use std::{fs, time::Duration};

use serde::{Deserialize, Serialize};
use tauri::LogicalSize;

const MAIN_WINDOW_STATE_FILE: &str = "window-state.json";
const MAIN_WINDOW_DEFAULT_WIDTH: f64 = 1280.0;
const MAIN_WINDOW_DEFAULT_HEIGHT: f64 = 820.0;
const MAIN_WINDOW_MIN_WIDTH: f64 = 1150.0;
const MAIN_WINDOW_MIN_HEIGHT: f64 = 790.0;
const MAIN_WINDOW_RESIZE_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct MainWindowGeometry {
    width: f64,
    height: f64,
    maximized: bool,
}

impl Default for MainWindowGeometry {
    fn default() -> Self {
        Self {
            width: MAIN_WINDOW_DEFAULT_WIDTH,
            height: MAIN_WINDOW_DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

#[derive(Default)]
struct MainWindowGeometryPersistence {
    revision: std::sync::atomic::AtomicU64,
    write_lock: std::sync::Mutex<()>,
    tools_width: std::sync::atomic::AtomicU32,
    tools_minimum_width: std::sync::atomic::AtomicU32,
    tools_shift_x: std::sync::atomic::AtomicI32,
    tools_shifted_to_x: std::sync::atomic::AtomicI32,
    tools_close_pending: std::sync::atomic::AtomicBool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HostToolsExpandPlan {
    shift_x: i32,
    grow_width: u32,
}

fn compute_host_tools_expand_plan(
    outer_pos: PhysicalPosition<i32>,
    outer_size: PhysicalSize<u32>,
    area_pos: PhysicalPosition<i32>,
    area_size: PhysicalSize<u32>,
    tools_width: u32,
) -> Option<HostToolsExpandPlan> {
    let area_left = i64::from(area_pos.x);
    let area_right = area_left + i64::from(area_size.width);
    let current_right = i64::from(outer_pos.x) + i64::from(outer_size.width);
    let overflow = current_right + i64::from(tools_width) - area_right;
    if overflow <= 0 {
        return Some(HostToolsExpandPlan {
            shift_x: 0,
            grow_width: tools_width,
        });
    }
    let max_left_shift = (i64::from(outer_pos.x) - area_left).max(0);
    let shift_x = overflow.min(max_left_shift);
    let shifted_right = current_right - shift_x;
    let available_grow = (area_right - shifted_right).clamp(0, i64::from(tools_width));
    Some(HostToolsExpandPlan {
        shift_x: i32::try_from(shift_x).ok()?,
        grow_width: u32::try_from(available_grow).ok()?,
    })
}

fn host_tools_drag_reservation(requested: u32, reserved: u32, right_room: i64) -> u32 {
    requested.min(reserved.saturating_add(u32::try_from(right_room.max(0)).unwrap_or(u32::MAX)))
}

fn compute_host_tools_restore_x(
    outer_pos_x: i32,
    outer_width: u32,
    area_pos: PhysicalPosition<i32>,
    area_size: PhysicalSize<u32>,
    reserved_width: u32,
    shift_x: i32,
    shifted_to_x: i32,
) -> Option<i32> {
    if shift_x <= 0 || (outer_pos_x - shifted_to_x).abs() > 2 {
        return None;
    }
    let area_right = i64::from(area_pos.x) + i64::from(area_size.width);
    let restored_x = i64::from(outer_pos_x) + i64::from(shift_x);
    let restored_width = i64::from(outer_width.saturating_sub(reserved_width));
    if restored_x + restored_width > area_right {
        return None;
    }
    i32::try_from(restored_x).ok()
}

fn host_tools_window_is_fixed(window: &WebviewWindow<Wry>) -> tauri::Result<bool> {
    if window.is_fullscreen()? {
        return Ok(true);
    }
    if !window.is_maximized()? {
        return Ok(false);
    }
    if cfg!(target_os = "macos") {
        if let Some(monitor) = window.current_monitor()? {
            // AppKit can report a window as zoomed at its standard frame, even
            // when the display still has horizontal space for the wing.
            let (_, area) = monitor_work_area(&monitor);
            return Ok(window.outer_size()?.width.saturating_add(2) >= area.width);
        }
    }
    Ok(true)
}

pub(crate) fn resize_host_tools(
    app: &AppHandle<Wry>,
    window: &WebviewWindow<Wry>,
    width: u32,
    sync: bool,
    opening: bool,
) -> tauri::Result<u32> {
    use std::sync::atomic::Ordering::Relaxed;

    let state = app.state::<MainWindowGeometryPersistence>();
    if sync {
        // The renderer already absorbed the new width, only the reservation
        // has to follow so closing restores the right workspace width.
        state.tools_width.store(width, Relaxed);
        return Ok(width);
    }
    if opening {
        // A newly mounted renderer has no open wing. Rebase on the current
        // window even if native state survived a webview reload.
        state.tools_width.store(0, Relaxed);
        state.tools_shift_x.store(0, Relaxed);
        state.tools_shifted_to_x.store(0, Relaxed);
        state.tools_close_pending.store(false, Relaxed);
    }
    let reserved = state.tools_width.load(Relaxed);
    let fixed = host_tools_window_is_fixed(window)?;
    if width == 0 {
        set_host_tools_minimum_width(window, 0)?;
        if fixed {
            state.tools_close_pending.store(reserved != 0, Relaxed);
        } else if reserved != 0 {
            let size = window.inner_size()?;
            let scale = window.scale_factor()?;
            let monitor = window.current_monitor()?;
            let minimum = LogicalSize::new(MAIN_WINDOW_MIN_WIDTH, MAIN_WINDOW_MIN_HEIGHT);
            let fitted_minimum = monitor
                .as_ref()
                .map(|monitor| {
                    let (_, area) = monitor_work_area(monitor);
                    fit_window_size(minimum, minimum, area.to_logical(monitor.scale_factor())).1
                })
                .unwrap_or(minimum);
            let min_width = fitted_minimum.to_physical::<u32>(scale).width;
            let next_width = size
                .width
                .saturating_sub(reserved)
                .max(min_width.min(size.width));
            let restore_position = match (window.outer_position(), window.outer_size(), monitor) {
                (Ok(pos), Ok(outer), Some(monitor)) => {
                    let (area_pos, area_size) = monitor_work_area(&monitor);
                    compute_host_tools_restore_x(
                        pos.x,
                        outer.width,
                        area_pos,
                        area_size,
                        size.width - next_width,
                        state.tools_shift_x.load(Relaxed),
                        state.tools_shifted_to_x.load(Relaxed),
                    )
                    .map(|x| PhysicalPosition::new(x, pos.y))
                }
                _ => None,
            };
            window.set_size(PhysicalSize::new(next_width, size.height))?;
            state.tools_width.store(0, Relaxed);
            state.tools_close_pending.store(false, Relaxed);
            state.tools_shift_x.store(0, Relaxed);
            state.tools_shifted_to_x.store(0, Relaxed);
            if let Some(pos) = restore_position {
                window.set_position(pos)?;
            }
        }
        return Ok(0);
    }

    if fixed || cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Ok(0);
    }
    if reserved != 0 {
        // Dragging the wing divider re-allocates window width between the
        // workspace and the tool sidebar: the divider follows the pointer, the
        // window right edge stays and the left edge moves.
        state.tools_close_pending.store(false, Relaxed);
        let next_reserved = if width <= reserved {
            width
        } else if let Some(monitor) = window.current_monitor()? {
            let (area_position, _) = monitor_work_area(&monitor);
            let left_room = i64::from(window.outer_position()?.x) - i64::from(area_position.x);
            host_tools_drag_reservation(width, reserved, left_room)
        } else {
            reserved
        };
        if next_reserved != reserved {
            let size = window.inner_size()?;
            let minimum = main_window_minimum_for_tools(state.tools_minimum_width.load(Relaxed))
                .to_physical::<u32>(window.scale_factor()?)
                .width
                .min(size.width);
            let next_reserved = next_reserved.max(reserved.saturating_sub(size.width - minimum));
            if next_reserved == reserved {
                return Ok(reserved);
            }
            let outer_pos = window.outer_position()?;
            let outer_size = window.outer_size()?;
            let delta = i64::from(next_reserved) - i64::from(reserved);
            let next_inner_width = (i64::from(size.width) + delta).max(1);
            let right = i64::from(outer_pos.x) + i64::from(outer_size.width);
            window.set_size(PhysicalSize::new(
                u32::try_from(next_inner_width).unwrap_or(u32::MAX),
                size.height,
            ))?;
            if let Ok(next_x) = i32::try_from(right - (i64::from(outer_size.width) + delta)) {
                window.set_position(PhysicalPosition::new(next_x, outer_pos.y))?;
            }
            state.tools_width.store(next_reserved, Relaxed);
            return Ok(next_reserved);
        }
        return Ok(next_reserved);
    }
    let Some(monitor) = window.current_monitor()? else {
        return Ok(0);
    };
    let (area_position, area_size) = monitor_work_area(&monitor);
    let outer_pos = window.outer_position()?;
    let outer_size = window.outer_size()?;
    let Some(plan) =
        compute_host_tools_expand_plan(outer_pos, outer_size, area_position, area_size, width)
    else {
        return Ok(0);
    };
    if plan.grow_width == 0 {
        return Ok(0);
    }
    let size = window.inner_size()?;
    if plan.shift_x > 0 {
        let shifted_x = outer_pos.x - plan.shift_x;
        window.set_position(PhysicalPosition::new(shifted_x, outer_pos.y))?;
        state.tools_shift_x.store(plan.shift_x, Relaxed);
        state.tools_shifted_to_x.store(shifted_x, Relaxed);
    } else {
        state.tools_shift_x.store(0, Relaxed);
        state.tools_shifted_to_x.store(0, Relaxed);
    }
    window.set_size(PhysicalSize::new(size.width + plan.grow_width, size.height))?;
    state.tools_width.store(plan.grow_width, Relaxed);
    Ok(plan.grow_width)
}

pub(crate) fn set_host_tools_minimum_width(
    window: &WebviewWindow<Wry>,
    physical_width: u32,
) -> tauri::Result<()> {
    use std::sync::atomic::Ordering::Relaxed;

    let state = window.app_handle().state::<MainWindowGeometryPersistence>();
    let scale = window.scale_factor()?;
    let width = PhysicalSize::new(physical_width, 0)
        .to_logical::<u32>(scale)
        .width;
    state.tools_minimum_width.store(width, Relaxed);
    let requested = main_window_minimum_for_tools(width);
    let Some(monitor) = window.current_monitor()? else {
        return window.set_min_size(Some(requested));
    };
    let (area_position, area_size) = monitor_work_area(&monitor);
    let (_, minimum) = fit_window_size(
        requested,
        requested,
        area_size.to_logical(monitor.scale_factor()),
    );
    let size = window.inner_size()?;
    let missing_width = minimum
        .to_physical::<u32>(scale)
        .width
        .saturating_sub(size.width);
    if physical_width > 0
        && missing_width > 0
        && !host_tools_window_is_fixed(window)?
        && !(cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some())
    {
        let pos = window.outer_position()?;
        if let Some(plan) = compute_host_tools_expand_plan(
            pos,
            window.outer_size()?,
            area_position,
            area_size,
            missing_width,
        ) {
            if plan.shift_x > 0 {
                window.set_position(PhysicalPosition::new(pos.x - plan.shift_x, pos.y))?;
            }
            if plan.grow_width > 0 {
                window.set_size(PhysicalSize::new(size.width + plan.grow_width, size.height))?;
                state.tools_width.fetch_add(plan.grow_width, Relaxed);
            }
        }
    }
    window.set_min_size(Some(minimum))
}

fn main_window_minimum_for_tools(width: u32) -> LogicalSize<f64> {
    LogicalSize::new(
        MAIN_WINDOW_MIN_WIDTH.max(f64::from(width)),
        MAIN_WINDOW_MIN_HEIGHT,
    )
}

fn read_main_window_geometry(
    app: &AppHandle<Wry>,
) -> Result<Option<MainWindowGeometry>, crate::AppError> {
    let path = crate::storage::workspace_file(&crate::runtime_app(app), MAIN_WINDOW_STATE_FILE)?;
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(crate::AppError::Storage(error.to_string())),
    };
    let geometry: MainWindowGeometry = serde_json::from_str(&content)
        .map_err(|error| crate::AppError::Serialization(error.to_string()))?;
    if !geometry.width.is_finite()
        || !geometry.height.is_finite()
        || geometry.width <= 0.0
        || geometry.height <= 0.0
    {
        return Err(crate::AppError::Serialization(
            "主窗口尺寸必须为有限正数".to_string(),
        ));
    }
    Ok(Some(geometry))
}

fn fit_window_size(
    desired: LogicalSize<f64>,
    minimum: LogicalSize<f64>,
    work_area: LogicalSize<f64>,
) -> (LogicalSize<f64>, LogicalSize<f64>) {
    // Leave room for native frames without letting a minimum exceed the screen.
    let max_width = (work_area.width - 24.0).max(1.0);
    let max_height = (work_area.height - 48.0).max(1.0);
    let minimum = LogicalSize::new(minimum.width.min(max_width), minimum.height.min(max_height));
    (
        LogicalSize::new(
            desired.width.clamp(minimum.width, max_width),
            desired.height.clamp(minimum.height, max_height),
        ),
        minimum,
    )
}

fn monitor_work_area(monitor: &tauri::Monitor) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let area = monitor.work_area();
    if area.size.width > 0 && area.size.height > 0 {
        (area.position, area.size)
    } else {
        (*monitor.position(), *monitor.size())
    }
}

fn watch_window_display_changes(window: &WebviewWindow<Wry>, minimum: LogicalSize<f64>) {
    let display_geometry = |window: &WebviewWindow<Wry>| {
        window.current_monitor().ok().flatten().map(|monitor| {
            let (position, area) = monitor_work_area(&monitor);
            (position, area, monitor.scale_factor())
        })
    };
    let previous = std::sync::Mutex::new(display_geometry(window));
    let tracked = window.clone();
    window.on_window_event(move |event| {
        if !matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::Moved(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
        ) {
            return;
        }
        let Some(display) = display_geometry(&tracked) else {
            return;
        };
        {
            let Ok(mut previous) = previous.lock() else {
                return;
            };
            if *previous == Some(display) {
                return;
            }
            // macOS scaled modes can change the work area while backingScaleFactor stays 2.
            *previous = Some(display);
        }
        let tools_minimum_width = tracked
            .app_handle()
            .state::<MainWindowGeometryPersistence>()
            .tools_minimum_width
            .load(std::sync::atomic::Ordering::Relaxed);
        let minimum = if tools_minimum_width == 0 {
            minimum
        } else {
            main_window_minimum_for_tools(tools_minimum_width)
        };
        if let Err(error) = fit_existing_window_to_display(&tracked, minimum, display) {
            crate::services::logging::warn(
                &crate::runtime_app(tracked.app_handle()),
                "window",
                format!(
                    "unable to adapt display change label={}: {error}",
                    tracked.label()
                ),
            );
        }
    });
}

fn fit_existing_window_to_display(
    window: &WebviewWindow<Wry>,
    minimum: LogicalSize<f64>,
    (position, area, scale): (PhysicalPosition<i32>, PhysicalSize<u32>, f64),
) -> tauri::Result<()> {
    let current = window.inner_size()?.to_logical(window.scale_factor()?);
    let (size, minimum) = fit_window_size(current, minimum, area.to_logical(scale));
    window.set_min_size(Some(minimum))?;
    if window.is_maximized()? || window.is_fullscreen()? {
        return Ok(());
    }
    if size != current {
        window.set_size(size)?;
    }
    let outer_size = window.outer_size()?;
    let current_position = window.outer_position()?;
    let fitted_position = center_child_window_position(
        current_position,
        outer_size,
        outer_size,
        Some((position, area)),
    );
    if fitted_position != current_position {
        window.set_position(fitted_position)?;
    }
    Ok(())
}

fn restore_main_window_geometry(
    app: &AppHandle<Wry>,
    window: &WebviewWindow<Wry>,
    remember_window_size: bool,
) {
    let geometry = if remember_window_size {
        match read_main_window_geometry(app) {
            Ok(Some(geometry)) => geometry,
            Ok(None) => MainWindowGeometry::default(),
            Err(error) => {
                crate::services::logging::warn(
                    &crate::runtime_app(app),
                    "window",
                    format!("unable to read saved main window size: {error}"),
                );
                MainWindowGeometry::default()
            }
        }
    } else {
        MainWindowGeometry::default()
    };
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let mut size = LogicalSize::new(geometry.width, geometry.height);
    if let Some(monitor) = &monitor {
        let (_, area) = monitor_work_area(monitor);
        let (fitted, minimum) = fit_window_size(
            size,
            LogicalSize::new(MAIN_WINDOW_MIN_WIDTH, MAIN_WINDOW_MIN_HEIGHT),
            area.to_logical(monitor.scale_factor()),
        );
        if let Err(error) = window.set_min_size(Some(minimum)) {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("unable to adapt minimum window size: {error}"),
            );
        }
        size = fitted;
    }
    if !geometry.maximized && window.is_maximized().unwrap_or(false) {
        if let Err(error) = window.unmaximize() {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("unable to unmaximize fixed-size main window: {error}"),
            );
        }
    }
    if let Err(error) = window.set_size(size) {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("unable to restore main window size: {error}"),
        );
        return;
    }
    if geometry.maximized {
        if let Err(error) = window.maximize() {
            crate::services::logging::warn(
                &crate::runtime_app(app),
                "window",
                format!("unable to restore maximized main window: {error}"),
            );
        }
    } else if let Some(monitor) = monitor {
        let (position, area) = monitor_work_area(&monitor);
        if let Ok(outer_size) = window.outer_size() {
            let centered =
                center_child_window_position(position, area, outer_size, Some((position, area)));
            if let Err(error) = window.set_position(centered) {
                crate::services::logging::warn(
                    &crate::runtime_app(app),
                    "window",
                    format!("unable to position main window in work area: {error}"),
                );
            }
        }
    }
}

