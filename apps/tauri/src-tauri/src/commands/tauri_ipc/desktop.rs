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
#[allow(clippy::too_many_arguments)]
pub async fn app_set_desktop_display(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    view_mode: Option<String>,
    resolution: Option<String>,
    rdp_scale: Option<u32>,
    frame_rate: Option<u32>,
    retina_scale: Option<bool>,
    map_cmd_to_ctrl: Option<bool>,
    monitor_layout: Option<String>,
) -> Result<(), AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let _guard = super::super::lock_library_after_transfer_hydration(&app).await?;
    crate::services::profile_ops::set_desktop_display(
        &app,
        &profile_id,
        view_mode,
        resolution,
        rdp_scale,
        frame_rate,
        retina_scale,
        map_cmd_to_ctrl,
        monitor_layout,
    )?;
    super::super::get_workspace_snapshot_and_emit(&app).await?;
    Ok(())
}

#[tauri::command]
pub async fn app_apply_rdp_scale(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    scale: u32,
) -> Result<bool, AppError> {
    check_window(&window)?;
    if !crate::sessions::desktop::valid_rdp_scale(scale) {
        return Err(AppError::Command("Invalid Windows display scaling".into()));
    }
    let app = crate::runtime_app(&app);
    let trace = |level: &str, scope: &str, stage: &str| {
        crate::services::logging::session(
            &app,
            level,
            scope,
            &tab_id,
            format!("display-scale {stage} scale={scale} generation={generation}"),
        );
    };
    trace("INFO", "rdp", "ipc-received");
    let state = app.state::<WorkspaceState>();
    let session = state
        .desktop_frames
        .read()
        .await
        .get(&tab_id)
        .filter(|session| session.generation == generation)
        .cloned();
    let Some(session) = session else {
        trace("WARN", "rdp", "session-missing");
        return Ok(false);
    };
    let (completion, applied) = tokio::sync::oneshot::channel();
    if session
        .input
        .try_send(DesktopInput::ApplyRdpScale { scale, completion })
        .is_err()
    {
        trace("WARN", "rdp", "queue-rejected");
        return Ok(false);
    }
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), applied).await;
    match result {
        Ok(Ok(true)) => trace("INFO", "app:rdp", "confirmed"),
        Ok(Ok(false)) => trace("WARN", "rdp", "not-applied"),
        Ok(Err(_)) => trace("WARN", "rdp", "worker-stopped"),
        Err(_) => trace("WARN", "rdp", "timed-out"),
    };
    Ok(matches!(result, Ok(Ok(true))))
}

#[tauri::command]
pub async fn app_set_desktop_capabilities(
    app: AppHandle,
    window: WebviewWindow,
    webcodecs_h264: bool,
) -> Result<(), AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    state
        .webcodecs_h264
        .store(webcodecs_h264, std::sync::atomic::Ordering::Release);
    crate::services::logging::info(
        &app,
        "desktop",
        format!("renderer capabilities webcodecs_h264={webcodecs_h264}"),
    );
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
    let (gpu_active, gpu_packet) = {
        let mut queue = crate::sessions::desktop::lock_gpu_queue(&session.gpu_queue);
        (queue.is_active(), queue.take_packet(session.generation))
    };
    if !gpu_packet.is_empty() {
        session.gpu_drained.notify_one();
        return Ok(Response::new(gpu_packet));
    }
    if gpu_active {
        return Ok(Response::new(Vec::new()));
    }
    let packet = crate::sessions::desktop::lock_frame(&session.frame)
        .packet(session.generation, full || generation != session.generation);
    Ok(Response::new(packet))
}

#[tauri::command]
pub async fn app_wait_desktop_frame(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    timeout_ms: Option<u64>,
) -> Result<bool, AppError> {
    check_window(&window)?;
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    let session = state.desktop_frames.read().await.get(&tab_id).cloned();
    let Some(session) = session else {
        return Ok(false);
    };
    if session.closed.load(std::sync::atomic::Ordering::Acquire) {
        return Ok(false);
    }
    let has_pending = || {
        let gpu_queue = crate::sessions::desktop::lock_gpu_queue(&session.gpu_queue);
        if gpu_queue.is_active() {
            return gpu_queue.has_pending();
        }
        drop(gpu_queue);
        session.generation != generation
            || crate::sessions::desktop::lock_frame(&session.frame).has_pending_packet(false)
    };
    let notified = session.frame_ready.notified();
    tokio::pin!(notified);
    notified.as_mut().enable();
    if has_pending() {
        return Ok(true);
    }
    if session.closed.load(std::sync::atomic::Ordering::Acquire) {
        return Ok(false);
    }
    let wait = std::time::Duration::from_millis(timeout_ms.unwrap_or(250).min(1000));
    let _ = tokio::time::timeout(wait, notified).await;
    Ok(!session.closed.load(std::sync::atomic::Ordering::Acquire) && has_pending())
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
        .text
        .clone();
    Ok(text)
}
