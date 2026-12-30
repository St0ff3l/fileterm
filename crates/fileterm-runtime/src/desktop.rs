use crate::AppError;
use std::{future::Future, pin::Pin};
use tauri::{AppHandle, Manager};

type Confirmation<'a> = Pin<Box<dyn Future<Output = Result<bool, AppError>> + Send + 'a>>;

/// Window ownership stays in the desktop host. Web and GPUI never register these callbacks.
pub struct Host {
    pub show_main_window: fn(&AppHandle),
    pub install_localized_application_menu: fn(&AppHandle, bool) -> Result<(), AppError>,
    pub install_localized_tray_menu: fn(&AppHandle, bool) -> Result<(), AppError>,
    pub request_file_editors_for_quit: fn(&AppHandle) -> Confirmation<'_>,
    #[cfg(target_os = "macos")]
    pub schedule_macos_traffic_light_recalibration: fn(&AppHandle),
}
pub(crate) fn show_main_window(app: &AppHandle) {
    (app.state::<Host>().show_main_window)(app)
}
pub(crate) fn install_localized_application_menu(
    app: &AppHandle,
    en: bool,
) -> Result<(), AppError> {
    (app.state::<Host>().install_localized_application_menu)(app, en)
}
pub(crate) fn install_localized_tray_menu(app: &AppHandle, en: bool) -> Result<(), AppError> {
    (app.state::<Host>().install_localized_tray_menu)(app, en)
}
pub(crate) async fn request_file_editors_for_quit(app: &AppHandle) -> Result<bool, AppError> {
    (app.state::<Host>().request_file_editors_for_quit)(app).await
}
#[cfg(target_os = "macos")]
pub(crate) fn schedule_macos_traffic_light_recalibration(app: &AppHandle) {
    (app.state::<Host>()
        .schedule_macos_traffic_light_recalibration)(app)
}
