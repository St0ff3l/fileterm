use std::{
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};

use serde::Deserialize;
use serde_json::Value;
use tokio::{
    sync::{mpsc, Notify},
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::sessions::desktop_settings::valid_resolution_size;
pub(crate) use crate::sessions::desktop_settings::{parse_resolution, valid_rdp_scale};

use crate::{
    runtime::AppHandle,
    services::{workspace::WorkspaceState, WorkspaceTabStatus},
};

use super::{reconnect::port_from_profile, terminal::set_terminal_state};

mod clipboard;
pub use clipboard::RemoteClipboardFile;
mod frame;
mod gpu_queue;
mod latency;
mod rdp;
mod vnc;

pub(crate) use frame::Frame;
#[cfg(feature = "desktop")]
pub(crate) use gpu_queue::{compress_gpu_packet_with_result, MIN_COMPRESS_BODY_BYTES};
pub(crate) use gpu_queue::{lock_gpu_queue, GpuQueue, SharedGpuQueue};
pub use rdp::LocalMonitorSpec;
pub(crate) use rdp::{lock_audio_queue, RdpShareStatus};

type SharedRdpShares = Arc<Mutex<Option<rdp::RdpdrHandle>>>;

pub(crate) type Surface = Arc<Mutex<Frame>>;

pub(crate) fn lock_frame(surface: &Surface) -> MutexGuard<'_, Frame> {
    surface.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Clone)]
pub(crate) struct DesktopHandle {
    pub frame: Surface,
    pub latency: latency::Latency,
    pub gpu_queue: SharedGpuQueue,
    pub audio: rdp::SharedAudioQueue,
    pub frame_ready: Arc<Notify>,
    pub gpu_drained: Arc<Notify>,
    pub audio_ready: Arc<Notify>,
    pub closed: Arc<AtomicBool>,
    pub deflate_skip_remaining: Arc<AtomicU8>,
    pub input: mpsc::Sender<DesktopInput>,
    pub generation: u32,
    pub clipboard: Option<clipboard::RemoteClipboard>,
    pub rdp_profile_id: Option<String>,
    pub rdp_shares: SharedRdpShares,
}

static NEXT_GENERATION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

#[derive(Clone, Copy)]
struct Rect {
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DesktopInput {
    Key {
        code: u16,
        extended: bool,
        keysym: u32,
        down: bool,
    },
    Pointer {
        x: u16,
        y: u16,
        buttons: u8,
    },
    Scroll {
        x: u16,
        y: u16,
        delta: i16,
        horizontal: bool,
    },
    Resize {
        width: u16,
        height: u16,
        #[serde(default)]
        scale: Option<u32>,
    },
    Refresh,
    #[serde(skip)]
    ApplyRdpScale {
        scale: u32,
        completion: tokio::sync::oneshot::Sender<bool>,
    },
    #[serde(skip)]
    SetMonitorLayout {
        mode: String,
        monitors: Vec<rdp::LocalMonitorSpec>,
        width: u16,
        height: u16,
        completion: tokio::sync::oneshot::Sender<bool>,
    },
    #[serde(skip)]
    OfferClipboardFiles {
        paths: Vec<std::path::PathBuf>,
        completion: tokio::sync::oneshot::Sender<Result<usize, String>>,
    },
    #[serde(skip)]
    DownloadClipboardFile {
        version: u64,
        index: u32,
        target_path: std::path::PathBuf,
        completion: tokio::sync::oneshot::Sender<Result<String, String>>,
    },
    #[serde(skip)]
    ReloadSharedFolders,
    Text {
        text: String,
    },
    Clipboard {
        text: String,
    },
}

impl DesktopInput {
    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::Key { code, keysym, .. } => *code <= 0x7f && *keysym <= 0x0110ffff,
            Self::Pointer { buttons, .. } => *buttons <= 7,
            Self::Scroll { delta, .. } => (-240..=240).contains(delta) && *delta != 0,
            Self::Resize {
                width,
                height,
                scale,
            } => valid_resolution_size(*width, *height) && scale.is_none_or(valid_rdp_scale),
            Self::Refresh => true,
            Self::ApplyRdpScale { .. }
            | Self::SetMonitorLayout { .. }
            | Self::OfferClipboardFiles { .. }
            | Self::DownloadClipboardFile { .. }
            | Self::ReloadSharedFolders => false,
            Self::Text { text } => text.len() <= 256,
            Self::Clipboard { text } => text.len() <= clipboard::LIMIT,
        }
    }
}

