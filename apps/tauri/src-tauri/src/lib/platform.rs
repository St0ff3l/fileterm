/// Preserve the standard app-quit accelerator on macOS and Alt+F4 elsewhere.
/// All other window-menu accelerators are intentionally left unbound.
fn application_quit_accelerator(platform: &str) -> &'static str {
    if platform == "macos" {
        "Cmd+Q"
    } else {
        "Alt+F4"
    }
}

fn tray_icon_should_be_template(platform: &str) -> bool {
    platform == "macos"
}

pub(crate) fn focused_webview_window(app: &AppHandle<Wry>) -> Option<WebviewWindow<Wry>> {
    app.webview_windows()
        .into_values()
        .find(|window| window.is_focused().unwrap_or(false))
        .or_else(|| app.get_webview_window("main"))
}

pub(crate) fn request_close_focused_window(app: &AppHandle<Wry>) {
    let Some(window) = focused_webview_window(app) else {
        return;
    };
    if window.label() == "main" {
        let _ = window.emit("app:close-active-workspace-item-request", ());
    } else {
        // `close()` intentionally goes through the child's CloseRequested
        // guard, so unsaved file editors show the discard confirmation.
        let _ = window.close();
    }
}

pub(crate) fn show_window_context_menu(
    app: &AppHandle<Wry>,
    window: &WebviewWindow<Wry>,
    kind: WindowMenuKind,
    x: f64,
    y: f64,
) -> Result<(), AppError> {
    if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
        return Err(AppError::Command(
            "Window menu position is invalid".to_string(),
        ));
    }
    let is_english = crate::commands::app_get_ui_preferences(crate::runtime_app(app))
        .map(|preferences| preferences.locale == "enUS")
        .unwrap_or(false);
    let quit_accelerator = application_quit_accelerator(std::env::consts::OS);

    let menu = match kind {
        WindowMenuKind::App => {
            let version = MenuItemBuilder::with_id(
                "app-version",
                format!(
                    "{} {}",
                    localized(is_english, "Version", "版本"),
                    app.package_info().version
                ),
            )
            .enabled(false)
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            MenuBuilder::new(app)
                .item(&version)
                .build()
                .map_err(|error| AppError::Window(error.to_string()))?
        }
        WindowMenuKind::File => {
            let new_connection = MenuItemBuilder::with_id(
                "new-connection",
                localized(is_english, "New Connection", "新建连接"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            let connection_manager = MenuItemBuilder::with_id(
                "connection-manager",
                localized(is_english, "Connection Manager", "连接管理"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            let command_manager = MenuItemBuilder::with_id(
                "command-manager",
                localized(is_english, "Command Manager", "命令管理"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            let logs = MenuItemBuilder::with_id(
                "open-logs-directory",
                localized(is_english, "Open Logs Directory", "打开日志目录"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            let quit = MenuItemBuilder::with_id("quit", localized(is_english, "Exit", "退出"))
                .accelerator(quit_accelerator)
                .build(app)
                .map_err(|error| AppError::Window(error.to_string()))?;
            MenuBuilder::new(app)
                .item(&new_connection)
                .item(&connection_manager)
                .item(&command_manager)
                .separator()
                .item(&logs)
                .separator()
                .item(&quit)
                .build()
                .map_err(|error| AppError::Window(error.to_string()))?
        }
        WindowMenuKind::View => {
            let reload = MenuItemBuilder::with_id(
                "view-reload",
                localized(is_english, "Reload", "重新加载"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;

            let builder = MenuBuilder::new(app).item(&reload);
            #[cfg(all(debug_assertions, target_os = "macos"))]
            let builder = {
                let devtools = MenuItemBuilder::with_id(
                    "view-toggle-devtools",
                    localized(is_english, "Toggle Developer Tools", "开发者工具"),
                )
                .accelerator("F12")
                .build(app)
                .map_err(|error| AppError::Window(error.to_string()))?;
                builder.item(&devtools)
            };
            builder
                .build()
                .map_err(|error| AppError::Window(error.to_string()))?
        }
        WindowMenuKind::Window => {
            let minimize = MenuItemBuilder::with_id(
                "window-minimize",
                localized(is_english, "Minimize", "最小化"),
            )
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            let maximize_label = if window.is_maximized().unwrap_or(false) {
                localized(is_english, "Restore", "还原")
            } else {
                localized(is_english, "Maximize", "最大化")
            };
            let maximize = MenuItemBuilder::with_id("window-toggle-maximize", maximize_label)
                .build(app)
                .map_err(|error| AppError::Window(error.to_string()))?;
            let close = MenuItemBuilder::with_id(
                "window-request-close",
                localized(is_english, "Close Window", "关闭窗口"),
            )
            .accelerator(if cfg!(target_os = "macos") {
                "Cmd+W"
            } else {
                "Alt+F4"
            })
            .build(app)
            .map_err(|error| AppError::Window(error.to_string()))?;
            MenuBuilder::new(app)
                .item(&minimize)
                .item(&maximize)
                .separator()
                .item(&close)
                .build()
                .map_err(|error| AppError::Window(error.to_string()))?
        }
    };
    window
        .popup_menu_at(&menu, LogicalPosition::new(x, y))
        .map_err(|error| AppError::Window(error.to_string()))
}

fn window_query(input: &OpenWindowInput) -> String {
    let mut serializer = Serializer::new(String::new());
    serializer.append_pair("window", &input.kind);
    if let Some(value) = &input.mode {
        serializer.append_pair("mode", value);
    }
    if let Some(value) = &input.profile_id {
        serializer.append_pair("profileId", value);
    }
    if let Some(value) = &input.command_id {
        serializer.append_pair("commandId", value);
    }
    if let Some(value) = &input.folder_id {
        serializer.append_pair("folderId", value);
    }
    if let Some(value) = &input.command {
        serializer.append_pair("command", value);
    }
    if let Some(value) = input.append_carriage_return {
        serializer.append_pair("appendCarriageReturn", if value { "true" } else { "false" });
    }
    if let Some(value) = &input.source {
        serializer.append_pair("source", value);
    }
    if let Some(value) = &input.path {
        serializer.append_pair("path", value);
    }
    if let Some(value) = &input.name {
        serializer.append_pair("name", value);
    }
    if let Some(value) = &input.tab_id {
        serializer.append_pair("tabId", value);
    }
    if let Some(value) = &input.encoding {
        serializer.append_pair("encoding", value);
    }
    serializer.finish()
}

#[cfg(test)]
mod command_form_query_tests {
    use super::{window_query, OpenWindowInput};

    #[test]
    fn preserves_optional_append_setting_and_command_text() {
        for value in [None, Some(false), Some(true)] {
            let mut json = serde_json::json!({
                "kind": "command-form", "mode": "create", "command": "printf 'a&b=中'"
            });
            if let Some(value) = value {
                json["appendCarriageReturn"] = value.into();
            }
            let input: OpenWindowInput = serde_json::from_value(json).unwrap();
            let query = window_query(&input);
            let values: std::collections::HashMap<_, _> =
                url::form_urlencoded::parse(query.as_bytes())
                    .into_owned()
                    .collect();
            assert_eq!(
                values.get("command").map(String::as_str),
                Some("printf 'a&b=中'")
            );
            assert_eq!(
                values.get("appendCarriageReturn").map(String::as_str),
                value.map(|value| if value { "true" } else { "false" })
            );
        }
    }
}

fn window_label(input: &OpenWindowInput) -> String {
    match input.kind.as_str() {
        "connection-manager" => "connection-manager".to_string(),
        "command-manager" => "command-manager".to_string(),
        "connection-form" => "connection-form".to_string(),
        "command-form" => "command-form".to_string(),
        "proxy-form" => "proxy-form".to_string(),
        "tunnel-form" => "tunnel-form".to_string(),
        "file-editor" => {
            let key = format!(
                "{}:{}:{}",
                input.source.as_deref().unwrap_or(""),
                input.tab_id.as_deref().unwrap_or(""),
                input.path.as_deref().unwrap_or("")
            );
            let hash = key.bytes().fold(0_u64, |value, byte| {
                value.wrapping_mul(31).wrapping_add(byte as u64)
            });
            format!("file-editor-{hash:x}")
        }
        _ => "main".to_string(),
    }
}

fn window_url(input: &OpenWindowInput) -> WebviewUrl {
    WebviewUrl::App(format!("index.html?{}", window_query(input)).into())
}


fn is_wayland() -> bool {
    #[cfg(target_os = "linux")]
    return GTK_BACKEND.get().is_some_and(|backend| backend.is_wayland());
    #[cfg(not(target_os = "linux"))]
    false
}

fn child_window_should_be_transparent(platform: &str, decorations: bool, rounded: bool) -> bool {
    !decorations && (platform == "macos" || (platform == "linux" && rounded))
}

/// Calculates a child window position centered over the main window's native
/// frame. Tauri's builder-level `center()` centers on the current monitor, so
/// it is not enough for the standalone windows that should follow the main
/// FileTerm window instead.
fn center_child_window_position(
    main_position: PhysicalPosition<i32>,
    main_size: PhysicalSize<u32>,
    child_size: PhysicalSize<u32>,
    work_area: Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>,
) -> PhysicalPosition<i32> {
    let desired_x =
        i64::from(main_position.x) + (i64::from(main_size.width) - i64::from(child_size.width)) / 2;
    let desired_y = i64::from(main_position.y)
        + (i64::from(main_size.height) - i64::from(child_size.height)) / 2;

    let clamp_to_work_area = |desired: i64, start: i32, available: u32, child: u32| {
        let min = i64::from(start);
        let max = min + i64::from(available) - i64::from(child);
        if max < min {
            min
        } else {
            desired.clamp(min, max)
        }
    };

    let (x, y) = if let Some((work_area_position, work_area_size)) = work_area {
        (
            clamp_to_work_area(
                desired_x,
                work_area_position.x,
                work_area_size.width,
                child_size.width,
            ),
            clamp_to_work_area(
                desired_y,
                work_area_position.y,
                work_area_size.height,
                child_size.height,
            ),
        )
    } else {
        (desired_x, desired_y)
    };

    PhysicalPosition::new(
        x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

/// Repositions an existing or newly-created standalone window over the main
/// window. Failures are deliberately non-fatal: the builder-level monitor
/// centering remains the safe fallback when a desktop backend cannot expose
/// native bounds (for example, some Wayland compositors).
fn center_child_window_on_main(app: &AppHandle<Wry>, child: &WebviewWindow<Wry>) {
    if is_wayland() {
        return;
    }
    let label = child.label();
    let Some(main) = app.get_webview_window("main") else {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("center skipped label={label}: main window unavailable"),
        );
        return;
    };

    let main_position = match main.outer_position() {
        Ok(position) => position,
        Err(error) => {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("center skipped label={label}: main position unavailable: {error}"),
            );
            return;
        }
    };
    let main_size = match main.outer_size() {
        Ok(size) => size,
        Err(error) => {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("center skipped label={label}: main size unavailable: {error}"),
            );
            return;
        }
    };
    let child_size = match child.outer_size() {
        Ok(size) => size,
        Err(error) => {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("center skipped label={label}: child size unavailable: {error}"),
            );
            return;
        }
    };
    let work_area = match main.current_monitor() {
        Ok(Some(monitor)) => {
            let area = monitor.work_area();
            Some((area.position, area.size))
        }
        Ok(None) => None,
        Err(error) => {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("work area unavailable label={label}: {error}"),
            );
            None
        }
    };

    let position = center_child_window_position(main_position, main_size, child_size, work_area);
    if let Err(error) = child.set_position(position) {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("center failed label={label} position={position:?}: {error}"),
        );
    }
}

#[cfg(target_os = "windows")]
fn windows_icon_image() -> Result<Image<'static>, AppError> {
    Image::from_bytes(crate::app_icon::platform_icon_bytes(crate::commands::DEFAULT_APP_ICON, 256))
        .map_err(|error| AppError::Window(error.to_string()))
}

#[cfg(target_os = "windows")]
fn prefer_windows_native_rounded_corners(window: &WebviewWindow<Wry>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DWM_WINDOW_CORNER_PREFERENCE,
        },
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let hwnd = match handle.as_raw() {
        RawWindowHandle::Win32(handle) => handle.hwnd.get() as HWND,
        _ => return,
    };

    // SetWindowRgn uses a 1-bit GDI mask, which makes a large custom radius
    // visibly jagged. Let DWM own the outline instead: it is anti-aliased,
    // adapts to DPI, and automatically becomes square while maximized.
    let preference: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &preference as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

/// Wry disables pinch along with zoom hotkeys. Restore Ctrl+wheel for renderer gestures.
#[cfg(target_os = "windows")]
fn configure_windows_webview_zoom(window: &WebviewWindow<Wry>) {
    let install_result = window.with_webview(|webview| {
        let controller = webview.controller();

        unsafe {
            let Ok(core_webview) = controller.CoreWebView2() else {
                return;
            };
            let Ok(settings) = core_webview.Settings() else {
                return;
            };

            if let Ok(settings5) = settings.cast::<ICoreWebView2Settings5>() {
                let _ = settings5.SetIsPinchZoomEnabled(true);
            }
        }
    });

    if let Err(error) = install_result {
        crate::services::logging::warn(
            &crate::runtime_app(window.app_handle()),
            "window",
            format!("failed to enable WebView2 touchpad pinch: {error}"),
        );
    }
}

#[cfg(target_os = "macos")]
fn apply_macos_main_window_vibrancy(window: &WebviewWindow<Wry>) -> Result<(), String> {
    window_vibrancy::apply_vibrancy(
        window,
        window_vibrancy::NSVisualEffectMaterial::UnderWindowBackground,
        // Keep AppKit's blur state deterministic. The renderer adds the
        // measured 32/60 color overlay; AppKit supplies only the stable blur
        // behind it.
        Some(window_vibrancy::NSVisualEffectState::Active),
        None,
    )
    .map_err(|error| error.to_string())?;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAppearance, NSAppearanceCustomization, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Ok(());
    };
    if MainThreadMarker::new().is_none() {
        return Ok(());
    }

    let view = unsafe { &*(handle.ns_view.as_ptr() as *const NSView) };
    // window-vibrancy uses this stable tag for the view it inserts beneath
    // the WebView. Leave it visible so AppKit owns blur consistently; the
    // renderer's semi-transparent surface overlay keeps the resulting color
    // deterministic.
    if let Some(effect_view) = view.viewWithTag(91_376_254) {
        // Keep Codex's dark blur local to the material; window controls must
        // inherit the application's current light/dark appearance.
        let dark_appearance =
            unsafe { NSAppearance::appearanceNamed(objc2_app_kit::NSAppearanceNameDarkAqua) };
        effect_view.setAppearance(dark_appearance.as_deref());
        effect_view.setHidden(false);
        effect_view.setAlphaValue(1.0);
    }

    Ok(())
}
