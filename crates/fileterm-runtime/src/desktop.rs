//! Operations supplied by the desktop shell, never linked by GPUI or Web.
use crate::{services::WorkspaceState, AppError};
use serde_json::Value;
use std::{future::Future, path::PathBuf, pin::Pin};

pub type Task<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub trait Host: Send + Sync + 'static {
    fn workspace(&self) -> &WorkspaceState;
    fn identifier(&self) -> &str;
    fn package_info(&self) -> crate::runtime::PackageInfoRef;
    fn app_data_dir(&self) -> Result<PathBuf, AppError>;
    fn app_config_dir(&self) -> Result<PathBuf, AppError>;
    fn home_dir(&self) -> Result<PathBuf, AppError>;
    fn has_window(&self, label: &str) -> bool;
    fn emit(&self, label: Option<&str>, event: &str, payload: Value) -> Result<(), AppError>;
    fn show_main_window(&self);
    fn install_application_menu(&self, en: bool) -> Result<(), AppError>;
    fn install_tray_menu(&self, en: bool) -> Result<(), AppError>;
    fn set_app_icon(&self, variant: &str) -> Result<(), String>;
    fn confirm_quit(&self) -> Task<'_, Result<bool, AppError>>;
    fn updater_key(&self) -> Option<&str>;
    fn resolve_update<'a>(
        &'a self,
        url: url::Url,
        target: Option<&'static str>,
        manifest: &'a Value,
        signed: bool,
    ) -> Task<'a, Result<Option<Update>, String>>;
    #[cfg(windows)]
    fn exit(&self, code: i32);
    #[cfg(unix)]
    fn request_restart(&self);
    #[cfg(target_os = "macos")]
    fn bundle_path(&self) -> Result<PathBuf, String>;
    #[cfg(target_os = "macos")]
    fn tray_visible(&self, visible: bool) -> Result<(), AppError>;
    #[cfg(target_os = "macos")]
    fn recalibrate(&self);
    #[cfg(target_os = "linux")]
    fn linux_install(&self) -> LinuxInstall;
}

#[cfg(any(target_os = "linux", all(test, unix)))]
#[derive(Clone, Copy, Debug)]
pub enum BundleType {
    AppImage,
    Deb,
    Rpm,
    Other,
}
#[cfg(target_os = "linux")]
pub struct LinuxInstall {
    pub bundle: Option<BundleType>,
    pub appimage: Option<PathBuf>,
    pub appdir: Option<PathBuf>,
    pub executable: Result<PathBuf, String>,
    pub restart_path: Result<PathBuf, String>,
}

pub struct Update {
    pub version: String,
    pub download_url: url::Url,
    pub signature: String,
    pub package: Box<dyn Package>,
}

pub trait Package: Send + Sync {
    fn verify(&self, bytes: &[u8]) -> Result<(), String>;
    fn install(&self, bytes: Vec<u8>) -> Result<(), String>;
}

impl Update {
    pub(crate) fn verify(&self, bytes: &[u8]) -> Result<(), String> {
        self.package.verify(bytes)
    }
    pub(crate) fn install(&self, bytes: Vec<u8>) -> Result<(), String> {
        self.package.install(bytes)
    }
}
