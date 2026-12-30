#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
use tauri::image::Image;
#[cfg(feature = "desktop")]
use tauri::AppHandle;
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
use tauri::Manager;

#[cfg(any(target_os = "linux", test))]
pub(crate) mod linux;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

pub use crate::commands::APP_ICON_VARIANTS;
#[cfg(target_os = "linux")]
pub const LINUX_DESKTOP_ENTRY: &str = linux::DESKTOP_ENTRIES[1].1;
pub const TRAY_TEMPLATE: &[u8] =
    include_bytes!("../../../apps/tauri/src-tauri/icons/tray/macos/template@2x.png");

pub fn icon_bytes(variant: &str) -> &'static [u8] {
    platform_icon_bytes(variant, 1024)
}

// Resolve the same variant across native surfaces, including missing/stale preferences.
macro_rules! icon_asset {
    ($variant:expr, $prefix:literal, $suffix:literal) => {
        match $variant {
            "classic" => &include_bytes!(concat!($prefix, "classic", $suffix))[..],
            "material" => &include_bytes!(concat!($prefix, "material", $suffix))[..],
            "clean" => &include_bytes!(concat!($prefix, "clean", $suffix))[..],
            "glass-dark" => &include_bytes!(concat!($prefix, "glass-dark", $suffix))[..],
            "folder-straight" => &include_bytes!(concat!($prefix, "folder-straight", $suffix))[..],
            "folder-stack" => &include_bytes!(concat!($prefix, "folder-stack", $suffix))[..],
            "folder-parallel" => &include_bytes!(concat!($prefix, "folder-parallel", $suffix))[..],
            "folder-pocket" => &include_bytes!(concat!($prefix, "folder-pocket", $suffix))[..],
            _ => &include_bytes!(concat!($prefix, "glass-light", $suffix))[..],
        }
    };
}

pub fn platform_icon_bytes(variant: &str, size: u16) -> &'static [u8] {
    match size {
        1024 => icon_asset!(
            variant,
            "../../../apps/tauri/src-tauri/icons/app/shared/",
            "-1024.png"
        ),
        256 => icon_asset!(
            variant,
            "../../../apps/tauri/src-tauri/icons/app/shared/",
            "-256.png"
        ),
        _ => icon_asset!(
            variant,
            "../../../apps/tauri/src-tauri/icons/app/shared/",
            "-512.png"
        ),
    }
}

#[cfg(any(windows, all(feature = "desktop", test)))]
fn windows_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(
        variant,
        "../../../apps/tauri/src-tauri/icons/app/windows/",
        ".ico"
    )
}

#[cfg(any(target_os = "macos", all(feature = "desktop", test)))]
pub fn macos_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(
        variant,
        "../../../apps/tauri/src/renderer/assets/app-icons/dock-",
        ".png"
    )
}

#[cfg(target_os = "linux")]
#[cfg(feature = "desktop")]
pub fn window_icon_image(variant: &str) -> Result<Image<'static>, String> {
    Image::from_bytes(icon_bytes(variant)).map_err(|error| error.to_string())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
pub fn set_window_icon(window: &tauri::WebviewWindow, variant: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::set_window_icon(window, variant)
    }

    #[cfg(target_os = "linux")]
    {
        window
            .set_icon(window_icon_image(variant)?)
            .map_err(|error| error.to_string())
    }
}

#[cfg(target_os = "linux")]
pub fn tray_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(
        variant,
        "../../../apps/tauri/src-tauri/icons/tray/linux/",
        "-32.png"
    )
}

#[cfg(all(windows, feature = "desktop"))]
fn tray_icon_bytes(variant: &str) -> &'static [u8] {
    platform_icon_bytes(variant, 256)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
pub fn tray_icon_image(variant: &str) -> Result<Image<'static>, String> {
    Image::from_bytes(tray_icon_bytes(variant)).map_err(|error| error.to_string())
}

#[cfg(feature = "desktop")]
pub fn set_app_icon(app: &AppHandle, variant: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    crate::macos_icon::set_app_icon(app, variant)?;

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        for window in app.webview_windows().values() {
            set_window_icon(window, variant)?;
        }

        if let Some(tray) = app.tray_by_id("main") {
            tray.set_icon(Some(tray_icon_image(variant)?))
                .map_err(|error| error.to_string())?;
        }

        #[cfg(target_os = "windows")]
        windows::refresh_shortcut_icons(app, variant);
    }

    #[cfg(target_os = "linux")]
    linux::set_launcher_icon(app, variant)?;

    Ok(())
}

#[cfg(test)]
#[cfg(feature = "desktop")]
mod tests;
