#![cfg(target_os = "windows")]

mod clipboard;
mod destination_list;
mod dialog;
mod direct_manipulation;
mod direct_write;
mod dispatcher;
mod display;
mod events;
mod graphics;
mod keyboard;
mod platform;
mod system_notifications;
mod system_settings;
mod util;
mod vsync;
mod window;
mod wrapper;

pub(crate) use clipboard::*;
pub(crate) use destination_list::*;
pub(crate) use direct_write::*;
pub(crate) use dispatcher::*;
pub(crate) use display::*;
pub(crate) use events::*;
pub(crate) use keyboard::*;
pub(crate) use platform::*;
pub(crate) use system_notifications::*;
pub(crate) use system_settings::*;
pub(crate) use util::*;
pub(crate) use vsync::*;
pub(crate) use window::*;
pub(crate) use wrapper::*;

#[cfg(feature = "test-support")]
pub use direct_write::grayscale_alpha_table;
#[cfg(feature = "test-support")]
pub use events::{caption_top_hit, read_ime_utf16};
pub use events::current_scan_code;
pub use platform::WindowsPlatform;

/// FileTerm tests exercise real glyph masks without starting a window or GPU.
#[cfg(feature = "test-support")]
pub fn isolated_text_system() -> anyhow::Result<impl gpui::PlatformTextSystem> {
    DirectWriteTextSystem::new()
}

pub(crate) use windows::Win32::Foundation::HWND;
