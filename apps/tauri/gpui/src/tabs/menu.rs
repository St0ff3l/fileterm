use super::Tab;
use crate::{Page, Workspace, tr};
use fileterm_lib::commands;
use gpui_kit::{
    component::{
        WindowExt,
        button::ButtonVariant,
        menu::{PopupMenu, PopupMenuItem},
    },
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
        order: Rc<Vec<Tab>>,
        label: String,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let owner = cx.weak_entity();
        let zh = self.zh;
        let session = match &order[index] {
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
        let connect_all = session.is_some() && self.sessions.tabs.iter().any(reconnectable);
        let log = session.is_some_and(|t| t["sessionType"] != "ftp");
        move |menu, _, _| {
            let item = |title, action, enabled: bool| {
                let view = owner.clone();
                let order = order.clone();
                let label = label.clone();
                PopupMenuItem::new(title)
                    .disabled(!enabled)
                    .on_click(move |_, w, cx| {
                        let _ = view.update(cx, |ws, cx| {
                            if !enabled || !ws.can_navigate() || ws.sessions.order != *order {
                                return;
                            }
                            ws.tab_menu_action(index, action, &label, w, cx);
                        });
                    })
            };
            menu.item(item(tr(zh, "复制标签", "Copy Tab"), Action::Copy, true))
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
                    tr(zh, "断开连接", "Disconnect"),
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
                    order[index] == Tab::Home(crate::Page::Transfers)
                        || session_present(&order[index])
                        || order.len() > 1,
                ))
                .separator()
                .item(item(
                    tr(zh, "关闭其他", "Close Others"),
                    Action::Others,
                    order.len() > 1,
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
                    Action::Log => self.export_tab_log(id, w, cx),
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

    fn confirm_tab_batch(&self, keep: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let order = self.sessions.order.clone();
        let owner = cx.weak_entity();
        let title = if keep.is_some() {
            tr(zh, "关闭其他", "Close Others")
        } else {
            tr(zh, "关闭全部", "Close All")
        };
        let count = order.len() - usize::from(keep.is_some());
        let note = if zh {
            format!("将关闭 {count} 个标签页并断开其中的连接。")
        } else {
            format!("Close {count} tabs and disconnect their sessions?")
        };
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = owner.clone();
            let order = order.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(note.clone()))
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if !ws.can_navigate() || ws.sessions.order != order {
                            return;
                        }
                        let ids = closing(&order, keep);
                        if let Some(i) = keep {
                            ws.switch_tab(i, w, cx);
                        }
                        for i in (0..order.len()).rev() {
                            if Some(i) != keep && !session_present(&order[i]) {
                                ws.close_tab(i, w, cx);
                            }
                        }
                        if keep.is_none() {
                            ws.navigate(Page::Overview, cx);
                        }
                        ws.tab_batch(ids, false, w, cx);
                    });
                    true
                })
        });
    }

    fn tab_batch(&mut self, ids: Vec<String>, reconnect: bool, w: &Window, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        cx.spawn_in(w, async move |view, cx| {
            for id in ids {
                let Ok(Some(job)) = view.read_with(cx, |ws, _| {
                    if ws.store.locked {
                        return None;
                    }
                    let tab = ws.sessions.tabs.iter().find(|t| t["id"] == id)?;
                    if reconnect && !reconnectable(tab) {
                        return None;
                    }
                    let app = ws.store.app.clone();
                    Some(ws.store.runtime.spawn(async move {
                        if reconnect {
                            commands::app_reconnect_tab(app, id).await
                        } else {
                            commands::app_close_tab(app, id).await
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
                    break;
                }
            }
        })
        .detach();
    }
}

fn session_present(tab: &Tab) -> bool {
    matches!(tab, Tab::Session(_))
}
fn closing(order: &[Tab], keep: Option<usize>) -> Vec<String> {
    let protected = keep.and_then(|i| match order.get(i) {
        Some(Tab::Session(id) | Tab::Monitor(id, _)) => Some(id),
        _ => None,
    });
    order
        .iter()
        .filter_map(|tab| match tab {
            Tab::Session(id) if Some(id) != protected => Some(id.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Page, Tab, closing, reconnectable};
    use crate::session::MonitorPage;
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[test]
    fn keeping_monitor_protects_its_session_and_only_idle_saved_ssh_can_reconnect() {
        let tabs = [
            Tab::Home(Page::Overview),
            Tab::Session("a".into()),
            Tab::Monitor("a".into(), MonitorPage::System),
            Tab::Session("b".into()),
        ];
        assert_eq!(closing(&tabs, Some(2)), ["b"]);
        assert_eq!(closing(&tabs, None), ["a", "b"]);
        let mut tab = json!({"id":"a","sessionType":"ssh","status":"idle"});
        assert!(reconnectable(&tab));
        tab["status"] = json!("connected");
        assert!(!reconnectable(&tab));
        tab["id"] = json!("temporary-ssh-x");
        tab["status"] = json!("error");
        assert!(!reconnectable(&tab));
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
