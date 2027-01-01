use crate::Workspace;
use gpui_kit::{prelude::*, *};
use std::ops::Range;

fn key_bytes(key: &Keystroke, application: bool) -> Option<String> {
    let name = key.key.as_str();
    let m = key.modifiers;
    if m.platform || (m.control && m.alt && key.key_char.is_some()) {
        // Let the platform input handler deliver composed text and AltGr.
        return None;
    }
    if m.control && !m.alt && !m.shift {
        let control = match name {
            "space" => Some(0),
            "[" | "3" => Some(27),
            "\\" | "4" => Some(28),
            "]" | "5" => Some(29),
            "6" => Some(30),
            "7" => Some(31),
            "8" => Some(127),
            _ if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() => {
                Some(name.as_bytes()[0] & 31)
            }
            _ => None,
        };
        if let Some(byte) = control {
            return Some(char::from(byte).to_string());
        }
    }
    let modifiers = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let arrow = match name {
        "up" => Some('A'),
        "down" => Some('B'),
        "right" => Some('C'),
        "left" => Some('D'),
        "home" => Some('H'),
        "end" => Some('F'),
        "f1" => Some('P'),
        "f2" => Some('Q'),
        "f3" => Some('R'),
        "f4" => Some('S'),
        _ => None,
    };
    if let Some(code) = arrow {
        return Some(if modifiers != 1 {
            format!("\x1b[1;{modifiers}{code}")
        } else if application || name.starts_with('f') {
            format!("\x1bO{code}")
        } else {
            format!("\x1b[{code}")
        });
    }
    let tilde = match name {
        "insert" if m.shift || m.control => return None,
        "insert" => return Some("\x1b[2~".into()),
        "delete" => Some(3),
        "pageup" | "pagedown" if m.shift => return None,
        "pageup" if !m.control => return Some("\x1b[5~".into()),
        "pagedown" if !m.control => return Some("\x1b[6~".into()),
        "pageup" => Some(5),
        "pagedown" => Some(6),
        "f5" => Some(15),
        "f6" => Some(17),
        "f7" => Some(18),
        "f8" => Some(19),
        "f9" => Some(20),
        "f10" => Some(21),
        "f11" => Some(23),
        "f12" => Some(24),
        _ => None,
    };
    if let Some(n) = tilde {
        return Some(if modifiers == 1 {
            format!("\x1b[{n}~")
        } else {
            format!("\x1b[{n};{modifiers}~")
        });
    }
    let bytes = match name {
        "enter" | "return" => "\r",
        "backspace" if m.control => "\x08",
        "backspace" => "\x7f",
        "tab" => return Some(if m.shift { "\x1b[Z" } else { "\t" }.to_owned()),
        "escape" => "\x1b",
        "space" if m.alt && !cfg!(target_os = "macos") => {
            if m.control {
                "\0"
            } else {
                " "
            }
        }
        _ if m.alt && !cfg!(target_os = "macos") && name.len() == 1 => {
            let ch = name.as_bytes()[0];
            let byte = if m.control && ch.is_ascii_alphabetic() {
                ch & 31
            } else if m.shift {
                crate::shortcuts::shifted_ascii(ch)
            } else {
                ch.to_ascii_lowercase()
            };
            return Some(format!("\x1b{}", char::from(byte)));
        }
        // Ordinary printable keys arrive via EntityInputHandler, including
        // dead keys, composed text and non-Latin keyboard layouts.
        _ => return None,
    };
    Some(if m.alt {
        format!("\x1b{bytes}")
    } else {
        bytes.to_owned()
    })
}

pub(super) fn paste_bytes(text: &str, bracketed: bool) -> String {
    let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        // The payload must not close the bracket before the requested paste ends.
        format!(
            "\x1b[200~{}\x1b[201~",
            normalized.replace(['\x1b', '\u{009b}'], "")
        )
    } else {
        normalized
    }
}

