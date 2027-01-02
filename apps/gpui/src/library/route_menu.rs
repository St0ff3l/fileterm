use super::{Library, actions::Action, field};
use crate::{Page, Workspace, icon, tr, ui::unit};
use fileterm_lib::{commands, services::proxies::TestProxyInput};
use gpui_kit::{
    component::{Sizable, menu::PopupMenu, spinner::Spinner},
    prelude::*,
    *,
};
use serde_json::Value;
use std::rc::Rc;

pub(super) enum TestState {
    Pending(Rc<()>),
    Success(u64),
}

impl Library {
    pub(super) fn replace_routes(&mut self, items: Vec<Value>) {
        self.proxy_tests.retain(|id, _| {
            let same = |p: &&Value| p["host"].is_string() && p["id"] == *id;
            self.items
                .iter()
                .find(same)
                .zip(items.iter().find(same))
                .is_some_and(|(old, new)| {
                    [
                        "type",
                        "host",
                        "port",
                        "username",
                        "hasPassword",
                        "createdAt",
                        "updatedAt",
                    ]
                    .iter()
                    .all(|key| old[*key] == new[*key])
                })
        });
        self.items = items;
    }

    fn testing(&self, id: &str) -> bool {
        matches!(self.proxy_tests.get(id), Some(TestState::Pending(_)))
    }

    fn finish_test(&mut self, id: &str, request: &Rc<()>, latency: Option<u64>) -> bool {
        if !matches!(self.proxy_tests.get(id),Some(TestState::Pending(current)) if Rc::ptr_eq(current,request))
        {
            return false;
        }
        if let Some(ms) = latency {
            self.proxy_tests.insert(id.into(), TestState::Success(ms));
        } else {
            self.proxy_tests.remove(id);
        }
        true
    }
}

fn saved_test_input(proxy: &Value) -> Option<TestProxyInput> {
    Some(TestProxyInput {
        id: Some(proxy["id"].as_str()?.into()),
        proxy_type: Some(proxy["type"].as_str()?.into()),
        host: Some(proxy["host"].as_str()?.into()),
        port: Some(proxy["port"].as_u64()?.try_into().ok()?),
        username: Some(proxy["username"].as_str().unwrap_or_default().into()),
        password: None,
        target: None,
    })
}

pub(super) fn active(data: &Value) -> bool {
    matches!(
        field(&data["standaloneStatus"], "status"),
        "starting" | "running" | "stopping"
    )
}

pub(super) fn matches_filter(data: &Value, query: &str, masked: bool) -> bool {
    let matches = |v: &Value| match v {
        Value::String(value) => value.to_lowercase().contains(query),
        Value::Number(value) => value.to_string().contains(query),
        _ => false,
    };
    if query.is_empty() || matches(&data["name"]) || matches(&data["type"]) {
        return true;
    }
    if masked {
        return false;
    }
    if data["host"].is_string() {
        return ["host", "port", "username"]
            .iter()
            .any(|key| matches(&data[*key]));
    }
    matches(&data["scriptUrl"])
        || data["forwards"].as_array().is_some_and(|rules| {
            rules.iter().any(|rule| {
                ["bindHost", "bindPort", "targetHost", "targetPort"]
                    .iter()
                    .any(|key| matches(&rule[*key]))
            })
        })
}

impl Workspace {
    pub(super) fn interactive_route(
        &self,
        row: Stateful<Div>,
        data: &Value,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = field(data, "id").to_owned();
        let proxy = data["host"].is_string();
        row.role(Role::Button)
            .aria_label(field(data, "name").to_owned())
            .tab_index(0)
            .on_click(cx.listener(move |ws, e: &ClickEvent, w, cx| {
                if (e.is_keyboard() || e.click_count() == 2)
                    && ws.page == Page::Proxies
                    && !ws.library.loading
                    && ws.can_navigate()
                    && ws.library.items.iter().any(|item| {
                        item["id"] == id && item["host"].is_string() == proxy && !active(item)
                    })
                {
                    ws.library_action(Action::EditRoute, &id, w, cx);
                }
            }))
    }

