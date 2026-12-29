use super::{Terminal, Workspace, tr};
use gpui_kit::{ClipboardItem, Context, EntityInputHandler, Window, component::WindowExt};

impl Terminal {
    pub(super) fn clear_display(&mut self) {
        self.flush_output();
        self.parser.screen_mut().set_scrollback(0);
        let (row, col) = self.screen().cursor_position();
        // Preserve the cursor line like xterm.clear(). A separate decoder keeps
        // incomplete remote escape sequences and UTF-8 in the live parser intact.
        let mut local = vt100::Parser::default();
        std::mem::swap(local.screen_mut(), self.parser.screen_mut());
        if row > 0 {
            local.process(format!("\x1b[{row}S").as_bytes());
        }
        if local.screen().size().0.get() > 1 {
            local.process(b"\x1b[2;1H\x1b[J");
        }
        local.process(format!("\x1b[1;{}H", col.saturating_add(1)).as_bytes());
        std::mem::swap(local.screen_mut(), self.parser.screen_mut());
        self.parser.screen_mut().clear_scrollback();
        self.selection = None;
        self.drag = None;
        self.search = None;
    }
}

impl Workspace {
    pub(super) fn paste_selection(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.active_terminal_mut().and_then(Terminal::selected_text) {
            self.paste(ClipboardItem::new_string(text), w, cx);
        }
    }
    pub(super) fn save_session_log(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        self.export_tab_log(id, w, cx);
    }
    pub(crate) fn export_tab_log(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(async move {
            fileterm_lib::services::session_logs::export_session_log_bytes(&app, &id).await
        });
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| v.map_err(|e| e.to_string()));
            let (name, bytes) = match result {
                Ok(data) => data,
                Err(e) => {
                    let _ = view.update(cx, |ws, cx| ws.show_error(e, cx));
                    return;
                }
            };
            let dir = dirs::document_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_default();
            let Ok(Some(dialog)) = view.update(cx, |ws, cx| {
                (!ws.store.locked).then(|| cx.prompt_for_new_path(&dir, Some(&name)))
            }) else {
                return;
            };
            let path = match dialog.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(e)) => {
                    let _ = view.update(cx, |ws, cx| ws.show_error(e.to_string(), cx));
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
            let _ = view.update_in(cx, |ws, w, cx| {
                if ws.store.locked {
                    return;
                }
                match result {
                    Ok(path) => w.push_notification(
                        format!(
                            "{} · {}",
                            tr(ws.zh, "终端内容日志已保存", "Terminal content log saved"),
                            path.display()
                        ),
                        cx,
                    ),
                    Err(e) => ws.show_error(e.to_string(), cx),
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
