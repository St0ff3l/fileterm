mod channel;
mod standalone_runtime;

use std::future::Future;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

use semver::Version;
use serde::Serialize;

use crate::services::workspace::WorkspaceState;
use crate::AppError;

pub use channel::{StreamChannel, TerminalOutputDelivery};
pub use standalone_runtime::{
    remove_staged_path, RuntimeEvent, StagedDownload, StandaloneRuntime, WebServerMessage,
};

pub const GPUI_APP_IDENTIFIER: &str = "com.fileterm.gpui";
const WEB_APP_IDENTIFIER: &str = "com.fileterm.desktop";

#[derive(Clone)]
pub struct AppHandle {
    inner: AppHandleInner,
    native_desktop: bool,
}

#[derive(Clone)]
enum AppHandleInner {
    #[cfg(feature = "desktop")]
    Desktop(Arc<dyn crate::desktop::Host>),
    Standalone(Arc<StandaloneRuntime>),
}

#[derive(Clone, Debug)]
pub enum EventTarget {
    WebviewWindow(String),
}

impl EventTarget {
    pub fn webview_window(label: impl Into<String>) -> Self {
        Self::WebviewWindow(label.into())
    }
}

pub struct AppConfigRef {
    pub identifier: String,
}

pub struct PackageInfoRef {
    pub version: Version,
}

pub struct PathResolver<'a> {
    app: &'a AppHandle,
}

impl PathResolver<'_> {
    pub fn app_data_dir(&self) -> Result<PathBuf, AppError> {
        match &self.app.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(app) => app.app_data_dir(),
            AppHandleInner::Standalone(runtime) => Ok(runtime.data_dir.clone()),
        }
    }

    pub fn app_config_dir(&self) -> Result<PathBuf, AppError> {
        match &self.app.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(app) => app.app_config_dir(),
            AppHandleInner::Standalone(runtime) => Ok(runtime.config_dir.clone()),
        }
    }

    pub fn home_dir(&self) -> Result<PathBuf, AppError> {
        match &self.app.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(app) => app.home_dir(),
            AppHandleInner::Standalone(runtime) => Ok(runtime.home_dir.clone()),
        }
    }
}

pub trait RuntimeState: Sized + Send + Sync + 'static {
    fn from_standalone_runtime(runtime: &StandaloneRuntime) -> &Self;
    #[cfg(feature = "desktop")]
    fn from_host(host: &dyn crate::desktop::Host) -> &Self;
}

impl RuntimeState for WorkspaceState {
    #[cfg(feature = "desktop")]
    fn from_host(host: &dyn crate::desktop::Host) -> &Self {
        host.workspace()
    }
    fn from_standalone_runtime(runtime: &StandaloneRuntime) -> &Self {
        &runtime.workspace
    }
}

pub struct StateRef<'a, T: 'static> {
    inner: &'a T,
}

pub type State<'a, T> = StateRef<'a, T>;

impl<T: 'static> Deref for StateRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.inner
    }
}

impl AppHandle {
    #[cfg(feature = "desktop")]
    pub fn from_desktop(host: impl crate::desktop::Host, executor: tokio::runtime::Handle) -> Self {
        register_desktop_executor(executor);
        Self {
            inner: AppHandleInner::Desktop(Arc::new(host)),
            native_desktop: true,
        }
    }

