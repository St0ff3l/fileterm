use super::{Terminal, Workspace, tr};
use fileterm_lib::services::session_logs::{PreparedSessionLogExport, prepare_session_log_export};
use gpui_kit::{Context, WeakEntity, Window, component::menu::PopupMenuItem};

impl Terminal {
    pub(super) fn clear_display(&mut self) {
        self.flush_output();
        self.screen.set_scrollback(0);
        let (row, col) = self.screen().cursor_position();
        // Preserve the cursor line like xterm.clear(). A separate decoder keeps
        // incomplete remote escape sequences and UTF-8 in the live parser intact.
        self.screen.clear_display(row, col);
        self.selection = None;
        self.drag = None;
        self.search = None;
    }
}

#[derive(Clone)]
pub(super) struct MenuTarget {
    id: String,
    revision: Option<String>,
    pub(super) can_copy: bool,
    pub(super) selected: Option<std::rc::Rc<str>>,
}

impl MenuTarget {
    pub(super) fn capture(ws: &mut Workspace, id: &str) -> Option<Self> {
        if !ws.terminal_allowed() || ws.sessions.pane_id() != Some(id) {
            return None;
        }
        let term = ws.active_terminal_mut()?;
        let selected = term.selected_text();
        let can_copy = selected.is_some() || super::vim::selection(term.screen()).is_some();
        Some(Self {
            can_copy,
            id: id.to_owned(),
            revision: ws.sessions.snapshot["sessions"][id]["aiSessionRevision"]
                .as_str()
                .map(str::to_owned),
            selected: selected.map(Into::into),
        })
    }

    pub(super) fn current(&self, ws: &Workspace) -> bool {
        ws.terminal_allowed()
            && ws.sessions.pane_id() == Some(self.id.as_str())
            && ws.sessions.snapshot["sessions"][&self.id]["aiSessionRevision"].as_str()
                == self.revision.as_deref()
    }

    pub(super) fn item(
        &self,
        view: WeakEntity<Workspace>,
        label: &'static str,
        shortcut: String,
        callback: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> PopupMenuItem {
        let target = self.clone();
        crate::ui::menu_item(label, shortcut).on_click(move |_, w, cx| {
            let _ = view.update(cx, |ws, cx| {
                if target.current(ws) {
                    ws.sessions.focus.focus(w, cx);
                    callback(ws, w, cx);
                }
            });
        })
    }
}

impl Workspace {
    pub(super) fn save_session_log(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        self.export_tab_log(id, w, cx);
    }
    pub(crate) fn export_tab_log(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(async move {
            let mut log = prepare_session_log_export(&app, &id)
                .await
                .map_err(|e| e.to_string())?;
            log.default_directory = log.default_directory.filter(|path| path.is_dir());
            Ok::<_, String>(log)
        });
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = view.update_in(cx, |ws, w, cx| match result {
                Ok(log) => ws.choose_log_path(log, w, cx),
                Err(e) => ws.log_export_failed(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn log_export_failed(&mut self, error: String, cx: &mut Context<Self>) {
        let lower = error.to_ascii_lowercase();
        if [
            "会话已断开",
            "session disconnected",
            "session not found",
            "remote connection closed",
            "connection closed",
        ]
        .iter()
        .any(|reason| lower.contains(reason))
        {
            self.show_error(
                tr(
                    self.zh,
                    "会话已断开，请先重连。",
                    "Session disconnected. Reconnect first.",
                )
                .into(),
                cx,
            );
            return;
        }
        let scope = tr(
            self.zh,
            "终端内容日志保存失败",
            "Unable to save the terminal content log",
        );
        self.show_error(format!("{scope}: {error}"), cx);
    }

    fn choose_log_path(
        &mut self,
        log: PreparedSessionLogExport,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked {
            return;
        }
        let dir = log
            .default_directory
            .or_else(dirs::document_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let dialog = cx.prompt_for_new_path(&dir, Some(&log.file_name));
        let bytes = log.bytes;
        cx.spawn_in(w, async move |view, cx| {
            let path = match dialog.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(e)) => {
                    let _ = view.update(cx, |ws, cx| ws.log_export_failed(e.to_string(), cx));
                    return;
                }
                _ => return,
            };
            if !view
                .read_with(cx, |ws, _| !ws.store.locked)
                .unwrap_or(false)
            {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move { crate::manager::write_export(&path, &bytes).map(|_| path) })
                .await;
            let _ = view.update(cx, |ws, cx| {
                if ws.store.locked {
                    return;
                }
                match result {
                    Ok(path) => ws.show_error(
                        format!(
                            "{}: {}",
                            tr(ws.zh, "终端内容日志已保存", "Terminal content log saved"),
                            path.display()
                        ),
                        cx,
                    ),
                    Err(e) => ws.log_export_failed(e.to_string(), cx),
                }
            });
        })
        .detach();
    }
}

#[test]
fn clear_keeps_prompt_and_partial_remote_input() {
    let mut term = super::parser(80);
    term.process(b"previous\r\n$ \x1b[");
    term.clear_display();
    term.process(b"31mred");
    assert_eq!(term.screen().contents(), "$ red");
    assert_eq!(term.screen().cursor_position(), (0, 5));
    assert_eq!(term.screen().scrollback_len(), 0);
}

#[gpui_kit::test]
fn log_picker_keeps_profile_directory_and_rechecks_lock(cx: &mut gpui_kit::TestAppContext) {
    use std::fs;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let path = root.join("demo.log");
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.log_export_failed("Session disconnected".into(), cx);
            assert_eq!(ws.error.as_deref(), Some("会话已断开，请先重连。"));
        })
    });
    for (cancel, lock) in [(true, false), (false, false), (false, false), (false, true)] {
        let existing = path.exists();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.error = None;
                ws.choose_log_path(
                    PreparedSessionLogExport {
                        default_directory: Some(root.clone()),
                        file_name: "demo.log".into(),
                        bytes: if existing {
                            b"replacement".to_vec()
                        } else {
                            b"original".to_vec()
                        },
                    },
                    w,
                    cx,
                );
                if lock {
                    ws.store.locked = true;
                }
            })
        });
        cx.simulate_new_path_selection(|dir| {
            assert_eq!(dir, root);
            (!cancel).then(|| path.clone())
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let message = view.read(cx).error.as_deref();
            if cancel || lock {
                assert!(message.is_none());
                assert!(!path.exists());
            } else {
                assert_eq!(fs::read(&path).unwrap(), b"original");
                if existing {
                    assert!(message.unwrap().starts_with("终端内容日志保存失败: "));
                    fs::remove_file(&path).unwrap();
                } else {
                    assert_eq!(
                        message.unwrap(),
                        format!("终端内容日志已保存: {}", path.display())
                    );
                }
            }
        });
    }
    fs::remove_dir_all(root).unwrap();
}
