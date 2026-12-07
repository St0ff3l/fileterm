use tauri::{ipc::Response, AppHandle, WebviewWindow};

use crate::{services::workspace::WorkspaceState, sessions::desktop::DesktopInput, AppError};

const INCOMPRESSIBLE_DEFLATE_COOLDOWN: u8 = 4;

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
    graphics_mode: Option<String>,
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
        graphics_mode,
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
        return Err(AppError::Command("Invalid remote desktop scaling".into()));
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
    deflate_raw: Option<bool>,
) -> Result<(), AppError> {
    check_window(&window)?;
    let deflate_raw = deflate_raw.unwrap_or(false);
    let app = crate::runtime_app(&app);
    let state = app.state::<WorkspaceState>();
    state
        .webcodecs_h264
        .store(webcodecs_h264, std::sync::atomic::Ordering::Release);
    state
        .desktop_deflate_raw
        .store(deflate_raw, std::sync::atomic::Ordering::Release);
    crate::services::logging::info(
        &app,
        "desktop",
        format!("renderer capabilities webcodecs_h264={webcodecs_h264} deflate_raw={deflate_raw}"),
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
    let (gpu_active, gpu_packet, has_bitmap_rgba) = {
        let mut queue = crate::sessions::desktop::lock_gpu_queue(&session.gpu_queue);
        let active = queue.is_active();
        let (packet, has_bitmap) = queue.take_packet_for_ipc(session.generation);
        (active, packet, has_bitmap)
    };
    if !gpu_packet.is_empty() {
        session.gpu_drained.notify_one();
        let packet = if has_bitmap_rgba
            && state
                .desktop_deflate_raw
                .load(std::sync::atomic::Ordering::Acquire)
            && gpu_packet.len() >= 12 + crate::sessions::desktop::MIN_COMPRESS_BODY_BYTES
        {
            let skip_deflate = session
                .deflate_skip_remaining
                .try_update(
                    std::sync::atomic::Ordering::AcqRel,
                    std::sync::atomic::Ordering::Acquire,
                    |remaining| remaining.checked_sub(1),
                )
                .is_ok();
            if skip_deflate {
                gpu_packet
            } else {
                let (packet, compressed) = tokio::task::spawn_blocking(move || {
                    crate::sessions::desktop::compress_gpu_packet_with_result(gpu_packet)
                })
                .await
                .map_err(|_| AppError::Command("Failed to compress desktop frame".into()))?;
                if !compressed {
                    session.deflate_skip_remaining.store(
                        INCOMPRESSIBLE_DEFLATE_COOLDOWN,
                        std::sync::atomic::Ordering::Release,
                    );
                }
                packet
            }
        } else {
            gpu_packet
        };
        return Ok(Response::new(packet));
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
        crate::sessions::desktop::lock_frame(&session.frame)
            .has_pending_packet(session.generation != generation)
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

#[cfg(target_os = "windows")]
#[tauri::command]
pub async fn app_set_rdp_keyboard_capture(
    app: AppHandle,
    window: WebviewWindow,
    tab_id: String,
    generation: u32,
    capture: bool,
    map_win_to_ctrl: bool,
    on_release: tauri::ipc::Channel<bool>,
) -> Result<(), AppError> {
    use tauri::Manager;

    check_window(&window)?;
    let session = if capture {
        let state = app.state::<WorkspaceState>();
        let session = state
            .desktop_frames
            .read()
            .await
            .get(&tab_id)
            .filter(|session| session.generation == generation && session.rdp_profile_id.is_some())
            .cloned()
            .ok_or_else(|| AppError::Command("Remote desktop disconnected".into()))?;
        Some(session)
    } else {
        None
    };
    let (released, release) = tokio::sync::oneshot::channel();
    let (done, result) = tokio::sync::oneshot::channel();
    let main_window = window.clone();
    window
        .run_on_main_thread(move || {
            let result = if let Some(session) = session {
                main_window
                    .hwnd()
                    .map_err(|error| error.to_string())
                    .and_then(|hwnd| {
                        crate::rdp_keyboard::start(hwnd.0, session, map_win_to_ctrl, released)
                            .map_err(|error| error.to_string())
                    })
            } else {
                crate::rdp_keyboard::release();
                Ok(())
            };
            let _ = done.send(result);
        })
        .map_err(|error| AppError::Command(error.to_string()))?;
    result
        .await
        .map_err(|error| AppError::Command(error.to_string()))?
        .map_err(AppError::Command)?;
    if capture {
        crate::runtime::spawn(async move {
            if let Ok(leave_fullscreen) = release.await {
                let _ = on_release.send(leave_fullscreen);
            }
        });
    }
    Ok(())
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
