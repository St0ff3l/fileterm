use super::{Workspace, input::paste_bytes};
use crate::ui::PanelButton as _;
use crate::ui::selection::SelectionControl;
use crate::{tr, ui};
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use regex::Regex;
use std::{
    cell::Cell,
    rc::Rc,
    sync::LazyLock,
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Target {
    id: String,
    revision: String,
    serial: bool,
}

impl Target {
    fn current(&self, ws: &Workspace) -> bool {
        ws.terminal_allowed() && self.matches_session(&ws.sessions)
    }

    fn matches_session(&self, sessions: &super::super::Sessions) -> bool {
        let session = &sessions.snapshot["sessions"][&self.id];
        sessions.pane_id() == Some(self.id.as_str())
            && !sessions.serial_busy(&self.id)
            && sessions.session_tabs().any(|tab| {
                tab["id"] == self.id
                    && if self.serial {
                        tab["sessionType"] == "serial"
                    } else {
                        tab["sessionType"] == "ssh" && session["deviceMode"] == "network-device"
                    }
            })
            && session["connected"] == true
            && session["connecting"] != true
            && session["aiSessionRevision"] == self.revision
    }
}

#[derive(Default)]
struct Reply {
    tail: String,
    ready: Option<Instant>,
    blocked: Option<&'static str>,
}

fn prompt(line: &str) -> Option<(&str, bool)> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^([a-zA-Z0-9_.:/@-]+)(?:\([^()\s]+\))*[>#]$|^<([^<>\s]+)>$|^\[[~*]?([^\]\[\s]+)\]$",
        )
        .unwrap()
    });
    let m = NAME.captures(line.trim())?;
    if let Some(name) = m.get(3) {
        return (!matches!(
            line.trim().to_ascii_lowercase().as_str(),
            "[ok]" | "[done]" | "[failed]" | "[error]"
        ))
        .then_some((name.as_str(), true));
    }
    Some((m.get(1).or_else(|| m.get(2))?.as_str(), false))
}

impl Reply {
    fn observe(&mut self, expected: (&str, bool), chunk: &str, gap: bool) {
        static CSI: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x08").unwrap());
        static GAP: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)\[fileterm: window display skipped").unwrap());
        static PAGER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)--\s*more(?-u:\b)").unwrap());
        static ERROR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?im)(?:^|\r)[ \t]*(?:%[ \t]*(?:invalid|incomplete|ambiguous|unknown|unrecognized|too many parameters|wrong parameter|error|failed|denied|authorization failed)(?-u:\b)|error\s*:)").unwrap()
        });
        static QUESTION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?im)(?:password|passphrase|username|login|密码|用户名)\s*[:：]\s*(?:\r|$)|[\[(]\s*(?:confirm|y/n|yes/no|y/n/q)\s*[\])]\s*[:?]?\s*(?:\r|$)").unwrap()
        });
        if self.blocked.is_some() {
            return;
        }
        self.tail.push_str(chunk);
        let visible = CSI.replace_all(&self.tail, "");
        self.blocked = if gap || GAP.is_match(&visible) {
            Some("output-gap")
        } else if PAGER.is_match(&visible) {
            Some("pager")
        } else if ERROR.is_match(&visible) {
            Some("cli-error")
        } else if QUESTION.is_match(&visible) {
            Some("interactive")
        } else {
            None
        };
        self.ready = prompt(visible.rsplit(['\n', '\r']).next().unwrap_or_default())
            .filter(|(name, view)| {
                *name == expected.0
                    || *view
                        && name
                            .strip_prefix(expected.0)
                            .is_some_and(|s| s.starts_with('-'))
                    || expected.1
                        && expected
                            .0
                            .strip_prefix(name)
                            .is_some_and(|s| s.starts_with('-'))
            })
            .map(|_| Instant::now() + Duration::from_millis(100));
        if let Some((i, _)) = self.tail.char_indices().rev().nth(1023) {
            self.tail.drain(..i);
        }
    }
}

pub(crate) struct Pending {
    target: Target,
    expected: Option<(String, bool)>,
    reply: Reply,
    app: fileterm_lib::runtime::AppHandle,
    started: Instant,
    written: usize,
    outcome: &'static str,
    _task: Task<()>,
}

