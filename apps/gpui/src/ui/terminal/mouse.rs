#[path = "mouse/wheel.rs"]
mod wheel;
use super::engine::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};
use super::{
    Selection, Terminal,
    paint::{LEFT, TOP},
    selection::Position,
};
use crate::Workspace;
use crate::ui::unit;
use gpui_kit::{prelude::*, *};

#[derive(Clone, Copy)]
pub(super) enum Granularity {
    Word,
    Line,
}

pub(super) enum Drag {
    Selection {
        timer: Option<Task<()>>,
        seed: Option<(Selection, Granularity)>,
        copy: bool,
    },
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
    fn grid_position(&self, position: Point<Pixels>) -> (u16, f32) {
        let d = position - self.bounds.get().origin;
        let x = (f32::from(d.x - unit(LEFT))) / self.grid.width;
        let y = (f32::from(d.y - unit(TOP))) / self.grid.height;
        let row = (y.floor() as u16).min(self.grid.rows.get() - 1);
        (row, x)
    }

    // Remote programs address physical cells, including the second half of a wide glyph.
    fn report_cell(&self, position: Point<Pixels>) -> (u16, u16) {
        let (row, x) = self.grid_position(position);
        (row, (x.floor() as u16).min(self.grid.cols.get() - 1))
    }

