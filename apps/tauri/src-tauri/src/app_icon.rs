#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
use tauri::image::Image;
#[cfg(feature = "desktop")]
use tauri::AppHandle;
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[cfg(feature = "desktop")]
use tauri::Manager;

#[cfg(any(test, target_os = "linux"))]
use fileterm_runtime::app_icon::icon_bytes;
#[cfg(any(test, windows))]
pub(crate) use fileterm_runtime::app_icon::platform_icon_bytes;
#[cfg(target_os = "linux")]
use fileterm_runtime::app_icon::tray_icon_bytes;
#[cfg(test)]
use fileterm_runtime::app_icon::{macos_icon_bytes, windows_icon_bytes};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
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
