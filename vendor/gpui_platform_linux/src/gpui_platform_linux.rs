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
