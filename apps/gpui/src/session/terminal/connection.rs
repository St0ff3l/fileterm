use crate::{Workspace, tr};
use fileterm_lib::commands;
use gpui_kit::Context;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::session) enum Source {
    Terminal,
    Dock,
    Button,
}

pub(in crate::session) fn reconnecting(zh: bool) -> &'static str {
    tr(zh, "正在重新连接...", "Reconnecting...")
}

fn enter_enabled(kind: &serde_json::Value, session: &serde_json::Value) -> bool {
    kind == "local" || matches!(session["reconnectMode"].as_str(), Some("enter" | "auto"))
}

impl Workspace {
    pub(in crate::session) fn terminal_state(
        &mut self,
        data: &serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = data["tabId"].as_str() else {
            return;
        };
        let Some(connected) = data["connected"].as_bool() else {
            return;
        };
        let Some(session) = self.sessions.snapshot["sessions"].get_mut(id) else {
            return;
        };
        let was_connected = session["connected"] == true;
        session["connected"] = connected.into();
        session["summary"] = data["summary"].clone();
        if data["status"] == "error" && data["transcript"].is_string() {
            session["terminalTranscript"] = data["transcript"].clone();
        }
        let Some(tab) = self.sessions.snapshot["tabs"]
            .as_array_mut()
            .and_then(|tabs| tabs.iter_mut().find(|t| t["id"] == id))
        else {
            return;
        };
        if let Some(status) = data["status"].as_str() {
            tab["status"] = status.into();
            if let Some(root) = self.sessions.tabs.iter_mut().find(|t| t["id"] == id) {
                root["status"] = status.into();
            }
        }
        let kind = tab["sessionType"].clone();
        cx.notify();
        let Some(screen) = self.sessions.screens.get_mut(id) else {
            return;
        };
        if connected {
            screen.sync_size |= !was_connected;
            screen.hint_shown = false;
            return;
        }
        if !matches!(kind.as_str(), Some("local" | "ssh" | "serial" | "telnet")) {
            return;
        }
        let local = kind == "local";
        if was_connected {
            let message = if local {
                tr(self.zh, "[本地 Shell 已退出]", "[local shell exited]")
            } else {
                tr(self.zh, "[连接已关闭]", "[connection closed]")
            };
            screen.process(
                format!("\x1b[?1049l\x1b[?1047l\x1b[?47l\x1b[?25h\r\n{message}\r\n").as_bytes(),
            );
        }
        if (was_connected || data["status"] == "error")
            && !screen.hint_shown
            && enter_enabled(&kind, &self.sessions.snapshot["sessions"][id])
        {
            let hint = if local {
                tr(
                    self.zh,
                    "按回车重新启动本地 Shell…",
                    "Press Enter to restart the local shell…",
                )
            } else {
                tr(self.zh, "按回车重新连接…", "Press Enter to reconnect…")
            };
            screen.process(format!("\r\n{hint}\r\n").as_bytes());
            screen.hint_shown = true;
        }
    }

    pub(super) fn pane_disconnected(&self) -> bool {
        self.sessions
            .pane_id()
            .is_some_and(|id| self.sessions.snapshot["sessions"][id]["connected"] != true)
    }