impl Workspace {
    pub(super) fn terminal_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.prefer_character_input || !self.terminal_has_focus(w, cx) {
            return;
        }
        if self.completion_key(event, cx) {
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        let key = &event.keystroke;
        let mods = key.modifiers;
        let action = if cfg!(target_os = "macos") {
            Modifiers::command()
        } else {
            Modifiers::control_shift()
        };
        let Some(term) = self.active_terminal() else {
            return;
        };
        if !term.composition.is_empty() {
            return;
        }
        let shortcut =
            crate::shortcuts::shortcut_event(event, cfg!(windows) && w.modifiers().shift);
        match self.shortcuts.model.action(&shortcut) {
            Some("copy") => self.terminal_copy(cx),
            Some("paste") => self.terminal_paste(w, cx),
            Some("find") => {
                w.prevent_default();
                if !event.is_held {
                    self.toggle_terminal_find(w, cx);
                }
            }
            Some("zoomIn") => self.terminal_zoom(1, cx),
            Some("zoomReset") => self.terminal_zoom(0, cx),
            Some("zoomOut") => self.terminal_zoom(-1, cx),
            Some(split @ ("splitVertical" | "splitHorizontal")) => {
                if !event.is_held {
                    self.split_terminal(
                        if split == "splitVertical" {
                            "row"
                        } else {
                            "column"
                        },
                        w,
                        cx,
                    );
                }
            }
            _ => match key.key.as_str() {
                "enter" | "return" if self.pane_disconnected() => {
                    if !event.is_held {
                        self.change_connection(super::connection::Source::Terminal, cx);
                    }
                    w.prevent_default();
                }
                "insert" if mods == Modifiers::shift() => self.terminal_paste(w, cx),
                "insert" if mods == Modifiers::control() => self.terminal_copy(cx),
                "a" if mods == action => self.terminal_select_all(cx),
                "pageup" | "pagedown" if mods.shift => {
                    // xterm keeps one row of context and consumes paging even in the alternate buffer.
                    let page = term.grid.rows.get() as isize - 1;
                    if let Some(term) = self.active_terminal_mut() {
                        term.scroll(if key.key == "pageup" { page } else { -page });
                    }
                    w.prevent_default();
                    cx.notify();
                }
                _ => {
                    let Some(bytes) = key_bytes(key, term.screen().application_cursor()) else {
                        return;
                    };
                    self.terminal_input(bytes, true, cx);
                }
            },
        }
        cx.stop_propagation();
    }

    pub(crate) fn terminal_paste(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.terminal_allowed() {
            return;
        }
        self.sessions.focus.focus(w, cx);
        if self.terminal_has_focus(w, cx)
            && let Some(item) = cx.read_from_clipboard()
        {
            self.paste(item, w, cx);
        }
    }
}

impl Workspace {
    fn composition_matches(&self) -> bool {
        self.sessions
            .ime_target
            .as_ref()
            .is_none_or(|(id, revision)| {
                self.sessions.pane_id() == Some(id.as_str())
                    && self.sessions.snapshot["sessions"][id]["aiSessionRevision"].as_str()
                        == revision.as_deref()
            })
    }

    pub(crate) fn clear_terminal_composition(&mut self) {
        if let Some((id, _)) = self.sessions.ime_target.take()
            && let Some(term) = self.sessions.screens.get_mut(&id)
        {
            term.composition.clear();
            term.composition_selection = 0..0;
        }
    }
}