    fn mouse_cell(&self, position: Point<Pixels>, nearest: bool) -> (u16, u16) {
        let (row, x) = self.grid_position(position);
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
                .is_some_and(|c| c.is_wide_continuation())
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

    fn motion_report(&mut self, event: &MouseMoveEvent) -> Option<String> {
        let mode = self.screen().mouse_protocol_mode();
        let button = match (&self.drag, event.pressed_button) {
            (Some(Drag::Report(0)), Some(MouseButton::Left)) => 0,
            (Some(Drag::Report(1)), Some(MouseButton::Middle)) => 1,
            (None, None) if mode == Mode::AnyMotion => 3,
            _ => return None,
        };
        if !matches!(mode, Mode::AnyMotion | Mode::ButtonMotion) {
            return None;
        }
        let cell = self.report_cell(event.position);
        let motion = (cell, button, event.modifiers);
        if self.last_mouse == Some(motion) {
            return None;
        }
        self.last_mouse = Some(motion);
        Some(report(
            self.screen().mouse_protocol_encoding(),
            button + 32,
            cell,
            event.modifiers,
            false,
        ))
    }

    fn report(
        &self,
        button: u8,
        position: Point<Pixels>,
        modifiers: Modifiers,
        release: bool,
    ) -> String {
        let cell = self.report_cell(position);
        let modifiers = if self.screen().mouse_protocol_mode() == Mode::Press {
            Modifiers::none()
        } else {
            modifiers
        };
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
    if encoding == Encoding::Default && (row >= 223 || col >= 223) {
        return String::new();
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

impl Terminal {
    fn drag_speed(&self, y: Pixels) -> isize {
        let top = self.bounds.get().top() + unit(TOP);
        let bottom = top + px(self.grid.height * f32::from(self.grid.rows.get()));
        let distance = f32::from(y.clamp(top, bottom) - y).clamp(-50., 50.);
        if distance == 0. {
            return 0;
        }
        // xterm uses positive offsets downward and Math.round ties toward +infinity.
        (distance.signum() - (-distance * 14. / 50. + 0.5).floor()) as isize
    }

    fn extend_selection(&mut self, pos: Point<Pixels>, tick: bool) -> bool {
        let speed = self.drag_speed(pos.y);
        let before = self.viewport();
        if tick {
            self.scroll(speed);
        }
        let end = if self.selection.is_some_and(|s| s.column) {
            self.pointer(pos)
        } else if speed > 0 {
            (self.viewport(), 0)
        } else if speed < 0 {
            (
                self.viewport() + usize::from(self.grid.rows.get() - 1),
                self.grid.cols.get(),
            )
        } else {
            self.pointer(pos)
        };
        let Some(old) = self.selection else {
            return false;
        };
        if let Some(Drag::Selection {
            seed: Some((origin, mode)),
            ..
        }) = self.drag
        {
            let (_, col) = self.mouse_cell(pos, false);
            self.extend_span(origin, mode, (end.0, col));
        } else {
            self.selection = Some(Selection { head: end, ..old });
        }
        self.selection != Some(old) || self.viewport() != before
    }

    fn extend_span(&mut self, origin: Selection, mode: Granularity, target: Position) {
        self.select_span(
            target.0,
            matches!(mode, Granularity::Word).then_some(target.1),
        );
        if let Some(span) = &mut self.selection {
            if target < origin.anchor {
                span.head = span.anchor;
                span.anchor = origin.head;
            } else {
                span.anchor = origin.anchor;
                span.head = span.head.max(origin.head);
            }
        }
    }
}

// AppKit Ctrl+left becomes Right without Control in GPUI. It must still open
// the menu, even when a plain right click would send clipboard text.
#[cfg(target_os = "macos")]
fn native_control_click() -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSEventType};
    MainThreadMarker::new()
        .and_then(|mtm| NSApplication::sharedApplication(mtm).currentEvent())
        .is_some_and(|event| {
            event.r#type() == NSEventType::LeftMouseDown
                && event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Control)
        })
}

#[cfg(not(target_os = "macos"))]
fn native_control_click() -> bool {
    false
}

fn paste_on_right_click(modifiers: Modifiers, control_click: bool) -> bool {
    !modifiers.control && !modifiers.shift && !control_click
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
                && paste_on_right_click(e.modifiers, native_control_click())
            {
                cx.stop_propagation();
                self.terminal_paste(w, cx);
            }
            return;
        }
        if !self.terminal_has_focus(w, cx) {
            return;
        }
        let copy = self.store.preferences["terminalInteraction"]["copyOnSelect"] == true;
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        let screen = term.screen();
        let history = screen.scrollback_len();
        let handle = thumb(
            term.bounds.get(),
            term.grid.rows.get(),
            history,
            screen.scrollback(),
        );
        let force_selection = if cfg!(target_os = "macos") {
            e.modifiers.alt
        } else {
            e.modifiers.shift
        };
        if history > 0 && e.button == MouseButton::Left && handle.contains(&e.position) {
            term.drag = Some(Drag::Scrollbar(e.position.y - handle.top()));
        } else if screen.mouse_protocol_mode() != Mode::None && !force_selection {
            let n = if e.button == MouseButton::Middle {
                1
            } else {
                0
            };
            let data = term.report(n, e.position, e.modifiers, false);
            if data.is_empty() {
                return;
            }
            term.drag = Some(Drag::Report(n));
            term.last_mouse = None;
            self.terminal_input(data, false, cx);
        } else if e.button == MouseButton::Left {
            let (row, col) = term.mouse_cell(e.position, false);
            let line = term.viewport() + usize::from(row);
            let position = term.pointer(e.position);
            match e.click_count {
                2 => term.select_word(row, col),
                3.. => term.select_span(line, None),
                _ => {
                    let anchor = if e.modifiers.shift {
                        term.selection.map_or(position, |s| s.anchor)
                    } else {
                        position
                    };
                    term.selection = Some(Selection {
                        column: !cfg!(target_os = "macos") && e.modifiers.alt,
                        anchor,
                        head: position,
                    });
                }
            }
            let seed = match e.click_count {
                2 => Some(Granularity::Word),
                3.. => Some(Granularity::Line),
                _ => None,
            }
            .zip(term.selection)
            .map(|(mode, span)| (span, mode));
            term.drag = Some(Drag::Selection {
                timer: None,
                seed,
                copy,
            });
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

        match term.drag {
            Some(Drag::Scrollbar(delta)) if e.dragging() => {
                let bounds = term.bounds.get();
                let history = term.screen().scrollback_len();
                let len = thumb(bounds, term.grid.rows.get(), history, 0).size.height;
                let track = (bounds.size.height - unit(4.) - len).max(px(1.));
                let ratio =
                    f32::from(e.position.y - bounds.top() - unit(2.) - delta) / f32::from(track);
                term.screen
                    .set_scrollback(((1. - ratio.clamp(0., 1.)) * history as f32).round() as usize);
            }
            Some(Drag::Selection { .. }) if e.pressed_button == Some(MouseButton::Left) => {
                term.extend_selection(e.position, false);
                let inside = term.drag_speed(e.position.y) == 0;
                let Some(Drag::Selection { timer, .. }) = &mut term.drag else {
                    return;
                };
                if inside {
                    *timer = None;
                } else if timer.is_none() {
                    let source = term.bounds.clone();
                    let task = cx.spawn_in(w, async move |view, cx| {
                        loop {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(50))
                                .await;
                            let running = view.update_in(cx, |ws, w, cx| {
                                let focused = ws.terminal_has_focus(w, cx) && w.is_window_active();
                                let Some(term) = ws.active_terminal_mut() else {
                                    return false;
                                };
                                if !std::rc::Rc::ptr_eq(&source, &term.bounds)
                                    || !matches!(
                                        term.drag,
                                        Some(Drag::Selection { timer: Some(_), .. })
                                    )
                                {
                                    return false;
                                }
                                if !focused || term.selection.is_none() {
                                    term.drag = None;
                                    return false;
                                }
                                if term.extend_selection(w.mouse_position(), true) {
                                    cx.notify();
                                }
                                true
                            });
                            if !running.unwrap_or(false) {
                                break;
                            }
                        }
                    });
                    *timer = Some(task);
                }
            }
            _ => {
                let Some(data) = term.motion_report(e) else {
                    return;
                };
                self.terminal_input(data, false, cx);
                return;
            }
        }
        cx.notify();
    }

    pub(super) fn terminal_up(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.terminal_allowed() {
            return;
        }
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        let expected = if matches!(term.drag, Some(Drag::Report(1))) {
            MouseButton::Middle
        } else {
            MouseButton::Left
        };
        if e.button != expected {
            return;
        }
        term.last_mouse = None;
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
            Some(Drag::Selection { copy: true, .. })
                if w.is_window_active() && self.terminal_has_focus(w, cx) =>
            {
                if let Some(text) = self.active_terminal_mut().and_then(Terminal::selected_text) {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Encoding, Modifiers, paste_on_right_click, report};

    #[test]
    fn secondary_click_preserves_menu_modifiers_after_platform_translation() {
        let mut keys = Modifiers::default();
        assert!(paste_on_right_click(keys, false));
        assert!(!paste_on_right_click(keys, true));
        keys.shift = true;
        assert!(!paste_on_right_click(keys, false));
        keys.shift = false;
        keys.control = true;
        assert!(!paste_on_right_click(keys, false));
    }

    #[cfg(not(target_os = "macos"))]
    #[gpui_kit::test]
    fn alt_drag_selects_only_the_dragged_columns(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{MouseButton, MouseMoveEvent, point, px, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (start, end) = cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            w.activate_window();
            w.render_frame(cx);
            view.update(cx, |ws, _| {
                let term = ws.active_terminal_mut().unwrap();
                term.process(b"\x1b[2J\x1b[Habcdef\r\n123456");
                let origin = term.bounds.get().origin
                    + point(super::unit(super::LEFT), super::unit(super::TOP));
                (
                    origin + point(px(term.grid.width), px(term.grid.height * 0.5)),
                    origin + point(px(term.grid.width * 4.), px(term.grid.height * 1.5)),
                )
            })
        });
        cx.run_until_parked();
        let modifiers = Modifiers {
            alt: true,
            ..Default::default()
        };
        cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
        cx.update(|w, cx| w.render_frame(cx));
        cx.simulate_event(MouseMoveEvent {
            position: end,
            pressed_button: Some(MouseButton::Left),
            modifiers,
        });
        cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                assert_eq!(
                    ws.active_terminal_mut().unwrap().selected_text().as_deref(),
                    Some("bcd\n234")
                );
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn dragging_above_view_scrolls_until_release(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{MouseButton, MouseMoveEvent, point, px, test::TestWindowExt};
        use std::time::Duration;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let bounds = cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, _| {
                ws.active_terminal_mut()
                    .unwrap()
                    .process(&b"line\r\n".repeat(120))
            });
            w.render_frame(cx);
            w.find("terminal-viewport").bounds()
        });
        let outside = point(bounds.center().x, bounds.top() - px(55.));
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Default::default());
        cx.update(|w, cx| w.render_frame(cx));
        cx.simulate_event(MouseMoveEvent {
            position: outside,
            pressed_button: Some(MouseButton::Left),
            modifiers: Default::default(),
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx)
                    .active_terminal()
                    .unwrap()
                    .screen()
                    .scrollback(),
                15
            )
        });
        cx.simulate_mouse_up(outside, MouseButton::Left, Default::default());
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let term = view.read(cx).active_terminal().unwrap();
            assert!(term.drag.is_none());
            assert_eq!(term.screen().scrollback(), 15);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn copy_on_select_requires_left_release_and_terminal_focus(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{ClipboardItem, MouseButton, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let pos = cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            w.activate_window();
            w.render_frame(cx);
            w.find("terminal-viewport").bounds().center()
        });
        cx.run_until_parked();
        for focused in [true, false] {
            cx.update(|_, cx| {
                view.update(cx, |ws, _| {
                    ws.store.preferences["terminalInteraction"]["copyOnSelect"] = true.into()
                })
            });
            cx.simulate_mouse_down(pos, MouseButton::Left, Default::default());
            let other = cx.update(|w, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string("keep".to_owned()));
                view.update(cx, |ws, _| {
                    ws.store.preferences["terminalInteraction"]["copyOnSelect"] = false.into();
                    let term = ws.active_terminal_mut().unwrap();
                    term.process("\x1b[Hsample\u{a0}中 ".as_bytes());
                    term.select_word(0, 1);
                });
                let other = cx.focus_handle();
                if !focused {
                    w.focus(&other, cx);
                }
                other
            });
            cx.simulate_mouse_up(pos, MouseButton::Middle, Default::default());
            cx.update(|_, cx| assert!(view.read(cx).active_terminal().unwrap().drag.is_some()));
            cx.simulate_mouse_up(pos, MouseButton::Left, Default::default());
            cx.update(|_, cx| {
                assert!(view.read(cx).active_terminal().unwrap().drag.is_none());
                assert_eq!(
                    cx.read_from_clipboard().unwrap().text().as_deref(),
                    Some(if focused { "sample 中" } else { "keep" })
                );
            });
            drop(other);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reversing_drag_keeps_the_initial_word_or_line() {
        use super::{
            super::{nonzero, parser},
            Granularity::*,
        };
        let mut term = parser(100);
        term.resize(nonzero(4), nonzero(16));
        term.process("first\r\none 中文 last\r\nthird".as_bytes());
        term.select_word(1, 5);
        let word = term.selection.unwrap();
        for (x, expected) in [(1, "one 中文"), (10, "中文 last"), (4, "中文")] {
            term.extend_span(word, Word, (1, x));
            assert_eq!(term.selected_text().as_deref(), Some(expected));
        }
        term.select_span(1, None);
        let line = term.selection.unwrap();
        term.extend_span(line, Line, (0, 3));
        assert_eq!(
            term.selected_text().as_deref(),
            Some("first\none 中文 last")
        );
        term.extend_span(line, Line, (2, 3));
        assert_eq!(
            term.selected_text().as_deref(),
            Some("one 中文 last\nthird")
        );
    }

    #[test]
    fn selection_scroll_clamps_speed_and_tracks_viewport_edges() {
        use super::super::{Selection, nonzero, parser};
        use gpui_kit::{point, px};
        let mut term = parser(100);
        term.resize(nonzero(3), nonzero(10));
        term.grid.rows = nonzero(3);
        term.grid.cols = nonzero(10);
        term.process(&b"line\r\n".repeat(60));
        term.selection = Some(Selection {
            column: false,
            anchor: (59, 3),
            head: (59, 3),
        });
        let top = super::unit(super::TOP);
        assert_eq!(term.drag_speed(top), 0);
        assert_eq!(term.drag_speed(top - px(1.)), 1);
        assert_eq!(term.drag_speed(top - px(100.)), 15);
        let initial = term.viewport();
        term.extend_selection(point(px(30.), top - px(100.)), true);
        assert_eq!(term.selection.unwrap().head, (initial - 15, 0));
        term.extend_selection(point(px(30.), top + px(200.)), true);
        assert_eq!(term.selection.unwrap().head, (initial + 2, 10));
    }

    #[test]
    fn motion_requires_a_reported_button_and_tracks_modifier_changes() {
        use gpui_kit::{MouseButton, MouseMoveEvent};
        let mut term = super::super::parser(10);
        term.flush_output();
        term.process(b"\x1b[?1006h\x1b[?1003h");
        let mut event = MouseMoveEvent {
            position: Default::default(),
            pressed_button: Some(MouseButton::Right),
            modifiers: Modifiers::none(),
        };
        assert!(term.motion_report(&event).is_none());
        event.pressed_button = None;
        assert_eq!(term.motion_report(&event).as_deref(), Some("\x1b[<35;1;1M"));
        assert!(term.motion_report(&event).is_none());
        event.modifiers.control = true;
        assert_eq!(term.motion_report(&event).as_deref(), Some("\x1b[<51;1;1M"));
        event.pressed_button = Some(MouseButton::Left);
        assert!(term.motion_report(&event).is_none());
        term.drag = Some(super::Drag::Report(0));
        assert_eq!(term.motion_report(&event).as_deref(), Some("\x1b[<48;1;1M"));
        term.process(b"\x1b[?9h");
        assert!(term.motion_report(&event).is_none());
        assert_eq!(
            term.report(0, event.position, event.modifiers, false),
            "\x1b[<0;1;1M"
        );
    }

    #[test]
    fn reports_use_physical_cells_and_skip_unaddressable_legacy_coordinates() {
        use gpui_kit::{point, px};
        let mut term = super::super::parser(10);
        term.flush_output();
        term.process("中".as_bytes());
        let right = term.bounds.get().origin
            + point(
                super::unit(super::LEFT) + px(term.grid.width * 1.25),
                super::unit(super::TOP),
            );
        assert_eq!(term.mouse_cell(right, false), (0, 0));
        assert_eq!(term.report_cell(right), (0, 1));
        let outside = point(px(1e6), px(1e6));
        assert_eq!(
            term.report_cell(outside),
            (term.grid.rows.get() - 1, term.grid.cols.get() - 1)
        );
        assert!(!report(Encoding::Default, 0, (222, 222), Modifiers::none(), false).is_empty());
        for cell in [(223, 0), (0, 223)] {
            for button in [0, 32, 64] {
                assert!(
                    report(Encoding::Default, button, cell, Modifiers::none(), false).is_empty()
                );
                assert!(!report(Encoding::Sgr, button, cell, Modifiers::none(), false).is_empty());
            }
        }
    }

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
