use super::{Workspace, commands, tr, unit};
use crate::ui::PanelButton as _;
use fileterm_lib::sessions::SerialLineStatus;
use gpui_kit::{
    component::{Disableable, WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use std::{rc::Rc, time::Duration};

#[derive(Default)]
pub(super) struct Lines {
    status: Option<SerialLineStatus>,
    error: Option<String>,
    pub(super) changing: bool,
    pub(super) refreshing: bool,
    pub(super) poll: Option<Task<()>>,
    dialog: Option<(AnyWindowHandle, gpui_kit::component::dialog::DialogId)>,
}

impl Lines {
    pub(super) fn dismiss_dialog(&mut self, cx: &mut Context<Workspace>) {
        if let Some((window, dialog)) = self.dialog.take() {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, w, cx| w.close_dialog_by_id(dialog, cx));
            });
        }
    }

    fn allowed(&self, action: &str) -> bool {
        !self.changing
            && match action {
                "set-rts" | "pulse-rts" => self.status.as_ref().is_none_or(|s| s.rts_manual),
                "status" => !self.refreshing,
                _ => true,
            }
    }
    fn parameters(&self, action: &str) -> (Option<bool>, Option<u64>) {
        let s = self.status.as_ref();
        match action {
            "set-dtr" => (Some(s.and_then(|s| s.dtr) != Some(true)), None),
            "set-rts" => (Some(s.and_then(|s| s.rts) != Some(true)), None),
            "pulse-dtr" | "pulse-rts" => (None, Some(100)),
            "send-break" => (None, Some(250)),
            _ => (None, None),
        }
    }
    fn summary(&self, zh: bool) -> Vec<String> {
        let s = self.status.as_ref();
        let mut labels = Vec::new();
        for (name, value, remembered) in [
            (
                "DTR",
                s.and_then(|s| s.dtr),
                !s.is_some_and(|s| s.dtr_readback),
            ),
            (
                "RTS",
                s.and_then(|s| s.rts),
                !s.is_some_and(|s| s.rts_readback),
            ),
            ("CTS", s.and_then(|s| s.cts), false),
            ("DSR", s.and_then(|s| s.dsr), false),
            ("RING", s.and_then(|s| s.ring), false),
            ("DCD", s.and_then(|s| s.carrier_detect), false),
        ] {
            let value = match value {
                Some(true) => "ON",
                Some(false) => "OFF",
                None => tr(zh, "不可用", "N/A"),
            };
            let suffix = if remembered {
                tr(zh, " (记忆值)", " (remembered)")
            } else {
                ""
            };
            labels.push(format!("{name}: {value}{suffix}"));
            if name == "RTS" && s.is_some_and(|s| !s.rts_manual) {
                labels.push(tr(zh, "RTS 自动", "RTS automatic").into());
            }
        }
        labels
    }
}

