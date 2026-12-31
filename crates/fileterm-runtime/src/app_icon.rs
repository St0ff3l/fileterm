#[cfg(any(target_os = "linux", test))]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

pub use crate::commands::APP_ICON_VARIANTS;
#[cfg(target_os = "linux")]
pub const LINUX_DESKTOP_ENTRY: &str = linux::DESKTOP_ENTRIES[1].1;
pub const TRAY_TEMPLATE: &[u8] =
    include_bytes!("../../../assets/platform/icons/tray/macos/template@2x.png");

pub fn icon_bytes(variant: &str) -> &'static [u8] {
    platform_icon_bytes(variant, 1024)
}

// Resolve the same variant across native surfaces, including missing/stale preferences.
macro_rules! icon_asset {
    ($variant:expr, $prefix:literal, $suffix:literal) => {
        match $variant {
            "classic" => &include_bytes!(concat!($prefix, "classic", $suffix))[..],
            "material" => &include_bytes!(concat!($prefix, "material", $suffix))[..],
            "clean" => &include_bytes!(concat!($prefix, "clean", $suffix))[..],
            "glass-dark" => &include_bytes!(concat!($prefix, "glass-dark", $suffix))[..],
            "folder-straight" => &include_bytes!(concat!($prefix, "folder-straight", $suffix))[..],
            "folder-stack" => &include_bytes!(concat!($prefix, "folder-stack", $suffix))[..],
            "folder-parallel" => &include_bytes!(concat!($prefix, "folder-parallel", $suffix))[..],
            "folder-pocket" => &include_bytes!(concat!($prefix, "folder-pocket", $suffix))[..],
            _ => &include_bytes!(concat!($prefix, "glass-light", $suffix))[..],
        }
    };
}

pub fn platform_icon_bytes(variant: &str, size: u16) -> &'static [u8] {
    match size {
        1024 => icon_asset!(
            variant,
            "../../../assets/platform/icons/app/shared/",
            "-1024.png"
        ),
        256 => icon_asset!(
            variant,
            "../../../assets/platform/icons/app/shared/",
            "-256.png"
        ),
        _ => icon_asset!(
            variant,
            "../../../assets/platform/icons/app/shared/",
            "-512.png"
        ),
    }
}

#[cfg(any(windows, feature = "desktop"))]
pub fn windows_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(
        variant,
        "../../../assets/platform/icons/app/windows/",
        ".ico"
    )
}

#[cfg(any(target_os = "macos", feature = "desktop"))]
pub fn macos_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(variant, "../../../assets/ui/app-icons/dock-", ".png")
}

#[cfg(target_os = "linux")]
pub fn tray_icon_bytes(variant: &str) -> &'static [u8] {
    icon_asset!(
        variant,
        "../../../assets/platform/icons/tray/linux/",
        "-32.png"
    )
}
