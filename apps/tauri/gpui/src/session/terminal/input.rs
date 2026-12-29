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
    if m.control {
        let control = match name {
            "space" | "@" | "2" => Some(0),
            "[" | "3" => Some(27),
            "\\" | "4" => Some(28),
            "]" | "5" => Some(29),
            "^" | "6" => Some(30),
            "_" | "7" | "-" => Some(31),
            "?" | "8" => Some(127),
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
        "insert" => Some(2),
        "delete" => Some(3),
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
        "tab" if m.shift => "\x1b[Z",
        "tab" => "\t",
        "escape" => "\x1b",
        _ if m.alt && !cfg!(target_os = "macos") && name.len() == 1 => name,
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

fn paste_bytes(text: &str, bracketed: bool) -> String {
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
        if !self.terminal_has_focus(w, cx) {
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
        match self.shortcuts.model.action(event) {
            Some("copy") => self.terminal_copy(cx),
            Some("paste") => self.terminal_paste(w, cx),
            Some("find") => self.terminal_find(w, cx),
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
                "insert" if mods == Modifiers::shift() => self.terminal_paste(w, cx),
                "insert" if mods == Modifiers::control() => self.terminal_copy(cx),
                "a" if mods == action => self.terminal_select_all(cx),
                "pageup" | "pagedown" | "home" | "end"
                    if mods == Modifiers::shift() && !term.screen().alternate_screen() =>
                {
                    let page = isize::try_from(term.grid.rows.get()).unwrap_or(1);
                    let delta = match key.key.as_str() {
                        "pageup" => page,
                        "pagedown" => -page,
                        "home" => isize::MAX,
                        _ => isize::MIN,
                    };
                    if let Some(term) = self.active_terminal_mut() {
                        term.scroll(delta);
                    }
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
        let end = self.active_terminal()?.composition.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let count = self.active_terminal()?.composition.encode_utf16().count();
        (count > 0).then_some(0..count)
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(term) = self.active_terminal_mut()
            && !term.composition.is_empty()
        {
            term.composition.clear();
            cx.notify();
        }
    }

    fn paste(&mut self, item: ClipboardItem, w: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_has_focus(w, cx)
            && let Some(text) = item.text().filter(|s| !s.is_empty())
            && let Some(term) = self.active_terminal()
        {
            self.terminal_input(
                paste_bytes(&text, term.screen().bracketed_paste()),
                true,
                cx,
            );
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal_has_focus(w, cx) {
            let composing = self
                .active_terminal()
                .is_some_and(|t| !t.composition.is_empty());
            self.unmark_text(w, cx);
            self.write_input(text.to_owned(), true, composing, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal_has_focus(w, cx)
            && let Some(term) = self.active_terminal_mut()
        {
            term.composition = text.to_owned();
            cx.notify();
        }
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let term = self.active_terminal()?;
        let (row, col) = term.screen().cursor_position();
        Some(
            term.grid
                .cell_bounds(bounds, row, col.min(term.grid.cols.get() - 1)),
        )
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Keystroke, key_bytes, paste_bytes};
    #[test]
    fn encodes_controls_and_skips_ime_text() {
        for (key, mode, expected) in [
            ("ctrl-c", false, Some("\x03")),
            ("up", true, Some("\x1bOA")),
            ("shift-tab", false, Some("\x1b[Z")),
            ("ctrl-left", true, Some("\x1b[1;5D")),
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
