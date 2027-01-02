use std::{borrow::Cow, path::PathBuf};

use serde::Serialize;
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, WebviewWindow,
};

use crate::{
    services::{rdp_shared_folders, workspace::WorkspaceState},
    sessions::desktop::{lock_audio_queue, DesktopInput, LocalMonitorSpec, RdpShareStatus},
    AppError,
};

fn check_window(window: &WebviewWindow) -> Result<(), AppError> {
    if window.label() != "main" {
        return Err(AppError::Command(
            "Remote desktop requires the main window".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopClipboardFilePayload {
    pub index: u32,
    pub name: String,
    pub size: u64,
    pub is_directory: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopClipboardStatePayload {
    pub version: u64,
    pub text: Option<String>,
    pub files: Vec<DesktopClipboardFilePayload>,
    pub offered_local_files: usize,
    pub sync_supported: bool,
}

#[tauri::command]
pub async fn app_read_desktop_audio(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
) -> Result<Response, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned();
    let Some(session) = session else {
        return Ok(Response::new(Vec::<u8>::new()));
    };
    let packet = lock_audio_queue(&session.audio).take_packet(generation);
    Ok(Response::new(packet))
}

#[tauri::command]
pub async fn app_wait_desktop_audio(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    timeout_ms: Option<u64>,
) -> Result<bool, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned();
    let Some(session) = session else {
        return Ok(false);
    };
    if session.closed.load(std::sync::atomic::Ordering::Acquire) {
        return Ok(false);
    }
    let notified = session.audio_ready.notified();
    tokio::pin!(notified);
    notified.as_mut().enable();
    if lock_audio_queue(&session.audio).has_pending() {
        return Ok(true);
    }
    let wait = std::time::Duration::from_millis(timeout_ms.unwrap_or(250).min(1000));
    let _ = tokio::time::timeout(wait, notified).await;
    Ok(!session.closed.load(std::sync::atomic::Ordering::Acquire)
        && lock_audio_queue(&session.audio).has_pending())
}

#[tauri::command]
pub async fn app_get_desktop_clipboard_state(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
) -> Result<DesktopClipboardStatePayload, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned();
    let Some(clipboard) = session.and_then(|entry| entry.clipboard) else {
        return Ok(DesktopClipboardStatePayload {
            version: 0,
            text: None,
            files: Vec::new(),
            offered_local_files: 0,
            sync_supported: false,
        });
    };
    let snap = clipboard
        .lock()
        .map_err(|_| AppError::Command("Remote clipboard is unavailable".into()))?;
    Ok(DesktopClipboardStatePayload {
        version: snap.version,
        text: snap.text.clone(),
        files: snap
            .files
            .iter()
            .map(|file| DesktopClipboardFilePayload {
                index: file.index,
                name: file.name.clone(),
                size: file.size,
                is_directory: file.is_directory,
            })
            .collect(),
        offered_local_files: snap.offered_local_files,
        sync_supported: true,
    })
}

async fn offer_clipboard_paths(
    app: &crate::runtime::AppHandle,
    tab_id: &str,
    generation: u32,
    paths: Vec<PathBuf>,
) -> Result<usize, AppError> {
    if paths.is_empty() {
        return Ok(0);
    }
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned()
        .ok_or_else(|| AppError::Command("Remote desktop disconnected".into()))?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    session
        .input
        .send(DesktopInput::OfferClipboardFiles {
            paths,
            completion: tx,
        })
        .await
        .map_err(|_| AppError::Command("Remote desktop disconnected".into()))?;
    let result = tokio::time::timeout(std::time::Duration::from_secs(10), rx)
        .await
        .map_err(|_| AppError::Command("Clipboard file offer timed out".into()))?
        .map_err(|_| AppError::Command("Remote desktop disconnected".into()))?;
    result.map_err(AppError::Command)
}

#[tauri::command]
pub async fn app_pick_and_send_desktop_clipboard_files(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
) -> Result<usize, AppError> {
    check_window(&window)?;
    let Some(selected) = rfd::AsyncFileDialog::new().pick_files().await else {
        return Ok(0);
    };
    let paths: Vec<PathBuf> = selected
        .into_iter()
        .map(|item| item.path().to_path_buf())
        .collect();
    let app = crate::runtime_app(&app);
    offer_clipboard_paths(&app, &tab_id, generation, paths).await
}

#[tauri::command]
pub async fn app_send_desktop_clipboard_files(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    paths: Vec<String>,
) -> Result<usize, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    offer_clipboard_paths(&app, &tab_id, generation, paths).await
}

#[tauri::command]
pub async fn app_download_desktop_clipboard_file(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    index: u32,
) -> Result<Option<String>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned()
        .ok_or_else(|| AppError::Command("Remote desktop disconnected".into()))?;
    let (version, default_name) = session
        .clipboard
        .as_ref()
        .and_then(|clip| clip.lock().ok())
        .and_then(|snap| {
            snap.files
                .iter()
                .find(|file| file.index == index && !file.is_directory)
                .map(|file| (snap.version, file.name.clone()))
        })
        .ok_or_else(|| AppError::Command("Remote clipboard file list changed".into()))?;
    let Some(target) = rfd::AsyncFileDialog::new()
        .set_file_name(&default_name)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    session
        .input
        .send(DesktopInput::DownloadClipboardFile {
            version,
            index,
            target_path: target.path().to_path_buf(),
            completion: tx,
        })
        .await
        .map_err(|_| AppError::Command("Remote desktop disconnected".into()))?;
    let saved = tokio::time::timeout(std::time::Duration::from_secs(120), rx)
        .await
        .map_err(|_| AppError::Command("Clipboard file download timed out".into()))?
        .map_err(|_| AppError::Command("Remote desktop disconnected".into()))?
        .map_err(AppError::Command)?;
    Ok(Some(saved))
}

