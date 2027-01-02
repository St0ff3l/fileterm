#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(target_os = "linux")]
    let context = {
        use gtk::gdk::prelude::DisplayExtManual;
        // XWayland can inherit WAYLAND_DISPLAY. Cache GTK's choice on the UI thread.
        gtk::init().expect("failed to initialize GTK");
        if let Some(display) = gtk::gdk::Display::default() {
            let backend = display.backend();
            let _ = fileterm_runtime::WAYLAND_SESSION.set(backend.is_wayland());
            let _ = GTK_BACKEND.set(backend);
        }
        let mut context = context;
        if crate::commands::app_get_linux_window_corner_style() == "square" {
            for window in &mut context.config_mut().app.windows {
                window.transparent = false;
                window.background_color = Some(Color(21, 21, 21, 255));
            }
        }
        context
    };
    let builder = tauri::Builder::default();
    // Supported desktop packages share Tauri's signed updater.
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .setup(|app| {
            // Initialize the logger before migration so portable-root and
            // legacy-source decisions remain diagnosable on first launch.
            let runtime_app = crate::runtime_app(app.handle());
            crate::services::logging::init(&runtime_app);
            let migration_result = crate::storage::migrate_legacy_data_once(&runtime_app);
            // Install after `logging::init` so `LOG_DIRECTORY` is populated.
            // Captures panic location + payload for any spawned task that
            // panics (SSH worker, output pump, transfer service) — without
            // this, supervision code only sees a `JoinError` with no source
            // location and the panic site is lost.
            crate::services::logging::install_panic_hook();
            if let Err(error) = migration_result.as_ref() {
                crate::services::logging::error(
                    &runtime_app,
                    "storage",
                    format!("startup migration failed: {error}"),
                );
            }
            migration_result?;
            match crate::commands::app_get_ui_preferences(runtime_app.clone()) {
                Ok(preferences) => crate::services::logging::set_preferences(
                    preferences.basic_logging_enabled,
                    preferences.diagnostic_log_categories,
                ),
                Err(error) => crate::services::logging::warn(
                    &runtime_app,
                    "logging",
                    format!("unable to load log preferences: {error}"),
                ),
            }

            match crate::storage::ensure_portable_marker() {
                Ok(Some(marker)) => crate::services::logging::info(
                    &runtime_app,
                    "storage",
                    format!("portable marker ready path={}", marker.display()),
                ),
                Ok(None) => {}
                Err(error) => crate::services::logging::warn(
                    &runtime_app,
                    "storage",
                    format!("unable to persist portable marker: {error}"),
                ),
            }

            let executable = std::env::current_exe()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|error| format!("<unavailable:{error}>"));
            let portable_directory = crate::storage::portable_config_directory();
            let storage_mode = if portable_directory.is_some() {
                "portable"
            } else {
                "app-data"
            };
            let portable_directory = portable_directory
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "<none>".to_string());
            let app_data_directory = crate::storage::app_data_directory(&runtime_app)
                .map(|path| path.display().to_string())
                .unwrap_or_else(|error| format!("<unavailable:{error}>"));
            match crate::storage::storage_root(&runtime_app) {
                Ok(root) => crate::services::logging::info(
                    &runtime_app,
                    "storage",
                    format!(
                        "resolved mode={storage_mode} compiled_portable={} executable={executable} root={} portable_config={portable_directory} app_data={app_data_directory}",
                        crate::storage::is_compiled_portable_build(),
                        root.display()
                    ),
                ),
                Err(error) => crate::services::logging::error(
                    &runtime_app,
                    "storage",
                    format!(
                        "unable to resolve storage root mode={storage_mode} compiled_portable={} executable={executable} portable_config={portable_directory} app_data={app_data_directory}: {error}",
                        crate::storage::is_compiled_portable_build()
                    ),
                ),
            }
            crate::services::logging::info(
                &runtime_app,
                "app",
                format!(
                    "startup version={} platform={} arch={}",
                    app.package_info().version,
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ),
            );
            #[cfg(target_os = "linux")]
            crate::services::logging::info(
                &runtime_app,
                "window",
                format!(
                    "GTK backend={:?} corners={} dmabuf_override={}",
                    GTK_BACKEND.get(),
                    crate::commands::app_get_linux_window_corner_style(),
                    std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some()
                ),
            );
            app.manage(crate::services::WorkspaceState::default());
            let (session_locked, provisional) = crate::commands::app_get_security_settings(runtime_app.clone())
                .map(|settings| (settings.lock_enabled && settings.has_lock_password, false))
                .unwrap_or((true, true));
            app.manage(SessionLockRegistry::new(session_locked, provisional));
            app.manage(MainWindowGeometryPersistence::default());
            crate::services::serial_ports::start_watcher(&runtime_app);
            crate::services::mcp::start_runtime(&runtime_app)?;
            app.manage(FileEditorCloseRegistry::default());
            app.manage(QuitPreparationRegistry::default());
            app.manage(HiddenWithMainRegistry::default());

            let main_window = app
                .get_webview_window("main")
                .ok_or_else(|| "Failed to find main window".to_string())?;

            #[cfg(target_os = "linux")]
            crate::linux_renderer::start(&main_window);

            // ── Platform-specific window chrome ────────────────────────────
            // macOS: keep decorations + Overlay titleBarStyle so the traffic
            //        lights float over renderer content. AppKit control size
            //        and frames are calibrated before the renderer reveals it.
            // Windows/Linux: drop the OS frame so the renderer owns the
            // compact menu/title row. This also avoids a GTK titlebar above
            // the themed renderer menu on Linux.
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            {
                let _ = main_window.set_decorations(false);
            }

            #[cfg(target_os = "windows")]
            {
                prefer_windows_native_rounded_corners(&main_window);
                configure_windows_webview_zoom(&main_window);
                crate::desktop::track_webview_processes(&main_window);
                main_window
                    .set_icon(windows_icon_image().map_err(|error| error.to_string())?)
                    .map_err(|error| error.to_string())?;
            }

            #[cfg(target_os = "macos")]
            if let Err(error) = apply_macos_main_window_vibrancy(&main_window) {
                crate::services::logging::warn(
                    &runtime_app,
                    "window",
                    format!("failed to apply macOS main-window vibrancy: {error}"),
                );
            }

            let remember_window_size =
                crate::commands::app_get_ui_preferences(runtime_app.clone())
                    .map(|preferences| preferences.remember_window_size)
                    .unwrap_or(false);
            restore_main_window_geometry(app.handle(), &main_window, remember_window_size);
            watch_window_display_changes(
                &main_window,
                LogicalSize::new(MAIN_WINDOW_MIN_WIDTH, MAIN_WINDOW_MIN_HEIGHT),
            );

            let app_handle = app.handle().clone();
            let resized_window = main_window.clone();
            let last_maximized = AtomicBool::new(main_window.is_maximized().unwrap_or(false));
            main_window.on_window_event(move |event| match event {
                #[cfg(target_os = "windows")]
                WindowEvent::Focused(false) | WindowEvent::Destroyed => crate::rdp_keyboard::release(),
                WindowEvent::CloseRequested { api, .. } => {
                    crate::services::logging::info(
                        &crate::runtime_app(&app_handle),
                        "window",
                        "main close requested",
                    );
                    flush_main_window_geometry(&app_handle);
                    api.prevent_close();
                    request_main_window_close(&app_handle, false);
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    schedule_main_window_geometry_save(&app_handle);
                    if let Ok(maximized) = resized_window.is_maximized() {
                        let geometry = app_handle.state::<MainWindowGeometryPersistence>();
                        if !maximized
                            && geometry.tools_close_pending.load(Ordering::Relaxed)
                            && !resized_window.is_fullscreen().unwrap_or(true)
                            && geometry.tools_close_pending.swap(false, Ordering::Relaxed)
                            && resize_host_tools(&app_handle, &resized_window, 0, false, false).is_err()
                        {
                            geometry.tools_close_pending.store(true, Ordering::Relaxed);
                        }
                        if last_maximized.swap(maximized, Ordering::Relaxed) != maximized {
                            let _ = app_handle.emit("app:window-maximized-change", maximized);
                        }
                    }
                }
                _ => {}
            });

            // Native menu building. Keep shortcuts on the same main-side
            // lifecycle paths as Electron and build labels from persisted UI
            // preferences so the native chrome matches the renderer locale.
            let ui_preferences =
                crate::commands::app_get_ui_preferences(runtime_app.clone()).ok();
            let is_english = ui_preferences
                .as_ref()
                .is_some_and(|preferences| preferences.locale == "enUS");
            #[cfg(target_os = "macos")]
            let show_macos_menu_bar_icon = ui_preferences
                .as_ref()
                .map(|preferences| preferences.show_macos_menu_bar_icon)
                .unwrap_or(true);
            install_localized_application_menu(app.handle(), is_english)
                .map_err(|error| error.to_string())?;

            // Tray labels use the same persisted locale as the application
            // menu and are rebuilt when preferences change.
            let tray_menu =
                build_tray_menu(app.handle(), is_english).map_err(|error| error.to_string())?;

            #[cfg(target_os = "macos")]
            // tray-icon renders the source at 18 logical points on macOS.
            // Feed it the 36px Retina representation so the status item has
            // one physical source pixel per output pixel on @2x displays.
            let tray_icon = Image::from_bytes(include_bytes!("../../../../../assets/platform/icons/tray/macos/template@2x.png"))
                .map_err(|error| error.to_string())?;
            #[cfg(target_os = "windows")]
            let tray_icon = windows_icon_image().map_err(|error| error.to_string())?;
            #[cfg(target_os = "linux")]
            // Tauri embeds the first Linux bundle PNG as raw pixels. The
            // tray backend accepts 32bpp RGBA only, so use the checked-in
            // 8-bit source directly instead of the generated window icon.
            let tray_icon = Image::from_bytes(include_bytes!("../../icons/app/linux/32x32.png"))
                .map_err(|error| error.to_string())?;
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            let tray_icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| "Failed to load the default tray icon".to_string())?;

            let tray = TrayIconBuilder::with_id("main");
            let tray = if tray_icon_should_be_template(std::env::consts::OS) {
                tray.icon_templated(tray_icon)
            } else {
                tray.icon(tray_icon)
            };
            let _tray = tray
                .tooltip("FileTerm")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let Some(action) = tray_menu_action(event.id().as_ref()) else {
                        return;
                    };
                    crate::services::logging::info(
                        &crate::runtime_app(app),
                        "tray",
                        format!("menu action={action:?}"),
                    );
                    match action {
                        TrayMenuAction::OpenConnectionManager => {
                            open_child_window_from_native_event(
                                app,
                                OpenWindowInput {
                                    kind: "connection-manager".to_string(),
                                    mode: None,
                                    profile_id: None,
                                    command_id: None,
                                    folder_id: None,
                                    command: None,
                                    append_carriage_return: None,
                                    source: None,
                                    path: None,
                                    name: None,
                                    tab_id: None,
                                    encoding: None,
                                },
                            );
                        }
                        TrayMenuAction::OpenCommandManager => {
                            open_child_window_from_native_event(
                                app,
                                OpenWindowInput {
                                    kind: "command-manager".to_string(),
                                    mode: None,
                                    profile_id: None,
                                    command_id: None,
                                    folder_id: None,
                                    command: None,
                                    append_carriage_return: None,
                                    source: None,
                                    path: None,
                                    name: None,
                                    tab_id: None,
                                    encoding: None,
                                },
                            );
                        }
                        TrayMenuAction::ShowMain => show_main_window(app),
                        TrayMenuAction::RequestQuit => request_main_window_close(app, true),
                        TrayMenuAction::QuitDirectly => {
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move {
                                if let Err(error) = crate::commands::quit_application(&app).await {
                                    crate::services::logging::error(
                                        &crate::runtime_app(&app),
                                        "tray",
                                        format!("quit failed: {error}"),
                                    );
                                }
                            });
                        }
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        crate::services::logging::info(
                            &crate::runtime_app(tray.app_handle()),
                            "tray",
                            "left click toggle main window",
                        );
                        toggle_main_window_visibility(tray.app_handle());
                    }
                })
                .build(app)
                .map_err(|error| error.to_string())?;

            #[cfg(target_os = "macos")]
            if !show_macos_menu_bar_icon {
                _tray.set_visible(false).map_err(|error| error.to_string())?;
            }

            // 启动后仅在用户允许时触发更新检查。延迟 1s 让前端先完成
            // onUpdateStatus 订阅；updates::check 内部已有 single-flight
            // 互斥，用户在此期间手动点击"检查更新"会复用同一次结果。
            // 无法读取旧偏好时维持既有行为，默认检查更新。
            let auto_check_updates = crate::commands::app_get_ui_preferences(runtime_app.clone())
                .map(|preferences| preferences.auto_check_updates)
                .unwrap_or(true);
            if auto_check_updates {
                let startup_handle = runtime_app.clone();
                crate::runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    let _ = crate::services::updates::check(&startup_handle).await;
                });
            }

            #[cfg(target_os = "macos")]
            {
                // The config creates this window hidden. Read persisted zoom
                // and restore native geometry before the first visible frame.
                refresh_macos_titlebar_zoom(app.handle());
                install_macos_titlebar_observers(&main_window);
                if !calibrate_macos_traffic_lights(&main_window) {
                    crate::services::logging::warn(
                        &runtime_app,
                        "window",
                        "native titlebar unavailable before show",
                    );
                }
            }

            crate::services::tunnels::start_configured(&runtime_app);
            Ok(())
        })
        .on_menu_event(|app, event| {
            let action = event.id().as_ref();
            let locked = app
                .state::<SessionLockRegistry>()
                .data
                .lock()
                .map_or(true, |state| state.locked);
            if locked && !menu_action_allowed_while_locked(action) {
                show_main_window(app);
                return;
            }
            match action {
            #[cfg(target_os = "macos")]
            "about" => {
                if let Err(error) = crate::macos_icon::show_about_panel(app) {
                    crate::services::logging::warn(&crate::runtime_app(app), "app-icon", error);
                }
            }
            "new-connection" => {
                open_child_window_from_native_event(
                    app,
                    OpenWindowInput {
                        kind: "connection-form".to_string(),
                        mode: Some("create".to_string()),
                        profile_id: None,
                        command_id: None,
                        folder_id: None,
                        command: None,
                        append_carriage_return: None,
                        source: None,
                        path: None,
                        name: None,
                        tab_id: None,
                        encoding: None,
                    },
                );
            }
            "connection-manager" => {
                open_child_window_from_native_event(
                    app,
                    OpenWindowInput {
                        kind: "connection-manager".to_string(),
                        mode: None,
                        profile_id: None,
                        command_id: None,
                        folder_id: None,
                        command: None,
                        append_carriage_return: None,
                        source: None,
                        path: None,
                        name: None,
                        tab_id: None,
                        encoding: None,
                    },
                );
            }
            "command-manager" => {
                open_child_window_from_native_event(
                    app,
                    OpenWindowInput {
                        kind: "command-manager".to_string(),
                        mode: None,
                        profile_id: None,
                        command_id: None,
                        folder_id: None,
                        command: None,
                        append_carriage_return: None,
                        source: None,
                        path: None,
                        name: None,
                        tab_id: None,
                        encoding: None,
                    },
                );
            }
            "open-logs-directory" => {
                let _ = crate::commands::app_open_logs_directory(crate::runtime_app(app));
            }
            "view-reload" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.reload();
                }
            }
            "view-toggle-devtools" =>
            {
                #[cfg(debug_assertions)]
                if let Some(window) = focused_webview_window(app) {
                    if window.is_devtools_open() {
                        window.close_devtools();
                    } else {
                        window.open_devtools();
                    }
                }
            }
            "view-ui-zoom-in" => {
                let runtime_app = crate::runtime_app(app);
                if let Err(error) = crate::commands::app_adjust_ui_zoom(runtime_app.clone(), "in") {
                    crate::services::logging::warn(
                        &runtime_app,
                        "ui-preferences",
                        format!("failed to increase interface zoom: {error}"),
                    );
                }
            }
            "view-ui-zoom-out" => {
                let runtime_app = crate::runtime_app(app);
                if let Err(error) = crate::commands::app_adjust_ui_zoom(runtime_app.clone(), "out") {
                    crate::services::logging::warn(
                        &runtime_app,
                        "ui-preferences",
                        format!("failed to decrease interface zoom: {error}"),
                    );
                }
            }
            "view-ui-zoom-reset" => {
                let runtime_app = crate::runtime_app(app);
                if let Err(error) = crate::commands::app_adjust_ui_zoom(runtime_app.clone(), "reset")
                {
                    crate::services::logging::warn(
                        &runtime_app,
                        "ui-preferences",
                        format!("failed to reset interface zoom: {error}"),
                    );
                }
            }
            "view-ui-zoom-lock" => {
                let runtime_app = crate::runtime_app(app);
                if let Err(error) = crate::commands::app_toggle_ui_zoom_lock(runtime_app.clone()) {
                    crate::services::logging::warn(
                        &runtime_app,
                        "ui-preferences",
                        format!("failed to toggle interface zoom lock: {error}"),
                    );
                }
            }
            "view-terminal-zoom-in" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:terminal-zoom-request", "in");
                }
            }
            "view-terminal-zoom-out" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:terminal-zoom-request", "out");
                }
            }
            "view-terminal-zoom-reset" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:terminal-zoom-request", "reset");
                }
            }
            "view-terminal-zoom-lock" => {
                let runtime_app = crate::runtime_app(app);
                if let Err(error) =
                    crate::commands::app_toggle_terminal_zoom_lock(runtime_app.clone())
                {
                    crate::services::logging::warn(
                        &runtime_app,
                        "ui-preferences",
                        format!("failed to toggle terminal zoom lock: {error}"),
                    );
                }
            }
            "workspace-new-tab" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:new-tab-request", ());
                }
            }
            "view-split-vertical" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:split-pane-request", "row");
                }
            }
            "view-split-horizontal" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:split-pane-request", "column");
                }
            }
            "view-focus-pane-left" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:focus-pane-request", "left");
                }
            }
            "view-focus-pane-right" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:focus-pane-request", "right");
                }
            }
            "view-focus-pane-up" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:focus-pane-request", "up");
                }
            }
            "view-focus-pane-down" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.emit("app:focus-pane-request", "down");
                }
            }
            "window-minimize" => {
                if let Some(window) = focused_webview_window(app) {
                    let _ = window.minimize();
                }
            }
            "window-toggle-maximize" => {
                if let Some(window) = focused_webview_window(app) {
                    if window.is_maximized().unwrap_or(false) {
                        let _ = window.unmaximize();
                    } else {
                        let _ = window.maximize();
                    }
                    let _ = app.emit(
                        "app:window-maximized-change",
                        window.is_maximized().unwrap_or(false),
                    );
                }
            }
            "window-request-close" => request_close_focused_window(app),
            "show-main" => show_main_window(app),
            "quit" => request_main_window_close(app, true),
            _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::tauri_ipc::app_get_platform,
            crate::commands::tauri_ipc::app_get_linux_window_corner_style,
            #[cfg(target_os = "linux")]
            crate::commands::tauri_ipc::app_linux_rendering_mode,
            crate::commands::tauri_ipc::app_get_mcp_agent_setup,
            crate::commands::tauri_ipc::app_read_mcp_call_log,
            crate::commands::tauri_ipc::app_get_arch,
            crate::commands::tauri_ipc::app_get_runtime_version,
            crate::commands::tauri_ipc::app_read_clipboard_text,
            crate::commands::tauri_ipc::app_write_clipboard_text,
            crate::commands::tauri_ipc::app_open_external_url,
            crate::commands::tauri_ipc::app_get_update_status,
            crate::commands::tauri_ipc::app_probe_update_routes,
            crate::commands::tauri_ipc::app_check_for_updates,
            crate::commands::tauri_ipc::app_download_update,
            crate::commands::tauri_ipc::app_install_update,
            crate::commands::tauri_ipc::app_open_logs_directory,
            crate::commands::tauri_ipc::app_write_diagnostic_log,
            #[cfg(target_os = "linux")]
            crate::commands::tauri_ipc::app_renderer_activity,
            crate::commands::tauri_ipc::app_list_serial_ports,
            crate::commands::tauri_ipc::app_serial_control,
            crate::commands::tauri_ipc::app_serial_transfer,
            crate::commands::tauri_ipc::app_serial_cancel_transfer,
            crate::commands::tauri_ipc::app_save_session_log,
            crate::commands::tauri_ipc::app_get_ui_preferences,
            crate::commands::tauri_ipc::app_set_ui_preferences,
            crate::commands::tauri_ipc::app_get_security_settings,
            crate::commands::tauri_ipc::app_set_security_settings,
            crate::commands::tauri_ipc::app_reset_security_backup_password,
            crate::commands::tauri_ipc::app_verify_security_password,
            crate::commands::tauri_ipc::app_list_local_terminal_shells,
            crate::commands::tauri_ipc::app_list_ai_providers,
            crate::commands::tauri_ipc::app_list_ai_models,
            crate::commands::tauri_ipc::app_save_ai_provider,
            crate::commands::tauri_ipc::app_delete_ai_provider,
            crate::commands::tauri_ipc::app_test_ai_provider,
            crate::commands::tauri_ipc::app_list_ai_conversations,
            crate::commands::tauri_ipc::app_get_ai_conversation,
            crate::commands::tauri_ipc::app_create_ai_conversation,
            crate::commands::tauri_ipc::app_rename_ai_conversation,
            crate::commands::tauri_ipc::app_summarize_ai_conversation_title,
            crate::commands::tauri_ipc::app_delete_ai_message,
            crate::commands::tauri_ipc::app_delete_ai_conversation,
            crate::commands::tauri_ipc::app_get_ai_copilot_mode_state,
            crate::commands::tauri_ipc::app_set_ai_copilot_mode,
            crate::commands::tauri_ipc::app_set_ai_context_attach,
            crate::commands::tauri_ipc::app_set_ai_dangerous_command_restrictions,
            crate::commands::tauri_ipc::app_create_ai_context_preview,
            crate::commands::tauri_ipc::app_start_ai_chat,
            crate::commands::tauri_ipc::app_retry_ai_chat,
            crate::commands::tauri_ipc::app_cancel_ai_chat,
            crate::commands::tauri_ipc::app_get_ui_state_item,
            crate::commands::tauri_ipc::app_set_ui_state_item,
            crate::commands::tauri_ipc::app_compare_and_set_ui_state_item,
            crate::commands::tauri_ipc::app_remove_ui_state_item,
            crate::commands::tauri_ipc::app_get_terminal_command_history,
            crate::commands::tauri_ipc::app_set_terminal_command_history,
            crate::commands::tauri_ipc::app_compare_and_set_terminal_command_history,
            crate::commands::tauri_ipc::app_get_path_bookmarks,
            crate::commands::tauri_ipc::app_update_path_bookmark,
            crate::commands::tauri_ipc::app_get_command_send_preferences,
            crate::commands::tauri_ipc::app_set_command_send_preferences,
            crate::commands::tauri_ipc::app_get_snapshot,
            crate::commands::tauri_ipc::app_get_connection_library,
            crate::commands::tauri_ipc::app_list_imported_fonts,
            crate::commands::tauri_ipc::app_import_font,
            crate::commands::tauri_ipc::app_get_imported_font_data,
            crate::commands::tauri_ipc::app_delete_imported_font,
            crate::commands::tauri_ipc::app_list_ssh_keys,
            crate::commands::tauri_ipc::app_list_ssh_config_hosts,
            crate::commands::tauri_ipc::app_select_ssh_key_file,
            crate::commands::tauri_ipc::app_import_ssh_key,
            crate::commands::tauri_ipc::app_update_ssh_key_note,
            crate::commands::tauri_ipc::app_delete_ssh_key,
            crate::commands::tauri_ipc::app_preview_connection_import,
            crate::commands::tauri_ipc::app_discard_connection_json_import,
            crate::commands::tauri_ipc::app_commit_connection_json_import,
            crate::commands::tauri_ipc::app_export_connections,
            crate::commands::tauri_ipc::app_export_connections_as_files,
            crate::commands::tauri_ipc::app_get_webdav_sync_config,
            crate::commands::tauri_ipc::app_set_webdav_sync_config,
            crate::commands::tauri_ipc::app_test_webdav_sync,
            crate::commands::tauri_ipc::app_upload_webdav_sync,
            crate::commands::tauri_ipc::app_download_webdav_sync,
            crate::commands::tauri_ipc::app_get_s3_backup_config,
            crate::commands::tauri_ipc::app_set_s3_backup_config,
            crate::commands::tauri_ipc::app_test_s3_backup,
            crate::commands::tauri_ipc::app_upload_s3_backup,
            crate::commands::tauri_ipc::app_download_s3_backup,
            crate::commands::tauri_ipc::app_workspace_mutation,
            crate::commands::tauri_ipc::app_open_window,
            crate::commands::tauri_ipc::app_window_action,
            crate::commands::tauri_ipc::app_resize_host_tools,
            crate::commands::tauri_ipc::app_is_window_maximized,
            crate::commands::tauri_ipc::app_cancel_file_editor_close,
            crate::commands::tauri_ipc::app_show_window_menu,
            // Phase 3 commands
            crate::commands::tauri_ipc::app_open_profile,
            crate::commands::tauri_ipc::app_read_desktop_frame,
            crate::commands::tauri_ipc::app_wait_desktop_frame,
            crate::commands::tauri_ipc::app_set_desktop_capabilities,
            crate::commands::tauri_ipc::app_set_desktop_display,
            crate::commands::tauri_ipc::app_apply_rdp_scale,
            crate::commands::tauri_ipc::app_read_desktop_clipboard,
            crate::commands::tauri_ipc::app_send_desktop_input,
            #[cfg(target_os = "windows")]
            crate::commands::tauri_ipc::app_set_rdp_keyboard_capture,
            crate::commands::tauri_ipc::app_read_desktop_audio,
            crate::commands::tauri_ipc::app_wait_desktop_audio,
            crate::commands::tauri_ipc::app_get_desktop_clipboard_state,
            crate::commands::tauri_ipc::app_pick_and_send_desktop_clipboard_files,
            crate::commands::tauri_ipc::app_send_desktop_clipboard_files,
            crate::commands::tauri_ipc::app_download_desktop_clipboard_file,
            crate::commands::tauri_ipc::app_copy_desktop_screenshot,
            crate::commands::tauri_ipc::app_save_desktop_screenshot,
            crate::commands::tauri_ipc::app_list_rdp_shared_folders,
            crate::commands::tauri_ipc::app_get_rdp_share_status,
            crate::commands::tauri_ipc::app_set_rdp_shared_folder_read_only,
            crate::commands::tauri_ipc::app_add_rdp_shared_folder,
            crate::commands::tauri_ipc::app_remove_rdp_shared_folder,
            crate::commands::tauri_ipc::app_apply_rdp_monitor_layout,
            crate::commands::tauri_ipc::app_open_profile_background,
            crate::commands::tauri_ipc::app_activate_tab,
            crate::commands::tauri_ipc::app_attach_background_session,
            crate::commands::tauri_ipc::app_detach_session_to_background,
            crate::commands::tauri_ipc::app_hide_session_to_background,
            crate::commands::tauri_ipc::app_reconnect_tab,
            crate::commands::tauri_ipc::app_retry_monitoring,
            crate::commands::tauri_ipc::app_get_network_connections,
            crate::commands::tauri_ipc::app_query_host_tool,
            crate::commands::tauri_ipc::app_probe_topology_services,
            crate::commands::tauri_ipc::app_set_monitoring_enabled,
            crate::commands::tauri_ipc::app_disconnect_tab,
            crate::commands::tauri_ipc::app_close_tab,
            crate::commands::tauri_ipc::app_split_tab,
            crate::commands::tauri_ipc::app_close_pane,
            crate::commands::tauri_ipc::app_set_active_pane,
            crate::commands::tauri_ipc::app_set_pane_weights,
            crate::commands::tauri_ipc::app_open_local_terminal,
            crate::commands::tauri_ipc::app_write_terminal,
            crate::commands::tauri_ipc::app_subscribe_terminal_data,
            crate::commands::tauri_ipc::app_ack_terminal_data,
            crate::commands::tauri_ipc::app_resize_terminal,
            crate::commands::tauri_ipc::app_open_remote_path,
            crate::commands::tauri_ipc::app_list_remote_directory,
            crate::commands::tauri_ipc::app_set_follow_shell_cwd,
            crate::commands::tauri_ipc::app_execute_remote_command,
            crate::commands::tauri_ipc::app_read_remote_file,
            crate::commands::tauri_ipc::app_write_remote_file,
            crate::commands::tauri_ipc::app_create_remote_directory,
            crate::commands::tauri_ipc::app_create_remote_file,
            crate::commands::tauri_ipc::app_copy_remote_path,
            crate::commands::tauri_ipc::app_move_remote_path,
            crate::commands::tauri_ipc::app_rename_remote_path,
            crate::commands::tauri_ipc::app_delete_remote_path,
            crate::commands::tauri_ipc::app_change_remote_permissions,
            crate::commands::tauri_ipc::app_set_remote_file_access_mode,
            crate::commands::tauri_ipc::app_browse_transfer_directory,
            crate::commands::tauri_ipc::app_copy_between_servers,
            crate::commands::tauri_ipc::app_queue_upload,
            crate::commands::tauri_ipc::app_upload_file,
            crate::commands::tauri_ipc::app_download_file,
            crate::commands::tauri_ipc::app_download_remote_path,
            crate::commands::tauri_ipc::app_cancel_transfer,
            crate::commands::tauri_ipc::app_pause_transfer,
            crate::commands::tauri_ipc::app_resume_transfer,
            crate::commands::tauri_ipc::app_discard_transfer,
            crate::commands::tauri_ipc::app_clear_transfers,
            crate::commands::tauri_ipc::app_resolve_ssh_interaction,
            crate::commands::tauri_ipc::app_resolve_sudo_password_prompt,
            crate::commands::tauri_ipc::app_set_sudo_password_renderer_ready,
            crate::commands::tauri_ipc::app_resolve_backup_password,
            crate::commands::tauri_ipc::app_set_backup_password_renderer_ready,
            crate::commands::tauri_ipc::app_list_ssh_tunnels,
            crate::commands::tauri_ipc::app_create_ssh_tunnel,
            crate::commands::tauri_ipc::app_start_ssh_tunnel,
            crate::commands::tauri_ipc::app_stop_ssh_tunnel,
            crate::commands::tauri_ipc::app_delete_ssh_tunnel,
            crate::commands::tauri_ipc::app_list_tunnel_profiles,
            crate::commands::tauri_ipc::app_save_tunnel_profile,
            crate::commands::tauri_ipc::app_delete_tunnel_profile,
            crate::commands::tauri_ipc::app_set_standalone_tunnel_running,
            crate::commands::tauri_ipc::app_list_proxy_profiles,
            crate::commands::tauri_ipc::app_get_ssh_route_policy,
            crate::commands::tauri_ipc::app_save_ssh_route_policy,
            crate::commands::tauri_ipc::app_probe_ssh_route_policy,
            crate::commands::tauri_ipc::app_save_proxy_profile,
            crate::commands::tauri_ipc::app_delete_proxy_profile,
            crate::commands::tauri_ipc::app_test_proxy_profile,
            // Phase 2: profile / folder / command CRUD
            crate::commands::tauri_ipc::app_create_profile,
            crate::commands::tauri_ipc::app_update_profile,
            crate::commands::tauri_ipc::app_assign_ssh_proxy,
            crate::commands::tauri_ipc::app_list_ssh_network_interfaces,
            crate::commands::tauri_ipc::app_set_profile_file_pane_mode,
            crate::commands::tauri_ipc::app_set_profile_default_directory,
            crate::commands::tauri_ipc::app_clear_trusted_host_fingerprint,
            crate::commands::tauri_ipc::app_test_connection,
            crate::commands::tauri_ipc::app_delete_profile,
            crate::commands::tauri_ipc::app_update_folder,
            crate::commands::tauri_ipc::app_delete_folder,
            crate::commands::tauri_ipc::app_update_entity_order,
            crate::commands::tauri_ipc::app_update_command_folder,
            crate::commands::tauri_ipc::app_delete_command_folder,
            crate::commands::tauri_ipc::app_update_command_order,
            crate::commands::tauri_ipc::app_update_command_template,
            crate::commands::tauri_ipc::app_update_command_template_checked,
            crate::commands::tauri_ipc::app_delete_command_template,
            crate::commands::tauri_ipc::app_execute_command_template,
            crate::commands::tauri_ipc::app_run_command_batch,
            crate::commands::tauri_ipc::app_list_command_batches,
            crate::commands::tauri_ipc::app_resolve_mcp_approval,
            crate::commands::tauri_ipc::app_resolve_action_approval,
            crate::commands::tauri_ipc::app_execute_ai_terminal_handoff,
            // Local files
            crate::commands::tauri_ipc::app_list_local_directory,
            crate::commands::tauri_ipc::app_connect_local_network_share,
            crate::commands::tauri_ipc::app_read_local_file,
            crate::commands::tauri_ipc::app_write_local_file,
            crate::commands::tauri_ipc::app_create_local_directory,
            crate::commands::tauri_ipc::app_create_local_file,
            crate::commands::tauri_ipc::app_copy_local_path,
            crate::commands::tauri_ipc::app_move_local_path,
            crate::commands::tauri_ipc::app_rename_local_path,
            crate::commands::tauri_ipc::app_delete_local_path,
            crate::commands::tauri_ipc::app_change_local_permissions,
            crate::commands::tauri_ipc::app_select_local_files,
            crate::commands::tauri_ipc::app_svn,
            crate::commands::tauri_ipc::app_svn_cli,
            crate::commands::tauri_ipc::app_version_control,
            crate::commands::tauri_ipc::app_select_local_directory
        ])
        .build(context)
        .expect("error while building FileTerm Tauri application")
        .run(|_app_handle, _event| {
            // Restore the saved icon after native windows are available.
            #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
            if matches!(_event, tauri::RunEvent::Ready) {
                let runtime_app = crate::runtime_app(_app_handle);
                if let Ok(preferences) = crate::commands::app_get_ui_preferences(runtime_app.clone())
                {
                    if let Err(error) =
                        crate::app_icon::set_app_icon(_app_handle, &preferences.app_icon)
                    {
                        crate::services::logging::warn(
                            &runtime_app,
                            "app-icon",
                            format!("failed to restore app icon preference: {error}"),
                        );
                    }
                }
            }

            #[cfg(target_os = "macos")]
            // Clicking the Dock icon when the main window is hidden should reopen it.
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_main_window(_app_handle);
            }

            if matches!(_event, tauri::RunEvent::Exit) {
                let runtime_app = crate::runtime_app(_app_handle);
                flush_main_window_geometry(_app_handle);
                crate::services::mcp::remove_runtime_descriptor(&runtime_app);
            }

            #[cfg(target_os = "macos")]
            if matches!(_event, tauri::RunEvent::Exit) {
                remove_macos_titlebar_observers();
                crate::sessions::local_files::cleanup_network_mounts();
            }
            if matches!(_event, tauri::RunEvent::Exit) {
                let runtime_app = crate::runtime_app(_app_handle);
                crate::services::logging::info(&runtime_app, "app", "application exiting");
                crate::services::logging::flush();
            }
        });
}
