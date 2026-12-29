mod actions;
mod background;
#[cfg(test)]
mod fixtures;
mod keys;
mod managed;
mod proxy_order;
mod records;
mod route;
mod rows;
mod table;

use crate::ui::unit;
use fileterm_lib::{AppError, commands};
use gpui_kit::{
    Context, Entity, ScrollHandle, TestSupportExt, Window,
    component::{
        Disableable,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
use serde_json::Value;

use crate::{Page, Workspace, tr};

pub(crate) struct Library {
    searches: Vec<(Page, Entity<InputState>)>,
    page: Option<Page>,
    items: Vec<Value>,
    scroll: ScrollHandle,
    revision: u64,
    loading: bool,
    cursor: Option<String>,
    total: usize,
    groups: Vec<(String, String)>,
    active: String,
    sort: crate::manager::Sort,
    proxy_order: Vec<String>,
    pub(crate) drawer: bool,
    routes: bool,
}

fn placeholder(page: Page, zh: bool) -> &'static str {
    match page {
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
    fn reset(&mut self, page: Page) {
        self.items.clear();
        self.scroll.set_offset(Default::default());
        self.total = 0;
        self.groups.clear();
        self.active.clear();
        self.sort = Default::default();
        self.routes = false;
        self.drawer = false;
        self.cursor = None;
        self.page = Some(page);
    }
    pub(crate) fn set_locale(&self, w: &mut Window, cx: &mut Context<Workspace>, zh: bool) {
        for (page, search) in &self.searches {
            search.update(cx, |input, cx| {
                input.set_placeholder(placeholder(*page, zh), w, cx)
            });
        }
    }

    pub(crate) fn new(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        let searches = [
            Page::Keys,
            Page::Proxies,
            Page::Background,
            Page::Records,
            Page::Transfers,
        ]
        .into_iter()
        .map(|page| {
            let search =
                cx.new(|cx| InputState::new(window, cx).placeholder(placeholder(page, zh)));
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
            (page, search)
        })
        .collect();
        Self {
            searches,
            page: None,
            items: vec![],
            scroll: ScrollHandle::new(),
            revision: 0,
            loading: false,
            cursor: None,
            total: 0,
            groups: vec![],
            active: String::new(),
            sort: Default::default(),
            proxy_order: vec![],
            drawer: false,
            routes: false,
        }
    }
}

enum Loaded {
    Proxies(Vec<Value>),
    Keys(Vec<Value>, Vec<(String, String)>),
    Records(Vec<Value>, Option<String>, usize),
    Snapshot(Value),
}

fn field<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

fn merge_transfer(snapshot: &mut Value, task: Value) -> bool {
    let id = field(&task, "id");
    if id.is_empty() {
        return false;
    }
    let Some(items) = snapshot["transfers"].as_array_mut() else {
        return false;
    };
    if let Some(item) = items.iter_mut().find(|item| item["id"] == id) {
        if item["updatedAt"].as_u64() > task["updatedAt"].as_u64() {
            return false;
        }
        *item = task;
    } else {
        items.insert(0, task);
    }
    true
}

impl Workspace {
    pub(crate) fn update_transfer(&mut self, task: Value, cx: &mut Context<Self>) {
        if merge_transfer(&mut self.sessions.snapshot, task)
            && (self.page == Page::Transfers || self.sessions.active.is_some())
            && !self.store.locked
        {
            cx.notify();
        }
    }

    pub(crate) fn load_library(&mut self, cx: &mut Context<Self>) {
        self.fetch_library(None, cx);
    }

    fn fetch_library(&mut self, cursor: Option<String>, cx: &mut Context<Self>) {
        let page = self.page;
        if self.store.locked || !self.library.searches.iter().any(|(p, _)| *p == page) {
            return;
        }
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
        let append = cursor.is_some();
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
                    let data = commands::app_read_mcp_call_log(app, Some(60), None, cursor).await?;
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
                if ws.page != page || ws.store.locked {
                    return;
                }
                match result {
                    Ok(Loaded::Snapshot(snapshot)) => ws.sessions.apply(snapshot, cx),
                    Ok(Loaded::Proxies(items)) => ws.library.items = items,
                    Ok(Loaded::Keys(items, groups)) => {
                        if !groups.iter().any(|(id, _)| id == &ws.library.active) {
                            ws.library.active.clear();
                        }
                        ws.library.groups = groups;
                        ws.library.items = items;
                    }
                    Ok(Loaded::Records(items, next, total)) => {
                        ws.library.total = total;
                        if append {
                            ws.library.items.extend(items);
                        } else {
                            ws.library.items = items;
                        }
                        ws.library.cursor = next;
                    }
                    Err(error) => ws.show_error(error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn library_page(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let zh = self.zh;
        let p = self.palette;
        let page = self.page;
        let lib = &self.library;
        let sidebar = if self.focus_mode {
            0.
        } else if self.collapsed {
            44.
        } else {
            self.sidebar_width
        };
        let viewport_width = crate::ui::design(window.viewport_size().width);
        let width = viewport_width - sidebar;
        let narrow = width < 740.;
        let inset = if narrow { 12. } else { 24. };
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
        let Some((_, search)) = lib.searches.iter().find(|(p, _)| *p == page) else {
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
        let short = records && (viewport_width <= 980. || table_width < 640.);
        let list = div()
            .id(format!("library-{page:?}"))
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&lib.scroll)
            .when(managed || records, |d| d.pb(unit(144.)))
            .when(rows.is_empty(), |list| {
                list.child(self.library_empty(!filter.is_empty()))
            })
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(idx, row)| self.library_row(idx, row, compact, short, cx)),
            )
            .when_some(lib.cursor.clone(), |list, cursor| {
                list.child(
                    div().flex().justify_center().py(unit(12.)).child(
                        Button::new("records-more")
                            .ghost()
                            .disabled(lib.loading)
                            .label(tr(zh, "加载更多", "Load more"))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                ws.fetch_library(Some(cursor.clone()), cx)
                            })),
                    ),
                )
            });
        let min = match page {
            Page::Keys if !compact => 740.,
            Page::Proxies if !compact => 620.,
            Page::Records => 446.,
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
            .child(self.entrance.section(1, card).test_support())
    }
}

#[cfg(test)]
mod tests {
    use super::merge_transfer;
    use crate::Page;
    use gpui_kit::{px, size, test::TestWindowExt};
    use serde_json::json;

    #[gpui_kit::test]
    fn language_switch_preserves_query_and_loaded_proxies(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(800.), px(650.)));
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                ws.sidebar_width = 360.;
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
            assert!(w.find("library-0-cell-0").bounds().size.width > px(100.));
            assert!(w.try_find("library-0-cell-1").is_none());
            w.click("manager-actions", cx);
            assert!(w.find("New proxy").bounds().right() < px(800.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ignores_stale_progress_and_updates_in_place() {
        let mut snapshot = json!({"transfers":[{"id":"x","updatedAt":10,"progress":54}]});
        assert!(!merge_transfer(
            &mut snapshot,
            json!({"id":"x","updatedAt":8})
        ));
        assert_eq!(snapshot["transfers"][0]["progress"], 54);
        assert!(merge_transfer(
            &mut snapshot,
            json!({"id":"x","updatedAt":12,"progress":72})
        ));
        assert!(merge_transfer(
            &mut snapshot,
            json!({"id":"b","updatedAt":13})
        ));
        assert_eq!(snapshot["transfers"].as_array().unwrap().len(), 2);
        assert_eq!(snapshot["transfers"][1]["progress"], 72);
        assert!(!merge_transfer(&mut snapshot, json!({})));
    }
}
