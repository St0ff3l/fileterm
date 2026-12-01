use tauri::{ipc::Response, AppHandle, WebviewWindow};

use crate::{services::workspace::WorkspaceState, sessions::desktop::DesktopInput, AppError};

fn check_window(window: &WebviewWindow) -> Result<(), AppError> {
    if window.label() != "main" {
        return Err(AppError::Command(
            "Remote desktop requires the main window".into(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn app_read_desktop_frame(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    full: bool,
) -> Result<Response, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state.desktop_frames.read().await.get(&tab_id).cloned();
    let Some(session) = session else {
        return Ok(Response::new(Vec::<u8>::new()));
    };
    let packet = session
        .frame
        .lock()
        .await
        .packet(full || generation != session.generation);
    if packet.is_empty() {
        return Ok(Response::new(packet));
    }
    let mut bytes = Vec::with_capacity(4 + packet.len());
    bytes.extend_from_slice(&session.generation.to_le_bytes());
    bytes.extend_from_slice(&packet);
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn app_send_desktop_input(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    input: DesktopInput,
) -> Result<(), AppError> {
    check_window(&window)?;
    if !input.valid() {
        return Err(AppError::Command("Invalid remote desktop input".into()));
    }
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|s| s.generation == generation)
        .cloned()
        .ok_or_else(|| AppError::Command("Remote desktop disconnected".into()))?;
    tokio::time::timeout(
        std::time::Duration::from_millis(500),
        session.input.send(input),
    )
    .await
    .map_err(|_| AppError::Command("Remote desktop input busy".into()))?
    .map_err(|_| AppError::Command("Remote desktop disconnected".into()))
}

#[tauri::command]
pub async fn app_read_desktop_clipboard(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
) -> Result<Option<String>, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let clipboard = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|s| s.generation == generation)
        .and_then(|s| s.clipboard.clone())
        .ok_or_else(|| AppError::Command("Remote clipboard is unavailable".into()))?;
    let text = clipboard
        .lock()
        .map_err(|_| AppError::Command("Remote clipboard is unavailable".into()))?
        .clone();
    Ok(text)
}
