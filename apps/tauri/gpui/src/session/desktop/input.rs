use super::*;

#[derive(Copy, Clone)]
pub(super) struct Key(u16, bool, u32);
impl Key {
    pub(super) fn event(self, down: bool) -> DesktopInput {
        DesktopInput::Key {
            code: self.0,
            extended: self.1,
            keysym: self.2,
            down,
        }
    }
}
pub(super) fn key(name: &str, text: Option<&str>) -> Option<Key> {
    let (code, extended, symbol) = match name {
        "escape" => (1, false, 0xff1b),
        "backspace" => (14, false, 0xff08),
        "tab" => (15, false, 0xff09),
        "enter" => (28, false, 0xff0d),
        "space" => (57, false, 32),
        "delete" => (83, true, 0xffff),
        "insert" => (82, true, 0xff63),
        "home" => (71, true, 0xff50),
        "end" => (79, true, 0xff57),
        "pageup" => (73, true, 0xff55),
        "pagedown" => (81, true, 0xff56),
        "left" => (75, true, 0xff51),
        "up" => (72, true, 0xff52),
        "right" => (77, true, 0xff53),
        "down" => (80, true, 0xff54),
        "control" => (29, false, 0xffe3),
        "shift" => (42, false, 0xffe1),
        "alt" => (56, false, 0xffe9),
        "platform" => (91, true, 0xffeb),
        "printscreen" => (55, true, 0xff61),
        "capslock" => (58, false, 0xffe5),
        _ => {
            if let Some(n @ 1..=12) = name.strip_prefix('f').and_then(|s| s.parse::<u16>().ok()) {
                return Some(Key(
                    if n <= 10 { 58 + n } else { 76 + n },
                    false,
                    0xffbd + u32::from(n),
                ));
            }
            let mut chars = text.filter(|s| !s.is_empty()).unwrap_or(name).chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            let mut scan = 0;
            for (start, row) in [
                (2, "1234567890-="),
                (16, "qwertyuiop[]"),
                (30, "asdfghjkl;'"),
                (41, "`"),
                (43, "\\zxcvbnm,./"),
                (2, "!@#$%^&*()_+"),
                (26, "{}"),
                (39, ":\"~"),
                (43, "|"),
                (51, "<>?"),
            ] {
                if name.len() == 1
                    && let Some(i) = row.find(name)
                {
                    scan = start + i as u16;
                    break;
                }
            }

            let point = c as u32;
            (
                scan,
                false,
                if point > 255 {
                    0x01000000 | point
                } else {
                    point
                },
            )
        }
    };
    Some(Key(code, extended, symbol))
}

fn coords(
    bounds: Bounds<Pixels>,
    size: (u16, u16),
    position: Point<Pixels>,
    drag: bool,
) -> Option<(u16, u16)> {
    if size.0 == 0
        || size.1 == 0
        || bounds.size.width <= px(0.)
        || bounds.size.height <= px(0.)
        || (!drag && !bounds.contains(&position))
    {
        return None;
    }
    let d = position - bounds.origin;
    let axis = |v: Pixels, total: Pixels, n: u16| {
        ((f32::from(v) / f32::from(total) * n as f32).floor() as u16).min(n - 1)
    };
    Some((
        axis(d.x, bounds.size.width, size.0),
        axis(d.y, bounds.size.height, size.1),
    ))
}

impl Desktop {
    pub(super) fn release(&mut self) {
        self.keys.clear();
        self.pointer_release = None;
        self.pointer.2 = 0;
    }
    fn modifiers(&mut self, m: Modifiers, map: bool) {
        for (name, pressed) in [
            ("shift", m.shift),
            ("control", m.control || (m.platform && map)),
            ("alt", m.alt),
            ("platform", m.platform && !map),
        ] {
            if pressed != self.keys.contains_key(name) {
                self.press(name, None, pressed);
            }
        }
    }
    pub(super) fn press(&mut self, name: &str, text: Option<&str>, down: bool) {
        if !down {
            self.keys.remove(name);
            return;
        }
        let Some(k) = key(name, text) else { return };
        if self.keys.contains_key(name) {
            let _ = self.send(k.event(true));
        } else if let Some(surface) = &self.surface
            && let Ok(release) = surface.hold(k.event(true))
        {
            self.keys.insert(name.into(), release);
        }
    }
    fn pointer(&mut self, pos: Point<Pixels>, buttons: u8) {
        let Some((x, y)) = coords(self.bounds.get(), self.size, pos, self.pointer.2 != 0) else {
            return;
        };
        if self.pointer == (x, y, buttons) {
            return;
        }
        let Some(surface) = &self.surface else { return };
        let event = DesktopInput::Pointer { x, y, buttons };
        if self.pointer.2 == 0 && buttons != 0 {
            let Ok(release) = surface.hold(event) else {
                return;
            };
            self.pointer_release = Some(release);
        } else if self.pointer.2 != 0 && buttons == 0 {
            if let Some(mut release) = self.pointer_release.take() {
                release.pointer_position(x, y);
            }
        } else {
            if surface.send(event).is_err() {
                return;
            }
            if let Some(release) = &mut self.pointer_release {
                release.pointer_position(x, y);
            }
        }
        self.pointer = (x, y, buttons);
    }
}