impl Workspace {
    fn run_line(&mut self, id: &str, action: &'static str, cx: &mut Context<Self>) {
        if !self.can_navigate()
            || !self.sessions.visible_pane(id)
            || !self.sessions.serial_connected(id)
            || !self.sessions.snapshot["sessions"][id]["aiSessionRevision"].is_string()
        {
            return;
        }
        let Some(p) = self.sessions.serial.get_mut(id) else {
            return;
        };
        let Some(revision) = p.revision.as_str().map(str::to_owned) else {
            return;
        };
        if self.sessions.snapshot["sessions"][id]["aiSessionRevision"] != revision {
            return;
        }
        if p.busy() || !p.lines.allowed(action) {
            return;
        }
        let refresh = action == "status";
        let (value, duration) = p.lines.parameters(action);
        if refresh {
            p.lines.refreshing = true;
        } else {
            p.lines.changing = true;
            p.lines.error = None;
            p.lines.refreshing = false;
            p.generation = Rc::new(());
            cx.notify();
        }
        let generation = p.generation.clone();
        let id = id.to_owned();
        let job = self.store.runtime.spawn(commands::app_serial_control(
            self.store.app.clone(),
            id.clone(),
            action.into(),
            value,
            duration,
            Some(revision),
        ));
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let Some(p) = ws.sessions.serial.get_mut(&id) else {
                    return;
                };
                if !Rc::ptr_eq(&p.generation, &generation) {
                    return;
                }
                p.lines.refreshing = false;
                p.lines.changing = false;
                if !p.busy() {
                    match result {
                        Ok(status) => p.lines.status = Some(status),
                        Err(_) if refresh => p.lines.status = None,
                        Err(e) => p.lines.error = Some(e),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn line_controls(
        &mut self,
        id: &str,
        connected: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let enabled = connected
            && self.sessions.snapshot["sessions"][id]["aiSessionRevision"].is_string()
            && !self.sessions.serial_busy(id)
            && self.can_navigate();
        let p = self.sessions.panel(id);
        if !enabled {
            p.lines.status = None;
            p.lines.poll = None;
        } else if p.lines.poll.is_none() {
            let target = id.to_owned();
            p.lines.poll = Some(cx.spawn(async move |view, cx| {
                loop {
                    if !matches!(
                        view.update(cx, |ws, cx| {
                            if !ws.can_navigate()
                                || !ws.sessions.visible_pane(&target)
                                || !ws.sessions.serial_connected(&target)
                                || ws.sessions.serial_busy(&target)
                            {
                                if let Some(p) = ws.sessions.serial.get_mut(&target) {
                                    p.lines.poll = None;
                                }
                                return false;
                            }
                            ws.run_line(&target, "status", cx);
                            true
                        }),
                        Ok(true)
                    ) {
                        break;
                    }
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                }
            }));
        }
        let zh = self.zh;
        let palette = self.palette;
        let lines = &p.lines;
        let mut controls = div().flex().flex_wrap().items_center().gap(unit(4.));
        for (action, label) in [
            ("set-dtr", "DTR"),
            ("pulse-dtr", tr(zh, "脉冲 DTR", "Pulse DTR")),
            ("set-rts", "RTS"),
            ("pulse-rts", tr(zh, "脉冲 RTS", "Pulse RTS")),
            ("send-break", "Break"),
            ("clear-buffers", tr(zh, "清空串口", "Clear serial")),
            ("reset", tr(zh, "复位串口", "Reset serial")),
            ("status", tr(zh, "刷新线路状态", "Refresh line status")),
        ] {
            let active = lines.status.as_ref().is_some_and(|s| match action {
                "set-dtr" => s.dtr == Some(true),
                "set-rts" => s.rts == Some(true),
                _ => false,
            });
            let id = id.to_owned();
            let generation = p.generation.clone();
            let mut button = palette
                .serial_button(format!("serial-{action}"), cx)
                .map(crate::ui::button_tip(label))
                .h(unit(24.))
                .when(active, |b| {
                    b.text_color(palette.text)
                        .border_color(palette.focus_ring)
                        .bg(palette.focus_ring.opacity(0.14))
                })
                .disabled(!enabled || !lines.allowed(action));
            if action == "status" {
                button = button.w(unit(26.)).px(unit(4.)).child(crate::icon(
                    "app-refresh",
                    13.,
                    palette.muted,
                ));
            } else {
                if action == "send-break" {
                    button = button
                        .gap(unit(4.))
                        .child(crate::ui::inherited_icon("app-flash", 13.));
                }
                button = button.toolbar_label(label);
            }
            controls = controls.child(button.on_click(cx.listener(move |ws, _, w, cx| {
                let description = match action {
                    "clear-buffers" => tr(
                        zh,
                        "确认清空串口接收和发送缓冲区？",
                        "Clear the serial input and output buffers?",
                    ),
                    "reset" => tr(
                        zh,
                        "确认复位串口并恢复打开时线路状态？",
                        "Reset the serial port and restore the line states used on open?",
                    ),
                    _ => {
                        ws.run_line(&id, action, cx);
                        return;
                    }
                };
                let view = cx.weak_entity();
                let id = id.clone();
                let dialog_key = id.clone();
                let generation = generation.clone();
                let cancel = cx.focus_handle();
                let initial = cancel.clone();
                let dialog = w.open_alert_dialog(cx, move |dialog, w, cx| {
                    let view = view.clone();
                    let id = id.clone();
                    let generation = generation.clone();
                    crate::ui::confirm::action(dialog, cx, label, Some(description.to_string()))
                        .in_window(w)
                        .cancel_focus(initial.clone())
                        .ok_text(label)
                        .cancel_text(tr(zh, "取消", "Cancel"))
                        .ok_variant(ButtonVariant::Danger)
                        .on_ok(move |_, _, cx| {
                            let _ = view.update(cx, |ws, cx| {
                                if ws
                                    .sessions
                                    .serial
                                    .get(&id)
                                    .is_some_and(|p| Rc::ptr_eq(&p.generation, &generation))
                                {
                                    ws.run_line(&id, action, cx);
                                }
                            });
                            true
                        })
                });
                if let Some(p) = ws.sessions.serial.get_mut(&dialog_key) {
                    p.lines.dialog = Some((w.window_handle(), dialog));
                }
                cancel.focus(w, cx);
            })));
        }
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(unit(10.))
            .gap_y(unit(6.))
            .child(controls)
            .child(
                div()
                    .font(crate::ui::code_font(crate::ui::code_family(
                        &self.store.preferences,
                    )))
                    .text_size(crate::ui::text(10.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(unit(4.))
                    .text_color(palette.muted)
                    .children(lines.summary(zh).into_iter().enumerate().map(|(i, label)| {
                        div()
                            .flex()
                            .items_center()
                            .whitespace_nowrap()
                            .when(i != 0, |d| {
                                d.child(div().mr(unit(6.)).text_color(palette.border).child("·"))
                            })
                            .child(label)
                    })),
            );
        if let Some(error) = &lines.error {
            row = row.child(
                div()
                    .w_full()
                    .text_color(palette.danger)
                    .truncate()
                    .child(super::notice::notice(zh, error)),
            );
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::{Lines, SerialLineStatus};
    #[test]
    fn line_commands_respect_hardware_flow_control_and_pulse_widths() {
        let mut lines = Lines::default();
        // Tauri INITIAL_STATUS allows manual RTS until hardware reports otherwise.
        assert!(lines.allowed("set-rts"));
        assert!(lines.allowed("pulse-rts"));
        lines.status = Some(SerialLineStatus {
            dtr: Some(true),
            rts: Some(false),
            dtr_readback: false,
            rts_readback: true,
            rts_manual: false,
            cts: None,
            dsr: Some(true),
            ring: None,
            carrier_detect: Some(false),
        });
        assert!(!lines.allowed("set-rts"));
        assert!(!lines.allowed("pulse-rts"));
        assert!(
            lines
                .summary(false)
                .join(" · ")
                .contains("DTR: ON (remembered) · RTS: OFF · RTS automatic")
        );
        assert!(lines.summary(true).join(" · ").contains("CTS: 不可用"));
        lines.status.as_mut().unwrap().rts_manual = true;
        assert!(lines.allowed("set-rts"));
        assert_eq!(lines.parameters("set-rts"), (Some(true), None));
        assert_eq!(lines.parameters("set-dtr"), (Some(false), None));
        for action in ["pulse-dtr", "pulse-rts"] {
            assert_eq!(lines.parameters(action), (None, Some(100)));
        }
        assert_eq!(lines.parameters("send-break"), (None, Some(250)));
        lines.changing = true;
        assert!(!lines.allowed("reset"));
    }

    #[gpui_kit::test]
    fn old_line_confirmation_cannot_control_a_reconnected_session(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::component::WindowExt;
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let id = "terminal-demo";
        let other = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut snapshot: serde_json::Value =
                    serde_json::from_str(include_str!("../fixture.json")).unwrap();
                snapshot["tabs"][0]["sessionType"] = "serial".into();
                snapshot["tabs"][0]["layout"] = "terminal".into();
                snapshot["sessions"][id]["aiSessionRevision"] = "one".into();
                snapshot["sessions"][id]["connected"] = true.into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some(id.into());
                ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
            });
            w.render_frame(cx);
            w.click("serial-reset", cx);
            assert!(w.has_active_dialog(cx));
            let other = w.open_dialog(cx, |dialog, _, _| dialog.title("Other dialog"));
            view.update(cx, |ws, cx| {
                let mut snapshot = ws.sessions.snapshot.clone();
                snapshot["sessions"][id]["aiSessionRevision"] = "two".into();
                snapshot["workspaceRevision"] =
                    (snapshot["workspaceRevision"].as_u64().unwrap() + 1).into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
            });
            other
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.active_dialog(cx), Some(other));
            w.close_dialog_by_id(other, cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!view.read(cx).sessions.serial[id].lines.changing);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
