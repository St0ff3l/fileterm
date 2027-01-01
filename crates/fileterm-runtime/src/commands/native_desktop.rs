//! In-process desktop surface for the native renderer. No Web IPC exports.
use crate::{
    runtime::AppHandle,
    services::workspace::WorkspaceState,
    sessions::desktop::{lock_frame, DesktopHandle},
};
use std::sync::atomic::Ordering;

pub use crate::sessions::desktop::{DesktopInput, LocalMonitorSpec, RemoteClipboardFile};
pub const TILE_SIZE: u16 = 256;

pub struct Tile {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}
pub struct FrameUpdate {
    pub width: u16,
    pub height: u16,
    pub tiles: Vec<Tile>,
}

// Keep a channel slot for each release. Pointer motion must never crowd out key-up.
pub struct Release(Option<(tokio::sync::mpsc::OwnedPermit<DesktopInput>, DesktopInput)>);

impl Release {
    pub fn pointer_position(&mut self, x: u16, y: u16) {
        if let Some((
            _,
            DesktopInput::Pointer {
                x: old_x, y: old_y, ..
            },
        )) = &mut self.0
        {
            *old_x = x;
            *old_y = y;
        }
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        if let Some((permit, event)) = self.0.take() {
            permit.send(event);
        }
    }
}

fn hold(
    sender: &tokio::sync::mpsc::Sender<DesktopInput>,
    input: DesktopInput,
) -> Result<Release, &'static str> {
    if !input.valid() {
        return Err("Invalid remote desktop input");
    }
    let release = match input {
        DesktopInput::Key {
            code,
            extended,
            keysym,
            down: true,
        } => DesktopInput::Key {
            code,
            extended,
            keysym,
            down: false,
        },
        DesktopInput::Pointer { x, y, buttons } if buttons != 0 => {
            DesktopInput::Pointer { x, y, buttons: 0 }
        }
        _ => return Err("Expected a key or pointer press"),
    };
    let permit = sender
        .clone()
        .try_reserve_owned()
        .map_err(|_| "Remote desktop input busy")?;
    sender
        .try_send(input)
        .map_err(|_| "Remote desktop input busy")?;
    Ok(Release(Some((permit, release))))
}

#[derive(Clone)]
pub struct Surface(DesktopHandle);

pub async fn attach(app: AppHandle, tab_id: String) -> Option<Surface> {
    if !app.supports_remote_desktop() {
        return None;
    }
    let state = app.state::<WorkspaceState>();
    let frames = state.desktop_frames.read().await;
    frames.get(&tab_id).cloned().map(Surface)
}

impl Surface {
    pub fn latency_ms(&self) -> Option<u32> {
        self.0.latency.ms()
    }

    pub fn generation(&self) -> u32 {
        self.0.generation
    }

    pub fn closed(&self) -> bool {
        self.0.closed.load(Ordering::Acquire) || self.0.input.is_closed()
    }

