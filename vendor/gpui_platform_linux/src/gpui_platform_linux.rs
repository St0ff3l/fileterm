#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;

pub use linux::{current_platform, linux_platform};

// FileTerm needs physical positions that GPUI normalizes to the same logical key.
thread_local! {
    static KEY_NAME: std::cell::Cell<[u8; 4]> = const { std::cell::Cell::new([0; 4]) };
}

/// Zero-padded XKB physical name during synchronous keyboard delivery.
pub fn current_key_name() -> [u8; 4] {
    KEY_NAME.get()
}

#[cfg(any(feature = "wayland", feature = "x11"))]
fn physical_name(state: &xkbcommon::xkb::State, code: xkbcommon::xkb::Keycode) -> [u8; 4] {
    let mut bytes = [0; 4];
    if let Some(name) = state.get_keymap().key_get_name(code)
        && name.len() <= bytes.len()
    {
        bytes[..name.len()].copy_from_slice(name.as_bytes());
    }
    bytes
}

#[cfg(any(feature = "wayland", feature = "x11"))]
fn with_key_name(name: [u8; 4], dispatch: impl FnOnce()) {
    let previous = KEY_NAME.replace(name);
    dispatch();
    KEY_NAME.set(previous);
}

// PlatformDisplay omits wl_output.scale. Collect it only during the caller's
// synchronous enumeration so hot-plugged outputs never reuse cached scales.
thread_local! {
    static OUTPUT_SCALES: std::cell::Cell<Option<Vec<i32>>> = const { std::cell::Cell::new(None) };
}

pub fn displays_with_scales(
    cx: &gpui::App,
    fallback: f32,
) -> Vec<(std::rc::Rc<dyn gpui::PlatformDisplay>, f32)> {
    let previous = OUTPUT_SCALES.replace(Some(Vec::new()));
    let displays = cx.displays();
    let scales = OUTPUT_SCALES.replace(previous).unwrap_or_default();
    let mut scales = scales.into_iter();
    displays
        .into_iter()
        .map(|display| {
            let scale = scales
                .next()
                .filter(|s| *s > 0)
                .map_or(fallback, |s| s as f32);
            (display, scale)
        })
        .collect()
}