    pub(super) fn test_saved_proxy(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.page != Page::Proxies || !self.can_navigate() || self.library.testing(id) {
            return;
        }
        let Some(input) = self
            .library
            .items
            .iter()
            .find(|p| p["id"] == id && p["host"].is_string())
            .and_then(saved_test_input)
        else {
            return;
        };
        let request = Rc::new(());
        let id = id.to_owned();
        self.library
            .proxy_tests
            .insert(id.clone(), TestState::Pending(request.clone()));
        cx.notify();
        let job = self.store.runtime.spawn(commands::app_test_proxy_profile(
            self.store.app.clone(),
            input,
        ));
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let latency = result
                    .as_ref()
                    .ok()
                    .filter(|r| r.success)
                    .map(|r| r.latency_ms.unwrap_or_default());
                if !ws.library.finish_test(&id, &request, latency) {
                    return;
                }
                if let Err(e) = result {
                    ws.show_error(e, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn proxy_test_button(
        &self,
        index: usize,
        id: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let label = tr(self.zh, "测试", "Test");
        let busy = self.library.testing(id);
        let (glyph, color, tip) = match self.library.proxy_tests.get(id) {
            Some(TestState::Success(ms)) => ("app-check", p.success, format!("{ms}ms")),
            _ => ("app-terminal", p.faint, label.to_string()),
        };
        let id = id.to_owned();
        div()
            .id(format!("library-{index}-TestProxy"))
            .role(Role::Button)
            .flex()
            .size(unit(28.))
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(unit(6.))
            .border_1()
            .border_color(p.border)
            .opacity(0.)
            .group_hover("library-row", move |s| {
                s.opacity(if busy { 0.35 } else { 0.62 })
            })
            .aria_label(label)
            .tooltip(move |w, cx| crate::ui::compact_tip(tip.clone(), w, cx))
            .when(busy, |d| {
                d.cursor_not_allowed()
                    .child(Spinner::new().with_size(unit(12.)))
            })
            .when(!busy, |d| {
                d.tab_index(0)
                    .cursor_pointer()
                    .group("library-action")
                    .focus_visible(move |s| s.opacity(1.).border_color(p.focus_ring))
                    .hover(move |s| s.opacity(1.).bg(p.hover).border_color(p.text))
                    .child(icon(glyph, 13., color).when(glyph != "app-check", |i| {
                        i.group_hover("library-action", move |s| s.text_color(p.text))
                    }))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        cx.stop_propagation();
                        ws.test_saved_proxy(&id, cx);
                    }))
            })
            .test_support()
    }

