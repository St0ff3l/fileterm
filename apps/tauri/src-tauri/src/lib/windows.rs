pub fn open_child_window(app: &AppHandle, input: OpenWindowInput) -> Result<(), AppError> {
    let locked = {
        let registry = app.state::<SessionLockRegistry>();
        let state = registry
            .data
            .lock()
            .map_err(|error| AppError::Window(error.to_string()))?;
        state.locked
    };
    if locked {
        show_main_window(app);
        return Err(AppError::Window("会话已锁定，请先解锁".into()));
    }
    if app
        .state::<QuitPreparationRegistry>()
        .in_progress
        .load(Ordering::Acquire)
    {
        return Err(AppError::Window("正在确认退出，请稍后重试".into()));
    }
    if input.kind == "file-editor"
        && input.source.as_deref() == Some("remote")
        && input.tab_id.as_deref().is_none_or(str::is_empty)
    {
        return Err(AppError::Window(
            "远程文件编辑器缺少会话标识，已阻止打开".to_string(),
        ));
    }

    let label = window_label(&input);
    if let Some(window) = app.get_webview_window(&label) {
        // Reuse the form window and navigate only when its mode/id changes.
        // Native window destruction is asynchronous on macOS and
        // Windows; rebuilding synchronously used to race with label removal,
        // leaving an old form/listener alive and making SSH prompts appear
        // intermittently.
        if matches!(
            input.kind.as_str(),
            "connection-form" | "command-form" | "proxy-form" | "tunnel-form"
        ) {
            let current_url = window
                .url()
                .map_err(|error| AppError::Window(error.to_string()))?;
            let target_url = current_url
                .join(&window_url(&input).to_string())
                .map_err(|error| AppError::Window(error.to_string()))?;
            if current_url == target_url {
                center_child_window_on_main(app, &window);
                restore_window(app, &window, true);
                return Ok(());
            }
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);
            let window_to_navigate = window.clone();
            let app_for_navigation = app.clone();
            app.run_on_main_thread(move || {
                let registry = app_for_navigation.state::<SessionLockRegistry>();
                let result = registry
                    .data
                    .lock()
                    .map_err(|error| AppError::Window(error.to_string()))
                    .and_then(|state| {
                        if state.locked
                            || app_for_navigation
                                .state::<QuitPreparationRegistry>()
                                .in_progress
                                .load(Ordering::Acquire)
                        {
                            return Err(AppError::Window("窗口请求已因锁屏或退出失效".into()));
                        }
                        window_to_navigate
                            .hide()
                            .and_then(|()| window_to_navigate.navigate(target_url))
                            .map_err(|error| AppError::Window(error.to_string()))
                    });
                let _ = sender.send(result);
            })
            .map_err(|error| AppError::Window(error.to_string()))?;
            if let Err(error) = receiver
                .recv()
                .map_err(|error| AppError::Window(error.to_string()))?
            {
                restore_window(app, &window, true);
                return Err(error);
            }
            center_child_window_on_main(app, &window);
            // The new renderer reveals the window after its form is ready.
            crate::services::logging::debug(
                &crate::runtime_app(app),
                "window",
                format!("navigated existing label={label} kind={}", input.kind),
            );
            return Ok(());
        } else {
            crate::services::logging::debug(
                &crate::runtime_app(app),
                "window",
                format!("focus existing label={label} kind={}", input.kind),
            );
            center_child_window_on_main(app, &window);
            restore_window(app, &window, true);
            return Ok(());
        }
    }

    let (title, width, height, min_width, min_height, decorations) = match input.kind.as_str() {
        // Manager windows render their own title bar. Keep the native frame
        // disabled so macOS does not add a second traffic-light row above it.
        "connection-manager" => ("连接管理器", 860.0, 680.0, 760.0, 520.0, false),
        "command-manager" => ("命令管理器", 860.0, 680.0, 760.0, 620.0, false),
        "connection-form" => ("连接", 860.0, 680.0, 760.0, 620.0, false),
        "command-form" => ("命令", 860.0, 680.0, 760.0, 620.0, false),
        "proxy-form" => ("代理与隧道", 860.0, 680.0, 760.0, 620.0, false),
        "tunnel-form" => ("隧道配置", 860.0, 680.0, 760.0, 620.0, false),
        "file-editor" => ("编辑文件", 1220.0, 780.0, 1040.0, 620.0, false),
        _ => return Ok(()),
    };

    let transparent = child_window_should_be_transparent(
        std::env::consts::OS,
        decorations,
        crate::commands::app_get_linux_window_corner_style() == "rounded",
    );
    let background_color = if transparent {
        Color(0, 0, 0, 0)
    } else {
        Color(21, 21, 21, 255)
    };

    let desired = LogicalSize::new(width, height);
    let minimum = LogicalSize::new(min_width, min_height);
    let (size, minimum) = app
        .get_webview_window("main")
        .and_then(|window| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .map(|monitor| {
            let (_, area) = monitor_work_area(&monitor);
            fit_window_size(desired, minimum, area.to_logical(monitor.scale_factor()))
        })
        .unwrap_or((desired, minimum));

    let builder = WebviewWindowBuilder::new(app, &label, window_url(&input))
        .title(title)
        .inner_size(size.width, size.height)
        .min_inner_size(minimum.width, minimum.height);
    let builder = if is_wayland() {
        builder
    } else {
        builder.center()
    };
    let window = builder
        .decorations(decorations)
        // Match Electron's `show: false` + `ready-to-show` lifecycle. Wry
        // otherwise shows a transparent native frame before React and the
        // theme bootstrap have painted, which flashes twice on Windows.
        .transparent(transparent)
        .background_color(background_color)
        .shadow(true)
        .visible(false)
        .build()
        .map_err(|error| {
            crate::services::logging::error(
                &crate::runtime_app(app),
                "window",
                format!(
                    "create failed label={label} kind={} error={error}",
                    input.kind
                ),
            );
            AppError::Window(error.to_string())
        })?;
    let locked_or_quitting = app
        .state::<SessionLockRegistry>()
        .data
        .lock()
        .map_or(true, |state| state.locked)
        || app
            .state::<QuitPreparationRegistry>()
            .in_progress
            .load(Ordering::Acquire);
    if locked_or_quitting {
        let _ = window.destroy();
        return Err(AppError::Window("窗口请求已因锁屏或退出失效".into()));
    }
    center_child_window_on_main(app, &window);
    #[cfg(target_os = "linux")]
    crate::linux_renderer::attach(&window);
    watch_window_display_changes(&window, LogicalSize::new(min_width, min_height));
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let variant = crate::commands::app_get_ui_preferences(crate::runtime_app(app))?.app_icon;
        crate::app_icon::set_window_icon(&window, &variant).map_err(AppError::Window)?;
    }
    #[cfg(target_os = "windows")]
    {
        prefer_windows_native_rounded_corners(&window);
        crate::desktop::track_webview_processes(&window);
    }
    crate::services::logging::info(
        &crate::runtime_app(app),
        "window",
        format!("created label={label} kind={}", input.kind),
    );
    if input.kind == "file-editor" {
        let editor_window = window.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if request_file_editor_close(editor_window.app_handle(), &editor_window) {
                    let _ = editor_window.emit("app:file-editor-close-request", ());
                }
            }
        });
    }
    Ok(())
}

