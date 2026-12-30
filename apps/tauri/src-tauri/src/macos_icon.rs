use fileterm_runtime::{apply_dock_icon, show_dock_about};
use objc2_foundation::{NSString, NSUserDefaults};
use tauri::AppHandle;
const APP_ICON_PREFERENCE_KEY: &str = "app_icon";
#[cfg(feature = "desktop")]
pub fn set_app_icon(app: &AppHandle, variant: &str) -> Result<(), String> {
    let variant = variant.to_owned();
    let logging_app = crate::runtime_app(app);
    app.run_on_main_thread(move || {
        if let Err(error) = apply_dock_icon(&logging_app, &variant) {
            crate::services::logging::warn(&logging_app, "app-icon", error);
        }
    })
    .map_err(|error| error.to_string())
}

#[cfg(feature = "desktop")]
pub fn show_about_panel(app: &AppHandle) -> Result<(), String> {
    let logging_app = crate::runtime_app(app);
    app.run_on_main_thread(move || {
        let variant = NSUserDefaults::standardUserDefaults()
            .stringForKey(&NSString::from_str(APP_ICON_PREFERENCE_KEY))
            .map(|variant| variant.to_string())
            .unwrap_or_default();

        if let Err(error) = show_dock_about(&variant) {
            crate::services::logging::warn(&logging_app, "app-icon", error);
        }
    })
    .map_err(|error| format!("unable to open the About panel: {error}"))
}