#[tauri::command]
pub fn app_copy_desktop_screenshot(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<(), AppError> {
    check_window(&window)?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Command("Invalid screenshot payload".into()));
    };
    if bytes.len() < 8 {
        return Err(AppError::Command("Screenshot payload too short".into()));
    }
    let width = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    let height = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let expected = width
        .checked_mul(height)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| AppError::Command("Invalid screenshot dimensions".into()))?;
    if width == 0 || height == 0 || width > 8192 || height > 4320 || bytes.len() != 8 + expected {
        return Err(AppError::Command("Invalid screenshot dimensions".into()));
    }
    let mut clipboard =
        arboard::Clipboard::new().map_err(|error| AppError::Clipboard(error.to_string()))?;
    clipboard
        .set_image(arboard::ImageData {
            width,
            height,
            bytes: Cow::Borrowed(&bytes[8..]),
        })
        .map_err(|error| AppError::Clipboard(error.to_string()))
}

#[tauri::command]
pub async fn app_save_desktop_screenshot(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<Option<String>, AppError> {
    check_window(&window)?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Command("Invalid PNG screenshot payload".into()));
    };
    if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
        return Err(AppError::Command("Invalid PNG screenshot size".into()));
    }
    let bytes = bytes.clone();
    let suggested = request
        .headers()
        .get("x-file-name")
        .and_then(|value| value.to_str().ok())
        .map(|raw| {
            raw.chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
                .collect::<String>()
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "remote-desktop.png".to_string());
    let Some(target) = rfd::AsyncFileDialog::new()
        .add_filter("PNG", &["png"])
        .set_file_name(&suggested)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    std::fs::write(target.path(), &bytes).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(Some(target.path().to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn app_list_rdp_shared_folders(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
) -> Result<Vec<rdp_shared_folders::RdpSharedFolder>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    rdp_shared_folders::list_for_profile(&app, &profile_id)
}

use super::super::native_desktop::notify_session_shared_folders;

#[tauri::command]
pub(crate) async fn app_get_rdp_share_status(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
) -> Result<Vec<RdpShareStatus>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let frames = state.desktop_frames.read().await;
    Ok(frames
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .and_then(|entry| entry.rdp_shares.lock().ok()?.clone())
        .map(|handle| handle.statuses())
        .unwrap_or_default())
}

async fn can_pick_share(state: &WorkspaceState, tab_id: &str, profile_id: &str) -> bool {
    if state.active_tab_id.read().await.as_deref() != Some(tab_id) {
        return false;
    }
    if !state.tabs.read().await.iter().any(|tab| {
        tab.id == tab_id
            && tab.profile_id == profile_id
            && tab.session_type == "rdp"
            && !tab.is_background
    }) {
        return false;
    }
    !state
        .sessions
        .read()
        .await
        .get(tab_id)
        .is_some_and(|s| s.rdp_standard_security == Some(true))
}

#[tauri::command]
pub async fn app_add_rdp_shared_folder(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    tab_id: String,
) -> Result<Vec<rdp_shared_folders::RdpSharedFolder>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    if !can_pick_share(&state, &tab_id, &profile_id).await {
        return rdp_shared_folders::list_for_profile(&app, &profile_id);
    }
    let generation = || async {
        state
            .desktop_frames
            .read()
            .await
            .get(&tab_id)
            .map(|frame| frame.generation)
    };
    let original = generation().await;
    let selected = rfd::AsyncFileDialog::new().pick_folders().await;
    let Some(selected) = selected else {
        return rdp_shared_folders::list_for_profile(&app, &profile_id);
    };
    if !can_pick_share(&state, &tab_id, &profile_id).await || generation().await != original {
        return rdp_shared_folders::list_for_profile(&app, &profile_id);
    }
    let folders = rdp_shared_folders::add_folders(
        &app,
        &profile_id,
        selected
            .into_iter()
            .map(|folder| folder.path().to_path_buf())
            .collect(),
    )?;
    notify_session_shared_folders(&app, &profile_id).await;
    Ok(folders)
}

