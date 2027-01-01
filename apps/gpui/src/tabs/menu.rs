use super::{Tab, close_revisions, order::TabSnapshot};
use crate::{Page, Workspace, tr};
use fileterm_lib::commands;
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant, menu::PopupMenu},
    prelude::*,
    *,
};
use serde_json::Value;
use std::rc::Rc;

#[derive(Clone, Copy)]
enum Action {
    Copy,
    Clone,
    Connect,
    ConnectAll,
    Disconnect,
    Log,
    Close,
    Others,
    All,
}

fn can_save_log(tab: &Value) -> bool {
    !matches!(tab["sessionType"].as_str(), Some("ftp" | "svn"))
}

fn reconnectable(tab: &Value) -> bool {
    tab["sessionType"] == "ssh"
        && tab["id"]
            .as_str()
            .is_some_and(|id| !id.starts_with("temporary-ssh-"))
        && !matches!(tab["status"].as_str(), Some("connecting" | "connected"))
}

impl Workspace {
    pub(super) fn tab_menu(
        &self,
        index: usize,
        order: Rc<TabSnapshot>,
        label: String,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let owner = cx.weak_entity();
        let zh = self.zh;
        let session = match &order.tabs[index] {
            Tab::Session(id) => self.sessions.tabs.iter().find(|t| t["id"] == *id),
            _ => None,
        };
        let can_open = session.is_some_and(|t| {
            t["id"]
                .as_str()
                .is_some_and(|id| !id.starts_with("temporary-ssh-"))
        });
        let status = session
            .and_then(|t| t["status"].as_str())
            .map(str::to_owned);
        let connect_all = self.sessions.pending_opens == 0
            && session.is_some()
            && self.sessions.tabs.iter().any(reconnectable);
        let log = session.is_some_and(can_save_log);
        move |menu, _, _| {
            let item = |title, action, enabled: bool| {
                let view = owner.clone();
                let order = order.clone();
                let label = label.clone();
                crate::ui::menu_item(title, String::new())
                    .disabled(!enabled)
                    .on_click(move |_, w, cx| {
                        let _ = view.update(cx, |ws, cx| {
                            if !enabled || !ws.can_navigate() || !order.matches(&mut ws.sessions) {
                                return;
                            }
                            ws.tab_menu_action(index, action, &label, w, cx);
                        });
                    })
            };
            menu.min_w(crate::ui::unit(120.))
                .item(item(tr(zh, "复制标签", "Copy Tab"), Action::Copy, true))
                .item(item(
                    tr(zh, "克隆连接", "Clone Connection"),
                    Action::Clone,
                    can_open,
                ))
                .separator()
                .item(item(
                    tr(zh, "连接", "Connect"),
                    Action::Connect,
                    can_open && matches!(status.as_deref(), Some("idle" | "error" | "closed")),
                ))
                .item(item(
                    tr(zh, "连接全部", "Connect All"),
                    Action::ConnectAll,
                    connect_all,
                ))
                .separator()
                .item(item(
                    tr(zh, "断开", "Disconnect"),
                    Action::Disconnect,
                    status.as_deref() == Some("connected"),
                ))
                .separator()
                .item(item(
                    tr(zh, "保存终端内容日志", "Save terminal content log"),
                    Action::Log,
                    log,
                ))
                .separator()
                .item(item(
                    tr(zh, "关闭", "Close"),
                    Action::Close,
                    session_present(&order.tabs[index]) || order.tabs.len() > 1,
                ))
                .separator()
                .item(item(
                    tr(zh, "关闭其他", "Close Others"),
                    Action::Others,
                    order.tabs.len() > 1,
                ))
                .item(item(tr(zh, "关闭全部", "Close All"), Action::All, true))
        }
    }

