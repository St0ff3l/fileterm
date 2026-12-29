use super::{
    Selection, Terminal,
    paint::{LEFT, TOP},
    selection::Position,
};
use crate::Workspace;
use crate::ui::unit;
use gpui_kit::{prelude::*, *};
use vt100::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};

pub(super) enum Drag {
    Selection,
    Scrollbar(Pixels),
    Report(u8),
}

pub(super) fn thumb(
    bounds: Bounds<Pixels>,
    rows: u16,
    history: usize,
    offset: usize,
) -> Bounds<Pixels> {
    let height = (bounds.size.height - unit(4.)).max(px(1.));
    let length = (height * (f32::from(rows) / (history as f32 + f32::from(rows))))
        .max(unit(24.))
        .min(height);
    let progress = 1. - offset as f32 / history.max(1) as f32;
    let top = bounds.top() + unit(2.) + (height - length) * progress;
    Bounds::new(
        point(bounds.right() - unit(10.), top),
        size(unit(8.), length),
    )
}

impl Terminal {
    fn mouse_cell(&self, position: Point<Pixels>, nearest: bool) -> (u16, u16) {
        let d = position - self.bounds.get().origin;
        let x = (f32::from(d.x - unit(LEFT))) / self.grid.width;
        let y = (f32::from(d.y - unit(TOP))) / self.grid.height;
        let row = (y.floor() as u16).min(self.grid.rows.get() - 1);
        let end = self.grid.cols.get();
        let mut col = if nearest {
            (x.round() as u16).min(end)
        } else {
            (x.floor() as u16).min(end - 1)
        };
        if col > 0
            && self
                .screen()
                .cell(row, col)
                .is_some_and(vt100::Cell::is_wide_continuation)
        {
            col = if nearest && x >= f32::from(col) {
                col.saturating_add(1)
            } else {
                col - 1
            };
        }
        (row, col)
    }

    fn pointer(&self, position: Point<Pixels>) -> Position {
        let (row, col) = self.mouse_cell(position, true);
        (self.viewport() + usize::from(row), col)
    }

    fn report(
        &self,
        button: u8,
        position: Point<Pixels>,
        modifiers: Modifiers,
        release: bool,
    ) -> String {
        let cell = self.mouse_cell(position, false);
        report(
            self.screen().mouse_protocol_encoding(),
            button,
            cell,
            modifiers,
            release,
        )
    }
}

fn report(
    encoding: Encoding,
    button: u8,
    (row, col): (u16, u16),
    modifiers: Modifiers,
    release: bool,
) -> String {
    let flags = 4 * u8::from(modifiers.shift)
        + 8 * u8::from(modifiers.alt)
        + 16 * u8::from(modifiers.control);
    if encoding == Encoding::Sgr {
        let end = if release { 'm' } else { 'M' };
        return format!("\x1b[<{};{};{}{end}", button + flags, col + 1, row + 1);
    }
    let code = if release { 3 } else { button };
    let coordinate = |n: u16| {
        char::from_u32((u32::from(n) + 33).min(if encoding == Encoding::Utf8 {
            2047
        } else {
            255
        }))
        .unwrap_or(' ')
    };
    format!(
        "\x1b[M{}{}{}",
        char::from(32 + code + flags),
        coordinate(col),
        coordinate(row)
    )
}

impl Workspace {
    pub(super) fn terminal_down(
        &mut self,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.terminal_allowed() {
            return;
        }
        self.sessions.focus.focus(w, cx);
        if e.button == MouseButton::Right {
            if self.store.preferences["terminalInteraction"]["rightClickPaste"] == true
                && !e.modifiers.control
                && !e.modifiers.shift
            {
                cx.stop_propagation();
                self.terminal_paste(w, cx);
            }
            return;
        }
        if !self.terminal_has_focus(w, cx) {
            return;
        }
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        let screen = term.screen();
        let (row, col) = term.mouse_cell(e.position, false);
        let history = screen.scrollback_len();
        let handle = thumb(
            term.bounds.get(),
            term.grid.rows.get(),
            history,
            screen.scrollback(),
        );
        if history > 0 && e.button == MouseButton::Left && handle.contains(&e.position) {
            term.drag = Some(Drag::Scrollbar(e.position.y - handle.top()));
        } else if screen.mouse_protocol_mode() != Mode::None && !e.modifiers.shift {
            let n = if e.button == MouseButton::Middle {
                1
            } else {
                0
            };
            let data = term.report(n, e.position, e.modifiers, false);
            term.drag = Some(Drag::Report(n));
            term.last_mouse = Some((row, col));
            self.terminal_input(data, false, cx);
        } else if e.button == MouseButton::Left {
            let line = term.viewport() + usize::from(row);
            let position = term.pointer(e.position);
            match e.click_count {
                2 => term.select_word(row, col),
                3.. => {
                    term.selection = Some(Selection {
                        anchor: (line, 0),
                        head: (line, term.grid.cols.get()),
                    })
                }
                _ => {
                    let anchor = if e.modifiers.shift {
                        term.selection.map_or(position, |s| s.anchor)
                    } else {
                        position
                    };
                    term.selection = Some(Selection {
                        anchor,
                        head: position,
                    });
                }
            }
            term.drag = Some(Drag::Selection);
        }
        cx.notify();
    }

