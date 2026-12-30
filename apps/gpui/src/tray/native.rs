use super::{labels, listen};
use crate::Workspace;
#[cfg(windows)]
use crate::window_icon::ICONS;
use gpui_kit::{AnyWindowHandle, App, Entity, Global, Window};
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsIconic, IsWindowVisible, SW_HIDE, SW_RESTORE, SW_SHOW, ShowWindow,
};

pub struct Tray {
    icon: TrayIcon,
    zh: bool,
    #[cfg(target_os = "macos")]
    visible: bool,
    #[cfg(windows)]
    key: Option<String>,
    #[cfg(windows)]
    hidden: Vec<AnyWindowHandle>,
}
impl Global for Tray {}

#[cfg(windows)]
fn hwnd(w: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    match HasWindowHandle::window_handle(w).ok()?.as_raw() {
        RawWindowHandle::Win32(native) => Some(native.hwnd.get() as _),
        _ => None,
    }
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Debug)]
enum MainState {
    Hidden,
    Minimized,
    Background,
    Focused,
}

#[cfg(windows)]
impl MainState {
    fn read(w: &Window) -> Option<Self> {
        let hwnd = hwnd(w)?;
        // SAFETY: GPUI owns the live main window on this thread.
        Some(unsafe {
            if IsWindowVisible(hwnd) == 0 {
                Self::Hidden
            } else if IsIconic(hwnd) != 0 {
                Self::Minimized
            } else if GetForegroundWindow() == hwnd {
                Self::Focused
            } else {
                Self::Background
            }
        })
    }

    fn restore_before_close(self, quit: bool) -> bool {
        quit || matches!(self, Self::Hidden | Self::Minimized)
    }

    fn hide_on_click(self, action: &str) -> bool {
        action == "toggle" && self == Self::Focused
    }
}

#[cfg(windows)]
pub fn prepare_close(w: &Window, quit: bool, cx: &mut App) {
    if MainState::read(w).is_some_and(|state| state.restore_before_close(quit)) {
        restore(w, cx);
    }
}

#[cfg(windows)]
pub fn reveal_child(w: &Window, cx: &mut App) {
    if cx.has_global::<Tray>() {
        let hidden = &mut cx.global_mut::<Tray>().hidden;
        if let Some(index) = hidden.iter().position(|h| *h == w.window_handle()) {
            hidden.swap_remove(index);
            visibility(w, true);
        }
    }
}

#[cfg(windows)]
pub fn restore(w: &Window, cx: &mut App) {
    visibility(w, true);
    if cx.has_global::<Tray>() {
        for child in std::mem::take(&mut cx.global_mut::<Tray>().hidden) {
            let _ = child.update(cx, |_, w, _| visibility(w, true));
        }
    }
    w.activate_window();
}

#[cfg(windows)]
fn visibility(w: &Window, show: bool) -> bool {
    let Some(hwnd) = hwnd(w) else {
        return false;
    };
    // SAFETY: GPUI owns this live HWND and all calls run on its UI thread.
    unsafe {
        if !show && IsWindowVisible(hwnd) == 0 {
            return false;
        }
        ShowWindow(
            hwnd,
            if !show {
                SW_HIDE
            } else if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
    }
    true
}

#[cfg(windows)]
pub fn hide(w: &Window, cx: &mut App) {
    let main = w.window_handle();
    let mut hidden = std::mem::take(&mut cx.global_mut::<Tray>().hidden);
    for child in cx.windows() {
        if child != main
            && child
                .update(cx, |_, w, _| visibility(w, false))
                .unwrap_or(false)
            && !hidden.contains(&child)
        {
            hidden.push(child);
        }
    }
    cx.global_mut::<Tray>().hidden = hidden;
    visibility(w, false);
}

#[cfg(windows)]
fn load_icon(key: Option<&str>) -> Result<Icon, Box<dyn std::error::Error>> {
    let bytes = ICONS
        .iter()
        .find(|(name, _)| Some(*name) == key)
        .unwrap_or(&ICONS[0])
        .1;
    let rgba = image::load_from_memory(bytes)?
        .thumbnail(64, 64)
        .into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(Icon::from_rgba(rgba.into_raw(), width, height)?)
}

#[cfg(any(test, target_os = "macos"))]
fn menu_bar_visible(prefs: &serde_json::Value) -> bool {
    prefs["showMacosMenuBarIcon"].as_bool().unwrap_or(true)
}

#[cfg(any(test, target_os = "macos"))]
fn template_icon() -> Result<Icon, Box<dyn std::error::Error>> {
    let image = image::load_from_memory(include_bytes!(
        "../../../tauri/src-tauri/icons/tray/macos/template@2x.png"
    ))?
    .into_rgba8();
    let (width, height) = image.dimensions();
    Ok(Icon::from_rgba(image.into_raw(), width, height)?)
}

#[cfg(target_os = "macos")]
struct MainWindow(AnyWindowHandle);
#[cfg(target_os = "macos")]
impl Global for MainWindow {}

#[cfg(target_os = "macos")]
pub fn reopen(cx: &mut App) {
    if let Some(main) = cx.try_global::<MainWindow>().map(|m| m.0) {
        let _ = main.update(cx, |_, w, cx| restore(w, cx));
    }
}

#[cfg(target_os = "macos")]
pub fn restore(w: &Window, cx: &mut App) {
    cx.activate(true);
    w.activate_window();
}

fn menu(zh: bool) -> Result<Menu, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    for (id, label) in labels(zh) {
        if matches!(id, "connections" | "quit") {
            menu.append(&PredefinedMenuItem::separator())?;
        }
        menu.append(&MenuItem::with_id(id, label, true, None))?;
    }
    Ok(menu)
}

