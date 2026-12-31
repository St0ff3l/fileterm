use fileterm_runtime::app_icon::linux::{packaged_launcher, update_launcher_icons};
#[cfg(all(feature = "desktop", target_os = "linux"))]
pub(super) fn set_launcher_icon(app: &tauri::AppHandle, variant: &str) -> Result<(), String> {
    use tauri::Manager;

    // Development builds share preferences with the installed app, but must
    // never replace its launchers with a target/debug executable.
    if app.config().identifier != "com.fileterm.desktop" {
        return Ok(());
    }
    let current_exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| packaged_launcher(&current_exe));
    let desktop_dir = app.path().desktop_dir().ok();
    let data_dir = app.path().data_dir().map_err(|error| error.to_string())?;
    update_launcher_icons(
        &data_dir.join("applications"),
        &app.path()
            .app_data_dir()
            .map_err(|error| error.to_string())?
            .join("app-icons"),
        &data_dir.join("icons"),
        desktop_dir.as_deref(),
        &executable,
        variant,
    )
}