impl Target {
    fn report(
        &self,
        app: &fileterm_lib::runtime::AppHandle,
        wait: bool,
        outcome: &str,
        written: usize,
        elapsed: u128,
    ) {
        let level = if matches!(outcome, "complete" | "interrupted") {
            "INFO"
        } else {
            "WARN"
        };
        let protocol = if self.serial { "serial" } else { "ssh" };
        let mode = if wait { "prompt" } else { "timed" };
        let _ = fileterm_lib::commands::app_write_diagnostic_log(
            app.clone(),
            level.into(),
            "terminal:device-paste".into(),
            format!(
                "tab={} protocol={protocol} mode={mode} outcome={outcome} written_lines={written} elapsed_ms={elapsed}",
                self.id
            ),
        );
    }
}

// Input, tab changes and disconnects can drop the task before its final callback.
impl Drop for Pending {
    fn drop(&mut self) {
        self.target.report(
            &self.app,
            self.expected.is_some(),
            self.outcome,
            self.written,
            self.started.elapsed().as_millis(),
        );
    }
}

impl Pending {
    pub(crate) fn observe(&mut self, id: &str, chunk: &str, gap: bool) {
        if id == self.target.id
            && let Some((name, view)) = &self.expected
        {
            self.reply.observe((name, *view), chunk, gap);
        }
    }
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

impl super::super::Sessions {
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn disconnect_preview_writer(&mut self) {
        self.input = tokio::sync::mpsc::channel(1).0;
    }

    pub(crate) fn stop_stale_paste(&mut self) {
        self.retire_hidden_serial_pickers();
        if self
            .line_paste
            .as_ref()
            .is_some_and(|paste| !paste.target.matches_session(self))
        {
            self.line_paste = None;
        }
    }
}

impl Workspace {
    pub(super) fn intercept_device_paste(
        &mut self,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.sessions.pane_id() else {
            return true;
        };
        if self.sessions.serial_busy(id) {
            return true;
        }
        if !text.contains(['\r', '\n']) {
            return false;
        }
        let Some(tab) = self.sessions.session_tabs().find(|t| t["id"] == id) else {
            return true;
        };
        let session = &self.sessions.snapshot["sessions"][id];
        let serial = tab["sessionType"] == "serial";
        if !(serial || (tab["sessionType"] == "ssh" && session["deviceMode"] == "network-device")) {
            return false;
        }
        let Some(revision) = session["aiSessionRevision"].as_str() else {
            return true;
        };
        let target = Target {
            id: id.into(),
            revision: revision.into(),
            serial,
        };
        if !target.current(self) {
            return true;
        }
        let owner = cx.weak_entity();
        let Some(term) = self.active_terminal_mut() else {
            return true;
        };
        let wait = term
            .paste_wait
            .get_or_insert_with(|| Rc::new(Cell::new(!serial)))
            .clone();
        let error = Rc::new(Cell::new(false));
        let text = Rc::new(normalize(text));
        let count = text.split_inclusive('\r').count();
        let title = if serial {
            ("粘贴到串口", "Paste to serial port")
        } else {
            ("粘贴到网络设备", "Paste to network device")
        };
        ui::confirm::open_without_default(title, w, cx, move |dialog, title, zh, w, cx| {
            let check = wait.clone();

            let body = div()
                .flex()
                .flex_col()
                .gap(ui::unit(10.))
                .child(if zh {
                    format!("共 {count} 行。逐行发送至少间隔 250 毫秒，按 Ctrl+C 停止后续发送。")
                } else {
                    format!("{count} lines. Line-by-line mode waits at least 250 ms between lines. Press Ctrl+C to stop.")
                })
                .child(
                    SelectionControl::new("paste-wait")
                        .checked(wait.get())
                        .label(tr(zh, "逐行发送时等待交换机提示符，遇到分页、报错或等待超过 10 秒时停止。", "Wait for a switch prompt between lines. Stop on a pager, an error or a 10-second timeout."))
                        .on_change(move |v, w, _| {
                            check.set(*v);

                            w.refresh();
                        }),
                );
            let (direct, dest, data) = (owner.clone(), target.clone(), text.clone());
            let now = cx
                .global::<ui::Palette>()
                .panel_button("paste-now", zh, w)
                .panel_label(tr(zh, "直接发送", "Send now"))
                .on_click(move |_, w, cx| {
                    w.close_all_dialogs(cx);
                    let _ = direct.update(cx, |ws, cx| {
                        if dest.current(ws)
                            && let Some(term) = ws.active_terminal()
                        {
                            ws.sessions.focus.focus(w, cx);
                            ws.terminal_input(
                                paste_bytes(&data, term.screen().bracketed_paste()),
                                true,
                                cx,
                            );
                        }
                    });
                });
            let (owner, target, text, wait, error) = (
                owner.clone(),
                target.clone(),
                text.clone(),
                wait.clone(),
                error.clone(),
            );
            ui::confirm::action(dialog, cx, title, Some(body))
                .in_window(w)
                .when(wait.get() && error.get(),|dialog|dialog.child(crate::interaction::modal_error(*cx.global::<ui::Palette>(),tr(zh,"未识别到交换机提示符，未发送。请确认设备状态后重试。","No switch prompt detected. Nothing sent. Check the device before retrying.").to_owned())))
                .extra(now)
                .ok_variant(ButtonVariant::Primary)
                .ok_text(tr(zh, "逐行发送", "Send line by line"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    owner
                        .update(cx, |ws, cx| {
                            if !target.current(ws) {
                                return true;
                            }
                            let expected = if wait.get() {
                                let Some(term) = ws.active_terminal() else {
                                    return true;
                                };
                                let line = term.screen().cursor_line();
                                let Some((name, view)) = prompt(&line) else {
                                    target.report(&ws.store.app, true, "no-initial-prompt", 0, 0);
                                    error.set(true);
                                    w.refresh();
                                    return false;
                                };
                                Some((name.to_owned(), view))
                            } else {
                                None
                            };
                            ws.sessions.focus.focus(w, cx);
                            ws.start_lines(target.clone(), text.clone(), expected, cx);
                            true
                        })
                        .unwrap_or(true)
                })
        });
        true
    }

