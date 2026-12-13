use std::{cell::RefCell, collections::HashMap, time::Instant};

use tokio::sync::{mpsc, oneshot};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CallNextHookEx, GetForegroundWindow, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION,
        HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_UP, WH_KEYBOARD_LL,
    },
};

use crate::sessions::desktop::{DesktopHandle, DesktopInput};

// The hook and its state are owned by the Tauri window thread.
thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

struct Capture {
    hook: HHOOK,
    window: HWND,
    session: DesktopHandle,
    map_win_to_ctrl: bool,
    pressed: HashMap<u32, (u16, bool, mpsc::OwnedPermit<DesktopInput>)>,
    last_right_alt: Option<Instant>,
    released: Option<oneshot::Sender<bool>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe { UnhookWindowsHookEx(self.hook) };
        for (_, (code, extended, permit)) in self.pressed.drain() {
            permit.send(key(code, extended, false));
        }
    }
}

pub(crate) fn release() {
    CAPTURE.with(|capture| capture.borrow_mut().take());
}

pub(crate) fn start(
    window: HWND,
    session: DesktopHandle,
    map_win_to_ctrl: bool,
    released: oneshot::Sender<bool>,
) -> Result<(), std::io::Error> {
    release();
    if unsafe { GetForegroundWindow() } != window || session.input.is_closed() {
        return Ok(());
    }
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) };
    if hook.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    CAPTURE.with(|capture| {
        *capture.borrow_mut() = Some(Capture {
            hook,
            window,
            session,
            map_win_to_ctrl,
            pressed: HashMap::new(),
            last_right_alt: None,
            released: Some(released),
        });
    });
    Ok(())
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let event = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let swallowed = CAPTURE.with(|capture| {
            let mut slot = capture.borrow_mut();
            let Some(capture) = slot.as_mut() else {
                return false;
            };
            if unsafe { GetForegroundWindow() } != capture.window
                || capture.session.input.is_closed()
                || capture
                    .session
                    .closed
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                slot.take();
                return false;
            }
            // A key pressed before capture still needs to reach the local app on release.
            if event.flags & LLKHF_UP != 0 && !capture.pressed.contains_key(&event.vkCode) {
                return false;
            }
            if let Some(leave_fullscreen) = capture.handle(event) {
                if let Some(released) = capture.released.take() {
                    let _ = released.send(leave_fullscreen);
                }
                slot.take();
            }
            true
        });
        if swallowed {
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

impl Capture {
    // Some(true) also exits the expanded view, matching Shift+Escape in the renderer.
    fn handle(&mut self, event: &KBDLLHOOKSTRUCT) -> Option<bool> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
            VK_RWIN,
        };

        let vk = event.vkCode;
        if event.flags & LLKHF_UP != 0 {
            if let Some((code, extended, permit)) = self.pressed.remove(&vk) {
                permit.send(key(code, extended, false));
            }
            return None;
        }
        let held = |vk| vk == event.vkCode || self.pressed.contains_key(&vk);
        let shift = held(VK_LSHIFT.0.into()) || held(VK_RSHIFT.0.into());
        let ctrl = held(VK_LCONTROL.0.into()) || held(VK_RCONTROL.0.into());
        let alt = held(VK_LMENU.0.into()) || held(VK_RMENU.0.into());
        if shift && vk == u32::from(VK_ESCAPE.0) {
            return Some(true);
        }
        if ctrl && alt && shift {
            return Some(false);
        }
        if let Some(&(code, extended, _)) = self.pressed.get(&vk) {
            let _ = self.session.input.try_send(key(code, extended, true));
            return None;
        }
        if vk == u32::from(VK_RMENU.0)
            && self
                .last_right_alt
                .replace(Instant::now())
                .is_some_and(|last| last.elapsed().as_millis() <= 400)
        {
            return Some(false);
        }
        let mut code = event.scanCode as u16;
        let mut extended = event.flags & LLKHF_EXTENDED != 0;
        if self.map_win_to_ctrl && (vk == u32::from(VK_LWIN.0) || vk == u32::from(VK_RWIN.0)) {
            code = 0x1d;
            extended = vk == u32::from(VK_RWIN.0);
        }
        if code != 0 && code <= 0xff {
            // Reserve a key-up slot before forwarding key-down so overload cannot stick modifiers.
            if let Ok(permit) = self.session.input.clone().try_reserve_owned() {
                if self
                    .session
                    .input
                    .try_send(key(code, extended, true))
                    .is_ok()
                {
                    self.pressed.insert(vk, (code, extended, permit));
                }
            }
        }
        None
    }
}

fn key(code: u16, extended: bool, down: bool) -> DesktopInput {
    DesktopInput::Key {
        code,
        extended,
        keysym: 0,
        down,
    }
}
