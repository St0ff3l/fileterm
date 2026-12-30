#[cfg(any(
    all(feature = "windows-shortcuts", windows),
    all(feature = "linux-launcher", target_os = "linux"),
    all(feature = "macos-dock", target_os = "macos"),
    all(
        feature = "desktop",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )
))]
pub mod app_icon;
#[cfg(all(feature = "linux-launcher", target_os = "linux"))]
pub use app_icon::linux::refresh_packaged_launcher;
#[cfg(all(feature = "windows-shortcuts", windows))]
pub use app_icon::windows::refresh_windows_shortcuts;
pub mod commands;
#[cfg(all(feature = "desktop", any(target_os = "linux", test)))]
#[path = "lib/linux_rendering.rs"]
pub mod linux_rendering;
#[cfg(all(feature = "macos-dock", target_os = "macos"))]
pub mod macos_icon;
#[cfg(all(feature = "macos-dock", target_os = "macos"))]
pub use macos_icon::{apply_dock_icon, show_dock_about};
pub mod runtime;
pub mod services;
pub mod sessions;
pub mod storage;
pub fn run_mcp_stdio(arguments: &[String]) -> Result<(), String> {
    crate::services::mcp::run_stdio(arguments)
}

pub fn run_cli(arguments: &[String]) -> Result<(), String> {
    crate::services::mcp::run_cli(arguments)
}

use thiserror::Error;
include!("lib/error.rs");

#[cfg(feature = "desktop")]
pub mod desktop;
#[cfg(feature = "desktop")]
use desktop::*;
#[cfg(all(feature = "desktop", target_os = "linux"))]
pub static GTK_BACKEND: std::sync::OnceLock<gtk::gdk::Backend> = std::sync::OnceLock::new();
#[cfg(feature = "desktop")]
fn runtime_app(app: &tauri::AppHandle) -> runtime::AppHandle {
    runtime::AppHandle::from_tauri(app.clone())
}
