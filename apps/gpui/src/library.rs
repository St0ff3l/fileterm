use crate::ui::PanelButton as _;
mod actions;
mod assignments;
mod background;
#[cfg(test)]
mod fixtures;
mod key_folders;
mod keys;
mod managed;
mod policy;
mod proxy_order;
mod records;
mod route;
mod route_menu;
mod rows;
mod table;
mod transfers;
pub(crate) use transfers::reconcile_transfers;
pub(crate) use transfers::transfer_bytes;

use crate::ui::unit;
use fileterm_lib::{AppError, commands};
use gpui_kit::{
    Context, Entity, Role, ScrollHandle, TestSupportExt, Window,
    component::{
        Disableable,
        button::ButtonVariants,
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
use serde_json::Value;
use std::collections::HashSet;

use crate::{Page, Workspace, tr};

pub(crate) struct Library {
    transfers: transfers::Center,
    searches: Vec<(Page, Entity<InputState>)>,
    background_searches: std::collections::HashMap<String, Entity<InputState>>,
    page: Option<Page>,
    items: Vec<Value>,
    scroll: ScrollHandle,
    revision: u64,
    deferred: Option<(Page, Option<String>)>,
    loading: bool,
    cursor: Option<String>,
    total: usize,
    assignment_notice: Option<bool>,
    tunnel_error: Option<String>,
    records_error: Option<String>,
    records_loaded: bool,
    key_tree: key_folders::Tree,
    groups: Vec<(String, String)>,
    active: String,
    sort: crate::manager::Sort,
    proxy_order: Vec<String>,
    tunnel_pending: std::collections::HashMap<String, std::rc::Rc<()>>,
    proxy_tests: std::collections::HashMap<String, route_menu::TestState>,
    pub(crate) drawer: bool,
    pub(crate) routes: bool,
    policy: policy::Policy,
    saved_routes: Vec<route::Saved>,
}

fn placeholder(page: Page, zh: bool) -> &'static str {
    match page {
        Page::Background => tr(zh, "筛选后台会话...", "Filter background sessions..."),
        Page::Keys => tr(zh, "筛选密钥...", "Filter keys..."),
        Page::Proxies => tr(zh, "筛选代理与隧道...", "Filter proxies and tunnels..."),
        _ => tr(zh, "搜索…", "Search…"),
    }
}

impl Library {
    pub(crate) fn set_sort(&mut self, choice: crate::manager::Sort) {
        self.sort = choice;
        self.scroll.set_offset(Default::default());
    }
    fn defer_load(&mut self, page: Page, cursor: Option<String>) {
        // A mutation supersedes any older in-flight page, including an append.
        self.revision += 1;
        self.loading = false;
        self.deferred = Some((page, cursor));
    }

    fn reset(&mut self, page: Page) {
        self.items.clear();
        self.proxy_tests.clear();
        self.tunnel_pending.clear();
        self.assignment_notice = None;
        self.tunnel_error = None;
        self.scroll.set_offset(Default::default());
        self.total = 0;
        self.records_error = None;
        self.records_loaded = false;
        self.groups.clear();
        self.key_tree = Default::default();
        self.active.clear();
        self.sort = Default::default();
        self.routes = false;
        self.policy = Default::default();
        self.drawer = false;
        self.cursor = None;
        self.page = Some(page);
    }
    pub(crate) fn set_locale(&self, w: &mut Window, cx: &mut Context<Workspace>, zh: bool) {
        for (page, search) in self
            .searches
            .iter()
            .map(|(page, search)| (*page, search))
            .chain(
                self.background_searches
                    .values()
                    .map(|input| (Page::Background, input)),
            )
        {
            search.update(cx, |input, cx| {
                input.set_placeholder(placeholder(page, zh), w, cx)
            });
        }
    }

    fn search_input(
        page: Page,
        window: &mut Window,
        cx: &mut Context<Workspace>,
        zh: bool,
    ) -> Entity<InputState> {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder(page, zh)));
        cx.subscribe(&search, |ws, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                ws.library.scroll.set_offset(Default::default());
            }
            if matches!(
                event,
                InputEvent::Focus | InputEvent::Blur | InputEvent::Change
            ) {
                cx.notify();
            }
        })
        .detach();
        search
    }

    pub(crate) fn new(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        // HomeWorkspace keeps hidden home tabs alive but unmounts the page
        // when navigating elsewhere inside a tab. Drop just those queries.
        cx.observe_self(|ws, _| {
            if !ws.library.background_searches.is_empty() {
                let homes = ws
                    .sessions
                    .background_home_ids()
                    .map(|(_, id)| id)
                    .collect::<std::collections::HashSet<_>>();
                ws.library
                    .background_searches
                    .retain(|id, _| homes.contains(id.as_str()));
            }
        })
        .detach();
        let searches = [
            Page::Keys,
            Page::Proxies,
            Page::Background,
            Page::Records,
            Page::Transfers,
        ]
        .into_iter()
        .map(|page| {
            let search = Self::search_input(page, window, cx, zh);
            (page, search)
        })
        .collect();
        Self {
            transfers: Default::default(),
            searches,
            background_searches: Default::default(),
            page: None,
            items: vec![],
            scroll: ScrollHandle::new(),
            revision: 0,
            deferred: None,
            loading: false,
            cursor: None,
            total: 0,
            records_error: None,
            assignment_notice: None,
            tunnel_error: None,
            records_loaded: false,
            key_tree: Default::default(),
            groups: vec![],
            active: String::new(),
            sort: Default::default(),
            proxy_order: vec![],
            tunnel_pending: Default::default(),
            proxy_tests: Default::default(),
            drawer: false,
            routes: false,
            policy: Default::default(),
            saved_routes: Vec::new(),
        }
    }
}

