use gpui_kit::{AnyWindowHandle, App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, IsZoomed, SW_RESTORE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        SetWindowPos, ShowWindow,
    },
};

pub(crate) struct Anchor {
    main: RECT,
    work: RECT,
}

fn hwnd(w: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(w).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

pub(crate) fn anchor(main: AnyWindowHandle, parent: &Window, cx: &mut App) -> Option<Anchor> {
    if main == parent.window_handle() {
        Anchor::read(parent)
    } else {
        main.update(cx, |_, w, _| Anchor::read(w)).ok().flatten()
    }
}

// Match the renderer's physical coordinates even across mixed-DPI monitors.
fn centered(start: i32, end: i32, width: i32, low: i32, high: i32) -> i32 {
    (start + (end - start - width) / 2).clamp(low, (high - width).max(low))
}

impl Anchor {
    fn read(w: &Window) -> Option<Self> {
        let handle = hwnd(w)?;
        let mut main = RECT::default();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: The window is live on the UI thread and both output buffers are local.
        unsafe {
            if IsIconic(handle) != 0
                || GetWindowRect(handle, &mut main) == 0
                || GetMonitorInfoW(
                    MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) == 0
            {
                return None;
            }
        }
        Some(Self {
            main,
            work: monitor.rcWork,
        })
    }

    pub(crate) fn keep_visible(w: &Window) {
        if let Some(anchor) = Self::read(w) {
            let Self { main, work } = &anchor;
            if main.left < work.left
                || main.top < work.top
                || main.right > work.right
                || main.bottom > work.bottom
            {
                // Centering against the window itself only clamps the overflowing axes.
                anchor.restore(w);
            }
        }
    }

    pub(crate) fn restore(self, w: &Window) {
        let Some(handle) = hwnd(w) else { return };
        if w.is_fullscreen() {
            return;
        }
        let Self { main, work } = self;
        let mut child = RECT::default();
        // SAFETY: Only the current GPUI window is moved, synchronously on its UI thread.
        unsafe {
            if IsIconic(handle) != 0 {
                ShowWindow(handle, SW_RESTORE);
            }
            if IsZoomed(handle) != 0 || GetWindowRect(handle, &mut child) == 0 {
                return;
            }
            let x = centered(
                main.left,
                main.right,
                child.right - child.left,
                work.left,
                work.right,
            );
            let y = centered(
                main.top,
                main.bottom,
                child.bottom - child.top,
                work.top,
                work.bottom,
            );
            if SetWindowPos(
                handle,
                std::ptr::null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
            {
                eprintln!(
                    "Could not center child window: {}",
                    std::io::Error::last_os_error()
                );
            }
        }
    }
}

#[test]
fn centers_without_resizing_on_negative_and_small_work_areas() {
    assert_eq!(centered(-1500, -300, 861, -1920, 0), -1331);
    assert_eq!(centered(-400, 400, 860, -1920, 0), -860);
    assert_eq!(centered(0, 900, 1040, 40, 940), 40);
}