    fn start_lines(
        &mut self,
        target: Target,
        text: Rc<String>,
        expected: Option<(String, bool)>,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |view, cx| {
            let mut lines = text.split_inclusive('\r').peekable();
            let mut outcome = "interrupted";
            'sending: while let Some(line) = lines.next() {
                let Ok(Some(receipt)) = view.update(cx, |ws, _| {
                    let pending = ws.sessions.line_paste.as_ref()?;
                    if !pending.target.current(ws) {
                        return None;
                    }
                    let rx = ws.sessions.queue_checked_write(
                        &pending.target.id, &pending.target.revision, line.to_owned()
                    );
                    ws.sessions.line_paste.as_mut()?.reply = Reply::default();
                    Some(rx)
                }) else {
                    break;
                };
                if receipt.await.is_err() {
                    outcome = "write-failed";
                    break;
                }
                if view.update(cx, |ws, _| {
                    if let Some(p) = ws.sessions.line_paste.as_mut() { p.written += 1; }
                }).is_err() { return; }
                if lines.peek().is_none() {
                    outcome = "complete";
                    break;
                }
                let deadline = cx.background_executor().now() + Duration::from_secs(10);
                loop {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let Ok(Some(ready)) = view.update(cx, |ws, cx| {
                        let p = ws.sessions.line_paste.as_ref()?;
                        if !p.target.current(ws) {
                            return None;
                        }
                        if let Some(reason) = p.reply.blocked {
                            outcome = reason;
                        } else if p.expected.is_some() && cx.background_executor().now() >= deadline {
                            outcome = "prompt-timeout";
                        }
                        Some(p.expected.is_none() || p.reply.ready.is_some_and(|at| Instant::now() >= at))
                    }) else {
                        break 'sending;
                    };
                    if outcome != "interrupted" { break 'sending; }
                    if ready {
                        break;
                    }
                }
            }
            let _ = view.update(cx, |ws, cx| {
                let Some(mut pending) = ws.sessions.line_paste.take() else { return };
                pending.outcome = outcome;
                if !matches!(outcome, "complete" | "interrupted") && pending.target.current(ws) {
                    let msg = tr(ws.zh, "逐行粘贴已停止。请检查终端输出，确认设备已收到哪些行。", "Line-by-line paste stopped. Check the terminal to see which lines reached the device.");
                    if let Some(term) = ws.active_terminal_mut() {
                        term.process(format!("\r\n{msg}\r\n").as_bytes());
                        cx.notify();
                    }
                }
            });
        });
        self.sessions.line_paste = Some(Pending {
            target,
            expected,
            reply: Reply::default(),
            app: self.store.app.clone(),
            started: Instant::now(),
            written: 0,
            outcome: "interrupted",
            _task: task,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Reply, normalize, prompt};
    #[gpui_kit::test]
    fn multiline_device_paste_requires_current_target_and_consent(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::{
            ClipboardItem, EntityInputHandler, component::WindowExt, test::TestWindowExt,
        };
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let original = cx.update(|w, cx| {
            let original = view.update(cx, |ws, cx| {
                let mut snapshot: serde_json::Value =
                    serde_json::from_str(include_str!("../fixture.json")).unwrap();
                snapshot["sessions"]["terminal-demo"]["deviceMode"] = "network-device".into();
                snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "first".into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                std::mem::replace(&mut ws.sessions.input, tx)
            });
            w.render_frame(cx);
            original
        });
        for (action, changed) in [("cancel", false), ("paste-now", true), ("paste-now", false)] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.focus.focus(w, cx);
                    if action == "cancel" {
                        let term = ws.active_terminal_mut().unwrap();
                        term.flush_output();
                        term.process(b"\x1b[999;1H\x1b[2Kold#\r\nbusy");
                        term.scroll(1);
                        let screen = term.screen();
                        assert_eq!(screen.scrollback(), 1);
                        assert_eq!(screen.cursor_line(), "busy");
                        let row = screen.cursor_position().0;
                        assert_eq!(screen.contents_between(row, 0, row, 4), "old#");
                    }
                    ws.paste(ClipboardItem::new_string("one\ntwo".into()), w, cx);
                    if changed {
                        ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                            "second".into();
                    }
                });
                assert!(w.has_active_dialog(cx));
                assert!(rx.try_recv().is_err());
            });
            cx.run_until_parked();
            if changed {
                cx.update(|_, cx| {
                    assert!(
                        !view
                            .read(cx)
                            .active_terminal()
                            .unwrap()
                            .paste_wait
                            .as_ref()
                            .unwrap()
                            .get()
                    );
                });
            }
            if action == "cancel" {
                cx.update(|w, cx| {
                    w.render_frame(cx);
                    w.press("enter", cx);
                    assert!(w.has_active_dialog(cx));
                    w.render_frame(cx);
                    w.click("ok", cx);
                });
                cx.run_until_parked();
                cx.update(|w, cx| {
                    w.render_frame(cx);
                    assert!(w.has_active_dialog(cx));
                    assert!(view.read(cx).sessions.line_paste.is_none());
                    assert_eq!(
                        view.read(cx)
                            .active_terminal()
                            .unwrap()
                            .screen()
                            .scrollback(),
                        1
                    );
                    assert!(rx.try_recv().is_err());
                    w.click("paste-wait", cx);
                });
            }
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click(action, cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
            if action == "paste-now" && !changed {
                assert_eq!(rx.try_recv().unwrap().data, "one\rtwo");
            }
            assert!(rx.try_recv().is_err());
        }
        let target = super::Target {
            id: "terminal-demo".into(),
            revision: "second".into(),
            serial: false,
        };
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.start_lines(
                    target.clone(),
                    std::rc::Rc::new("one\rtwo".into()),
                    None,
                    cx,
                );
            })
        });
        cx.run_until_parked();
        drop(rx.try_recv().unwrap().receipt.unwrap());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.sessions.line_paste.is_none());
            assert!(
                ws.active_terminal()
                    .unwrap()
                    .screen()
                    .contents()
                    .contains("Line-by-line paste stopped")
            );
        });
        assert!(rx.try_recv().is_err());
        for composing in [true, false] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.focus.focus(w, cx);
                    ws.start_lines(
                        target.clone(),
                        std::rc::Rc::new("first\rsecond".into()),
                        None,
                        cx,
                    );
                });
                w.render_frame(cx);
            });
            cx.run_until_parked();
            let first = rx.try_recv().unwrap();
            assert_eq!(first.data, "first\r");
            first.receipt.unwrap().send(()).unwrap();
            cx.run_until_parked();
            cx.update(|w, cx| {
                if composing {
                    view.update(cx, |ws, cx| {
                        ws.replace_and_mark_text_in_range(None, "zhong", None, w, cx);
                        assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
                        ws.unmark_text(w, cx);
                    });
                } else {
                    w.dispatch_event(
                        gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent {
                            keystroke: gpui_kit::Keystroke::parse("a").unwrap(),
                            is_held: true,
                            prefer_character_input: false,
                        }),
                        cx,
                    );
                }
                assert!(view.read(cx).sessions.line_paste.is_none());
            });
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            cx.run_until_parked();
            assert!(rx.try_recv().is_err());
        }
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.terminal_input("prior".into(), false, cx);
                ws.start_lines(
                    target.clone(),
                    std::rc::Rc::new("first\rsecond\rthird".into()),
                    None,
                    cx,
                );
            })
        });
        cx.run_until_parked();
        assert_eq!(rx.try_recv().unwrap().data, "prior");
        let first = rx.try_recv().unwrap();
        assert_eq!(first.data, "first\r");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(rx.try_recv().is_err());
        first.receipt.unwrap().send(()).unwrap();
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(249));
        cx.run_until_parked();
        assert!(rx.try_recv().is_err());
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(1));
        cx.run_until_parked();
        let second = rx.try_recv().unwrap();
        assert_eq!(second.data, "second\r");
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.stop_stale_paste();
                assert!(ws.sessions.line_paste.is_some());
                ws.sessions.snapshot["sessions"]["terminal-demo"]["deviceMode"] = "shell".into();
                ws.sessions.stop_stale_paste();
                assert!(ws.sessions.line_paste.is_none());
                ws.sessions.snapshot["sessions"]["terminal-demo"]["deviceMode"] =
                    "network-device".into();
                ws.start_lines(target, std::rc::Rc::new("never".into()), None, cx);
                assert!(ws.sessions.line_paste.is_some());
                ws.sessions.select_local(crate::Page::Overview);
                assert!(ws.sessions.line_paste.is_none());
                ws.sessions.input = original;
            })
        });
        cx.run_until_parked();
        assert!(second.receipt.unwrap().is_closed());
        assert!(rx.try_recv().is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preserves_line_endings_and_stops_on_questions_or_gaps() {
        assert_eq!(
            normalize("a\r\n\nb")
                .split_inclusive('\r')
                .collect::<Vec<_>>(),
            ["a\r", "\r", "b"]
        );
        assert_eq!(prompt("[done]"), None);
        assert_eq!(prompt(" [ERROR] "), None);
        assert_eq!(prompt("[~ok]"), Some(("ok", true)));
        assert_eq!(prompt("[*done]"), Some(("done", true)));
        assert_eq!(prompt("交换机#"), None);
        assert_eq!(prompt("<交换机>"), Some(("交换机", false)));
        let mut r = Reply::default();
        r.observe(("demo", false), "\x1b[32m[demo-view]\x1b[0m", false);
        assert!(r.ready.is_some());
        for (msg, reason) in [
            ("--More--", "pager"),
            ("[fileterm: window display skipped", "output-gap"),
            ("% Invalid input", "cli-error"),
            ("Password:", "interactive"),
        ] {
            let mut reply = Reply::default();
            reply.observe(("demo", false), msg, false);
            reply.observe(("demo", false), "\rdemo#", false);
            assert_eq!(reply.blocked, Some(reason));
        }
        for (msg, gap) in [
            ("\r--More--\rdemo#", false),
            ("\r% Invalid input\rdemo#", false),
            ("\nPassword:\ndemo#", false),
            ("\rPassword:\rdemo#", false),
            ("\r[yes/no]?\rdemo#", false),
            ("\r--More下一页\rdemo#", false),
            ("\r% Error错误\rdemo#", false),
            ("\rdemo#", true),
        ] {
            let mut r = Reply::default();
            r.observe(("demo", false), msg, gap);
            assert!(r.blocked.is_some());
        }
    }
}
