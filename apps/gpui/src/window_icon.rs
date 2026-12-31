#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::sync;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

use fileterm_lib::app_icon::{self, APP_ICON_VARIANTS};
use std::sync::LazyLock;
pub(crate) static ICONS: LazyLock<[(&str, &[u8]); APP_ICON_VARIANTS.len()]> =
    LazyLock::new(|| APP_ICON_VARIANTS.map(|key| (key, app_icon::icon_bytes(key))));
#[cfg(target_os = "linux")]
pub(crate) static TRAY: LazyLock<[&[u8]; APP_ICON_VARIANTS.len()]> =
    LazyLock::new(|| APP_ICON_VARIANTS.map(app_icon::tray_icon_bytes));

pub(crate) fn index(value: &serde_json::Value) -> usize {
    ICONS
        .iter()
        .position(|(key, _)| value.as_str() == Some(*key))
        .unwrap_or_default()
}
