#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod nal;

use std::sync::{atomic::AtomicU8, Arc};

use ironrdp_egfx::decode::H264Decoder;

pub(super) const HW_UNKNOWN: u8 = 0;
#[cfg(target_os = "macos")]
pub(super) const HW_SOFTWARE: u8 = 1;
pub(super) const HW_ACCELERATED: u8 = 2;

/// Creates the platform hardware-accelerated H.264 decoder when available.
pub(super) fn create_decoder(hw_flag: Arc<AtomicU8>) -> Option<Box<dyn H264Decoder>> {
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(macos::VideoToolboxDecoder::new(hw_flag)))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = hw_flag;
        None
    }
}