    pub fn from_web(runtime: Arc<StandaloneRuntime>) -> Self {
        Self {
            inner: AppHandleInner::Standalone(runtime),
            native_desktop: false,
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn desktop(&self) -> Option<&dyn crate::desktop::Host> {
        match &self.inner {
            AppHandleInner::Desktop(handle) => Some(handle.as_ref()),
            AppHandleInner::Standalone(_) => None,
        }
    }

    #[cfg(feature = "remote-desktop")]
    pub fn from_gpui(runtime: Arc<StandaloneRuntime>) -> Self {
        Self {
            inner: AppHandleInner::Standalone(runtime),
            native_desktop: true,
        }
    }

    pub(crate) fn supports_remote_desktop(&self) -> bool {
        self.is_native_desktop()
    }

    pub(crate) fn is_native_desktop(&self) -> bool {
        self.native_desktop
    }

    pub fn is_web(&self) -> bool {
        !self.is_native_desktop()
    }

    /// Both GPUI and Web own their workspace without an external desktop host.
    pub fn is_standalone(&self) -> bool {
        matches!(self.inner, AppHandleInner::Standalone(_))
    }

    pub fn standalone_runtime(&self) -> Option<&Arc<StandaloneRuntime>> {
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(_) => None,
            AppHandleInner::Standalone(runtime) => Some(runtime),
        }
    }

    pub fn state<T: RuntimeState>(&self) -> StateRef<'_, T> {
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(handle) => StateRef {
                inner: T::from_host(handle.as_ref()),
            },
            AppHandleInner::Standalone(runtime) => StateRef {
                inner: T::from_standalone_runtime(runtime),
            },
        }
    }

    pub fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<(), AppError> {
        self.dispatch(None, event, payload)
    }
    pub fn emit_to<S: Serialize>(
        &self,
        target: EventTarget,
        event: &str,
        payload: S,
    ) -> Result<(), AppError> {
        let EventTarget::WebviewWindow(label) = target;
        self.dispatch(Some(label), event, payload)
    }
    fn dispatch<S: Serialize>(
        &self,
        label: Option<String>,
        event: &str,
        payload: S,
    ) -> Result<(), AppError> {
        let value = serde_json::to_value(payload)
            .map_err(|error| AppError::Serialization(error.to_string()))?;
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(host) => host.emit(label.as_deref(), event, value),
            AppHandleInner::Standalone(runtime) => {
                runtime.emit_event(label, event, value);
                Ok(())
            }
        }
    }

    pub fn path(&self) -> PathResolver<'_> {
        PathResolver { app: self }
    }

    pub fn config(&self) -> AppConfigRef {
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(handle) => AppConfigRef {
                identifier: handle.identifier().to_owned(),
            },
            AppHandleInner::Standalone(_) => AppConfigRef {
                identifier: if self.native_desktop {
                    GPUI_APP_IDENTIFIER
                } else {
                    WEB_APP_IDENTIFIER
                }
                .to_string(),
            },
        }
    }

    pub fn package_info(&self) -> PackageInfoRef {
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(handle) => handle.package_info(),
            AppHandleInner::Standalone(_) => PackageInfoRef {
                version: Version::parse(env!("CARGO_PKG_VERSION"))
                    .unwrap_or_else(|_| Version::new(0, 0, 0)),
            },
        }
    }

    // GPUI receives events in-process and has no registered webview.
    pub(crate) fn has_native_main_window(&self) -> bool {
        self.is_native_desktop() && (self.is_standalone() || self.has_window("main"))
    }

    pub fn has_window(&self, label: &str) -> bool {
        match &self.inner {
            #[cfg(feature = "desktop")]
            AppHandleInner::Desktop(handle) => handle.has_window(label),
            AppHandleInner::Standalone(runtime) => runtime.has_connected_window(label),
        }
    }

    pub fn show_main_window(&self) {
        #[cfg(feature = "desktop")]
        if let AppHandleInner::Desktop(handle) = &self.inner {
            handle.show_main_window();
        }
    }
}

pub fn default_web_directories() -> (PathBuf, PathBuf, PathBuf) {
    let home_dir = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let fallback = PathBuf::from("/data");
            if fallback.is_dir() {
                fallback
            } else {
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
            }
        });
    let data_base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir.join(".local/share"));
    let config_base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir.join(".config"));
    let data_dir = std::env::var_os("FILETERM_DATA_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_base.join(WEB_APP_IDENTIFIER));
    let config_dir = config_base.join(WEB_APP_IDENTIFIER);
    (data_dir, config_dir, home_dir)
}

#[cfg(feature = "desktop")]
static DESKTOP_EXECUTOR: std::sync::OnceLock<tokio::runtime::Handle> = std::sync::OnceLock::new();

#[cfg(feature = "desktop")]
pub(crate) fn register_desktop_executor(executor: tokio::runtime::Handle) {
    DESKTOP_EXECUTOR.get_or_init(|| executor);
}

pub fn tokio_handle() -> tokio::runtime::Handle {
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        return handle;
    }
    #[cfg(feature = "desktop")]
    if let Some(handle) = DESKTOP_EXECUTOR.get() {
        return handle.clone();
    }
    panic!("FileTerm task outside a runtime")
}

pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    tokio_handle().spawn(future);
}

pub fn spawn_with_handle<F, R>(future: F) -> JoinHandle<R>
where
    F: Future<Output = R> + Send + 'static,
    R: Send + 'static,
{
    JoinHandle(tokio_handle().spawn(future))
}

pub fn spawn_blocking<F, R>(task: F) -> JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    JoinHandle(tokio_handle().spawn_blocking(task))
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    tokio_handle().block_on(future)
}

pub struct JoinHandle<T>(tokio::task::JoinHandle<T>);

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, String>;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        std::pin::Pin::new(&mut self.get_mut().0)
            .poll(cx)
            .map_err(|error| error.to_string())
    }
}
