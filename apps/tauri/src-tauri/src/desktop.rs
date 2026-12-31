use crate::AppError;
use fileterm_runtime::{
    desktop::{Host, Package, Task, Update},
    services::WorkspaceState,
};
use serde_json::Value;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, UpdaterExt};

pub(crate) struct Desktop(pub AppHandle);

struct SignedPackage(tauri_plugin_updater::Update);
impl Package for SignedPackage {
    fn verify(&self, bytes: &[u8]) -> Result<(), String> {
        self.0.verify(bytes).map_err(|e| e.to_string())
    }
    fn install(&self, bytes: Vec<u8>) -> Result<(), String> {
        self.0.install(bytes).map_err(|e| e.to_string())
    }
}

impl Host for Desktop {
    fn workspace(&self) -> &WorkspaceState {
        self.0.state::<WorkspaceState>().inner()
    }
    fn identifier(&self) -> &str {
        &self.0.config().identifier
    }
    fn package_info(&self) -> crate::runtime::PackageInfoRef {
        crate::runtime::PackageInfoRef {
            version: self.0.package_info().version.clone(),
        }
    }
    fn app_data_dir(&self) -> Result<PathBuf, AppError> {
        self.0
            .path()
            .app_data_dir()
            .map_err(|e| AppError::Storage(e.to_string()))
    }
    fn app_config_dir(&self) -> Result<PathBuf, AppError> {
        self.0
            .path()
            .app_config_dir()
            .map_err(|e| AppError::Storage(e.to_string()))
    }
    fn home_dir(&self) -> Result<PathBuf, AppError> {
        self.0
            .path()
            .home_dir()
            .map_err(|e| AppError::Storage(e.to_string()))
    }
    fn has_window(&self, label: &str) -> bool {
        self.0.get_webview_window(label).is_some()
    }
    fn emit(&self, label: Option<&str>, event: &str, payload: Value) -> Result<(), AppError> {
        match label {
            Some(label) => {
                self.0
                    .emit_to(tauri::EventTarget::webview_window(label), event, payload)
            }
            None => self.0.emit(event, payload),
        }
        .map_err(|error| AppError::Command(error.to_string()))
    }
    fn show_main_window(&self) {
        crate::show_main_window(&self.0)
    }
    fn install_application_menu(&self, en: bool) -> Result<(), AppError> {
        crate::install_localized_application_menu(&self.0, en)
    }
    fn install_tray_menu(&self, en: bool) -> Result<(), AppError> {
        crate::install_localized_tray_menu(&self.0, en)
    }
    fn set_app_icon(&self, variant: &str) -> Result<(), String> {
        crate::app_icon::set_app_icon(&self.0, variant)
    }
    fn confirm_quit(&self) -> Task<'_, Result<bool, AppError>> {
        Box::pin(crate::request_file_editors_for_quit(&self.0))
    }
    fn updater_key(&self) -> Option<&str> {
        self.0.config().plugins.0.get("updater")?["pubkey"].as_str()
    }
    fn resolve_update<'a>(
        &'a self,
        url: url::Url,
        target: Option<&'static str>,
        manifest: &'a Value,
        signed: bool,
    ) -> Task<'a, Result<Option<Update>, String>> {
        Box::pin(async move {
            let mut builder = self.0.updater_builder();
            if let Some(target) = target {
                builder = builder.target(target);
            }
            let Ok(builder) = builder
                .timeout(std::time::Duration::from_secs(20))
                .configure_client(|client| {
                    client
                        .https_only(true)
                        .connect_timeout(std::time::Duration::from_secs(15))
                        .read_timeout(std::time::Duration::from_secs(60))
                })
                .endpoints(vec![url])
            else {
                return Ok(None);
            };
            let Ok(updater) = builder.build() else {
                return Ok(None);
            };
            // Only restore authenticated manifests. Legacy manifests require an online check.
            let resolved = if signed {
                updater.restore_update(manifest.clone())
            } else {
                updater.check().await
            };
            match resolved {
                Ok(Some(update)) if update.raw_json == *manifest => Ok(Some(Update {
                    version: update.version.clone(),
                    download_url: update.download_url.clone(),
                    signature: update.signature.clone(),
                    package: Box::new(SignedPackage(update)),
                })),
                Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => Ok(None),
                _ => Err("无法确认更新清单，请重新检查。".into()),
            }
        })
    }
    #[cfg(windows)]
    fn exit(&self, code: i32) {
        self.0.exit(code)
    }
    #[cfg(unix)]
    fn request_restart(&self) {
        self.0.request_restart()
    }
    #[cfg(target_os = "macos")]
    fn bundle_path(&self) -> Result<PathBuf, String> {
        tauri_plugin_updater::extract_path_from_executable(
            &std::env::current_exe().map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    fn tray_visible(&self, visible: bool) -> Result<(), AppError> {
        self.0
            .tray_by_id("main")
            .ok_or_else(|| AppError::Window("main tray icon is unavailable".to_string()))?
            .set_visible(visible)
            .map_err(|e| AppError::Window(e.to_string()))
    }
    #[cfg(target_os = "macos")]
    fn recalibrate(&self) {
        crate::schedule_macos_traffic_light_recalibration(&self.0)
    }
    #[cfg(target_os = "linux")]
    fn linux_install(&self) -> fileterm_runtime::desktop::LinuxInstall {
        use fileterm_runtime::desktop::{BundleType, LinuxInstall};
        use tauri::utils::{config::BundleType as Bundle, platform};
        let env = self.0.env();
        LinuxInstall {
            bundle: platform::bundle_type().map(|v| match v {
                Bundle::Deb => BundleType::Deb,
                Bundle::Rpm => BundleType::Rpm,
                Bundle::AppImage => BundleType::AppImage,
                _ => BundleType::Other,
            }),
            restart_path: tauri::process::current_binary(&env).map_err(|e| e.to_string()),
            executable: platform::current_exe().map_err(|e| e.to_string()),
            appimage: env.appimage.map(PathBuf::from),
            appdir: env.appdir.map(PathBuf::from),
        }
    }
}

#[cfg(all(windows, not(feature = "windows-scheduler-fixture")))]
pub(crate) fn track_webview_processes(window: &tauri::WebviewWindow) {
    let Some(state) =
        crate::services::logging::BrowserRegistration::register(window.label().to_owned())
    else {
        return;
    };
    let closing = state.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            closing.closed()
        }
    });
    let captured = state.clone();
    if window
        .with_webview(move |view| {
            let result = unsafe {
                view.controller().CoreWebView2().and_then(|core| {
                    let mut pid = 0;
                    core.BrowserProcessId(&mut pid)?;
                    Ok(pid)
                })
            };
            captured.captured(result.map_err(|e| e.code().0));
        })
        .is_err()
    {
        state.dispatch_failed()
    }
}
#[cfg(all(windows, feature = "windows-scheduler-fixture"))]
pub(crate) fn track_webview_processes(_: &tauri::WebviewWindow) {}
