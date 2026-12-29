use gpui_kit::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::Value;
use std::io;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR,
    SendMessageW, WM_SETICON,
};

macro_rules! icons {
    ($($key:literal),+) => {
        [$(($key, include_bytes!(concat!("../../src-tauri/icons/app/shared/", $key, "-1024.png")) as &[u8])),+]
    };
}

const ICONS: [(&str, &[u8]); 9] = icons!(
    "glass-light",
    "glass-dark",
    "folder-straight",
    "folder-stack",
    "folder-parallel",
    "folder-pocket",
    "classic",
    "material",
    "clean"
);

struct Icon(HICON);

impl Icon {
    fn load(bytes: &'static [u8]) -> io::Result<Self> {
        // SAFETY: The full PNG buffer is embedded and valid for the duration of the call.
        // Keep both surfaces at master resolution so Windows handles monitor DPI changes.
        let icon = unsafe {
            CreateIconFromResourceEx(
                bytes.as_ptr(),
                bytes.len() as u32,
                1,
                0x0003_0000,
                1024,
                1024,
                LR_DEFAULTCOLOR,
            )
        };
        if icon.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(icon))
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: The icon was created without LR_SHARED and has exactly one owner.
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

#[derive(Default)]
struct WindowIcons {
    requested: Option<usize>,
    handles: Option<[Icon; 2]>,
}

pub fn sync(value: &Value, w: &mut Window, cx: &mut App) {
    let index = ICONS
        .iter()
        .position(|(key, _)| value.as_str() == Some(*key))
        .unwrap_or_default();
    let state = w.use_state(cx, |_, _| WindowIcons::default());
    if state.read(cx).requested == Some(index) {
        return;
    }
    let Ok(window) = HasWindowHandle::window_handle(w) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = window.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as *mut _;
    let (name, bytes) = ICONS[index];
    state.update(cx, |icons, _| {
        icons.requested = Some(index);
        let pair = Icon::load(bytes).and_then(|small| Ok([small, Icon::load(bytes)?]));
        let pair = match pair {
            Ok(pair) => pair,
            Err(error) => {
                eprintln!("FileTerm: failed to load window icon {name}: {error}");
                return;
            }
        };
        for (kind, icon) in [ICON_SMALL, ICON_BIG].into_iter().zip(&pair) {
            // SAFETY: This is the current GPUI window's live HWND on the UI thread.
            // WM_SETICON only borrows handles. Replace both before dropping the old pair.
            unsafe {
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon.0 as isize);
                #[cfg(test)]
                assert_eq!(
                    SendMessageW(
                        hwnd,
                        windows_sys::Win32::UI::WindowsAndMessaging::WM_GETICON,
                        kind as usize,
                        0
                    ),
                    icon.0 as isize
                );
            }
        }
        icons.handles = Some(pair);
    });
}

#[test]
fn windows_loads_all_master_icons() {
    for (name, bytes) in ICONS {
        assert_eq!(&bytes[16..24], &[0, 0, 4, 0, 0, 0, 4, 0], "{name}");
        let _icon = Icon::load(bytes).unwrap();
    }
}
