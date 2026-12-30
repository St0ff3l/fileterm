use fileterm_runtime::app_icon::windows::{apply_window_icon, queue_refresh};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
#[cfg(feature = "desktop")]
pub(super) fn refresh_shortcut_icons(app: &AppHandle, variant: &str) {
    let Ok(cache) = app.path().app_cache_dir() else {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "app-icon",
            "Windows icon cache unavailable",
        );
        return;
    };
    queue_refresh(
        crate::runtime_app(app),
        variant,
        cache,
        app.path().desktop_dir().ok(),
    );
}

#[cfg(feature = "desktop")]
pub(super) fn set_window_icon(window: &WebviewWindow, variant: &str) -> Result<(), String> {
    let target = window.clone();
    let variant = variant.to_string();
    window
        .run_on_main_thread(move || {
            let result = target
                .hwnd()
                .map_err(|error| error.to_string())
                .and_then(|hwnd| apply_window_icon(HWND(hwnd.0), &variant));
            if let Err(error) = result {
                crate::services::logging::warn(
                    &crate::runtime_app(target.app_handle()),
                    "app-icon",
                    format!("failed to update Windows window/taskbar icon: {error}"),
                );
            }
        })
        .map_err(|error| error.to_string())
}