#[tauri::command]
pub async fn app_remove_rdp_shared_folder(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    folder_id: String,
) -> Result<Vec<rdp_shared_folders::RdpSharedFolder>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let folders = rdp_shared_folders::remove_folder(&app, &profile_id, &folder_id)?;
    notify_session_shared_folders(&app, &profile_id).await;
    Ok(folders)
}

#[tauri::command]
pub async fn app_set_rdp_shared_folder_read_only(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    folder_id: String,
    read_only: bool,
) -> Result<Vec<rdp_shared_folders::RdpSharedFolder>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let folders = rdp_shared_folders::set_read_only(&app, &profile_id, &folder_id, read_only)?;
    notify_session_shared_folders(&app, &profile_id).await;
    Ok(folders)
}

#[tauri::command]
pub async fn app_apply_rdp_monitor_layout(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    mode: String,
    width: u16,
    height: u16,
) -> Result<bool, AppError> {
    check_window(&window)?;
    if !matches!(mode.as_str(), "single" | "dual" | "match-local") {
        return Err(AppError::Command("Invalid monitor layout mode".into()));
    }
    let current = window.current_monitor().ok().flatten();
    let monitors: Vec<LocalMonitorSpec> = window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let pos = monitor.position();
            let size = monitor.size();
            let scale_percent = (monitor.scale_factor() * 100.0).round() as u32;
            let is_primary = current.as_ref().is_some_and(|cur| {
                cur.position().x == pos.x
                    && cur.position().y == pos.y
                    && cur.size().width == size.width
                    && cur.size().height == size.height
            });
            LocalMonitorSpec {
                left: pos.x,
                top: pos.y,
                width: size.width,
                height: size.height,
                primary: is_primary,
                scale_percent: scale_percent.clamp(100, 500),
            }
        })
        .collect();
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|entry| entry.generation == generation)
        .cloned();
    let Some(session) = session else {
        return Ok(false);
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    if session
        .input
        .send(DesktopInput::SetMonitorLayout {
            mode,
            monitors,
            width,
            height,
            completion: tx,
        })
        .await
        .is_err()
    {
        return Ok(false);
    }
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), rx).await;
    Ok(matches!(result, Ok(Ok(true))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn share_picker_requires_the_original_foreground_rdp_tab() {
        let state = WorkspaceState::default();
        *state.active_tab_id.write().await = Some("desk".into());
        state.tabs.write().await.push(
            serde_json::from_value(serde_json::json!({
                "id":"desk", "profileId":"p", "sessionType":"rdp", "title":"Demo",
                "layout":"desktop", "status":"idle"
            }))
            .unwrap(),
        );
        assert!(can_pick_share(&state, "desk", "p").await);
        assert!(!can_pick_share(&state, "desk", "other").await);
        *state.active_tab_id.write().await = Some("other".into());
        assert!(!can_pick_share(&state, "desk", "p").await);
        *state.active_tab_id.write().await = Some("desk".into());
        state.tabs.write().await[0].session_type = "vnc".into();
        assert!(!can_pick_share(&state, "desk", "p").await);
        state.tabs.write().await.clear();
        assert!(!can_pick_share(&state, "desk", "p").await);
    }
}