impl Workspace {
    pub(crate) fn release_desktop_input(&mut self) {
        if let Some(d) = &mut self.sessions.desktop {
            d.release();
        }
    }
    pub(crate) fn desktop_captures(&self, w: &Window) -> bool {
        self.sessions.desktop.as_ref().is_some_and(|d| {
            self.sessions
                .desktop_settings
                .get(&d.id)
                .is_some_and(|o| o.capture && !o.read_only)
        }) && self.sessions.focus.is_focused(w)
    }
    fn desktop_key(&mut self, k: &Keystroke, down: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || !self.sessions.focus.is_focused(w) {
            return;
        }
        let Some(d) = self.sessions.desktop.as_mut() else {
            return;
        };
        let Some(o) = self.sessions.desktop_settings.get_mut(&d.id) else {
            return;
        };
        let m = k.modifiers;
        if o.read_only || (!o.capture && m.platform && matches!(k.key.as_str(), "q" | "w" | "m")) {
            return;
        }
        if (m.control && m.alt && m.shift && o.capture) || (k.key == "escape" && m.shift) {
            d.release();
            o.capture = false;
            self.focus.focus(w, cx);
            cx.notify();
        } else {
            d.modifiers(m, o.map_cmd);
            d.press(&k.key, k.key_char.as_deref(), down);
        }
        cx.stop_propagation();
    }
    pub(super) fn desktop_input(
        &self,
        mut viewport: Stateful<Div>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let Some(desktop) = &self.sessions.desktop else {
            return viewport;
        };
        if self.sessions.desktop_settings[&desktop.id].read_only {
            return viewport;
        }
        for (button, bit) in [
            (MouseButton::Left, 1u8),
            (MouseButton::Right, 2),
            (MouseButton::Middle, 4),
        ] {
            viewport = viewport
                .on_mouse_down(
                    button,
                    cx.listener(move |ws, e: &MouseDownEvent, w, cx| {
                        if let Some(d) = &mut ws.sessions.desktop
                            && d.bounds.get().contains(&e.position)
                        {
                            ws.sessions.focus.focus(w, cx);
                            d.pointer(e.position, d.pointer.2 | bit);
                            cx.stop_propagation();
                        }
                    }),
                )
                .on_mouse_up(
                    button,
                    cx.listener(move |ws, e: &MouseUpEvent, _, cx| {
                        if let Some(d) = &mut ws.sessions.desktop
                            && d.pointer.2 & bit != 0
                        {
                            d.pointer(e.position, d.pointer.2 & !bit);
                            cx.stop_propagation();
                        }
                    }),
                )
                .on_mouse_up_out(
                    button,
                    cx.listener(move |ws, e: &MouseUpEvent, _, _| {
                        if let Some(d) = &mut ws.sessions.desktop
                            && d.pointer.2 & bit != 0
                        {
                            d.pointer(e.position, d.pointer.2 & !bit);
                        }
                    }),
                );
        }
        viewport
            .on_mouse_move(cx.listener(|ws, e: &MouseMoveEvent, _, _| {
                if let Some(d) = &mut ws.sessions.desktop {
                    d.pointer(e.position, d.pointer.2);
                }
            }))
            .on_scroll(cx.listener(|ws, e: &ScrollEvent, _, cx| {
                if let Some(d) = &ws.sessions.desktop
                    && let Some((x, y)) = coords(d.bounds.get(), d.size, e.position, false)
                {
                    let delta = e.delta.pixel_delta(px(40.));
                    for (horizontal, amount) in [(false, delta.y), (true, delta.x)] {
                        let delta = (f32::from(amount) * 3.).round().clamp(-240., 240.) as i16;
                        if delta != 0 {
                            let _ = d.send(DesktopInput::Scroll {
                                x,
                                y,
                                delta,
                                horizontal,
                            });
                        }
                    }
                    cx.stop_propagation();
                }
            }))
            .on_key_down(
                cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                    ws.desktop_key(&e.keystroke, true, w, cx)
                }),
            )
            .on_key_up(
                cx.listener(|ws, e: &KeyUpEvent, w, cx| ws.desktop_key(&e.keystroke, false, w, cx)),
            )
            .on_modifiers_changed(cx.listener(|ws, e: &ModifiersChangedEvent, w, cx| {
                if !ws.sessions.focus.is_focused(w) {
                    return;
                }
                if let Some(d) = &mut ws.sessions.desktop
                    && let Some(o) = ws.sessions.desktop_settings.get_mut(&d.id)
                {
                    let m = e.modifiers;
                    if o.capture && m.control && m.alt && m.shift {
                        d.release();
                        o.capture = false;
                        ws.focus.focus(w, cx);
                        cx.notify();
                    } else if !o.read_only {
                        d.modifiers(m, o.map_cmd);
                    }
                }
            }))
    }
}
#[cfg(test)]
mod tests {
    use super::{coords, display, key};
    use gpui_kit::{Bounds, point, px, size};
    #[test]
    fn pointer_respects_letterbox_and_clips_drag() {
        let area = Bounds::new(point(px(20.), px(10.)), size(px(800.), px(600.)));
        let screen = (1600, 900);
        let b = display(area, screen, "fit", 1.);
        assert_eq!(
            coords(b, screen, point(px(420.), px(310.)), false),
            Some((800, 450))
        );
        assert_eq!(coords(b, screen, area.origin, false), None);
        assert_eq!(coords(b, screen, area.origin, true), Some((0, 0)));
        assert_eq!(
            coords(b, screen, area.bottom_right(), true),
            Some((1599, 899))
        );
    }
    #[test]
    fn desktop_key_codes_match_scan_and_vnc_tables() {
        assert_eq!(key("a", Some("A")).unwrap().0, 30);
        assert_eq!(key("left", None).unwrap().2, 0xff51);
        assert_eq!(key("f12", None).unwrap().0, 88);
        assert_eq!(key("中", None).unwrap().2, 0x01004e2d);
    }
}