    // The sender belongs only to this handle's generation, even across a reconnect.
    pub fn hold(&self, input: DesktopInput) -> Result<Release, &'static str> {
        if self.closed() {
            return Err("Remote desktop disconnected");
        }
        hold(&self.0.input, input)
    }

    pub async fn apply_rdp_scale(&self, scale: u32) -> bool {
        if self.closed() || !crate::sessions::desktop::valid_rdp_scale(scale) {
            return false;
        }
        Self::apply_display(&self.0.input, |completion| DesktopInput::ApplyRdpScale {
            scale,
            completion,
        })
        .await
    }

    pub async fn apply_rdp_monitor_layout(
        &self,
        mode: &str,
        monitors: Vec<LocalMonitorSpec>,
        width: u16,
        height: u16,
    ) -> bool {
        if self.closed()
            || !matches!(mode, "single" | "dual" | "match-local")
            || width == 0
            || height == 0
        {
            return false;
        }
        Self::apply_display(&self.0.input, |completion| DesktopInput::SetMonitorLayout {
            mode: mode.to_owned(),
            monitors,
            width,
            height,
            completion,
        })
        .await
    }

    async fn apply_display(
        input: &tokio::sync::mpsc::Sender<DesktopInput>,
        command: impl FnOnce(tokio::sync::oneshot::Sender<bool>) -> DesktopInput,
    ) -> bool {
        let (completion, applied) = tokio::sync::oneshot::channel();
        if input.send(command(completion)).await.is_err() {
            return false;
        }
        matches!(
            tokio::time::timeout(std::time::Duration::from_secs(5), applied).await,
            Ok(Ok(true))
        )
    }

    pub fn send(&self, input: DesktopInput) -> Result<(), &'static str> {
        if !input.valid() {
            return Err("Invalid remote desktop input");
        }
        if self.closed() {
            return Err("Remote desktop disconnected");
        }
        self.0.input.try_send(input).map_err(|e| match e {
            tokio::sync::mpsc::error::TrySendError::Full(_) => "Remote desktop input busy",
            tokio::sync::mpsc::error::TrySendError::Closed(_) => "Remote desktop disconnected",
        })
    }

    pub async fn next_frame(&self, full: bool) -> Option<(FrameUpdate, std::time::Duration)> {
        loop {
            let notified = self.0.frame_ready.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.closed() {
                return None;
            }
            {
                let start = std::time::Instant::now();
                let mut frame = lock_frame(&self.0.frame);
                if frame.has_pending_packet(full) {
                    let (width, height) = frame.dimensions();
                    return Some((
                        FrameUpdate {
                            width,
                            height,
                            tiles: frame.take_tiles(full),
                        },
                        start.elapsed(),
                    ));
                }
            }
            notified.await;
        }
    }
}

#[derive(Default)]
pub struct DisplaySettings {
    pub view_mode: Option<String>,
    pub resolution: Option<String>,
    pub rdp_scale: Option<u32>,
    pub frame_rate: Option<u32>,
    pub retina_scale: Option<bool>,
    pub map_cmd_to_ctrl: Option<bool>,
    pub monitor_layout: Option<String>,
    pub graphics_mode: Option<String>,
}

pub async fn set_display(
    app: AppHandle,
    id: String,
    options: DisplaySettings,
) -> Result<serde_json::Value, crate::AppError> {
    if !app.supports_remote_desktop() {
        return Err(crate::AppError::Command(
            "Remote desktop requires FileTerm desktop".into(),
        ));
    }
    let _guard = super::lock_library_after_transfer_hydration(&app).await?;
    crate::services::profile_ops::set_desktop_display(
        &app,
        &id,
        options.view_mode,
        options.resolution,
        options.rdp_scale,
        options.frame_rate,
        options.retina_scale,
        options.map_cmd_to_ctrl,
        options.monitor_layout,
        options.graphics_mode,
    )?;
    super::get_workspace_snapshot_and_emit(&app).await
}

impl Surface {
    pub async fn offer_clipboard_files(
        &self,
        paths: Vec<std::path::PathBuf>,
    ) -> Result<usize, String> {
        if self.closed() || self.0.clipboard.is_none() {
            return Err("Remote clipboard unavailable".into());
        }
        let (completion, result) = tokio::sync::oneshot::channel();
        self.0
            .input
            .try_send(DesktopInput::OfferClipboardFiles { paths, completion })
            .map_err(|_| "Remote desktop input unavailable")?;
        tokio::time::timeout(std::time::Duration::from_secs(10), result)
            .await
            .map_err(|_| "Clipboard file offer timed out")?
            .map_err(|_| "Remote desktop disconnected")?
    }

    pub fn clipboard_files(&self) -> (u64, usize, Vec<RemoteClipboardFile>) {
        self.0
            .clipboard
            .as_ref()
            .and_then(|data| {
                data.lock()
                    .ok()
                    .map(|s| (s.version, s.offered_local_files, s.files.clone()))
            })
            .unwrap_or_default()
    }

    pub async fn download_clipboard_file(
        &self,
        version: u64,
        index: u32,
        target_path: std::path::PathBuf,
    ) -> Result<(), String> {
        if self.closed() {
            return Err("Remote desktop disconnected".into());
        }
        let (completion, result) = tokio::sync::oneshot::channel();
        self.0
            .input
            .try_send(DesktopInput::DownloadClipboardFile {
                version,
                index,
                target_path,
                completion,
            })
            .map_err(|_| "Remote desktop input unavailable")?;
        tokio::time::timeout(std::time::Duration::from_secs(120), result)
            .await
            .map_err(|_| "Clipboard file download timed out")?
            .map_err(|_| "Remote desktop disconnected")??;
        Ok(())
    }