enum Loaded {
    Proxies(Vec<Value>),
    Keys(Vec<Value>, Value),
    Records(Vec<Value>, Option<String>, usize),
    Snapshot(Value),
}

fn field<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

// A split root may itself be the first leaf. Hide only the other leaves,
// including older snapshots that do not carry paneRootTabId on each tab.
fn session_roots(tabs: &[Value], background: bool) -> impl Iterator<Item = &Value> {
    let mut hidden = HashSet::new();
    for tab in tabs {
        if tab["paneRoot"].is_object()
            && let Ok(pane) =
                serde_json::from_value::<fileterm_lib::services::PaneNode>(tab["paneRoot"].clone())
        {
            hidden.extend(pane.leaf_tab_ids());
            hidden.remove(field(tab, "id"));
        }
    }
    let mut seen = HashSet::new();
    tabs.iter().filter(move |tab| {
        let id = field(tab, "id");
        (tab["isBackground"] == true) == background
            && !id.is_empty()
            && field(tab, "paneRootTabId").is_empty()
            && !hidden.contains(id)
            && seen.insert(id)
    })
}

fn merge_transfer(snapshot: &mut Value, task: Value) -> Option<(&mut Vec<Value>, usize)> {
    let id = field(&task, "id");
    if id.is_empty() {
        return None;
    }
    if snapshot["transfers"].is_null() {
        snapshot["transfers"] = serde_json::json!([]);
    }
    let items = snapshot["transfers"].as_array_mut()?;
    let index = if let Some(index) = items.iter().position(|item| item["id"] == id) {
        if transfers::newer(&items[index], &task) {
            return None;
        }
        items[index] = task;
        index
    } else {
        items.push(task);
        items.len() - 1
    };
    Some((items, index))
}

impl Workspace {
    pub(crate) fn update_transfer(&mut self, task: Value, cx: &mut Context<Self>) {
        let Some((items, index)) = merge_transfer(&mut self.sessions.snapshot, task) else {
            return;
        };
        let notice = self.sessions.upload_notices.event(&items[index], self.zh);
        let completed =
            (items[index]["status"] == "done" && !self.store.locked).then(|| items[index].clone());
        let count = items.len();
        transfers::retain_history(items);
        if count != items.len() {
            self.sessions.upload_notices.retain(items);
        }
        if self.store.locked {
            return;
        }
        if let Some(task) = completed {
            self.refresh_transfer_destination(&task, cx);
        }
        if let Some(message) = notice {
            self.show_error(message, cx);
        } else if self.page == Page::Transfers || self.sessions.active.is_some() {
            cx.notify();
        }
    }

    pub(crate) fn resume_library(&mut self, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let deferred = self.library.deferred.take();
        if self.page == Page::Proxies && !self.library.saved_routes.is_empty() {
            self.load_library(cx);
        } else if let Some((page, cursor)) = deferred
            && page == self.page
        {
            self.fetch_library(cursor, cx);
        }
        self.apply_saved_routes(cx);
    }

