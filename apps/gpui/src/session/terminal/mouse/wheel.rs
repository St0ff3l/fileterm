use super::{Mode, Terminal, Workspace};
use gpui_kit::{Context, ScrollDelta, ScrollEvent, px};

impl Terminal {
    // xterm sends at most one report per wheel event, even for multi-line notches.
    fn remote_wheel(&mut self, event: &ScrollEvent) -> Option<String> {
        if event.modifiers.shift {
            return None;
        }
        let up = match event.delta {
            ScrollDelta::Lines(d) if d.y.is_finite() && d.y != 0. => d.y > 0.,
            ScrollDelta::Pixels(d) => {
                let pixels = f32::from(d.y);
                if !pixels.is_finite() || pixels == 0. {
                    return None;
                }
                let sensitivity = if pixels.abs() < 50. { 0.3 } else { 1. };
                let speed = if event.modifiers.alt { 5. } else { 1. };
                self.remote_scroll += pixels * sensitivity * speed / self.grid.height;
                if self.remote_scroll.abs() < 1. {
                    return None;
                }
                self.remote_scroll = self.remote_scroll.fract();
                pixels > 0.
            }
            _ => return None,
        };
        if !matches!(
            self.screen().mouse_protocol_mode(),
            Mode::None | Mode::Press
        ) {
            self.last_mouse = None;
            let data = self.report(
                if up { 64 } else { 65 },
                event.position,
                event.modifiers,
                false,
            );
            return (!data.is_empty()).then_some(data);
        }
        let prefix = if self.screen().application_cursor() {
            "\x1bO"
        } else {
            "\x1b["
        };
        Some(format!("{prefix}{}", if up { "A" } else { "B" }))
    }
}

impl Workspace {
    pub(in crate::session::terminal) fn terminal_wheel(
        &mut self,
        id: &str,
        e: &ScrollEvent,
        cx: &mut Context<Self>,
    ) {
        if !self.terminal_allowed() || !self.sessions.visible_pane(id) {
            return;
        }
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        let zoom = e.modifiers.control || (cfg!(target_os = "macos") && e.modifiers.platform);
        if zoom {
            let delta = f32::from(e.delta.pixel_delta(px(4.)).y);
            if !delta.is_finite() {
                return;
            }
            term.zoom_delta += delta.clamp(-12., 12.);
            if term.zoom_delta.abs() >= 12. {
                let direction = term.zoom_delta.signum();
                term.zoom_delta -= direction * 12.;
                self.zoom_pane(id, direction as i32, cx);
            }
            return;
        }
        let screen = term.screen();
        if screen.alternate_screen()
            || screen.scrollback_capacity() == 0
            || !matches!(screen.mouse_protocol_mode(), Mode::None | Mode::Press)
        {
            if let Some(data) = term.remote_wheel(e) {
                self.write_to_pane(id, data, false, false, cx);
            }
            cx.stop_propagation();
            return;
        }
        let step = term.grid.height;
        let delta = f32::from(e.delta.pixel_delta(px(step)).y) / step;
        if !delta.is_finite() {
            return;
        }
        term.wheel += delta;
        let rows = term.wheel.trunc().clamp(-100., 100.) as isize;
        if rows != 0 {
            term.wheel = term.wheel.fract();
            term.scroll(rows);
            cx.notify();
        }
        cx.stop_propagation();
    }
}

#[test]
fn trackpad_accumulates_separately_and_notches_emit_once() {
    use gpui_kit::point;
    let mut term = super::super::parser(10);
    term.flush_output();
    term.process(b"\x1b[?1049h");
    term.wheel = 0.9;
    let mut e = ScrollEvent {
        delta: ScrollDelta::Pixels(point(px(0.), px(term.grid.height))),
        ..Default::default()
    };
    for _ in 0..3 {
        assert!(term.remote_wheel(&e).is_none());
    }
    assert_eq!(term.remote_wheel(&e).as_deref(), Some("\x1b[A"));
    assert_eq!(term.wheel, 0.9);
    e.delta = ScrollDelta::Lines(point(0., -3.));
    term.process(b"\x1b[?1h");
    assert_eq!(term.remote_wheel(&e).as_deref(), Some("\x1bOB"));
    term.process(b"\x1b[?1000h\x1b[?1006h");
    assert_eq!(term.remote_wheel(&e).as_deref(), Some("\x1b[<65;1;1M"));
    e.modifiers.shift = true;
    assert!(term.remote_wheel(&e).is_none());
}