    pub fn clipboard_snapshot(&self) -> Result<(u64, Option<String>), &'static str> {
        if self.closed() {
            return Err("Remote desktop disconnected");
        }
        let clipboard = self
            .0
            .clipboard
            .as_ref()
            .ok_or("Remote clipboard unavailable")?;
        let data = clipboard
            .lock()
            .map_err(|_| "Remote clipboard unavailable")?;
        Ok((data.version, data.text.clone()))
    }
}

pub async fn notify_session_shared_folders(app: &crate::runtime::AppHandle, profile_id: &str) {
    if !app.supports_remote_desktop() {
        return;
    }
    let state = app.state::<WorkspaceState>();
    let sessions: Vec<_> = state
        .desktop_frames
        .read()
        .await
        .values()
        .filter(|entry| entry.rdp_profile_id.as_deref() == Some(profile_id))
        .map(|entry| entry.input.clone())
        .collect();
    for input in sessions {
        let _ = input.send(DesktopInput::ReloadSharedFolders).await;
    }
}

impl Surface {
    pub fn share_statuses(&self) -> Vec<(String, &'static str, Option<u32>)> {
        self.0
            .rdp_shares
            .lock()
            .ok()
            .and_then(|s| s.clone())
            .map(|s| {
                s.statuses()
                    .into_iter()
                    .map(|item: crate::sessions::desktop::RdpShareStatus| {
                        (item.folder_id, item.state, item.code)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub async fn next_audio(&self) -> Option<Vec<u8>> {
        use crate::sessions::desktop::lock_audio_queue;
        loop {
            let notified = self.0.audio_ready.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.closed() {
                return None;
            }
            {
                let mut queue = lock_audio_queue(&self.0.audio);
                if queue.has_pending() {
                    return Some(queue.take_packet(self.generation()));
                }
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    #[tokio::test]
    async fn display_change_waits_for_input_capacity_before_starting_ack_timeout() {
        use super::{DesktopInput, Surface};
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        tx.try_send(DesktopInput::Refresh).unwrap();
        let change = Surface::apply_display(&tx, |completion| DesktopInput::ApplyRdpScale {
            scale: 125,
            completion,
        });
        tokio::pin!(change);
        tokio::select! {
            biased;
            _ = &mut change => panic!("display request dropped on a full input queue"),
            event = rx.recv() => assert!(matches!(event, Some(DesktopInput::Refresh))),
        }
        let (ok, ()) = tokio::join!(change, async {
            let Some(DesktopInput::ApplyRdpScale {
                scale: 125,
                completion,
            }) = rx.recv().await
            else {
                panic!("missing display change");
            };
            completion.send(true).unwrap();
        });
        assert!(ok);
        drop(rx);
        assert!(!Surface::apply_display(&tx, |_| DesktopInput::Refresh).await);
    }

    #[test]
    fn movement_cannot_starve_release() {
        use super::{hold, DesktopInput};
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        let mut release = hold(
            &tx,
            DesktopInput::Pointer {
                x: 1,
                y: 2,
                buttons: 1,
            },
        )
        .unwrap();
        assert!(tx.try_send(DesktopInput::Refresh).is_err());
        release.pointer_position(8, 9);
        drop(release);
        assert!(matches!(
            rx.try_recv(),
            Ok(DesktopInput::Pointer { buttons: 1, .. })
        ));
        assert!(matches!(
            rx.try_recv(),
            Ok(DesktopInput::Pointer {
                x: 8,
                y: 9,
                buttons: 0
            })
        ));
    }
    #[test]
    fn standalone_runtime_requires_an_explicit_native_host() {
        let dir = std::env::temp_dir();
        let runtime = StandaloneRuntime::new(dir.clone(), dir.clone(), dir);
        let web = AppHandle::from_web(runtime.clone());
        let gpui = AppHandle::from_gpui(runtime);
        assert!(web.is_standalone() && gpui.is_standalone());
        assert!(web.is_web() && !gpui.is_web());
        assert!(!web.supports_remote_desktop());
        assert!(gpui.supports_remote_desktop());
    }
}