fn field<'a>(profile: &'a Value, key: &str) -> &'a str {
    profile.get(key).and_then(Value::as_str).unwrap_or_default()
}

mod transport;
use transport::DesktopStream;

async fn connect(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
    latency: Option<&latency::Latency>,
) -> Result<DesktopStream, String> {
    let protocol = field(profile, "type");
    let host = field(profile, "host").trim();
    if host.is_empty() {
        return Err("Remote desktop host is required".into());
    }
    let port = port_from_profile(
        profile,
        if protocol == "rdp" { 3389 } else { 5900 },
        protocol,
    )?;
    let ssh_profile = field(profile, "desktopSshProfileId");
    if !ssh_profile.is_empty() {
        if !field(profile, "proxyProfileId").is_empty()
            || profile["proxy"]["type"]
                .as_str()
                .is_some_and(|mode| mode != "none")
        {
            return Err(
                "Choose either SSH forwarding or a proxy for the desktop connection".into(),
            );
        }
        let stream =
            super::ssh::forward_desktop_stream(app, ssh_profile, host, port, tab_id, window_label)
                .await?;
        return Ok(DesktopStream::Ssh(Box::new(stream)));
    }
    let stream = super::telnet::connect_network_stream(profile, host, port).await?;
    Ok(DesktopStream::Tcp(
        stream,
        latency.and_then(|value| value.track(profile)),
    ))
}

pub(crate) async fn test(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
) -> Result<(), String> {
    if field(profile, "type") == "rdp" {
        return rdp::probe(app, profile, tab_id, window_label).await;
    }
    let stream = connect(app, profile, tab_id, window_label, None).await?;
    timeout(Duration::from_secs(30), vnc::probe(stream))
        .await
        .map_err(|_| "Remote desktop connection test timed out".to_string())?
}

fn is_standard_rdp(profile: &Value) -> bool {
    field(profile, "type") == "rdp" && profile["rdpStandardSecurity"] == true
}

