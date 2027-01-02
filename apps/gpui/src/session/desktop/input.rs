use super::*;
use crate::shortcuts::physical_key;

// DesktopInput and VNC use left, middle, right in ascending bit order.
const POINTER_BUTTONS: [(MouseButton, u8); 3] = [
    (MouseButton::Left, 1),
    (MouseButton::Middle, 2),
    (MouseButton::Right, 4),
];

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
        "menu" => (93, true, 0xff67),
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
            let name = physical_key(name);
            let mut scan = 0;
            for (start, row) in [
                (2, "1234567890-="),
                (16, "qwertyuiop[]"),
                (30, "asdfghjkl;'"),
                (41, "`"),
                (43, "\\zxcvbnm,./"),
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

#[cfg(any(target_os = "linux", target_os = "macos", test))]
const PAD_DIGITS: [u16; 10] = [82, 79, 80, 81, 75, 76, 77, 71, 72, 73];

#[cfg(target_os = "macos")]
fn current_mac_pad_scan(down: bool) -> Option<u16> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventType};
    let event = NSApplication::sharedApplication(MainThreadMarker::new()?).currentEvent()?;
    let expected = if down {
        NSEventType::KeyDown
    } else {
        NSEventType::KeyUp
    };
    (event.r#type() == expected).then(|| mac_pad_scan(event.keyCode()))
}

#[cfg(any(target_os = "macos", test))]
fn mac_pad_scan(code: u16) -> u16 {
    match code {
        0x41 => 83,
        0x43 => 55,
        0x45 => 78,
        0x4b => 0x135,
        0x4c => 0x11c,
        0x4e => 74,
        0x52..=0x59 => PAD_DIGITS[usize::from(code - 0x52)],
        // 0x5a is F20, between keypad 7 and 8.
        0x5b..=0x5c => PAD_DIGITS[usize::from(code - 0x53)],
        _ => 0,
    }
}

#[cfg(any(target_os = "linux", test))]
fn xkb_pad_scan(name: [u8; 4]) -> u16 {
    match &name {
        b"KPMU" => 55,
        b"KPDV" => 0x135,
        b"KPEN" => 0x11c,
        b"KPSU" => 74,
        b"KPAD" => 78,
        b"KPDL" => 83,
        [b'K', b'P', digit @ b'0'..=b'9', 0] => PAD_DIGITS[usize::from(*digit - b'0')],
        _ => 0,
    }
}

