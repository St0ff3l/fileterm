mod actions;
mod keys;
mod route;
mod rows;

use fileterm_lib::{AppError, commands};
use gpui_kit::{
    Context, Entity, ScrollHandle, Window,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    px,
};
use serde_json::Value;

use crate::{Page, Workspace, icon, tr};

pub(crate) struct Library {
    searches: Vec<(Page, Entity<InputState>)>,
    page: Option<Page>,
    items: Vec<Value>,
    scroll: ScrollHandle,
    revision: u64,
    loading: bool,
    cursor: Option<String>,
}

impl Library {
    pub(crate) fn set_locale(&self, w: &mut Window, cx: &mut Context<Workspace>, zh: bool) {
        for (_, search) in &self.searches {
            search.update(cx, |input, cx| {
                input.set_placeholder(tr(zh, "搜索…", "Search…"), w, cx)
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
                cx.new(|cx| InputState::new(window, cx).placeholder(tr(zh, "搜索…", "Search…")));
            cx.subscribe(&search, |ws, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    ws.library.scroll.set_offset(Default::default());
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
        }
    }
}

enum Loaded {
    Items(Vec<Value>, Option<String>),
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
            self.library.items.clear();
            self.library.scroll.set_offset(Default::default());
            self.library.cursor = None;
            self.library.page = Some(page);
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
                    Loaded::Items(items, None)
                }
                Page::Keys => Loaded::Items(keys::list(app)?, None),
                Page::Records => {
                    let data = commands::app_read_mcp_call_log(app, Some(50), None, cursor).await?;
                    Loaded::Items(data.items, data.next_cursor.filter(|_| data.has_more))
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
                    Ok(Loaded::Items(items, next)) => {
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
        let compact = f32::from(window.viewport_size().width) - sidebar < 820.;
        let (symbol, empty) = match page {
            Page::Proxies => (
                "app-shield",
                tr(zh, "暂无代理或隧道", "No proxies or tunnels"),
            ),
            Page::Keys => ("material-key", tr(zh, "暂无密钥", "No keys yet")),
            Page::Background => (
                "app-history",
                tr(zh, "暂无后台会话", "No background sessions"),
            ),
            Page::Records => (
                "material-description",
                tr(zh, "还没有调用记录", "No call records yet"),
            ),
            Page::Transfers => ("app-transfer", tr(zh, "暂无传输任务", "No transfers")),
            _ => return div(),
        };
        let Some((_, search)) = lib.searches.iter().find(|(p, _)| *p == page) else {
            return div();
        };
        let filter = search.read(cx).value().trim().to_lowercase();
        let rows = self.library_rows(&filter);
        let empty_label = if lib.loading {
            tr(zh, "加载中…", "Loading…")
        } else if !filter.is_empty() {
            tr(zh, "没有匹配的结果", "No matching results")
        } else {
            empty
        };
        let title = div()
            .flex()
            .when(compact, |d| d.flex_wrap())
            .items_center()
            .flex_shrink_0()
            .pt(px(8.))
            .pb(px(16.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .min_w_0()
                    .when(!compact, |d| d.flex_1())
                    .when(compact, |d| d.w_full())
                    .truncate()
                    .text_size(px(24.))
                    .child(icon(symbol, 26., p.accent))
                    .child(page.title(zh)),
            )
            .child(
                div()
                    .when(!compact, |d| d.w(px(240.)))
                    .when(compact, |d| d.flex_1())
                    .min_w_0()
                    .child(
                        Input::new(search)
                            .aria_label(tr(zh, "搜索", "Search"))
                            .prefix(icon("app-search", 14., p.muted))
                            .cleanable(true)
                            .h(px(36.))
                            .text_size(px(13.))
                            .bg(p.card)
                            .border_color(p.border)
                            .rounded(px(8.)),
                    ),
            )
            .child(
                Button::new("library-refresh")
                    .ghost()
                    .small()
                    .accessibility_label(tr(zh, "刷新", "Refresh"))
                    .tooltip(tr(zh, "刷新", "Refresh"))
                    .child(icon("app-refresh", 16., p.muted))
                    .disabled(lib.loading)
                    .on_click(cx.listener(|ws, _, _, cx| ws.load_library(cx))),
            )
            .when(page == Page::Proxies, |bar| {
                bar.child(
                    Button::new("new-tunnel")
                        .label(tr(zh, "新建隧道", "New tunnel"))
                        .on_click(
                            cx.listener(|ws, _, w, cx| ws.edit_route(true, &Value::Null, w, cx)),
                        ),
                )
                .child(
                    Button::new("new-proxy")
                        .primary()
                        .label(tr(zh, "新建代理", "New proxy"))
                        .on_click(
                            cx.listener(|ws, _, w, cx| ws.edit_route(false, &Value::Null, w, cx)),
                        ),
                )
            })
            .when(page == Page::Keys, |bar| {
                bar.child(
                    Button::new("import-key")
                        .primary()
                        .label(tr(zh, "导入私钥", "Import key"))
                        .on_click(cx.listener(|ws, _, w, cx| ws.key_dialog(None, w, cx))),
                )
            });
        let list = div()
            .id(format!("library-{page:?}"))
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&lib.scroll)
            .when(rows.is_empty(), |list| {
                list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(156.))
                        .text_color(p.muted)
                        .child(empty_label),
                )
            })
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(idx, row)| self.library_row(idx, row, compact, cx)),
            )
            .when_some(lib.cursor.clone(), |list, cursor| {
                list.child(
                    div().flex().justify_center().py(px(12.)).child(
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
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .px(px(24.))
            .pt(px(18.))
            .pb(px(12.))
            .text_color(p.text)
            .text_size(px(13.))
            .child(title)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .shadow_sm()
                    .overflow_hidden()
                    .child(self.library_header(compact))
                    .child(list.vertical_scrollbar(&lib.scroll)),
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
            assert!(w.find("new-proxy").bounds().right() < px(800.));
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