// The terminal is a write-only input target. Only the in-progress composition
// belongs to the IME. Never expose terminal history as editable surrounding text.
impl EntityInputHandler for Workspace {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if !self.terminal_has_focus(w, cx) {
            return None;
        }
        let text: Vec<u16> = self.active_terminal()?.composition.encode_utf16().collect();
        let slice = text.get(range.clone())?;
        *adjusted_range = Some(range);
        String::from_utf16(slice).ok()
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if !self.terminal_has_focus(w, cx) {
            return None;
        }
        Some(UTF16Selection {
            range: self.active_terminal()?.composition_selection.clone(),
            reversed: false,
        })
    }

    fn marked_text_range(&self, w: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        if !self.terminal_has_focus(w, cx) {
            return None;
        }
        let count = self.active_terminal()?.composition.encode_utf16().count();
        (count > 0).then_some(0..count)
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.sessions.ime_target.is_some() {
            self.clear_terminal_composition();
            cx.notify();
        }
    }

    fn paste(&mut self, item: ClipboardItem, w: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_has_focus(w, cx)
            && let Some(text) = item.text().filter(|s| !s.is_empty())
        {
            self.sessions.line_paste = None;
            if self.intercept_device_paste(&text, w, cx) {
                return;
            }
            if let Some(term) = self.active_terminal() {
                self.terminal_input(
                    paste_bytes(&text, term.screen().bracketed_paste()),
                    true,
                    cx,
                );
            }
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sessions.line_paste = None;
        let composing = self.sessions.ime_target.is_some();
        let send = self.terminal_has_focus(w, cx) && self.composition_matches();
        self.unmark_text(w, cx);
        if send {
            self.write_input(text.to_owned(), true, composing, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if text.is_empty() && range.is_none() {
            self.unmark_text(w, cx);
            return;
        }
        if self.terminal_has_focus(w, cx)
            && self.composition_matches()
            && let Some(id) = self.sessions.pane_id().map(str::to_owned)
            && let Some(term) = self.sessions.screens.get_mut(&id)
        {
            // IME offsets are UTF-16 code units, relative to the inserted text for selection.
            let mut units: Vec<_> = term.composition.encode_utf16().collect();
            let range = range.unwrap_or(0..units.len());
            if units.get(range.clone()).is_none() {
                return;
            }
            let start = range.start;
            let len = text.encode_utf16().count();
            let selected = selection
                .filter(|r| r.start <= r.end && r.end <= len)
                .unwrap_or(len..len);
            units.splice(range, text.encode_utf16());
            let Ok(composition) = String::from_utf16(&units) else {
                return;
            };
            // IMEs can start composing without dispatching a key-down event.
            self.sessions.line_paste = None;
            self.sessions.ime_target = if composition.is_empty() {
                None
            } else {
                let revision = self.sessions.snapshot["sessions"][&id]["aiSessionRevision"]
                    .as_str()
                    .map(str::to_owned);
                Some((id, revision))
            };
            term.composition = composition;
            term.composition_selection = start + selected.start..start + selected.end;
            cx.notify();
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if !self.terminal_has_focus(w, cx) {
            return None;
        }
        if let Some(preedit) = self.terminal_preedit(bounds, w) {
            return Some(preedit.range_bounds(range));
        }
        let term = self.active_terminal()?;
        let (row, col) = term.screen().cursor_position();
        Some(
            term.grid
                .cell_bounds(bounds, row, col.min(term.grid.cols.get() - 1)),
        )
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.terminal_has_focus(w, cx) {
            return None;
        }
        self.terminal_preedit(self.active_terminal()?.bounds.get(), w)?
            .index_at(point)
    }
}

impl Workspace {
    fn terminal_preedit(
        &self,
        bounds: Bounds<Pixels>,
        w: &Window,
    ) -> Option<super::paint::Preedit> {
        let term = self.active_terminal()?;
        if term.composition.is_empty() {
            return None;
        }
        let (row, col) = term.screen().cursor_position();
        let caret = term
            .grid
            .cell_bounds(bounds, row, col.min(term.grid.cols.get() - 1));
        let prefs = &self.store.preferences;
        let mut family = super::paint::terminal_font(prefs, w.text_system());
        family.weight = super::paint::font_weight(prefs);
        Some(term.grid.preedit(
            term.composition.clone(),
            (&family, self.palette.text),
            caret,
            bounds,
            term.composition_selection.end,
            w,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Keystroke, key_bytes, paste_bytes};
    #[cfg(windows)]
    #[test]
    fn ime_read_respects_actual_utf16_byte_count() {
        use gpui_platform_windows::read_ime_utf16;
        for bytes in [-2, -1, 1, 3] {
            assert!(read_ime_utf16(bytes, |_| unreachable!()).is_none());
        }
        assert_eq!(read_ime_utf16(0, |_| unreachable!()), Some(vec![]));
        for written in [-1, 1, 8] {
            assert!(read_ime_utf16(6, |_| written).is_none());
        }
        assert_eq!(read_ime_utf16(6, |_| 0), Some(vec![]));
        let text = read_ime_utf16(10, |buffer| {
            buffer[..3].copy_from_slice(&[0x4e2d, 0xd83d, 0xde00]);
            6
        })
        .unwrap();
        assert_eq!(String::from_utf16(&text).unwrap(), "中😀");
    }

    #[gpui_kit::test]
    fn shift_paging_keeps_context_and_home_end_reach_the_application(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            w.render_frame(cx);
            w.click("terminal-viewport", cx);
            let (original, page) = view.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                    "paging".into();
                let term = ws.active_terminal_mut().unwrap();
                let page = usize::from(term.grid.rows.get()) - 1;
                term.process(&b"line\r\n".repeat(page * 3));
                (std::mem::replace(&mut ws.sessions.input, tx), page)
            });
            for (key, offset) in [("shift-pageup", page), ("shift-pagedown", 0)] {
                w.press(key, cx);
                assert_eq!(
                    view.read(cx)
                        .active_terminal()
                        .unwrap()
                        .screen()
                        .scrollback(),
                    offset
                );
                assert!(rx.try_recv().is_err());
            }
            for (key, data) in [("shift-home", "\x1b[1;2H"), ("shift-end", "\x1b[1;2F")] {
                w.press(key, cx);
                assert_eq!(rx.try_recv().unwrap().data, data);
            }
            view.update(cx, |ws, _| {
                ws.active_terminal_mut().unwrap().process(b"\x1b[?1049h")
            });
            w.press("shift-pageup", cx);
            assert!(rx.try_recv().is_err());
            view.update(cx, |ws, _| ws.sessions.input = original);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn alt_chords_preserve_shift_control_and_altgr_text() {
        for (key, expected) in [
            ("alt-shift-b", "\x1bB"),
            ("alt-shift-1", "\x1b!"),
            ("alt-shift-=", "\x1b+"),
            ("alt-ctrl-b", "\x1b\x02"),
            ("alt-ctrl-space", "\x1b\0"),
            ("alt-backspace", "\x1b\x7f"),
        ] {
            let mut stroke = Keystroke::parse(key).unwrap();
            stroke.key_char = None;
            assert_eq!(
                key_bytes(&stroke, false).as_deref(),
                Some(expected),
                "{key}"
            );
        }
        let mut altgr = Keystroke::parse("ctrl-alt-q").unwrap();
        altgr.key_char = Some("@".into());
        assert_eq!(key_bytes(&altgr, false), None);
    }

    #[test]
    fn encodes_controls_and_skips_ime_text() {
        for (key, mode, expected) in [
            ("ctrl-shift-c", false, None),
            ("ctrl-2", false, None),
            ("ctrl-7", false, Some("\x1f")),
            ("alt-shift-tab", false, Some("\x1b[Z")),
            ("ctrl-c", false, Some("\x03")),
            ("up", true, Some("\x1bOA")),
            ("shift-tab", false, Some("\x1b[Z")),
            ("ctrl-left", true, Some("\x1b[1;5D")),
            ("alt-pageup", false, Some("\x1b[5~")),
            ("ctrl-pagedown", false, Some("\x1b[6;5~")),
            ("alt-insert", false, Some("\x1b[2~")),
            ("ctrl-shift-insert", false, None),
            ("f12", false, Some("\x1b[24~")),
            ("a", false, None),
        ] {
            assert_eq!(
                key_bytes(&Keystroke::parse(key).unwrap(), mode).as_deref(),
                expected
            );
        }
    }
    #[test]
    fn paste_is_one_logical_bracketed_operation() {
        assert_eq!(paste_bytes("a\r\nb\nc", false), "a\rb\rc");
        assert_eq!(
            paste_bytes("a\x1b[201~b", true),
            "\x1b[200~a[201~b\x1b[201~"
        );
    }
}
