#[cfg(feature = "desktop")]
use crate::AppError;
pub use fileterm_runtime::commands::*;
#[cfg(feature = "desktop")]
use std::time::Duration;

/// Let a child-window close command resolve its IPC callback before destroying
/// the calling WebView. Destroying synchronously makes WebView2 report a
/// missing callback id and can leave renderer cleanup half-finished.
#[cfg(feature = "desktop")]
const CHILD_WINDOW_DESTROY_DELAY: Duration = Duration::from_millis(25);

#[cfg(feature = "desktop")]
pub mod tauri_ipc;

#[cfg(feature = "desktop")]
pub async fn app_open_window(
    app: tauri::AppHandle,
    input: OpenWindowInput,
) -> Result<(), AppError> {
    // WebView2 can deadlock when WebviewWindowBuilder is used from a
    // synchronous Tauri command on Windows. Keep the command asynchronous and
    // perform the blocking builder call on a worker thread so the native event
    // loop remains able to finish WebView2 initialization and service every
    // other invoke request.
    tauri::async_runtime::spawn_blocking(move || crate::open_child_window(&app, input))
        .await
        .map_err(|error| AppError::Window(format!("子窗口创建任务失败: {error}")))?
}

#[cfg(feature = "desktop")]
fn renderer_approved_close_should_destroy(window_label: &str) -> bool {
    window_label != "main"
}

#[cfg(feature = "desktop")]
fn destroy_child_window_after_invoke_reply(window: tauri::WebviewWindow) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(CHILD_WINDOW_DESTROY_DELAY).await;
        let _ = window.destroy();
    });
}

#[cfg(feature = "desktop")]
pub async fn app_window_action(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    action: String,
) -> Result<(), AppError> {
    use tauri::Emitter;
    match action.as_str() {
        "show" => {
            crate::show_window_with_session_lock(&app, &window).await?;
        }
        "lock-session" => {
            if window.label() != "main" {
                return Err(AppError::Window("只有主窗口可以锁定会话".into()));
            }
            crate::lock_session_windows(&app).await?;
        }
        "minimize" => {
            let _ = window.minimize();
        }
        "toggle-maximize" => {
            if let Ok(true) = window.is_maximized() {
                let _ = window.unmaximize();
            } else {
                let _ = window.maximize();
            }
            let _ = app.emit(
                "app:window-maximized-change",
                window.is_maximized().unwrap_or(false),
            );
        }
        "close" => {
            if !renderer_approved_close_should_destroy(window.label()) {
                // Match Electron: closing the last workspace item requests a
                // normal main-window close. The CloseRequested guard decides
                // whether to hide to tray, quit, or cancel.
                let _ = window.close();
            } else {
                // A child renderer has already approved this close. Destroy it
                // after this command's invoke reply so WebView2 does not try to
                // resolve the callback in an already-destroyed renderer.
                crate::resolve_file_editor_close(&app, &window);
                destroy_child_window_after_invoke_reply(window);
            }
        }
        "hide" => {
            crate::hide_main_window_and_children(&app);
        }
        "request-quit" => {
            crate::request_main_window_close(&app, true);
        }
        "reload" => {
            window
                .reload()
                .map_err(|error| AppError::Window(error.to_string()))?;
        }
        "toggle-devtools" => {
            #[cfg(debug_assertions)]
            {
                if window.is_devtools_open() {
                    window.close_devtools();
                } else {
                    window.open_devtools();
                }
            }
            #[cfg(not(debug_assertions))]
            {
                let _ = window;
            }
        }
        "request-close-window" => crate::request_close_focused_window(&app),
        "quit" => quit_application(&app).await?,
        _ => {}
    }
    Ok(())
}

#[cfg(feature = "desktop")]
pub(crate) async fn quit_application(app: &tauri::AppHandle) -> Result<(), AppError> {
    use tauri::Manager;

    let quit_registry = app.state::<crate::QuitPreparationRegistry>();
    if !quit_registry.try_begin() {
        return Ok(());
    }
    let locked = app
        .state::<crate::SessionLockRegistry>()
        .data
        .lock()
        .map_or(true, |state| state.locked);
    let has_editors = app
        .webview_windows()
        .keys()
        .any(|label| label.starts_with("file-editor-"));
    if crate::locked_quit_needs_editor_review(locked, has_editors) {
        quit_registry.cancel();
        crate::show_main_window(app);
        return Err(AppError::Window("请先解锁，再确认独立编辑器并退出".into()));
    }
    let editors_approved = match crate::request_file_editors_for_quit(app).await {
        Ok(approved) => approved,
        Err(error) => {
            quit_registry.cancel();
            return Err(error);
        }
    };
    if !editors_approved {
        quit_registry.cancel();
        return Ok(());
    }
    let runtime_app = crate::runtime_app(app);
    // Persist paused checkpoints so transfers remain resumable after exit.
    if let Err(error) = crate::services::transfers::shutdown(&runtime_app).await {
        quit_registry.cancel();
        return Err(error);
    }
    shutdown_session_workers(&runtime_app).await;
    // 清除持久化的 home tab UI 状态，确保下次启动只恢复一个默认新建标签页，
    // 而不是上一次退出前残留的所有 home tab。失败仅记录警告，不阻断退出。
    if let Err(error) = app_remove_ui_state_item(runtime_app.clone(), "main.tab-ui".to_string()) {
        crate::services::logging::warn(
            &runtime_app,
            "workspace",
            format!("failed to clear home tab ui state on quit: {error}"),
        );
    }
    app.exit(0);
    Ok(())
}

#[cfg(feature = "desktop")]
pub fn app_is_window_maximized(window: tauri::WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[cfg(feature = "desktop")]
pub fn app_cancel_file_editor_close(app: tauri::AppHandle, window: tauri::WebviewWindow) {
    crate::cancel_file_editor_close(&app, &window);
}

#[cfg(feature = "desktop")]
pub fn app_show_window_menu(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    menu_type: String,
    x: f64,
    y: f64,
) -> Result<(), AppError> {
    crate::show_window_context_menu(&app, &window, menu_type.parse()?, x, y)
}

#[cfg(all(test, feature = "desktop"))]
mod window_lifecycle_tests {
    use super::renderer_approved_close_should_destroy;

    #[test]
    fn main_window_close_keeps_the_lifecycle_guard() {
        assert!(!renderer_approved_close_should_destroy("main"));
        assert!(renderer_approved_close_should_destroy(
            "file-editor-local-1"
        ));
        assert!(renderer_approved_close_should_destroy("connection-manager"));
    }
}