    fn begin_connection(
        &mut self,
        source: Source,
        cx: &mut Context<Self>,
    ) -> Option<(String, bool)> {
        if !self.can_navigate() {
            return None;
        }
        let id = self.sessions.pane_id()?.to_owned();
        let tab = self.sessions.session_tabs().find(|t| t["id"] == id)?;
        let session = &self.sessions.snapshot["sessions"][&id];
        let connected = session["connected"] == true;
        if tab["status"] == "connecting" || session.is_null() {
            return None;
        }
        if source != Source::Button && (connected || !enter_enabled(&tab["sessionType"], session)) {
            return None;
        }
        let screen = self.sessions.screens.get_mut(&id)?;
        if screen.connection_pending {
            return None;
        }
        screen.connection_pending = true;
        screen.hint_shown = false;
        if source == Source::Terminal {
            screen.process(format!("\r\n{}\r\n", reconnecting(self.zh)).as_bytes());
        } else if source == Source::Dock
            && let Some(dock) = self.sessions.docks.get_mut(&id)
        {
            let pane = id.clone();
            dock.feedback = Some(cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
                let _ = view.update(cx, |ws, cx| {
                    if let Some(dock) = ws.sessions.docks.get_mut(&pane) {
                        dock.feedback = None;
                        cx.notify();
                    }
                });
            }));
        }
        cx.notify();
        Some((id, connected))
    }

    pub(in crate::session) fn change_connection(&mut self, source: Source, cx: &mut Context<Self>) {
        let Some((id, disconnect)) = self.begin_connection(source, cx) else {
            return;
        };
        let app = self.store.app.clone();
        let pane = id.clone();
        let job = self.store.runtime.spawn(async move {
            if disconnect {
                commands::app_disconnect_tab(app, pane).await
            } else {
                commands::app_reconnect_tab(app, pane).await
            }
        });
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let Some(screen) = ws.sessions.screens.get_mut(&id) else {
                    return;
                };
                screen.connection_pending = false;
                match result {
                    Ok(snapshot) => ws.sessions.apply(snapshot, cx),
                    Err(e) => ws.show_error(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::Source;
    #[gpui_kit::test]
    fn enter_respects_mode_busy_and_draft(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let id = "terminal-demo";
                ws.zh = false;
                ws.sessions.snapshot["sessions"][id]["reconnectMode"] = "enter".into();
                ws.sessions
                    .screens
                    .get_mut(id)
                    .unwrap()
                    .process(b"\x1b[?1049h");
                let error = serde_json::json!({"tabId":id,"status":"error","connected":false});
                ws.terminal_state(&error, cx);
                ws.terminal_state(&error, cx);
                assert_eq!(ws.sessions.snapshot["tabs"][0]["status"], "error");
                assert_eq!(ws.sessions.tabs[0]["status"], "error");
                let screen = ws.sessions.screens[id].screen();
                assert!(!screen.alternate_screen());
                assert_eq!(
                    screen
                        .contents()
                        .matches("Press Enter to reconnect")
                        .count(),
                    1
                );
                ws.terminal_state(
                    &serde_json::json!({"tabId":id,"status":"connected","connected":true}),
                    cx,
                );
                assert!(ws.sessions.screens[id].sync_size);
                let state = &mut ws.sessions.snapshot;
                state["sessions"][id]["connected"] = false.into();
                state["tabs"][0]["status"] = "disconnected".into();
                state["sessions"][id]["reconnectMode"] = "none".into();
                assert!(ws.begin_connection(Source::Terminal, cx).is_none());
                assert!(ws.begin_connection(Source::Dock, cx).is_none());
                assert_eq!(
                    ws.begin_connection(Source::Button, cx),
                    Some((id.into(), false))
                );
                ws.sessions.screens.get_mut(id).unwrap().connection_pending = false;
                ws.sessions.snapshot["sessions"][id]["reconnectMode"] = "enter".into();
                let input = ws.sessions.docks[id].input.clone();
                input.update(cx, |s, cx| s.set_value("draft", w, cx));
                assert!(ws.begin_connection(Source::Dock, cx).is_some());
                assert_eq!(input.read(cx).value().as_ref(), "draft");
                assert!(ws.begin_connection(Source::Button, cx).is_none());
                assert!(ws.sessions.docks[id].feedback.is_some());
                ws.sessions.screens.get_mut(id).unwrap().connection_pending = false;
                ws.sessions.snapshot["tabs"][0]["status"] = "connecting".into();
                assert!(ws.begin_connection(Source::Terminal, cx).is_none());
                ws.sessions.snapshot["tabs"][0]["status"] = "disconnected".into();
                ws.sessions.snapshot["sessions"][id]["reconnectMode"] = "auto".into();
                assert!(ws.begin_connection(Source::Terminal, cx).is_some());
                assert!(
                    ws.sessions.screens[id]
                        .screen()
                        .contents()
                        .contains(super::reconnecting(ws.zh))
                );
            });
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(1201));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .feedback
                    .is_none()
            )
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
