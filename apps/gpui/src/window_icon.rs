#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::sync;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

macro_rules! icons {
    ($($key:literal),+) => {
        pub(crate) const ICONS: [(&str, &[u8]); 9] = [$(($key, include_bytes!(concat!("../../tauri/src-tauri/icons/app/shared/", $key, "-1024.png")) as &[u8])),+];
        #[cfg(target_os = "linux")]
        pub(crate) const TRAY: [&[u8]; 9] = [$(include_bytes!(concat!("../../tauri/src-tauri/icons/tray/linux/", $key, "-32.png"))),+];
    };
}

icons!(
    "glass-light",
    "glass-dark",
    "folder-straight",
    "folder-stack",
    "folder-parallel",
    "folder-pocket",
    "classic",
    "material",
    "clean"
);

pub(crate) fn index(value: &serde_json::Value) -> usize {
    ICONS
        .iter()
        .position(|(key, _)| value.as_str() == Some(*key))
        .unwrap_or_default()
}
