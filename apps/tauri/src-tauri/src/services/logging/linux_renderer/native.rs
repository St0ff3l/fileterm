use super::{Activity, Monitor};
use crate::services::logging::{debug_global, info_global, warn_global};
use gtk::prelude::WidgetExt;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use tauri::{WebviewWindow, WindowEvent};
use webkit2gtk::{ffi, WebViewExt};

const SCOPE: &str = "performance:linux";
static WINDOWS: LazyLock<Mutex<HashMap<String, Monitor>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn start(main: &WebviewWindow) {
    attach(main);
    // SAFETY: these argument-free getters return the version of the loaded WebKitGTK library.
    let version = unsafe {
        format!(
            "{}.{}.{}",
            ffi::webkit_get_major_version(),
            ffi::webkit_get_minor_version(),
            ffi::webkit_get_micro_version()
        )
    };
    let flag = |key: &str| match std::env::var(key).as_deref() {
        Ok("1") => "1",
        Ok("0") => "0",
        Err(std::env::VarError::NotPresent) => "unset",
        _ => "other",
    };
    let dmabuf = flag("WEBKIT_DISABLE_DMABUF_RENDERER");
    let shm = flag("WEBKIT_DMABUF_RENDERER_FORCE_SHM");
    if let Err(err) = std::thread::Builder::new()
        .name("renderer-watch".into())
        .spawn(move || {
            info_global(
                "window",
                format!(
                    "webkitgtk={version} WEBKIT_DISABLE_DMABUF_RENDERER={dmabuf} WEBKIT_DMABUF_RENDERER_FORCE_SHM={shm} drm_drivers={}",
                    drm_drivers()
                ),
            );
            let mut marked = false;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                // Never call GTK/Tauri from the watchdog or hold the map during log I/O.
                let Ok(mut windows) = WINDOWS.lock() else {
                    return;
                };
                let now = Instant::now();
                let events: Vec<_> = windows
                    .iter_mut()
                    .filter_map(|(label, monitor)| {
                        monitor
                            .check(now)
                            .map(|event| format!("window={label} {event}"))
                    })
                    .collect();
                let stalled = windows.values().any(Monitor::needs_compatibility);
                drop(windows);
                if stalled != marked {
                    match crate::linux_rendering::record_stall(stalled) {
                        Ok(()) => marked = stalled,
                        Err(error) => warn_global(SCOPE, format!("renderer recovery marker failed: {error}")),
                    }
                }
                for event in events {
                    warn_global(SCOPE, event);
                }
            }
        })
    {
        warn_global(SCOPE, format!("renderer watchdog unavailable: {err}"));
    }
}

fn drm_drivers() -> String {
    let mut drivers = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            if !entry
                .file_name()
                .to_string_lossy()
                .strip_prefix("card")
                .is_some_and(|n| n.parse::<u32>().is_ok())
            {
                continue;
            }
            if let Ok(path) = std::fs::read_link(entry.path().join("device/driver")) {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    drivers.push(name.to_owned());
                }
            }
        }
    }
    drivers.sort();
    drivers.dedup();
    if drivers.is_empty() {
        "unknown".into()
    } else {
        drivers.join(",")
    }
}

pub(crate) fn record(label: &str, activity: Activity) {
    if !matches!(
        activity,
        Activity::Pulse | Activity::FramePending | Activity::Resize
    ) {
        debug_global(SCOPE, format!("window={label} activity={activity:?}"));
    }
    if let Ok(mut windows) = WINDOWS.lock() {
        if let Some(monitor) = windows.get_mut(label) {
            monitor.record(Instant::now(), activity);
        }
    }
}

fn webkit_event(label: &str, event: &str) {
    let recent = WINDOWS
        .lock()
        .ok()
        .and_then(|windows| windows.get(label).map(|m| m.trail(Instant::now())))
        .unwrap_or_default();
    warn_global(
        SCOPE,
        format!("window={label} event={event} recent=[{recent}]"),
    );
}

pub(crate) fn attach(window: &WebviewWindow) {
    let label = window.label().to_owned();
    if let Ok(mut windows) = WINDOWS.lock() {
        windows.insert(label.clone(), Monitor::default());
    }
    let key = label.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) => record(&key, Activity::Resize),
        WindowEvent::Destroyed => {
            if let Ok(mut windows) = WINDOWS.lock() {
                windows.remove(&key);
            }
        }
        _ => {}
    });
    if let Err(err) = window.with_webview(move |webview| {
        let view = webview.inner();
        if !view.is_mapped() {
            record(&label, Activity::Unmapped);
        }
        let key = label.clone();
        view.connect_map(move |_| record(&key, Activity::Mapped));
        let key = label.clone();
        view.connect_unmap(move |_| record(&key, Activity::Unmapped));
        let key = label.clone();
        view.connect_is_web_process_responsive_notify(move |view| {
            webkit_event(
                &key,
                if view.is_web_process_responsive() {
                    "webkit-responsive"
                } else {
                    "webkit-unresponsive"
                },
            );
        });
        view.connect_web_process_terminated(move |_, reason| {
            webkit_event(&label, &format!("webkit-terminated reason={reason:?}"));
            record(&label, Activity::Hidden);
        });
    }) {
        warn_global(SCOPE, format!("WebKit diagnostics unavailable: {err}"));
    }
}
