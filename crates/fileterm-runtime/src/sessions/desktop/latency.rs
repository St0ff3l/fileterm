use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::net::TcpStream;

#[derive(Clone, Default)]
pub(crate) struct Latency(Arc<AtomicU32>);

impl Latency {
    pub(crate) fn ms(&self) -> Option<u32> {
        let us = self.0.load(Ordering::Relaxed);
        (us != 0).then(|| us.saturating_add(500) / 1000)
    }

    pub(super) fn track(&self, profile: &serde_json::Value) -> Option<Sampler> {
        // A proxy socket measures the first hop, not the remote desktop.
        (profile["proxy"]["type"].as_str().unwrap_or("none") == "none"
            && profile["proxyProfileId"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
            && profile["desktopSshProfileId"]
                .as_str()
                .unwrap_or_default()
                .is_empty())
        .then(|| Sampler {
            latency: self.clone(),
            last: None,
        })
    }
}

pub(super) struct Sampler {
    latency: Latency,
    last: Option<Instant>,
}

impl Sampler {
    pub(super) fn observe(&mut self, stream: &TcpStream) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(5))
        {
            return;
        }
        self.last = Some(now);
        if let Some(us) = rtt_us(stream).filter(|n| *n > 0) {
            self.latency.0.store(us, Ordering::Relaxed);
        }
    }
}

#[cfg(windows)]
fn rtt_us(stream: &TcpStream) -> Option<u32> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{TCP_INFO_v0, WSAIoctl, SIO_TCP_INFO};
    let version = 0u32;
    let mut info = TCP_INFO_v0::default();
    let mut returned = 0;
    let size = size_of::<TCP_INFO_v0>() as u32;
    // Synchronous ioctl. Both buffers live through the call and the stream owns the socket.
    let result = unsafe {
        WSAIoctl(
            stream.as_raw_socket() as _,
            SIO_TCP_INFO,
            std::ptr::from_ref(&version).cast(),
            4,
            std::ptr::from_mut(&mut info).cast(),
            size,
            &mut returned,
            std::ptr::null_mut(),
            None,
        )
    };
    (result == 0 && returned >= size).then_some(info.RttUs)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rtt_us(stream: &TcpStream) -> Option<u32> {
    #[cfg(target_os = "macos")]
    use libc::{tcp_connection_info as Info, TCP_CONNECTION_INFO as OPTION};
    #[cfg(target_os = "linux")]
    use libc::{tcp_info as Info, TCP_INFO as OPTION};
    use std::os::fd::AsRawFd;
    // The kernel fills a platform-specific integer structure up to the supplied length.
    let mut info: Info = unsafe { std::mem::zeroed() };
    let mut len = size_of::<Info>() as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::IPPROTO_TCP,
            OPTION,
            std::ptr::from_mut(&mut info).cast(),
            &mut len,
        )
    } != 0
    {
        return None;
    }
    #[cfg(target_os = "linux")]
    return Some(info.tcpi_rtt);
    #[cfg(target_os = "macos")]
    return Some(info.tcpi_srtt.saturating_mul(1000));
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn rtt_us(_: &TcpStream) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_direct_connections_report_round_trip_time() {
        let value = Latency::default();
        assert_eq!(value.ms(), None);
        for profile in [
            json!({"proxy":{"type":"socks5"}}),
            json!({"proxyProfileId":"proxy"}),
            json!({"desktopSshProfileId":"ssh"}),
        ] {
            assert!(value.track(&profile).is_none());
        }
        let sampler = value.track(&json!({})).unwrap();
        sampler.latency.0.store(15500, Ordering::Relaxed);
        assert_eq!(value.ms(), Some(16));
    }
}