// Num Lock changes the logical key, but the same physical key must be released.
#[cfg(any(windows, target_os = "linux", target_os = "macos", test))]
fn keypad(scan: u16, name: &str, text: Option<&str>) -> Option<(&'static str, Key)> {
    let id = match scan {
        55 => "pad-multiply",
        0x11c => "pad-enter",
        0x135 => "pad-divide",
        71..=83 => [
            "pad-7",
            "pad-8",
            "pad-9",
            "pad-minus",
            "pad-4",
            "pad-5",
            "pad-6",
            "pad-plus",
            "pad-1",
            "pad-2",
            "pad-3",
            "pad-0",
            "pad-decimal",
        ][usize::from(scan - 71)],
        _ => return None,
    };
    let symbol = key(name, text).map_or(0, |key| key.2);
    Some((id, Key(scan & 0xff, scan > 0xff, symbol)))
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

impl Monitor {
    fn coords(
        self,
        bounds: Bounds<Pixels>,
        size: (u16, u16),
        position: Point<Pixels>,
        drag: bool,
    ) -> Option<(u16, u16)> {
        let (offset, region) = self.region(size);
        coords(bounds, region, position, drag).map(|(x, y)| (x + offset, y))
    }
}

impl Desktop {
    pub(super) fn release(&mut self) {
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.right_alt = Default::default();
        }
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
    pub(super) fn press(&mut self, name: &str, text: Option<&str>, down: bool) -> bool {
        self.press_mapped(physical_key(name), key(name, text), down)
    }
    fn press_mapped(&mut self, name: &str, mapped: Option<Key>, down: bool) -> bool {
        if !down {
            return self.keys.remove(name).is_some();
        }
        let Some(k) = mapped else {
            return false;
        };
        if self.keys.contains_key(name) {
            let _ = self.send(k.event(true));
        } else if let Some(surface) = &self.surface
            && let Ok(release) = surface.hold(k.event(true))
        {
            self.keys.insert(name.into(), release);
        }
        true
    }
    fn pointer(&mut self, pos: Point<Pixels>, buttons: u8) {
        let releasing = self.pointer.2 & !buttons != 0;
        let position = self
            .monitor
            .coords(self.bounds.get(), self.size, pos, self.pointer.2 != 0);
        let Some((x, y)) =
            position.or_else(|| releasing.then_some((self.pointer.0, self.pointer.1)))
        else {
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
                // Use the reserved release slot if a partial button-up cannot be queued.
                if releasing {
                    self.pointer_release = None;
                    self.pointer.2 = 0;
                }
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
                .is_some_and(|o| o.capture && !o.read_only && !o.connection_busy && d.size.0 > 0)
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
        let mut m = k.modifiers;
        if cfg!(windows) && physical_key(&k.key) != k.key {
            m.shift = w.modifiers().shift;
        }
        if o.connection_busy
            || d.size.0 == 0
            || o.read_only
            || (!o.capture && m.platform && matches!(k.key.as_str(), "q" | "w" | "m"))
        {
            return;
        }
        if down && ((m.control && m.alt && m.shift && o.capture) || (k.key == "escape" && m.shift))
        {
            d.release();
            o.capture = false;
            self.focus.focus(w, cx);
            cx.notify();
        } else {
            d.modifiers(m, o.map_cmd);
            #[cfg(windows)]
            let scan = gpui_platform_windows::current_scan_code();
            #[cfg(target_os = "linux")]
            let scan = xkb_pad_scan(gpui_platform_linux::current_key_name());
            #[cfg(target_os = "macos")]
            let scan = current_mac_pad_scan(down).unwrap_or_default();
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            let pad = keypad(scan, &k.key, k.key_char.as_deref());
            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            let pad = None;
            let handled = match pad {
                Some((id, mapped)) => d.press_mapped(id, Some(mapped), down),
                None => d.press(&k.key, k.key_char.as_deref(), down),
            };
            if !handled {
                return;
            }
        }
        w.prevent_default();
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
        for (button, bit) in POINTER_BUTTONS {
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
                    && let Some((x, y)) =
                        d.monitor.coords(d.bounds.get(), d.size, e.position, false)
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
                if ws.store.locked || !ws.sessions.focus.is_focused(w) {
                    return;
                }
                if let Some(d) = &mut ws.sessions.desktop
                    && let Some(o) = ws.sessions.desktop_settings.get_mut(&d.id)
                {
                    let m = e.modifiers;
                    #[cfg(any(windows, target_os = "macos"))]
                    let double_tap = o.capture
                        && d.right_alt
                            .update(right_alt_down(), std::time::Instant::now());
                    #[cfg(not(any(windows, target_os = "macos")))]
                    let double_tap = false;
                    if o.capture && ((m.control && m.alt && m.shift) || double_tap) {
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
#[cfg(windows)]
fn right_alt_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_RMENU};
    unsafe { GetKeyState(i32::from(VK_RMENU)) < 0 }
}

#[cfg(target_os = "macos")]
fn right_alt_down() -> bool {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID};
    const RIGHT_OPTION: u16 = 0x3D;
    CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, RIGHT_OPTION)
}

#[cfg(any(windows, target_os = "macos", test))]
#[derive(Default)]
pub(super) struct RightAlt {
    down: bool,
    last: Option<std::time::Instant>,
}

#[cfg(any(windows, target_os = "macos", test))]
impl RightAlt {
    fn update(&mut self, down: bool, now: std::time::Instant) -> bool {
        if std::mem::replace(&mut self.down, down) || !down {
            return false;
        }
        if self
            .last
            .is_some_and(|last| now.duration_since(last) <= Duration::from_millis(400))
        {
            self.last = None;
            return true;
        }
        self.last = Some(now);
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn right_alt_requires_distinct_presses_within_400ms() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut alt = super::RightAlt::default();
        for (ms, down, release) in [
            (0, true, false),
            (3, true, false),
            (10, false, false),
            (401, true, false),
            (450, false, false),
            (801, true, true),
        ] {
            assert_eq!(alt.update(down, start + Duration::from_millis(ms)), release);
        }
    }
    use super::{Key, POINTER_BUTTONS, coords, display, key, physical_key};
    #[test]
    fn remote_buttons_and_shifted_keys_keep_protocol_identity() {
        use gpui_kit::MouseButton;
        for (button, bit) in POINTER_BUTTONS {
            assert_eq!(
                bit,
                match button {
                    MouseButton::Left => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Right => 4,
                    _ => unreachable!(),
                }
            );
        }
        for (shifted, plain, code) in [
            ("+", "=", 13),
            ("!", "1", 2),
            ("?", "/", 53),
            ("~", "`", 41),
            ("|", "\\", 43),
        ] {
            assert_eq!(physical_key(shifted), physical_key(plain));
            let k = key(shifted, None).unwrap();
            assert_eq!(k.0, code);
            assert_eq!(k.2, u32::from(shifted.as_bytes()[0]));
        }
    }
    use gpui_kit::{Bounds, point, px, size};
    #[test]
    fn monitor_input_clips_drag_to_selected_half() {
        use super::Monitor;
        let area = Bounds::new(point(px(20.), px(10.)), size(px(800.), px(600.)));
        for (mode, left, right) in [
            (Monitor::All, 0, 1600),
            (Monitor::First, 0, 799),
            (Monitor::Second, 800, 1600),
        ] {
            let remote = (1601, 600);
            let b = display(area, mode.region(remote).1, "fit", 1.);
            assert_eq!(
                mode.coords(b, remote, point(px(0.), px(0.)), true),
                Some((left, 0))
            );
            assert_eq!(
                mode.coords(b, remote, area.bottom_right(), true),
                Some((right, 599))
            );
            assert_eq!(mode.coords(b, remote, point(px(0.), px(0.)), false), None);
        }
        assert_eq!(Monitor::Second.region((1, 600)), (0, (1, 600)));
    }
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
    fn keypad_preserves_scan_position_and_logical_symbol() {
        use super::{keypad, mac_pad_scan, xkb_pad_scan};
        assert_eq!(mac_pad_scan(0x4c), 0x11c);
        assert_eq!(mac_pad_scan(0x5a), 0);
        for (digit, code) in (0x52..=0x59).chain(0x5b..=0x5c).enumerate() {
            assert_eq!(
                mac_pad_scan(code),
                xkb_pad_scan([b'K', b'P', b'0' + digit as u8, 0])
            );
        }
        assert_eq!(xkb_pad_scan(*b"KP1\0"), 79);
        assert_eq!(xkb_pad_scan(*b"KPEN"), 0x11c);
        assert_eq!(xkb_pad_scan(*b"AE01"), 0);
        assert_eq!(
            keypad(xkb_pad_scan(*b"KP5\0"), "begin", None).unwrap().0,
            "pad-5"
        );
        let (id, Key(code, extended, symbol)) = keypad(79, "1", Some("1")).unwrap();
        assert_eq!((code, extended, symbol), (79, false, 49));
        assert_eq!(keypad(79, "end", None).unwrap().0, id);
        assert!(keypad(0x14f, "end", None).is_none());
        assert!(keypad(2, "1", None).is_none());
        assert!(matches!(
            keypad(0x11c, "enter", None),
            Some((_, Key(28, true, 0xff0d)))
        ));
        assert!(matches!(
            keypad(0x135, "/", None),
            Some((_, Key(53, true, 47)))
        ));
    }
    #[test]
    fn desktop_key_codes_match_scan_and_vnc_tables() {
        assert_eq!(key("a", Some("A")).unwrap().0, 30);
        assert_eq!(key("left", None).unwrap().2, 0xff51);
        assert_eq!(key("f12", None).unwrap().0, 88);
        assert!(matches!(key("menu", None), Some(Key(93, true, 0xff67))));
        assert_eq!(key("中", None).unwrap().2, 0x01004e2d);
    }
}