    pub(super) fn terminal_move(
        &mut self,
        e: &MouseMoveEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.terminal_has_focus(w, cx) {
            return;
        }
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        let cell = term.mouse_cell(e.position, false);
        let mode = term.screen().mouse_protocol_mode();
        match term.drag {
            Some(Drag::Scrollbar(delta)) if e.dragging() => {
                let bounds = term.bounds.get();
                let history = term.screen().scrollback_len();
                let len = thumb(bounds, term.grid.rows.get(), history, 0).size.height;
                let track = (bounds.size.height - unit(4.) - len).max(px(1.));
                let ratio =
                    f32::from(e.position.y - bounds.top() - unit(2.) - delta) / f32::from(track);
                term.parser
                    .screen_mut()
                    .set_scrollback(((1. - ratio.clamp(0., 1.)) * history as f32).round() as usize);
            }
            Some(Drag::Selection) if e.dragging() => {
                let end = term.pointer(e.position);
                if let Some(selection) = &mut term.selection {
                    selection.head = end;
                }
            }
            _ if !e.modifiers.shift
                && (mode == Mode::AnyMotion
                    || (mode == Mode::ButtonMotion
                        && matches!(term.drag, Some(Drag::Report(_))))) =>
            {
                if term.last_mouse == Some(cell) {
                    return;
                }
                term.last_mouse = Some(cell);
                let button = match term.drag {
                    Some(Drag::Report(n)) => n,
                    _ => 3,
                };
                let data = term.report(button + 32, e.position, e.modifiers, false);
                self.terminal_input(data, false, cx);
                return;
            }
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn terminal_up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.terminal_allowed() {
            return;
        }
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        match term.drag.take() {
            Some(Drag::Report(button))
                if !matches!(
                    term.screen().mouse_protocol_mode(),
                    Mode::None | Mode::Press
                ) =>
            {
                let data = term.report(button, e.position, e.modifiers, true);
                self.terminal_input(data, false, cx);
            }
            Some(Drag::Selection)
                if self.store.preferences["terminalInteraction"]["copyOnSelect"] == true =>
            {
                self.terminal_copy(cx);
            }
            _ => {}
        }
    }

    pub(super) fn terminal_wheel(&mut self, id: &str, e: &ScrollEvent, cx: &mut Context<Self>) {
        if !self.terminal_allowed() || !self.sessions.visible_pane(id) {
            return;
        }
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        let zoom = e.modifiers.control || (cfg!(target_os = "macos") && e.modifiers.platform);
        let step = if zoom { 48. } else { term.grid.height };
        term.wheel += f32::from(e.delta.pixel_delta(px(step)).y) / step;
        let rows = term.wheel.trunc().clamp(-100., 100.) as isize;
        if rows == 0 {
            return;
        }
        term.wheel = term.wheel.fract();
        let screen = term.screen();
        if zoom {
            self.zoom_pane(id, rows.signum() as i32, cx);
        } else if !e.modifiers.shift
            && !matches!(screen.mouse_protocol_mode(), Mode::None | Mode::Press)
        {
            let button = if rows > 0 { 64 } else { 65 };
            let data = term
                .report(button, e.position, e.modifiers, false)
                .repeat(rows.unsigned_abs());
            self.write_to_pane(id, data, false, false, cx);
        } else if screen.alternate_screen() && !e.modifiers.shift {
            let prefix = if screen.application_cursor() {
                "\x1bO"
            } else {
                "\x1b["
            };
            let direction = if rows > 0 { "A" } else { "B" };
            self.write_to_pane(
                id,
                format!("{prefix}{direction}").repeat(rows.unsigned_abs()),
                false,
                false,
                cx,
            );
        } else {
            term.scroll(rows);
            cx.notify();
        }
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use super::{Encoding, Modifiers, report};
    #[test]
    fn sgr_reports_one_based_cell_and_release() {
        assert_eq!(
            report(Encoding::Sgr, 0, (2, 3), Modifiers::control(), false),
            "\x1b[<16;4;3M"
        );
        assert_eq!(
            report(Encoding::Sgr, 0, (2, 3), Modifiers::none(), true),
            "\x1b[<0;4;3m"
        );
        assert_eq!(
            report(Encoding::Default, 0, (0, 0), Modifiers::none(), false),
            "\x1b[M !!"
        );
    }
}
