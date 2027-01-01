use crate::ui::PanelButton as _;
mod lines;
mod notice;
#[cfg(test)]
mod picker_tests;
mod quick;
use super::{Sessions, Workspace, commands, tr};
use crate::ui::{selection::SelectionControl, unit};
use gpui_kit::{
    component::{Disableable, input::InputState, scroll::ScrollableElement},
    prelude::*,
    *,
};
use serde_json::Value;
use std::rc::Rc;

pub(super) struct Panel {
    pub(super) revision: Value,
    measured: Pixels,
    lines: lines::Lines,
    quick: Option<quick::Quick>,
    open: bool,
    mode: &'static str,
    folder: String,
    name: Option<Entity<InputState>>,
    preserve: bool,
    pending: bool,
    canceling: bool,
    progress: Value,
    message: String,
    generation: Rc<()>,
    pub(super) picker: Option<Rc<()>>,
}

impl Panel {
    fn new(revision: Value) -> Self {
        Self {
            revision,
            measured: unit(116.),
            lines: Default::default(),
            quick: None,
            open: false,
            mode: "ymodem",
            folder: String::new(),
            name: None,
            preserve: true,
            pending: false,
            canceling: false,
            progress: Value::Null,
            message: String::new(),
            generation: Rc::new(()),
            picker: None,
        }
    }
    pub(super) fn stop_quick(&mut self) {
        if let Some(q) = &mut self.quick {
            q.stop();
        }
    }
    pub(super) fn dismiss_line_dialog(&mut self, cx: &mut Context<Workspace>) {
        self.lines.dismiss_dialog(cx);
    }
    fn busy(&self) -> bool {
        self.pending || self.progress["status"] == "running"
    }
    fn batch(&self) -> bool {
        matches!(self.mode, "ymodem" | "zmodem" | "kermit")
    }
}

impl Sessions {
    pub(crate) fn retire_hidden_serial_pickers(&mut self) {
        let hidden: Vec<_> = self
            .serial
            .keys()
            .filter(|id| !self.visible_pane(id))
            .cloned()
            .collect();
        for id in hidden {
            self.serial.get_mut(&id).unwrap().picker = None;
        }
    }

    pub(super) fn serial_busy(&self, id: &str) -> bool {
        self.serial.get(id).is_some_and(Panel::busy)
    }
    fn serial_connected(&self, id: &str) -> bool {
        self.session_tabs()
            .any(|t| t["id"] == id && t["sessionType"] == "serial" && t["status"] == "connected")
    }
    fn panel(&mut self, id: &str) -> &mut Panel {
        self.serial.entry(id.to_owned()).or_insert_with(|| {
            Panel::new(self.snapshot["sessions"][id]["aiSessionRevision"].clone())
        })
    }
}

#[derive(Clone, Copy)]
enum Action {
    Toggle,
    Mode(&'static str),
    Folder,
    Send,
    Receive,
    Cancel,
}

impl Workspace {
    pub(super) fn serial_progress(&mut self, data: Value, cx: &mut Context<Self>) {
        let Some(id) = data["tabId"].as_str() else {
            return;
        };
        if data["sessionRevision"].as_str().is_some_and(|revision| {
            self.sessions.snapshot["sessions"][id]["aiSessionRevision"].as_str() != Some(revision)
        }) {
            return;
        }
        if !self
            .sessions
            .session_tabs()
            .any(|t| t["id"] == id && t["sessionType"] == "serial")
        {
            return;
        }
        if data["status"] == "running" && self.sessions.pane_id() == Some(id) {
            self.sessions.line_paste = None;
        }
        let p = self.sessions.panel(id);
        if data["status"] == "running" {
            p.stop_quick();
        } else {
            p.canceling = false;
        }
        p.progress = data;
        cx.notify();
    }