    pub(crate) fn load_library(&mut self, cx: &mut Context<Self>) {
        self.fetch_library(None, cx);
    }

    fn fetch_library(&mut self, cursor: Option<String>, cx: &mut Context<Self>) {
        let page = self.page;
        if !self.library.searches.iter().any(|(p, _)| *p == page) {
            return;
        }
        if self.store.locked {
            self.library.defer_load(page, cursor);
            return;
        }
        if page == Page::Records && self.library.page == Some(page) && self.library.loading {
            return;
        }
        self.library.records_error = None;
        self.library.key_tree.delete_error = None;
        self.library.deferred = None;
        if self.library.page != Some(page) {
            self.library.reset(page);
            if page == Page::Proxies {
                self.library.proxy_order.clear();
                match commands::app_get_ui_state_item(
                    self.store.app.clone(),
                    proxy_order::KEY.into(),
                ) {
                    Ok(Some(value)) => match serde_json::from_str(&value) {
                        Ok(order) => self.library.proxy_order = order,
                        Err(e) => self.show_error(e.to_string(), cx),
                    },
                    Err(e) => self.show_error(e.to_string(), cx),
                    Ok(None) => {}
                }
            }
            if matches!(page, Page::Proxies | Page::Keys | Page::Background) {
                match commands::app_get_ui_state_item(
                    self.store.app.clone(),
                    crate::manager::Manager::sort_key(page),
                ) {
                    Ok(sort) => {
                        self.library.sort =
                            crate::manager::Sort::library(sort.as_deref().unwrap_or_default(), page)
                    }
                    Err(e) => self.show_error(e.to_string(), cx),
                }
            }
        }
        let request_cursor = cursor.clone();
        self.library.revision += 1;
        self.library.loading = true;
        let revision = self.library.revision;
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(async move {
            Ok::<_, AppError>(match page {
                Page::Background | Page::Transfers => {
                    Loaded::Snapshot(commands::app_get_snapshot(app).await?)
                }
                Page::Proxies => {
                    let mut items = commands::app_list_proxy_profiles(app.clone()).await?;
                    items.extend(commands::app_list_tunnel_profiles(app).await?);
                    items.sort_by_key(|data| {
                        (
                            proxy_order::protocol(data),
                            std::cmp::Reverse(proxy_order::timestamp(data).unwrap_or(0)),
                        )
                    });
                    Loaded::Proxies(items)
                }
                Page::Keys => keys::list(app)?,
                Page::Records => {
                    let data = commands::app_read_mcp_call_log(app, Some(60), None, request_cursor)
                        .await?;
                    Loaded::Records(
                        data.items,
                        data.next_cursor.filter(|_| data.has_more),
                        data.total,
                    )
                }
                _ => unreachable!(),
            })
        });
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                if ws.library.revision != revision {
                    return;
                }
                ws.library.loading = false;
                if ws.page != page {
                    return;
                }
                if ws.store.locked {
                    ws.library.defer_load(page, cursor);
                    return;
                }
                match result {
                    Ok(Loaded::Snapshot(snapshot)) => ws.sessions.apply(snapshot, cx),
                    Ok(Loaded::Proxies(items)) => ws.library.replace_routes(items),
                    Ok(Loaded::Keys(items, state)) => {
                        ws.library.items = items;
                        ws.library.apply_key_tree(state);
                    }
                    Ok(Loaded::Records(items, next, total)) => {
                        ws.library
                            .accept_records(items, next, total, cursor.is_some());
                    }
                    Err(error) if page == Page::Records => ws.library.records_error = Some(error),
                    Err(error) => ws.show_error(error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn library_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let zh = self.zh;
        let p = self.palette;
        let page = self.page;
        let background_query = if page == Page::Background {
            let current = self.sessions.home;
            self.sessions
                .background_home_ids()
                .find(|(i, _)| *i == current)
                .map(|(_, id)| {
                    self.library
                        .background_searches
                        .entry(id.to_owned())
                        .or_insert_with(|| Library::search_input(page, window, cx, zh))
                        .clone()
                })
        } else {
            None
        };
        let lib = &self.library;
        let sidebar = if self.server_mode() {
            self.host_width()
        } else if self.collapsed {
            44.
        } else {
            self.sidebar_width
        };
        let viewport_width = crate::ui::design(window.viewport_size().width);
        let width = viewport_width - sidebar;
        let narrow = width < 740.;
        let background = page == Page::Background;
        let inset = if narrow && !background { 12. } else { 24. };
        let managed = matches!(page, Page::Keys | Page::Proxies);
        let records = page == Page::Records;
        let compact = if managed { width < 600. } else { width < 820. };
        let side_width = if !managed || compact {
            0.
        } else if narrow {
            (width * 0.25).max(148.)
        } else {
            224.
        };
        let table_width = width - 2. * inset - side_width - 2.;
        let Some(search) = background_query.as_ref().or_else(|| {
            lib.searches
                .iter()
                .find(|(p, _)| *p == page)
                .map(|(_, input)| input)
        }) else {
            return div();
        };
        let filter = if records {
            String::new()
        } else {
            search.read(cx).value().trim().to_lowercase()
        };
        let rows = self.library_rows(&filter);
        let title = self.library_title(width, search, window, cx);
        let mut card = self.manager_card();
        if side_width > 0. && !lib.routes {
            card = card.child(self.library_groups(side_width, cx));
        }
        let short = (records && (viewport_width <= 980. || table_width < 640.))
            || (background && viewport_width <= 980.);
        let rendered = if page == Page::Keys {
            self.key_rows(rows, &filter, compact, window, cx)
        } else if background {
            let count = rows.len();
            rows.into_iter()
                .enumerate()
                .map(|(i, row)| self.background_row(row, short, i + 1 == count, window, cx))
                .collect()
        } else {
            rows.into_iter()
                .enumerate()
                .map(|(idx, row)| self.library_row(idx, row, compact, short, cx))
                .collect()
        };
        let list = div()
            .id(format!("library-{page:?}"))
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&lib.scroll)
            .when(managed || records || background, |d| d.pb(unit(144.)))
            .when(rendered.is_empty() && lib.records_error.is_none(), |list| {
                list.child(self.library_empty(!filter.is_empty()))
            })
            .children(rendered)
            .when_some(lib.cursor.clone(), |list, cursor| {
                list.child(
                    div().flex().justify_center().py(unit(12.)).child(
                        p.action_button("records-more")
                            .ghost()
                            .loading(lib.loading)
                            .disabled(lib.loading)
                            .panel_label(tr(zh, "加载更多", "Load more"))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                ws.fetch_library(Some(cursor.clone()), cx)
                            })),
                    ),
                )
            });
        let min = match page {
            Page::Keys if !compact => 740.,
            Page::Proxies if !compact => 620.,
            Page::Records if short => 474.,
            Page::Records => 630.,
            Page::Background if short => 755.,
            Page::Background => 858.,
            _ => 0.,
        };
        let data = div()
            .size_full()
            .min_w(unit(min))
            .flex()
            .flex_col()
            .child(
                self.library_header(compact, short, cx)
                    .id("library-head")
                    .test_support(),
            )
            .child(crate::scroll::vertical(list, &lib.scroll, p));
        let table = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(div().size_full().child(data).overflow_x_scrollbar())
            .when(managed, |d| {
                d.child(self.manager_drawer(self.page, table_width, viewport_width, cx))
            });
        let card = if lib.routes {
            card.child(self.library_routes(cx))
        } else {
            card.child(table)
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .px(unit(inset))
            .pt(unit(18.))
            .pb(unit(12.))
            .text_color(p.text)
            .text_size(crate::ui::text(13.))
            .child(self.entrance.section(0, title))
            .when_some(
                lib.assignment_notice.filter(|_| page == Page::Proxies),
                |d, refreshed| {
                    d.child(
                        div()
                            .id("assignment-notice")
                            .role(Role::Status)
                            .py(unit(8.))
                            .px(unit(16.))
                            .border_b_1()
                            .border_color(p.border)
                            .text_color(p.muted)
                            .text_size(crate::ui::text(12.))
                            .child(assignments::notice(self.zh, refreshed))
                            .test_support(),
                    )
                },
            )
            .when_some(lib.records_error.clone(), |d, message| {
                d.child(
                    div()
                        .id("records-error")
                        .role(Role::Alert)
                        .text_color(p.danger)
                        .text_size(crate::ui::text(12.))
                        .mb(unit(10.))
                        .child(message)
                        .test_support(),
                )
            })
            .child(self.entrance.section(1, card).test_support())
            .when_some(
                lib.tunnel_error.as_ref().filter(|_| page == Page::Proxies),
                |d, error| {
                    d.child(
                        table::tunnel_error(p)
                            .id("standalone-error")
                            .role(Role::Alert)
                            .test_support()
                            .my(unit(11.))
                            .child(crate::editor::localize_connection_error(error, self.zh)),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::merge_transfer;
    use crate::Page;
    use gpui_kit::{px, size, test::TestWindowExt};
    use serde_json::json;

    #[gpui_kit::test]
    fn records_retry_preserves_rows_and_refresh_resets_scroll(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Records);
                let lib = &mut ws.library;
                lib.records_error = Some("Read failed".into());
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.find("records-error").bounds().size.height > px(0.));
            assert!(w.find("record-0").bounds().size.height > px(0.));
            view.update(cx, |ws, _| {
                let lib = &mut ws.library;
                let offset = gpui_kit::point(px(0.), px(-24.));
                lib.scroll.set_offset(offset);
                lib.accept_records(vec![json!({"id":"r3"})], Some("next".into()), 7, true);
                assert_eq!(lib.items.len(), 4);
                assert_eq!(lib.scroll.offset(), offset);
                assert!(lib.records_error.is_none());
                lib.accept_records(vec![], Some(String::new()), 0, false);
                assert!(lib.items.is_empty() && lib.cursor.is_none() && lib.records_loaded);
                assert_eq!(lib.scroll.offset(), Default::default());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn locked_library_defers_pagination_and_drops_stale_requests(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.page = Page::Records;
                ws.store.locked = true;
                ws.fetch_library(Some("next".to_owned()), cx);
                ws.resume_library(cx);
                assert!(!ws.library.loading);
                assert_eq!(
                    ws.library.deferred.as_ref().unwrap().1.as_deref(),
                    Some("next")
                );
                ws.load_library(cx);
                assert!(ws.library.deferred.as_ref().unwrap().1.is_none());
                let revision = ws.library.revision;
                ws.page = Page::Keys;
                ws.store.locked = false;
                ws.resume_library(cx);
                assert_eq!(ws.library.revision, revision);
                assert!(ws.library.deferred.is_none());
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn language_switch_preserves_query_and_loaded_proxies(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(630.), px(650.)));
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                ws.set_navigation(360.);
                ws.page = Page::Proxies;
                ws.library.page = Some(Page::Proxies);
                ws.library.items = vec![
                    json!({
                        "id":"a","name":"Example","type":"socks5",
                        "host":"example.test","port":9000
                    }),
                    json!({
                        "id":"b","name":"Other","type":"http",
                        "host":"other.test","port":9001
                    }),
                ];
                let input = &ws
                    .library
                    .searches
                    .iter()
                    .find(|(page, _)| *page == Page::Proxies)
                    .unwrap()
                    .1;
                input.update(cx, |input, cx| input.set_value("example", w, cx));
                ws.zh = false;
                ws.library.set_locale(w, cx, false);
                let query = input.read(cx).value();
                assert_eq!(query.as_str(), "example");
                assert_eq!(ws.library_rows(&query).len(), 1);
                ws.store.preferences["maskConnectionAddresses"] = true.into();
                assert!(ws.library_rows("example.test").is_empty());
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(workspace.read(cx).sidebar_width, 190.);
            assert!(w.find("library-0-cell-0").bounds().size.width > px(100.));
            assert!(w.try_find("library-0-cell-1").is_none());
            w.click("manager-actions", cx);
            assert!(w.find("New proxy").bounds().right() < px(630.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ignores_stale_progress_and_updates_in_place() {
        let mut snapshot = json!({"transfers":[{"id":"x","updatedAt":10,"progress":54}]});
        assert!(merge_transfer(&mut snapshot, json!({"id":"x","updatedAt":8})).is_none());
        assert_eq!(snapshot["transfers"][0]["progress"], 54);
        assert_eq!(
            merge_transfer(
                &mut snapshot,
                json!({"id":"x","updatedAt":12,"progress":72})
            )
            .unwrap()
            .1,
            0
        );
        assert_eq!(
            merge_transfer(&mut snapshot, json!({"id":"b","updatedAt":13}))
                .unwrap()
                .1,
            1
        );
        assert_eq!(snapshot["transfers"].as_array().unwrap().len(), 2);
        assert_eq!(snapshot["transfers"][0]["progress"], 72);
        assert!(merge_transfer(&mut snapshot, json!({})).is_none());
    }
}