pub(crate) fn start(tab_id: String, profile: Value, app: AppHandle, cancel: CancellationToken) {
    crate::runtime::spawn(async move {
        let state = app.state::<WorkspaceState>();
        let frame = Arc::new(Mutex::new(Frame::default()));
        let gpu_queue = Arc::new(Mutex::new(GpuQueue::default()));
        let audio = rdp::SharedAudioQueue::default();
        let frame_ready = Arc::new(Notify::new());
        let latency = latency::Latency::default();
        let gpu_drained = Arc::new(Notify::new());
        let audio_ready = Arc::new(Notify::new());
        let closed = Arc::new(AtomicBool::new(false));
        let webcodecs_h264 = state.webcodecs_h264.load(Ordering::Acquire);
        let clipboard = (!is_standard_rdp(&profile)).then(clipboard::RemoteClipboard::default);
        let rdp_shares: SharedRdpShares = Arc::default();
        let (input, mut commands) = mpsc::channel(256);
        {
            let mut frames = state.desktop_frames.write().await;
            if cancel.is_cancelled() {
                return;
            }
            if !frames.contains_key(&tab_id) && frames.len() >= 4 {
                drop(frames);
                set_terminal_state(
                    &app,
                    &tab_id,
                    "Only four remote desktops can be open at once".into(),
                    WorkspaceTabStatus::Error,
                )
                .await;
                return;
            }
            frames.insert(
                tab_id.clone(),
                DesktopHandle {
                    frame: frame.clone(),
                    latency: latency.clone(),
                    gpu_queue: gpu_queue.clone(),
                    audio: audio.clone(),
                    frame_ready: frame_ready.clone(),
                    gpu_drained: gpu_drained.clone(),
                    audio_ready: audio_ready.clone(),
                    closed: closed.clone(),
                    deflate_skip_remaining: Arc::new(AtomicU8::new(0)),
                    input,
                    clipboard: clipboard.clone(),
                    rdp_profile_id: (field(&profile, "type") == "rdp")
                        .then(|| field(&profile, "id").to_owned()),
                    rdp_shares: rdp_shares.clone(),
                    generation: NEXT_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                },
            );
        }

        let session = Session {
            app: &app,
            tab_id: &tab_id,
            profile: &profile,
            frame: &frame,
            latency: &latency,
            gpu_queue: &gpu_queue,
            audio: &audio,
            frame_ready: &frame_ready,
            gpu_drained: &gpu_drained,
            audio_ready: &audio_ready,
            clipboard: clipboard.as_ref(),
            rdp_shares: &rdp_shares,
        };
        let result = tokio::select! {
            _ = cancel.cancelled() => None,
            result = async {
                if field(&profile, "type") == "rdp" {
                    rdp::run(session, webcodecs_h264, &mut commands).await
                } else {
                    let stream = connect(&app, &profile, &tab_id, "main".into(),Some(&latency)).await?;
                    vnc::run(session, stream, &mut commands).await
                }
            } => Some(result),
        };
        closed.store(true, Ordering::Release);
        frame_ready.notify_waiters();
        gpu_drained.notify_waiters();
        audio_ready.notify_waiters();
        {
            let mut frames = state.desktop_frames.write().await;
            if !frames
                .get(&tab_id)
                .is_some_and(|entry| Arc::ptr_eq(&entry.frame, &frame))
            {
                return;
            }
            frames.remove(&tab_id);
        }
        if !cancel.is_cancelled() {
            match result {
                Some(Err(error)) => {
                    crate::services::logging::session(
                        &app,
                        "WARN",
                        field(&profile, "type"),
                        &tab_id,
                        "remote desktop session failed",
                    );
                    set_terminal_state(&app, &tab_id, error, WorkspaceTabStatus::Error).await
                }
                Some(Ok(())) if field(&profile, "type") == "rdp" => {
                    match crate::commands::close_ended_rdp_tab(app.clone(), tab_id.clone(), &cancel)
                        .await
                    {
                        Ok(snapshot) => {
                            let _ = app.emit("workspace:snapshot", snapshot);
                        }
                        Err(error) => {
                            set_terminal_state(
                                &app,
                                &tab_id,
                                error.to_string(),
                                WorkspaceTabStatus::Error,
                            )
                            .await;
                        }
                    }
                }
                Some(Ok(())) => {
                    set_terminal_state(
                        &app,
                        &tab_id,
                        "Remote desktop disconnected".into(),
                        WorkspaceTabStatus::Closed,
                    )
                    .await
                }
                None => {}
            }
        }
    });
}

struct Session<'a> {
    app: &'a AppHandle,
    tab_id: &'a str,
    profile: &'a Value,
    frame: &'a Surface,
    latency: &'a latency::Latency,
    gpu_queue: &'a SharedGpuQueue,
    audio: &'a rdp::SharedAudioQueue,
    frame_ready: &'a Arc<Notify>,
    gpu_drained: &'a Notify,
    audio_ready: &'a Arc<Notify>,
    clipboard: Option<&'a clipboard::RemoteClipboard>,
    rdp_shares: &'a SharedRdpShares,
}

impl Session<'_> {
    async fn connected(&self, rdp_resize_on_reconnect: bool) {
        if let Some(snapshot) = self
            .app
            .state::<WorkspaceState>()
            .sessions
            .write()
            .await
            .get_mut(self.tab_id)
        {
            snapshot.rdp_resize_on_reconnect = rdp_resize_on_reconnect.then_some(true);
            // The saved profile may have been edited while this desktop is connected.
            snapshot.rdp_standard_security =
                (field(self.profile, "type") == "rdp").then(|| is_standard_rdp(self.profile));
        }
        set_terminal_state(
            self.app,
            self.tab_id,
            field(self.profile, "host").into(),
            WorkspaceTabStatus::Connected,
        )
        .await;
    }

    fn notify_frame(&self) {
        self.frame_ready.notify_one();
    }
}