pub fn sync(zh: bool, prefs: &serde_json::Value, cx: &mut App) {
    let Some(tray) = cx.try_global::<Tray>() else {
        return;
    };
    #[cfg(windows)]
    let key = prefs["appIcon"].as_str();
    #[cfg(windows)]
    let unchanged = tray.key.as_deref() == key;
    #[cfg(target_os = "macos")]
    let unchanged = tray.visible == menu_bar_visible(prefs);
    if tray.zh == zh && unchanged {
        return;
    }
    let tray = cx.global_mut::<Tray>();
    if tray.zh != zh {
        tray.zh = zh;
        match menu(zh) {
            Ok(menu) => tray.icon.set_menu(Some(Box::new(menu))),
            Err(e) => eprintln!("FileTerm tray menu: {e}"),
        }
    }
    #[cfg(target_os = "macos")]
    if !unchanged {
        let visible = menu_bar_visible(prefs);
        match tray.icon.set_visible(visible) {
            Ok(()) => tray.visible = visible,
            Err(e) => eprintln!("FileTerm menu bar: {e}"),
        }
    }
    #[cfg(windows)]
    if !unchanged {
        tray.key = key.map(str::to_owned);
        if let Err(e) = load_icon(key).and_then(|icon| Ok(tray.icon.set_icon(Some(icon))?)) {
            eprintln!("FileTerm tray icon: {e}");
        }
    }
}

fn build(zh: bool, prefs: &serde_json::Value) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let builder = TrayIconBuilder::new().with_tooltip("FileTerm");
    #[cfg(windows)]
    let builder = builder.with_icon(load_icon(prefs["appIcon"].as_str())?);
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(template_icon()?);
    let icon = builder
        .with_menu(Box::new(menu(zh)?))
        .with_menu_on_left_click(false)
        .build()?;
    #[cfg(target_os = "macos")]
    if !menu_bar_visible(prefs) {
        icon.set_visible(false)?;
    }
    Ok(icon)
}

pub fn install(view: &Entity<Workspace>, cx: &mut App) {
    #[cfg(target_os = "macos")]
    let main = view.read(cx).main_window;
    #[cfg(target_os = "macos")]
    {
        cx.set_global(MainWindow(main));
    }
    let ws = view.read(cx);
    let icon = match build(ws.zh, &ws.store.preferences) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("FileTerm tray: {e}");
            return;
        }
    };
    cx.set_global(Tray {
        icon,
        zh: ws.zh,
        #[cfg(target_os = "macos")]
        visible: menu_bar_visible(&ws.store.preferences),
        #[cfg(windows)]
        key: ws.store.preferences["appIcon"].as_str().map(str::to_owned),
        #[cfg(windows)]
        hidden: Vec::new(),
    });
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let clicks = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |e| {
        if matches!(
            e,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            let _ = clicks.send("toggle".into());
        }
    }));
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = tx.send(e.id.0);
    })));
    listen(view, rx, cx);
}

#[test]
#[cfg(windows)]
fn tray_click_and_close_follow_main_window_state() {
    use MainState::*;
    for state in [Hidden, Minimized, Background, Focused] {
        assert_eq!(state.hide_on_click("toggle"), state == Focused);
        assert!(!state.hide_on_click("show"));
        assert!(state.restore_before_close(true));
        assert_eq!(
            state.restore_before_close(false),
            matches!(state, Hidden | Minimized)
        );
    }
}

#[test]
#[cfg(windows)]
fn tray_icon_decodes_default_and_selected_assets() {
    for key in [None, Some("classic"), Some("unknown")] {
        load_icon(key).unwrap();
    }
}

#[test]
fn macos_template_and_visibility_follow_preferences() {
    use serde_json::json;
    template_icon().unwrap();
    assert!(menu_bar_visible(&json!({})));
    for visible in [false, true] {
        assert_eq!(
            menu_bar_visible(&json!({"showMacosMenuBarIcon": visible})),
            visible
        );
    }
}
pub(super) fn before_action(action: &str, w: &Window, cx: &mut App) -> bool {
    #[cfg(target_os = "macos")]
    if action == "toggle" && w.is_window_active() {
        cx.hide();
        return true;
    }
    #[cfg(target_os = "macos")]
    if matches!(action, "quit" | "connections" | "commands") {
        restore(w, cx);
    }
    #[cfg(windows)]
    if MainState::read(w).is_some_and(|state| state.hide_on_click(action)) {
        hide(w, cx);
        return true;
    }
    false
}