    fn tab_menu_action(
        &mut self,
        index: usize,
        action: Action,
        label: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            Action::Copy => cx.write_to_clipboard(ClipboardItem::new_string(label.into())),
            Action::Close => self.close_tab(index, w, cx),
            Action::All | Action::Others => {
                self.confirm_tab_batch(matches!(action, Action::Others).then_some(index), w, cx)
            }
            Action::ConnectAll => {
                let ids = self
                    .sessions
                    .tabs
                    .iter()
                    .filter(|t| reconnectable(t))
                    .filter_map(|t| t["id"].as_str().map(str::to_owned))
                    .collect();
                self.tab_batch(ids, true, w, cx);
            }
            _ => {
                let Some(Tab::Session(id)) = self.sessions.order.get(index).cloned() else {
                    return;
                };
                let Some(tab) = self.sessions.tabs.iter().find(|t| t["id"] == id) else {
                    return;
                };
                let app = self.store.app.clone();
                match action {
                    Action::Clone if tab["sessionType"] == "local" => self.local_terminal(w, cx),
                    Action::Clone => {
                        if let Some(key) = tab["profileId"].as_str() {
                            self.open_profile(key.into(), w, cx)
                        }
                    }
                    Action::Log if can_save_log(tab) => self.export_tab_log(id, w, cx),
                    Action::Disconnect if tab["status"] == "connected" => {
                        self.snapshot_task(commands::app_disconnect_tab(app, id), false, w, cx)
                    }
                    Action::Connect
                        if matches!(tab["status"].as_str(), Some("idle" | "closed" | "error")) =>
                    {
                        self.snapshot_task(commands::app_reconnect_tab(app, id), true, w, cx)
                    }
                    _ => {}
                }
            }
        }
    }

    fn confirm_tab_batch(&mut self, keep: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let order = self.sessions.tab_snapshot();
        let owner = cx.weak_entity();
        let title = if keep.is_some() {
            tr(zh, "关闭其他", "Close Others")
        } else {
            tr(zh, "关闭全部", "Close All")
        };
        let grouped = self.server_mode();
        let (ids, local) = closing(&order.tabs, keep, grouped);
        let revisions = Rc::new(
            ids.iter()
                .map(|id| close_revisions(&self.sessions, id))
                .collect::<Vec<_>>(),
        );
        let count = ids.len() + local.len();
        if count == 0 {
            return;
        }
        let note = if ids.is_empty() {
            if zh {
                format!("将关闭 {count} 个标签页。")
            } else {
                format!("Close {count} tabs?")
            }
        } else if zh {
            format!("将关闭 {count} 个标签页并断开其中的连接。")
        } else {
            format!("Close {count} tabs and disconnect their sessions?")
        };
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let view = owner.clone();
            let order = order.clone();
            let ids = ids.clone();
            let local = local.clone();
            let revisions = revisions.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(note.clone()))
                .in_window(w)
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if !ws.can_navigate()
                            || !order.matches(&mut ws.sessions)
                            || ws.server_mode() != grouped
                            || ids.iter().zip(revisions.iter()).any(|(id, previous)| {
                                close_revisions(&ws.sessions, id) != *previous
                            })
                        {
                            return;
                        }
                        if let Some(i) = keep
                            && i != ws.sessions.selected()
                        {
                            ws.switch_tab(i, w, cx);
                        }
                        for &i in local.iter().rev() {
                            ws.remove_local_tab(i);
                        }
                        if keep.is_none() {
                            ws.navigate(Page::Overview, cx);
                        } else {
                            ws.reveal_tab(ws.sessions.selected());
                            cx.notify();
                        }
                        ws.tab_batch(ids.clone(), false, w, cx);
                    });
                    true
                })
        });
    }

    fn tab_batch(&mut self, ids: Vec<String>, reconnect: bool, w: &Window, cx: &mut Context<Self>) {
        if ids.is_empty() || self.store.locked || (reconnect && self.sessions.pending_opens != 0) {
            return;
        }
        if reconnect {
            self.sessions.pending_opens += 1;
            cx.notify();
        }
        let targets = ids
            .into_iter()
            .map(|id| {
                let expected = (!reconnect).then(|| close_revisions(&self.sessions, &id));
                (id, expected)
            })
            .collect::<Vec<_>>();
        let request = self.sessions.activation_request;
        cx.spawn_in(w, async move |view, cx| {
            let mut active = None;
            for (id, expected) in targets {
                let Ok(Some(job)) = view.read_with(cx, |ws, _| {
                    if ws.store.locked {
                        return None;
                    }
                    let tab = ws.sessions.tabs.iter().find(|t| t["id"] == id)?;
                    if expected
                        .as_ref()
                        .is_some_and(|v| *v != close_revisions(&ws.sessions, &id))
                        || (reconnect && !reconnectable(tab))
                    {
                        return None;
                    }
                    let app = ws.store.app.clone();
                    Some(ws.store.runtime.spawn(async move {
                        if let Some(expected) = expected {
                            commands::app_close_confirmed_tab(app, id, expected).await
                        } else {
                            commands::app_reconnect_tab(app, id).await
                        }
                    }))
                }) else {
                    continue;
                };
                let result = job
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|s| s.map_err(|e| e.to_string()));
                if !matches!(
                    view.update(cx, |ws, cx| {
                        if ws.store.locked {
                            return false;
                        }
                        match result {
                            Ok(snapshot) => {
                                if reconnect {
                                    active = snapshot["activeTabId"].as_str().map(str::to_owned);
                                }
                                ws.sessions.apply(snapshot, cx);
                                true
                            }
                            Err(e) => {
                                ws.show_error(e, cx);
                                false
                            }
                        }
                    }),
                    Ok(true)
                ) {
                    active = None;
                    break;
                }
            }
            if reconnect {
                let _ = view.update_in(cx, |ws, w, cx| {
                    ws.sessions.pending_opens -= 1;
                    if active.is_some() && request == ws.sessions.activation_request {
                        ws.finish_open(active, w, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn session_present(tab: &Tab) -> bool {
    matches!(tab, Tab::Session(_))
}
fn closing(order: &[Tab], keep: Option<usize>, grouped: bool) -> (Vec<String>, Vec<usize>) {
    let protected = keep.and_then(|i| match order.get(i) {
        Some(Tab::Session(id) | Tab::Monitor(id, _)) => Some(id),
        _ => None,
    });
    let mut ids = Vec::new();
    let mut local = Vec::new();
    for (i, tab) in order.iter().enumerate() {
        match tab {
            Tab::Session(id) => {
                if Some(id) != protected {
                    ids.push(id.clone());
                }
            }
            Tab::Home(page)
                if grouped && !matches!(page, Page::Transfers | Page::VersionControl(_)) => {}
            _ if Some(i) != keep => local.push(i),
            _ => {}
        }
    }
    (ids, local)
}

#[cfg(test)]
mod tests {
    use super::{Page, Tab, can_save_log, closing, reconnectable};
    #[test]
    fn file_and_svn_tabs_do_not_offer_terminal_logs() {
        for kind in ["ftp", "svn", "local", "ssh", "serial"] {
            assert_eq!(
                can_save_log(&serde_json::json!({"sessionType":kind})),
                !matches!(kind, "ftp" | "svn")
            );
        }
    }

    use crate::session::MonitorPage;
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[gpui_kit::test]
    fn reconnect_batch_does_not_overlap_or_steal_focus_when_skipped(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                ws.sessions.active = None;
                ws.tab_batch(vec!["terminal-demo".into()], true, w, cx);
                assert_eq!(ws.sessions.pending_opens, 1);
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.sessions.pending_opens, 0);
                assert!(ws.sessions.active.is_none());
                ws.finish_open(Some("terminal-demo".into()), w, cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("terminal-demo"));
                assert!(ws.sessions.focus.is_focused(w));
                let other = cx.focus_handle();
                other.focus(w, cx);
                ws.finish_open(Some("closed".into()), w, cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("terminal-demo"));
                assert!(other.is_focused(w));
                ws.sessions.pending_opens += 1;
                ws.tab_batch(vec!["missing".into()], true, w, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.pending_opens, 1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeping_monitor_protects_its_session_and_only_idle_saved_ssh_can_reconnect() {
        let tabs = [
            Tab::Home(Page::Overview),
            Tab::Session("a".into()),
            Tab::Monitor("a".into(), MonitorPage::System),
            Tab::Session("b".into()),
        ];
        assert_eq!(closing(&tabs, Some(2), false), (vec!["b".into()], vec![0]));
        assert_eq!(closing(&tabs, Some(2), true), (vec!["b".into()], vec![]));
        assert_eq!(
            closing(&tabs, None, true),
            (vec!["a".into(), "b".into()], vec![2])
        );
        assert_eq!(
            closing(&tabs, None, false),
            (vec!["a".into(), "b".into()], vec![0, 2])
        );
        let mut tab = json!({"id":"a","sessionType":"ssh","status":"idle"});
        assert!(reconnectable(&tab));
        tab["status"] = json!("connected");
        assert!(!reconnectable(&tab));
        tab["id"] = json!("temporary-ssh-x");
        tab["status"] = json!("error");
        assert!(!reconnectable(&tab));
    }

    #[gpui_kit::test]
    fn cancel_batch_restores_terminal_focus_and_keeps_all_tabs(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, _| ws.embedded_editor = false);
            w.render_frame(cx);
            w.click("overview-new", cx);
        });
        cx.run_until_parked();
        let (editor, previous) = cx.update(|w, cx| {
            let editor = view.read(cx).editor_window.unwrap();
            let previous = editor
                .update(cx, |_, child, cx| {
                    child.render_frame(cx);
                    child.focused(cx).unwrap()
                })
                .unwrap();
            crate::visual::connected_workspace(&view, w, cx);
            (editor, previous)
        });
        for escape in [true, false] {
            let before = cx.update(|w, cx| {
                let before = view.read(cx).sessions.order.clone();
                view.update(cx, |ws, cx| ws.confirm_tab_batch(None, w, cx));
                w.render_frame(cx);
                before
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.find("cancel");
                if escape {
                    w.press("escape", cx);
                } else {
                    w.click("cancel", cx);
                }
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                let sessions = &view.read(cx).sessions;
                assert!(sessions.order == before);
                assert!(sessions.focus.is_focused(w));
                assert_eq!(view.read(cx).editor_window, Some(editor));
                editor
                    .update(cx, |_, child, cx| {
                        child.render_frame(cx);
                        assert!(previous.is_focused(child));
                    })
                    .unwrap();
                assert!(w.try_find("cancel").is_none());
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn batch_checks_home_identity_and_preserves_the_chosen_layout(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.new_home(cx);
                ws.confirm_tab_batch(Some(1), w, cx);
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, _| ws.sessions.reorder(1, 0));
            w.click("ok", cx);
            assert_eq!(view.read(cx).sessions.order.len(), 3);
        });
        cx.run_until_parked();
        let chosen = cx.update(|w, cx| {
            let key = view.update(cx, |ws, cx| {
                ws.switch_tab(1, w, cx);
                ws.confirm_tab_batch(Some(1), w, cx);
                ws.sessions.layout_key().unwrap().to_owned()
            });
            w.render_frame(cx);
            key
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("ok", cx);
            view.update(cx, |ws, _| {
                assert_eq!(ws.sessions.order.len(), 1);
                assert_eq!(ws.sessions.selected(), 0);
                assert_eq!(ws.sessions.layout_key(), Some(chosen.as_str()));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn backend_rejects_stale_close_before_worker_cleanup() {
        let (store, root) = crate::visual::fixture();
        store.runtime.block_on(async {
            let state = store.app.state::<fileterm_lib::services::WorkspaceState>();
            let fixture: serde_json::Value =
                serde_json::from_str(include_str!("../session/fixture.json")).unwrap();
            let id = "terminal-demo";
            state
                .tabs
                .write()
                .await
                .push(serde_json::from_value(fixture["tabs"][0].clone()).unwrap());
            let session = json!({
                "profileId":"id0","aiSessionRevision":"0","accessHost":"demo","summary":"",
                "terminalTranscript":"","remotePath":"/","followShellCwd":false,"remoteFilesLoading":false,
                "remoteFiles":[],"fileAccessMode":"user","hasReusableSudoAuth":false,"connected":true,
                "capabilities":fileterm_lib::services::workspace::ConnectionCapabilities::for_session_type("ssh")
            });
            state
                .sessions
                .write()
                .await
                .insert(id.into(), serde_json::from_value(session).unwrap());
            state.touch_ai_session_revision(id).await;
            let close = |rev: &str| {
                fileterm_lib::commands::app_close_confirmed_tab(
                    store.app.clone(),
                    id.into(),
                    std::collections::BTreeMap::from([(id.into(), Some(rev.to_owned()))]),
                )
            };
            close("0").await.unwrap();
            assert_eq!(state.tabs.read().await.len(), 1);
            assert!(state.sessions.read().await.contains_key(id));
            close("1").await.unwrap();
            assert!(state.tabs.read().await.is_empty());
            assert!(state.sessions.read().await.is_empty());
        });
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn close_confirmation_rejects_replaced_sessions_and_new_panes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| crate::visual::connected_workspace(&view, w, cx));
        for batch in [false, true] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    if batch {
                        ws.confirm_tab_batch(None, w, cx);
                    } else {
                        ws.close_session_tab("terminal-demo".into(), false, w, cx);
                    }
                })
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                view.update(cx, |ws, _| {
                    let snapshot = &mut ws.sessions.snapshot;
                    if batch {
                        snapshot["tabs"]
                            .as_array_mut()
                            .unwrap()
                            .push(json!({"id":"child","paneRootTabId":"terminal-demo"}));
                    } else {
                        snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                            "replacement".into();
                    }
                });
                w.click("ok", cx);
                assert_eq!(
                    view.read(cx).sessions.active.as_deref(),
                    Some("terminal-demo")
                );
            });
            cx.run_until_parked();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn batch_confirmation_rejects_a_changed_tab_list(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.confirm_tab_batch(None, w, cx);
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.new_home(cx));
            w.click("ok", cx);
            assert_eq!(view.read(cx).sessions.order.len(), 3);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