fn open_child_window_from_native_event(app: &AppHandle, input: OpenWindowInput) {
    // Tauri/WebView2 documents the same Windows deadlock for synchronous
    // event handlers as for synchronous commands. Tray and native menu
    // callbacks therefore hand the blocking builder work to a worker thread.
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let kind = input.kind.clone();
        if let Err(error) = open_child_window(&app, input) {
            crate::services::logging::error(
                &crate::runtime_app(&app),
                "window",
                format!("native request failed kind={kind} error={error}"),
            );
        }
    });
}

/// Restores a window from either the hidden or minimized state. `show()` alone
/// does not reliably deminiaturize a GTK window, which leaves renderer-owned
/// confirmation dialogs invisible after a tray action on Linux.
#[cfg(target_os = "linux")]
fn restore_linux_gtk_window(app: &AppHandle<Wry>, window: &WebviewWindow<Wry>, focus: bool) {
    let label = window.label();
    match window.gtk_window() {
        Ok(gtk_window) => {
            // `present()` is only an activation request. Under GNOME/Wayland
            // it can be ignored for an iconified window when a tray menu does
            // not provide an activation token, so undo iconification first.
            // This is a native minimize restore, not a hide-to-tray path: the
            // application remains represented in the Dock throughout.
            gtk_window.deiconify();
            if focus {
                gtk_window.present_with_time(gtk::gdk::ffi::GDK_CURRENT_TIME as u32);
            }
        }
        Err(error) => crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("native GTK restore failed label={label}: {error}"),
        ),
    }
}