    fn serial_action(&mut self, id: &str, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() || !self.sessions.visible_pane(id) {
            return;
        }
        let connected = self.sessions.serial_connected(id);
        let Some(p) = self.sessions.serial.get_mut(id) else {
            return;
        };
        let id = id.to_owned();
        match a {
            Action::Toggle => {
                p.open = !p.open;
                p.picker = None;
                if p.open && p.name.is_none() {
                    p.name =
                        Some(cx.new(|cx| InputState::new(w, cx).default_value("received.bin")));
                }
            }
            Action::Cancel if p.busy() && !p.canceling => {
                p.canceling = true;
                let generation = p.generation.clone();
                let task = self
                    .store
                    .runtime
                    .spawn(commands::app_serial_cancel_transfer(
                        self.store.app.clone(),
                        id.clone(),
                        p.revision.as_str().map(str::to_owned),
                    ));
                cx.spawn(async move |view, cx| {
                    let result = task
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()));
                    if let Err(e) = result {
                        let _ = view.update(cx, |ws, cx| {
                            if let Some(p) = ws.sessions.serial.get_mut(&id)
                                && Rc::ptr_eq(&p.generation, &generation)
                                && p.canceling
                            {
                                p.canceling = false;
                                p.message = notice::notice(ws.zh, &e);
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
            }
            _ if p.busy() || p.lines.changing || !connected => return,
            Action::Mode(mode) => {
                if p.mode != mode {
                    p.picker = None;
                    p.mode = mode;
                }
            }
            Action::Folder | Action::Send => {
                if p.picker.is_some() {
                    return;
                }
                let send = matches!(a, Action::Send);
                let request = Rc::new(());
                p.picker = Some(request.clone());
                let generation = p.generation.clone();
                let mode = p.mode;
                let picker = cx.prompt_for_paths(PathPromptOptions {
                    files: send,
                    directories: !send,
                    multiple: send && p.batch(),
                    prompt: None,
                });
                cx.spawn(async move |view, cx| {
                    let selected = picker.await;
                    let _ = view.update(cx, |ws, cx| {
                        let Some(p) = ws.sessions.serial.get_mut(&id) else {
                            return;
                        };
                        if !p
                            .picker
                            .as_ref()
                            .is_some_and(|picker| Rc::ptr_eq(picker, &request))
                        {
                            return;
                        }
                        p.picker = None;
                        if !ws.can_navigate()
                            || !ws.sessions.visible_pane(&id)
                            || !ws.sessions.serial_connected(&id)
                        {
                            return;
                        }
                        let Some(p) = ws.sessions.serial.get_mut(&id) else {
                            return;
                        };
                        if p.busy()
                            || !p.open
                            || p.mode != mode
                            || !Rc::ptr_eq(&generation, &p.generation)
                        {
                            return;
                        }
                        match selected {
                            Ok(Ok(Some(paths))) if !paths.is_empty() => {
                                let Some(paths) = paths
                                    .into_iter()
                                    .map(|path| path.into_os_string().into_string().ok())
                                    .collect::<Option<Vec<_>>>()
                                else {
                                    p.message =
                                        tr(ws.zh, "路径不是有效的 UTF-8", "Invalid UTF-8 path")
                                            .into();
                                    cx.notify();
                                    return;
                                };
                                if send {
                                    ws.start_serial(id, Some(paths), cx);
                                } else {
                                    p.folder = paths[0].clone();
                                }
                            }
                            Ok(Err(e)) => p.message = e.to_string(),
                            _ => return,
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Action::Receive => self.start_serial(id, None, cx),
            Action::Cancel => return,
        }
        cx.notify();
    }

    fn start_serial(&mut self, id: String, files: Option<Vec<String>>, cx: &mut Context<Self>) {
        let p = self.sessions.serial.get_mut(&id).unwrap();
        let receive = files.is_none();
        if receive && p.folder.is_empty() {
            p.message = tr(self.zh, "请选择接收目录", "Choose a receive directory").into();
            return;
        }
        let path = files
            .as_ref()
            .map_or_else(|| p.folder.clone(), |paths| paths[0].clone());
        let name = if receive && !p.batch() {
            p.name.as_ref().map(|n| n.read(cx).value().to_string())
        } else {
            None
        };
        let task = self.store.runtime.spawn(commands::app_serial_transfer(
            self.store.app.clone(),
            id.clone(),
            if receive { "receive" } else { "send" }.into(),
            p.mode.into(),
            path,
            name,
            files.filter(|_| p.batch()),
            (receive && p.mode == "xmodem").then_some(p.preserve),
            p.revision.as_str().map(str::to_owned),
        ));
        let request = Rc::new(());
        p.generation = request.clone();
        p.lines.refreshing = false;
        p.stop_quick();
        p.pending = true;
        p.progress = Value::Null;
        p.message.clear();
        p.canceling = false;
        if self.sessions.pane_id() == Some(&id) {
            self.sessions.line_paste = None;
        }
        cx.spawn(async move |view, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let Some(p) = ws.sessions.serial.get_mut(&id) else {
                    return;
                };
                if !Rc::ptr_eq(&request, &p.generation) {
                    return;
                }
                p.pending = false;
                p.canceling = false;
                if p.progress["status"] == "running" {
                    p.progress = Value::Null;
                }
                p.message = match result {
                    Ok(r) if ws.zh => format!("传输完成：{} 字节", r.bytes_transferred),
                    Ok(r) => format!("Transfer complete: {} bytes", r.bytes_transferred),
                    Err(e) => format!(
                        "{}{}",
                        tr(ws.zh, "传输失败：", "Transfer failed: "),
                        notice::notice(ws.zh, &e)
                    ),
                };
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn serial_panel(
        &mut self,
        id: &str,
        height: Pixels,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Pixels)> {
        if !self
            .sessions
            .session_tabs()
            .any(|t| t["id"] == id && t["sessionType"] == "serial")
        {
            return None;
        }
        let connected = self.sessions.serial_connected(id);
        let controls = self.line_controls(id, connected, cx);
        let p = self.sessions.panel(id);
        let zh = self.zh;
        let palette = self.palette;
        let busy = p.busy();
        let button = |key: &'static str, label: &'static str, a: Action| {
            let id = id.to_owned();
            let active = matches!(a,Action::Mode(m) if m==p.mode);
            palette
                .serial_button(key, cx)
                .toolbar_label(label)
                .when(active, |b| {
                    b.border_color(palette.focus_ring)
                        .bg(palette.focus_ring.opacity(0.14))
                })
                .disabled(if matches!(a, Action::Cancel) {
                    p.canceling
                } else {
                    busy || p.lines.changing || !connected
                })
                .on_click(cx.listener(move |ws, _, w, cx| ws.serial_action(&id, a, w, cx)))
        };
        let target = id.to_owned();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(unit(5.))
            .p(unit(5.))
            .text_size(crate::ui::text(11.))
            .text_color(palette.muted)
            .bg(palette.card.opacity(0.86))
            .border_1()
            .rounded(unit(7.))
            .mx(unit(14.))
            .mt(unit(8.))
            .px(unit(7.))
            .border_color(palette.border.opacity(0.78))
            .child(controls)
            .child(
                div()
                    .id("serial-transfer")
                    .border_t_1()
                    .border_color(palette.border.opacity(0.68))
                    .pt(unit(4.))
                    .role(Role::Button)
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(palette.text))
                    .child(format!(
                        "{} {}",
                        if p.open { "▾" } else { "▸" },
                        tr(zh, "文件传输", "File transfer")
                    ))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.serial_action(&target, Action::Toggle, w, cx)
                    }))
                    .test_support(),
            );
        if p.open {
            let row = || div().flex().flex_wrap().items_center().gap(unit(5.));
            let mut modes = row();
            for (mode, label) in [
                ("raw", "Raw"),
                ("xmodem", "XMODEM"),
                ("ymodem", "YMODEM"),
                ("zmodem", "ZMODEM"),
                ("kermit", "Kermit"),
            ] {
                modes = modes.child(button(mode, label, Action::Mode(mode)));
            }
            let mut actions = row()
                .child(button(
                    "serial-send",
                    tr(zh, "发送文件", "Send file"),
                    Action::Send,
                ))
                .child(button(
                    "serial-folder",
                    tr(zh, "选择目录", "Choose directory"),
                    Action::Folder,
                ));
            if p.batch() {
                actions=actions.child(match p.mode{
                    "ymodem"=>tr(zh,"YMODEM 将使用发送方提供的文件名，可一次接收多个文件。","YMODEM uses the sender-provided file names and can receive multiple files."),
                    "zmodem"=>tr(zh,"ZMODEM 支持批量发送或接收多个文件。","ZMODEM can send or receive multiple files in one batch."),
                    _=>tr(zh,"Kermit 使用经典短包和逐包确认，可一次发送或接收多个文件。","Kermit uses short packets and acknowledgments for batch transfers."),
                });
            } else if let Some(input) = &p.name {
                actions = actions.child(tr(zh, "文件名", "File name")).child(
                    crate::ui::compact_input(input, palette, w, cx, crate::ui::layout(23., 14.))
                        .w(unit(130.))
                        .disabled(busy),
                );
            }
            actions = actions.child(button(
                "serial-receive",
                tr(zh, "接收文件", "Receive file"),
                Action::Receive,
            ));
            if busy {
                actions = actions.child(button(
                    "serial-cancel",
                    if p.canceling {
                        tr(zh, "正在取消", "Canceling")
                    } else {
                        tr(zh, "取消", "Cancel")
                    },
                    Action::Cancel,
                ));
            }
            panel = panel.child(modes).child(actions);
            if !p.folder.is_empty() {
                panel = panel.child(p.folder.clone());
            }
            let hint = tr(
                zh,
                "Raw 适合连续字节；接收空闲超时和协议帧超时会按串口参数自动调整。YMODEM、ZMODEM 和 Kermit 支持批量文件；X/Y/ZMODEM/Kermit 需要对端同时进入对应协议。",
                "Raw sends a byte stream. Idle and protocol timeouts follow the serial settings. YMODEM, ZMODEM and Kermit support batches. X/Y/ZMODEM/Kermit require the peer to use the same protocol.",
            );
            panel = panel.child(hint);
            if p.mode == "xmodem" {
                let id = id.to_owned();
                let warning = tr(
                    zh,
                    "XMODEM 没有文件大小字段；勾选保留填充可避免丢失末尾 0x1A，但可能留下填充字节，精确二进制文件请使用 YMODEM/ZMODEM。",
                    "XMODEM has no file-size field. Preserving padding avoids losing trailing 0x1A bytes but may leave filler. Use YMODEM/ZMODEM for exact binary files.",
                );
                panel = panel.child(warning).child(
                    SelectionControl::new("serial-padding")
                        .checked(p.preserve)
                        .disabled(busy)
                        .label(tr(
                            zh,
                            "接收时保留末尾 0x1A 填充（避免二进制字节丢失）",
                            "Preserve trailing 0x1A padding on receive",
                        ))
                        .on_change(cx.listener(move |ws, v: &bool, _, cx| {
                            if let Some(p) = ws.sessions.serial.get_mut(&id)
                                && !p.busy()
                            {
                                p.preserve = *v;
                                cx.notify();
                            }
                        })),
                );
            }
            let data = &p.progress;
            if let Some(status) = data["status"].as_str() {
                let label = match status {
                    "running" => tr(zh, "传输中", "Transferring"),
                    "completed" => tr(zh, "已完成", "Completed"),
                    "failed" => tr(zh, "失败", "Failed"),
                    _ => tr(zh, "已取消", "Canceled"),
                };
                let bytes = data["bytesTransferred"].as_u64().unwrap_or_default();
                let total = data["totalBytes"].as_u64();
                let mut meta = format!(
                    "{}  {bytes} / {} B",
                    label,
                    total.map_or("?".into(), |n| n.to_string())
                );
                if let Some(speed) = data["speedBytesPerSecond"].as_u64().filter(|v| *v > 0) {
                    meta.push_str(&format!(" · {speed} B/s"));
                }
                if let Some(block) = data["block"].as_u64() {
                    meta.push_str(&format!(" · {} {block}", tr(zh, "数据块", "Block")));
                }
                panel = panel.child(meta);
                if let Some(n) = total.filter(|n| *n > 0) {
                    panel = panel.child(
                        div().w_full().h(unit(4.)).bg(palette.border).child(
                            div()
                                .h_full()
                                .w(relative(bytes.min(n) as f32 / n as f32))
                                .bg(palette.focus_ring),
                        ),
                    );
                }
                if let Some(msg) = data["message"].as_str() {
                    panel = panel.child(notice::notice(zh, msg));
                }
            }
            if !p.message.is_empty() {
                panel = panel.child(p.message.clone());
            }
        }
        let measured = p.measured;
        panel = panel.child(self.quick_panel(id, w, cx));
        let h = measured.min(height * 0.5);
        let view = cx.weak_entity();
        let target = id.to_owned();
        // Measure the unshrunk card after wrapping. Keep at least half the pane for the terminal.
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .flex_none()
            .on_children_prepainted(move |bounds, _, cx| {
                let Some(card) = bounds.first() else { return };
                let actual = (card.size.height + unit(8.)).ceil();
                if measured != actual {
                    let view = view.clone();
                    let target = target.clone();
                    cx.defer(move |cx| {
                        let _ = view.update(cx, |ws, cx| {
                            if let Some(p) = ws.sessions.serial.get_mut(&target)
                                && p.measured != actual
                            {
                                p.measured = actual;
                                cx.notify();
                            }
                        });
                    });
                }
            })
            .child(panel.flex_none());
        Some((
            div()
                .id(format!("serial-{id}"))
                .flex_none()
                .w_full()
                .h(h)
                .overflow_y_scrollbar()
                .child(content)
                .into_any_element(),
            h,
        ))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use serde_json::{Value, json};

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders serial control confirmations with Metal"]
    fn mac_region_previews_serial_controls() {
        use crate::visual::region_previews::{capture, render_regions};
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            let id = "terminal-demo";
            app.update_window(main, |_, w, cx| {
                cx.set_reduce_motion(true);
                view.update(cx, |ws, cx| {
                    let mut snapshot: Value =
                        serde_json::from_str(include_str!("fixture.json")).unwrap();
                    snapshot["tabs"][0]["sessionType"] = "serial".into();
                    snapshot["tabs"][0]["layout"] = "terminal".into();
                    snapshot["sessions"][id]["aiSessionRevision"] = "preview".into();
                    snapshot["sessions"][id]["connected"] = true.into();
                    ws.sessions.apply(snapshot, cx);
                    ws.sessions.active = Some(id.into());
                    ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
                    cx.notify();
                });
                w.render_frame(cx);
            })
            .unwrap();
            for (button, scene) in [
                ("serial-clear-buffers", "workspace-serial-clear"),
                ("serial-reset", "workspace-serial-reset"),
            ] {
                app.advance_clock(std::time::Duration::from_millis(350));
                app.update_window(main, |_, w, cx| {
                    w.render_frame(cx);
                    w.click(button, cx);
                })
                .unwrap();
                app.advance_clock(std::time::Duration::from_millis(350));
                app.update_window(main, |_, w, cx| {
                    assert!(w.has_active_dialog(cx));
                    capture(dir, scene, w, cx);
                    w.press("escape", cx);
                })
                .unwrap();
                app.run_until_parked();
                app.update_window(main, |_, w, cx| {
                    assert!(!w.has_active_dialog(cx));
                    assert!(!view.read(cx).sessions.serial[id].lines.changing);
                })
                .unwrap();
            }
        }));
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders serial file transfer with Metal"]
    fn mac_region_preview_serial_transfer() {
        use crate::visual::region_previews::render_regions;
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            app.update_window(main, |_, w, cx| {
                let id = "terminal-demo";
                view.update(cx, |ws, cx| {
                    let mut snapshot: Value =
                        serde_json::from_str(include_str!("fixture.json")).unwrap();
                    snapshot["tabs"][0]["sessionType"] = "serial".into();
                    snapshot["tabs"][0]["layout"] = "terminal".into();
                    snapshot["sessions"][id]["aiSessionRevision"] = "preview".into();
                    snapshot["sessions"][id]["connected"] = true.into();
                    ws.sessions.apply(snapshot, cx);
                    ws.sessions.active = Some(id.into());
                    ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
                    cx.notify();
                });
                w.render_frame(cx);
                w.click("serial-transfer", cx);
                w.render_frame(cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                assert!(w.try_find("serial-receive").is_some());
                let area = w.find("terminal-area").bounds();
                let header = w.find("serial-transfer").bounds();
                let last = w.find("serial-receive").bounds();
                let scale = |value| (f32::from(value) * 1.25).round() as u32;
                let image = w.render_to_image().unwrap();
                image::imageops::crop_imm(
                    &image,
                    scale(area.left()),
                    scale(header.top()),
                    scale(area.right()) - scale(area.left()),
                    scale(last.bottom() + gpui_kit::px(48.)) - scale(header.top()),
                )
                .to_image()
                .save(dir.join("serial-transfer-picker.png"))
                .unwrap();
            })
            .unwrap();
        }));
    }

    #[gpui_kit::test]
    fn serial_transfer_isolated_per_connection(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let id = "terminal-demo";
        let original = cx.update(|w, cx| {
            let original = view.update(cx, |ws, cx| {
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("fixture.json")).unwrap();
                snapshot["tabs"][0]["sessionType"] = "serial".into();
                snapshot["tabs"][0]["layout"] = "terminal".into();
                snapshot["sessions"][id]["aiSessionRevision"] = "one".into();
                snapshot["sessions"][id]["connected"] = true.into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some(id.into());
                ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
                std::mem::replace(&mut ws.sessions.input, tx)
            });
            w.render_frame(cx);
            original
        });
        let measure = |cx: &mut gpui_kit::VisualTestContext, width| {
            cx.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(840.)));
            cx.update(|w, cx| w.render_frame(cx));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                view.read(cx).sessions.serial[id].measured
            })
        };
        let wide = measure(cx, 1700.);
        let narrow = measure(cx, 760.);
        assert!(narrow > wide, "narrow={narrow:?}, wide={wide:?}");
        assert_eq!(measure(cx, 1700.), wide);
        for action in ["serial-clear-buffers", "serial-reset"] {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click(action, cx);
                assert!(w.has_active_dialog(cx));
            });
            cx.run_until_parked();
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert!(!w.has_active_dialog(cx));
                assert!(!view.read(cx).sessions.serial[id].lines.changing);
            });
        }
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("serial-transfer", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(view.read(cx).sessions.serial[id].batch());
            assert!(view.read(cx).sessions.serial[id].measured > wide);
            w.click("xmodem", cx);
        });
        cx.run_until_parked();
        cx.update(|w,cx|{
            w.render_frame(cx);
            let field = view.read(cx).sessions.serial[id].name.as_ref().unwrap();
            assert_eq!(w.find(("input",field.entity_id())).bounds().size,gpui_kit::size(super::unit(130.),super::unit(23.)));
            w.click("serial-receive",cx);
            view.update(cx,|ws,cx|{
                let panel=&ws.sessions.serial[id];
                assert!(!panel.batch() && panel.preserve && !panel.message.is_empty());
                ws.terminal_input("before".into(),true,cx);
                assert!(rx.try_recv().is_ok());
                let running = json!({"tabId":id,"status":"running","bytesTransferred":12,"totalBytes":10,"block":0});
                ws.serial_progress(running,cx);
                ws.terminal_input("during".into(),true,cx);
                assert!(rx.try_recv().is_err());
            });
            w.render_frame(cx);
            assert!(w.try_find("serial-cancel").is_some());
            view.update(cx,|ws,cx|{
                ws.serial_progress(json!({"tabId":id,"status":"canceled"}),cx);
                ws.terminal_input("after".into(),true,cx);
                assert!(rx.try_recv().is_ok());
                ws.sessions.input=original;
                let mut snapshot=ws.sessions.snapshot.clone();
                snapshot["sessions"][id]["aiSessionRevision"]="two".into();
                snapshot["workspaceRevision"] = (snapshot["workspaceRevision"].as_u64().unwrap()+1).into();
                ws.sessions.apply(snapshot,cx);
                assert!(!ws.sessions.serial.contains_key(id));
                ws.serial_progress(json!({"tabId":id,"sessionRevision":"one","status":"running"}),cx);
                assert!(!ws.sessions.serial.contains_key(id));
                ws.serial_progress(json!({"tabId":id,"sessionRevision":"two","status":"running"}),cx);
                assert!(ws.sessions.serial[id].busy());
                ws.sessions.panel(id).lines.poll=Some(gpui_kit::Task::ready(()));
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| w.render_frame(cx));
        cx.run_until_parked();
        std::fs::remove_dir_all(root).unwrap();
    }
}