fn schedule_main_window_geometry_save(app: &AppHandle<Wry>) {
    let revision = app
        .state::<MainWindowGeometryPersistence>()
        .revision
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(MAIN_WINDOW_RESIZE_DEBOUNCE).await;
        if app
            .state::<MainWindowGeometryPersistence>()
            .revision
            .load(std::sync::atomic::Ordering::Relaxed)
            != revision
        {
            return;
        }
        persist_main_window_geometry(&app);
    });
}

fn persist_main_window_geometry(app: &AppHandle<Wry>) {
    let persistence = app.state::<MainWindowGeometryPersistence>();
    let Ok(_guard) = persistence.write_lock.lock() else {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            "main window size write lock is poisoned",
        );
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let mut geometry = read_main_window_geometry(app)
        .ok()
        .flatten()
        .unwrap_or_default();
    let maximized = window.is_maximized().unwrap_or(false);
    if !maximized {
        let scale_factor = window.scale_factor().unwrap_or(1.0);
        let Ok(mut size) = window.inner_size() else {
            return;
        };
        size.width = size
            .width
            .saturating_sub(
                persistence
                    .tools_width
                    .load(std::sync::atomic::Ordering::Relaxed),
            )
            .max(1);
        let logical_size = size.to_logical::<f64>(scale_factor);
        geometry.width = logical_size.width;
        geometry.height = logical_size.height;
    }
    geometry.maximized = maximized;

    if let Err(error) = write_main_window_geometry(app, &geometry) {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "window",
            format!("unable to save main window size: {error}"),
        );
    }
}

fn flush_main_window_geometry(app: &AppHandle<Wry>) {
    app.state::<MainWindowGeometryPersistence>()
        .revision
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    persist_main_window_geometry(app);
}

fn write_main_window_geometry(
    app: &AppHandle<Wry>,
    geometry: &MainWindowGeometry,
) -> Result<(), crate::AppError> {
    let path = crate::storage::workspace_file(&crate::runtime_app(app), MAIN_WINDOW_STATE_FILE)?;
    let temporary = path.with_file_name(format!(
        ".{MAIN_WINDOW_STATE_FILE}.{}.tmp",
        uuid::Uuid::new_v4()
    ));
    let content = serde_json::to_vec_pretty(geometry)
        .map_err(|error| crate::AppError::Serialization(error.to_string()))?;
    fs::write(&temporary, content).map_err(|error| crate::AppError::Storage(error.to_string()))?;
    if let Err(error) = crate::storage::replace_file_atomically(&temporary, &path) {
        let _ = fs::remove_file(temporary);
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/window_geometry_tests.rs"]
mod window_geometry_tests;