fn restore_window_on_main_thread(app: &AppHandle<Wry>, window: &WebviewWindow<Wry>, focus: bool) {
    let label = window.label();
    let registry = app.state::<SessionLockRegistry>();
    let mut session = registry
        .data
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if !session.allow_show(label, false) {
        return;
    }
    #[cfg(target_os = "linux")]
    restore_linux_gtk_window(app, window, focus);

    if let Err(error) = window.unminimize() {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("unminimize failed label={label}: {error}"),
        );
    }
    if let Err(error) = window.show() {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("show failed label={label}: {error}"),
        );
        return;
    }
    #[cfg(target_os = "windows")]
    if label == "main" {
        crate::services::logging::debug(
            &crate::runtime_app(app),
            "window",
            "main restore show dispatched",
        );
    }
    if focus {
        if let Err(error) = window.set_focus() {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("focus failed label={label}: {error}"),
            );
        }
    }
    let deferred = if label == "main" && !session.locked {
        session.deferred.drain().collect()
    } else {
        Vec::new()
    };
    drop(session);
    restore_session_windows(app, deferred);
}

fn restore_window(app: &AppHandle<Wry>, window: &WebviewWindow<Wry>, focus: bool) {
    let label = window.label().to_string();
    let restore_app = app.clone();
    let restore_window = window.clone();
    // GTK activation must happen on its main loop. Tray menu callbacks can
    // arrive on another thread; restoring there races with a minimized window
    // and leaves it hidden until the desktop shell activates it from the dock.
    if let Err(error) = window.run_on_main_thread(move || {
        restore_window_on_main_thread(&restore_app, &restore_window, focus);
    }) {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("schedule restore failed label={label}: {error}"),
        );
    }
}

pub(crate) fn show_main_window(app: &AppHandle<Wry>) {
    let hidden_labels = {
        let state = app.state::<HiddenWithMainRegistry>();
        let mut labels = state
            .labels
            .lock()
            .expect("hidden window registry lock poisoned");
        labels.drain().collect::<Vec<_>>()
    };

    if let Some(window) = app.get_webview_window("main") {
        restore_window(app, &window, true);
    } else {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "tray",
            "show requested without a main window",
        );
    }

    for label in hidden_labels {
        if label != "main" {
            if let Some(window) = app.get_webview_window(&label) {
                restore_window(app, &window, false);
            }
        }
    }
}

pub(crate) fn hide_main_window_and_children(app: &AppHandle<Wry>) {
    let mut hidden_labels = HashSet::new();
    for (label, window) in app.webview_windows() {
        if window.is_visible().unwrap_or(false) {
            match window.hide() {
                Ok(()) => {
                    hidden_labels.insert(label);
                }
                Err(error) => crate::services::logging::warn(
                    &crate::runtime_app(app),
                    "tray",
                    format!("hide failed label={label}: {error}"),
                ),
            }
        }
    }

    let state = app.state::<HiddenWithMainRegistry>();
    *state
        .labels
        .lock()
        .expect("hidden window registry lock poisoned") = hidden_labels;
}

fn toggle_main_window_visibility(app: &AppHandle<Wry>) {
    let should_hide = app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false)
    });
    if should_hide {
        hide_main_window_and_children(app);
    } else {
        show_main_window(app);
    }
}

fn should_restore_main_window_before_close_request(
    is_quit: bool,
    is_visible: bool,
    is_minimized: bool,
) -> bool {
    is_quit || !is_visible || is_minimized
}

pub(crate) fn request_main_window_close(app: &AppHandle<Wry>, is_quit: bool) {
    if let Some(window) = app.get_webview_window("main") {
        // Desktop shells can send CloseRequested to an iconified window. We
        // cancel native close so the renderer can ask whether to hide or quit;
        // restore first so that confirmation is visible without another click.
        if should_restore_main_window_before_close_request(
            is_quit,
            window.is_visible().unwrap_or(true),
            window.is_minimized().unwrap_or(false),
        ) {
            // A tray action can arrive while every FileTerm window is hidden.
            // Restoring the app also brings back any child surfaces hidden
            // with the main window before their renderer-owned prompts run.
            show_main_window(app);
        }

        if let Err(error) = window.emit(
            "app:window-close-request",
            serde_json::json!({ "isQuit": is_quit }),
        ) {
            crate::services::logging::error(
                &crate::runtime_app(app),
                "tray",
                format!("close request delivery failed is_quit={is_quit}: {error}"),
            );
        }
    } else {
        crate::services::logging::error(
            &crate::runtime_app(app),
            "tray",
            "close requested without a main window",
        );
    }
}