    pub(super) fn route_menu(
        &self,
        data: &Value,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let proxy = data["host"].is_string();
        let id = field(data, "id").to_owned();
        let owner = cx.weak_entity();
        let testing = self.library.testing(&id);
        let zh = self.zh;
        let locked = active(data) || self.library.tunnel_pending.contains_key(&id);

        move |mut menu, _, _| {
            let item = |label, action: Option<Action>, disabled: bool| {
                let owner = owner.clone();
                let id = id.clone();
                crate::ui::menu_action(label, false)
                    .disabled(disabled)
                    .on_click(move |_, w, cx| {
                        let _ = owner.update(cx, |ws, cx| {
                            if disabled
                                || ws.page != Page::Proxies
                                || !ws.can_navigate()
                                || ws.library.loading
                            {
                                return;
                            }
                            let Some(current) = ws
                                .library
                                .items
                                .iter()
                                .find(|p| p["id"] == id && p["host"].is_string() == proxy)
                            else {
                                return;
                            };
                            if active(current) {
                                return;
                            }
                            if let Some(action) = action {
                                ws.library_action(action, &id, w, cx)
                            } else {
                                ws.open_assignments(&id, w, cx)
                            }
                        });
                    })
            };
            if proxy {
                menu = menu
                    .item(item(
                        tr(zh, "管理关联连接", "Manage linked connections"),
                        None,
                        false,
                    ))
                    .item(item(
                        tr(zh, "测试", "Test"),
                        Some(Action::TestProxy),
                        testing,
                    ))
                    .separator();
            }
            let delete = if proxy {
                Action::DeleteProxy
            } else {
                Action::DeleteTunnel
            };
            menu.min_w(unit(144.))
                .item(item(
                    tr(zh, "编辑", "Edit"),
                    Some(Action::EditRoute),
                    locked,
                ))
                .item(item(tr(zh, "删除", "Delete"), Some(delete), locked).danger())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Page, TestState};
    use gpui_kit::{component::WindowExt, px, size, test::TestWindowExt};
    use serde_json::json;
    use std::rc::Rc;

    #[gpui_kit::test]
    fn test_results_follow_unchanged_routes_only(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                ws.set_library_fixture(Page::Proxies);
                let lib = &mut ws.library;
                let mut proxy =
                    json!({"id":"p","host":"proxy.example.test","port":1080,"type":"socks5"});
                lib.replace_routes(vec![proxy.clone()]);
                let first = Rc::new(());
                lib.proxy_tests
                    .insert("p".into(), TestState::Pending(first.clone()));
                assert!(lib.testing("p"));
                proxy["port"] = 1081.into();
                lib.replace_routes(vec![proxy.clone()]);
                assert!(!lib.testing("p"));
                let second = Rc::new(());
                lib.proxy_tests
                    .insert("p".into(), TestState::Pending(second.clone()));
                assert!(!lib.finish_test("p", &first, Some(99)));
                assert!(lib.finish_test("p", &second, Some(17)));
                proxy["usageCount"] = 3.into();
                lib.replace_routes(vec![proxy.clone()]);
                assert!(matches!(
                    lib.proxy_tests.get("p"),
                    Some(TestState::Success(17))
                ));
                for (field, value) in [
                    ("username", json!("changed")),
                    ("hasPassword", json!(true)),
                    ("createdAt", json!(5)),
                ] {
                    let pending = Rc::new(());
                    lib.proxy_tests
                        .insert("p".into(), TestState::Pending(pending.clone()));
                    proxy[field] = value;
                    lib.replace_routes(vec![proxy.clone()]);
                    assert!(lib.proxy_tests.is_empty());
                    assert!(!lib.finish_test("p", &pending, Some(9)));
                }
                lib.replace_routes(vec![]);
                assert!(lib.proxy_tests.is_empty());
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saved_proxy_test_includes_identity_without_exposing_password() {
        let proxy = json!({"id":"p", "type":"socks5", "host":"proxy.test", "port":1080, "username":"alice"});
        let input = super::saved_test_input(&proxy).unwrap();
        assert_eq!(input.id.as_deref(), Some("p"));
        assert_eq!(input.proxy_type.as_deref(), Some("socks5"));
        assert_eq!(input.host.as_deref(), Some("proxy.test"));
        assert_eq!(input.port, Some(1080));
        assert_eq!(input.username.as_deref(), Some("alice"));
        assert!(input.password.is_none() && input.target.is_none());
        let mut invalid = proxy;
        invalid["port"] = json!(65536);
        assert!(super::saved_test_input(&invalid).is_none());
    }

    #[test]
    fn proxy_and_tunnel_search_uses_configured_fields_not_usage_counts() {
        let proxy = serde_json::json!({"type":"http","name":"Test","host":"proxy.example","username":"Alice","port":3128,"usageCount":7});
        let tunnel = serde_json::json!({"type":"ssh","name":"Forward","forwards":[{"bindHost":"localhost","targetHost":"db.example","bindPort":8181,"targetPort":3306}]});
        for term in ["alice", "3128", "proxy.example"] {
            assert!(super::matches_filter(&proxy, term, false));
            assert!(!super::matches_filter(&proxy, term, true));
        }
        assert!(!super::matches_filter(&proxy, "7", false));
        for term in ["localhost", "db.example", "3306", "8181"] {
            assert!(super::matches_filter(&tunnel, term, false));
            assert!(!super::matches_filter(&tunnel, term, true));
        }
        assert!(super::matches_filter(&tunnel, "forward", true));
    }

    #[gpui_kit::test]
    fn standalone_tunnels_retry_and_ignore_old_actions(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Proxies);
                ws.library.items = vec![json!({
                    "id":"t", "type":"ssh", "standalone":{"connectionId":"test"},
                    "standaloneStatus":{"status":"starting"}
                })];
                let rev = ws.library.revision;
                ws.library_action(Action::StopTunnel, "t", w, cx);
                let first = ws.library.tunnel_pending["t"].clone();
                ws.finish_tunnel_toggle("t", &first, rev, Err("retry".into()), cx);
                assert_eq!(ws.library.tunnel_error.as_deref(), Some("retry"));
                ws.library_action(Action::StopTunnel, "t", w, cx);
                assert!(ws.library.tunnel_error.is_none());
                let second = ws.library.tunnel_pending["t"].clone();
                ws.finish_tunnel_toggle("t", &first, rev, Err("expired".into()), cx);
                assert!(Rc::ptr_eq(&second, &ws.library.tunnel_pending["t"]));
                ws.library.revision += 1;
                ws.library.items[0]["standaloneStatus"]["status"] = "stopping".into();
                ws.finish_tunnel_toggle("t", &second, rev, Ok(json!({"status":"running"})), cx);
                assert_eq!(
                    ws.library.items[0]["standaloneStatus"]["status"],
                    "stopping"
                );
                assert!(ws.library.tunnel_error.is_none());
                ws.library.items[0]["standaloneStatus"] =
                    json!({"status":"error","error":"bind failed"});
                cx.notify();
            });
        });
        for width in [780., 1522.] {
            cx.simulate_resize(size(px(width), px(797.)));
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.find(("tunnel-status-error", 0usize));
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn context_menu_and_running_tunnel_guards(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1522.), px(797.)));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Proxies);
                ws.library.items = vec![json!({
                    "id":"proxy","type":"socks5","name":"Test",
                    "host":"proxy.example.test","port":1080
                })];
                cx.notify();
            });
            w.render_frame(cx);
            let test = w.find("library-0-TestProxy").bounds();
            assert_eq!(test.size.width, super::unit(28.));
            assert_eq!(
                w.find("library-0-EditRoute").bounds().left() - test.right(),
                super::unit(6.)
            );
            w.right_click("library-0-cell-0", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("popup-menu").is_some());
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.simulate_resize(size(px(780.), px(797.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("library-0-cell-1").is_none());
            let test = w.find("library-0-TestProxy").bounds();
            let edit = w.find("library-0-EditRoute").bounds();
            assert_eq!(test.size.height, super::unit(28.));
            assert_eq!(edit.left() - test.right(), super::unit(6.));
            assert_eq!(edit.size, test.size);
        });
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                for state in ["starting", "running", "stopping"] {
                    ws.library.items = vec![json!({
                        "id":"t","type":"ssh","name":"Tunnel","standalone":{"connectionId":"test"},
                        "standaloneStatus":{"status":state}
                    })];
                    ws.library_action(Action::DeleteTunnel, "t", w, cx);
                    assert!(!w.has_active_dialog(cx));
                    if state == "stopping" {
                        ws.library_action(Action::StopTunnel, "t", w, cx);
                        assert!(ws.library.tunnel_pending.is_empty());
                    }
                }
                ws.library.items[0]["standaloneStatus"]["status"] = "stopped".into();
                let request = std::rc::Rc::new(());
                ws.library
                    .tunnel_pending
                    .insert("t".into(), request.clone());
                ws.library_action(Action::StartTunnel, "t", w, cx);
                ws.library_action(Action::DeleteTunnel, "t", w, cx);
                assert!(!w.has_active_dialog(cx));
                assert!(std::rc::Rc::ptr_eq(
                    &request,
                    &ws.library.tunnel_pending["t"]
                ));
                cx.notify();
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
