#[cfg(target_os = "linux")]
mod x11;
use super::*;
use crate::ui::select::select;
use serde_json::json;

fn can_apply(action: Action, read_only: bool) -> bool {
    !read_only
        || !matches!(
            action,
            Action::Scale(_) | Action::Layout(_) | Action::Resolution(_) | Action::Custom(_, _)
        )
}

fn reconnect(action: Action, legacy: bool) -> bool {
    match action {
        Action::Graphics(_) => true,
        Action::Resolution(value) => legacy && value != "keep",
        Action::Scale(_) | Action::Layout(_) | Action::Custom(_, _) => legacy,
        _ => false,
    }
}

#[cfg(target_os = "macos")]
fn local_monitors(w: &Window, cx: &App) -> Vec<native_desktop::LocalMonitorSpec> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;
    use objc2_core_graphics::{CGDisplayBounds, CGDisplayPixelsHigh, CGDisplayPixelsWide};
    use objc2_foundation::{NSNumber, ns_string};

    let Some(main) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let current = w.display(cx).map(|display| u64::from(display.id()));
    // GPUI's MacDisplay::bounds discards the global origin. Read the same coordinates as Tao.
    NSScreen::screens(main)
        .iter()
        .filter_map(|screen| {
            let id = screen
                .deviceDescription()
                .objectForKey(ns_string!("NSScreenNumber"))?
                .downcast::<NSNumber>()
                .ok()?
                .unsignedIntValue();
            let origin = CGDisplayBounds(id).origin;
            let size = (CGDisplayPixelsWide(id), CGDisplayPixelsHigh(id));
            if size.0 == 0 || size.1 == 0 {
                return None;
            }
            Some(mac_monitor(
                (origin.x, origin.y),
                size,
                screen.backingScaleFactor(),
                current == Some(u64::from(id)),
            ))
        })
        .collect()
}

#[cfg(any(target_os = "macos", test))]
fn mac_monitor(
    origin: (f64, f64),
    size: (usize, usize),
    scale: f64,
    primary: bool,
) -> native_desktop::LocalMonitorSpec {
    native_desktop::LocalMonitorSpec {
        left: (origin.0 * scale).round() as i32,
        top: (origin.1 * scale).round() as i32,
        width: (size.0 as f64 * scale).round() as u32,
        height: (size.1 as f64 * scale).round() as u32,
        primary,
        scale_percent: (scale * 100.).round().clamp(100., 500.) as u32,
    }
}

#[cfg(not(target_os = "macos"))]
fn local_monitors(w: &Window, cx: &App) -> Vec<native_desktop::LocalMonitorSpec> {
    let current = w.display(cx).map(|display| display.id());
    #[cfg(target_os = "linux")]
    let displays = gpui_platform_linux::displays_with_scales(cx, w.scale_factor()).into_iter();
    #[cfg(not(target_os = "linux"))]
    let displays = cx
        .displays()
        .into_iter()
        .map(|display| (display, w.scale_factor()));
    displays
        .map(|(display, scale)| {
            let bounds = display.bounds();
            #[cfg(windows)]
            let scale = {
                use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
                let mut x = 0;
                let mut y = 0;
                // The pinned Windows GPUI backend uses HMONITOR as DisplayId.
                let handle = u64::from(display.id()) as usize as *mut _;
                if unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut x, &mut y) } == 0
                    && x > 0
                {
                    x as f32 / 96.
                } else {
                    scale
                }
            };
            native_desktop::LocalMonitorSpec {
                left: (f32::from(bounds.left()) * scale).round() as i32,
                top: (f32::from(bounds.top()) * scale).round() as i32,
                width: (f32::from(bounds.size.width) * scale).round() as u32,
                height: (f32::from(bounds.size.height) * scale).round() as u32,
                primary: current == Some(display.id()),
                scale_percent: (scale * 100.).round().clamp(100., 500.) as u32,
            }
        })
        .collect()
}

impl Workspace {
    pub(super) fn save_display(
        &mut self,
        id: &str,
        action: Action,
        key: Key,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| t["profileId"].as_str())
        else {
            return;
        };
        let Some(o) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        let Some(d) = self.sessions.desktop.as_mut().filter(|d| d.id == id) else {
            return;
        };
        if o.pending.contains(&key) || !can_apply(action, o.read_only || d.resize.waiting()) {
            return;
        }
        if let Action::Graphics(mode) = action
            && self
                .store
                .profiles
                .iter()
                .find(|p| p["id"] == profile)
                .is_some_and(|p| p["rdpGraphicsMode"].as_str().unwrap_or("quality") == mode)
        {
            return;
        }
        let old_dual = self
            .store
            .profiles
            .iter()
            .any(|p| p["id"] == profile && p["rdpMonitorLayout"] == "dual");
        let legacy = self.sessions.snapshot["sessions"][id]["rdpResizeOnReconnect"] == true;
        let mut change = native_desktop::DisplaySettings::default();
        let retina = !o.retina;
        let map = !o.map_cmd;
        match action {
            Action::Map => {
                d.release();
                change.map_cmd_to_ctrl = Some(map);
            }
            Action::Mode(mode) => change.view_mode = Some(mode.into()),
            Action::Custom(width, height) => change.resolution = Some(format!("{width}x{height}")),
            Action::Rate(rate) => change.frame_rate = Some(rate),
            Action::Resolution("follow") if legacy => {
                let dpr = if o.retina { w.scale_factor() } else { 1. };
                change.resolution = resize::reconnect_resolution(d.resize.viewport.get(), dpr);
                if change.resolution.is_none() {
                    return;
                }
            }
            Action::Resolution(value) => change.resolution = Some(value.into()),
            Action::Retina => change.retina_scale = Some(retina),
            Action::Scale(value) => change.rdp_scale = Some(value),
            Action::Layout(mode) => {
                d.release();
                if mode != "dual" {
                    d.monitor = Monitor::All;
                }
                change.monitor_layout = Some(mode.into());
            }
            Action::Graphics(value) => change.graphics_mode = Some(value.into()),
            _ => return,
        }
        let saved_resolution = change.resolution.clone();
        let mut generation = d.surface.as_ref().map(Surface::generation);
        let queued_for_connection =
            action.settings_change() && (o.connection_busy || o.connection_pending);
        o.pending.insert(key);
        cx.notify();
        let next = o.next_action();
        let profile = profile.to_owned();
        let id = id.to_owned();
        cx.spawn_in(w, async move |view, cx| {
            let turn = next.await;
            let job = view
                .update(cx, |ws, cx| {
                    let o = ws.sessions.desktop_settings.get_mut(&id)?;
                    if !std::sync::Arc::ptr_eq(
                        &o.actions,
                        tokio::sync::OwnedMutexGuard::mutex(&turn),
                    ) {
                        return None;
                    }
                    let current = ws.sessions.desktop.as_ref().filter(|d| d.id == id);
                    if queued_for_connection {
                        generation = current
                            .and_then(|d| d.surface.as_ref())
                            .map(Surface::generation);
                    }
                    if ws.store.locked
                        || !ws
                            .sessions
                            .tabs
                            .iter()
                            .any(|t| t["id"] == id && t["profileId"] == profile)
                        || ws.sessions.active.as_ref() != Some(&id)
                        || o.connection_busy
                        || !current.is_some_and(|d| {
                            d.surface.as_ref().map(Surface::generation) == generation
                                && can_apply(action, o.read_only || d.resize.waiting())
                        })
                    {
                        o.pending.remove(&key);
                        cx.notify();
                        return None;
                    }
                    if matches!(action, Action::Scale(_)) {
                        o.scale_pending = None;
                    }
                    Some(ws.store.runtime.spawn(native_desktop::set_display(
                        ws.store.app.clone(),
                        profile.clone(),
                        change,
                    )))
                })
                .ok()
                .flatten();
            let Some(job) = job else {
                return;
            };
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, w, cx| {
                let Some(o) = ws.sessions.desktop_settings.get_mut(&id) else {
                    return;
                };
                if !std::sync::Arc::ptr_eq(&o.actions, tokio::sync::OwnedMutexGuard::mutex(&turn)) {
                    return;
                }
                o.pending.remove(&key);
                cx.notify();
                if ws.store.locked
                    || !ws
                        .sessions
                        .tabs
                        .iter()
                        .any(|t| t["id"] == id && t["profileId"] == profile)
                {
                    return;
                }
                let snapshot = match result {
                    Ok(s) => s,
                    Err(e) => return ws.show_error(e, cx),
                };
                match action {
                    Action::Map => o.map_cmd = map,
                    Action::Mode(mode) => o.view_mode = mode.into(),
                    Action::Rate(rate) => o.rate = rate.into(),
                    Action::Retina => o.retina = retina,
                    Action::Scale(value) => {
                        o.rdp_scale = (value != 0).then_some(value);
                    }
                    _ => {}
                }
                if let Some(value) = saved_resolution {
                    o.resolution = value;
                }
                ws.sessions.apply(snapshot, cx);
                if let Err(e) = ws.store.reload() {
                    ws.show_error(e, cx);
                }
                let Some(d) = ws.sessions.desktop.as_mut().filter(|d| d.id == id) else {
                    return;
                };
                if matches!(action, Action::Layout(_)) && d.size == (0, 0) {
                    return;
                }
                let Some(surface) = d
                    .surface
                    .clone()
                    .filter(|s| Some(s.generation()) == generation && !s.closed())
                else {
                    return;
                };
                let Some(o) = ws.sessions.desktop_settings.get_mut(&id) else {
                    return;
                };
                if o.connection_busy
                    || ws.sessions.active.as_ref() != Some(&id)
                    || !can_apply(action, o.read_only || d.resize.waiting())
                {
                    return;
                }
                if matches!(action, Action::Resolution(_) | Action::Custom(_, _)) {
                    // A deliberate re-selection retries even after an unchanged size timed out.
                    d.resize.target.set(None);
                    d.resize.clear_feedback();
                }
                if reconnect(action, legacy) {
                    ws.start_desktop_connection(
                        &id,
                        turn,
                        commands::app_reconnect_tab(ws.store.app.clone(), id.clone()),
                        w,
                        cx,
                    );
                } else if matches!(action, Action::Scale(_) | Action::Layout(_)) {
                    let (width, height) = d.size;
                    let width = if old_dual { width / 2 } else { width };
                    let monitors = if matches!(action, Action::Layout("match-local")) {
                        local_monitors(w, cx)
                    } else {
                        Vec::new()
                    };
                    #[cfg(target_os = "linux")]
                    let x11 = if matches!(action, Action::Layout("match-local")) {
                        crate::window_icon::xid(w).map(|id| (id, w.scale_factor()))
                    } else {
                        None
                    };
                    o.pending.insert(key);
                    let job = ws.store.runtime.spawn(async move {
                        #[cfg(target_os = "linux")]
                        let monitors = if let Some((id, scale)) = x11 {
                            tokio::task::spawn_blocking(move || x11::monitors(id, scale))
                                .await
                                .ok()
                                .flatten()
                                .unwrap_or(monitors)
                        } else {
                            monitors
                        };
                        match action {
                            Action::Scale(scale) => surface.apply_rdp_scale(scale).await,
                            Action::Layout(mode) => {
                                surface
                                    .apply_rdp_monitor_layout(mode, monitors, width, height)
                                    .await
                            }
                            _ => unreachable!(),
                        }
                    });
                    cx.spawn(async move |view, cx| {
                        let applied = job.await.unwrap_or(false);
                        let _turn = turn;
                        let _ = view.update(cx, |ws, cx| {
                            if let Some(o) = ws.sessions.desktop_settings.get_mut(&id) {
                                o.pending.remove(&key);
                                // Tauri follows the saved layout even if the server declines it.
                                if matches!(action, Action::Scale(_))
                                    && let Some(generation) = generation
                                    && !ws.store.locked
                                    && ws
                                        .sessions
                                        .desktop
                                        .as_ref()
                                        .is_some_and(|d| d.owns_surface(&id, generation))
                                {
                                    o.scale_pending = (!applied).then_some(generation);
                                }
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
            });
        })
        .detach();
    }

    pub(super) fn display_selects(
        &self,
        id: &str,
        rdp: bool,
        standard: bool,
        profile: Option<&Value>,
        awaiting_frame: bool,
        cx: &Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let settings = self.sessions.desktop_settings.get(id);
        let busy = self.sessions.desktop.is_none() || profile.is_none() || settings.is_none();
        let waiting = self
            .sessions
            .desktop
            .as_ref()
            .is_some_and(|d| d.resize.waiting());
        let row = |key: &'static str,
                   label: &'static str,
                   current: Value,
                   items: Vec<(Value, String)>,
                   disabled,
                   action: fn(Value) -> Option<Action>| {
            let tab = id.to_owned();
            let field = select(key, current, items, p, cx, move |ws, v, w, cx| {
                if let Some(a) = action(v) {
                    ws.desktop_action(&tab, a, w, cx)
                }
            })
            .menu_panel(disabled);
            div()
                .flex()
                .items_center()
                .gap(unit(14.))
                .text_size(crate::ui::text(12.))
                .text_color(p.muted)
                .child(
                    div()
                        .flex_none()
                        .w(unit(if zh { 72. } else { 126. }))
                        .child(label),
                )
                .child(div().flex().flex_1().min_w_0().child(field))
        };
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .w(unit(if zh { 240. } else { 302. }));
        if rdp {
            let scale = settings.and_then(|s| s.rdp_scale).unwrap_or_default();
            panel = panel.child(row(
                "desktop-scale",
                tr(zh, "远端界面缩放", "Remote UI scaling"),
                json!(scale),
                [0, 100, 125, 150, 175, 200, 250, 300, 400, 500]
                    .into_iter()
                    .map(|n| {
                        (
                            json!(n),
                            if n == 0 {
                                tr(zh, "自动", "Automatic").into()
                            } else {
                                format!("{n}%")
                            },
                        )
                    })
                    .collect(),
                busy || settings.is_some_and(|o| o.pending.contains(&Key::Scale))
                    || waiting
                    || awaiting_frame
                    || settings.is_some_and(|s| s.read_only),
                |v| Some(Action::Scale(v.as_u64()?.try_into().ok()?)),
            ));
            if let Some(pending) =
                settings.and_then(|s| s.scale_pending.filter(|_| !s.pending.contains(&Key::Scale)))
                && self
                    .sessions
                    .desktop
                    .as_ref()
                    .and_then(|d| d.surface.as_ref())
                    .is_some_and(|s| s.generation() == pending)
            {
                panel = panel.child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.warning)
                        .whitespace_normal()
                        .child(tr(
                            zh,
                            "远端界面缩放已保存。当前会话未确认更改，请重连。",
                            "Scaling saved. Reconnect to apply it to this session.",
                        )),
                );
            }
        }
        if rdp && !standard {
            let graphics = profile
                .and_then(|v| v["rdpGraphicsMode"].as_str())
                .unwrap_or("quality");
            panel = panel.child(row(
                "desktop-graphics",
                tr(zh, "画质与帧率", "Graphics mode"),
                json!(graphics),
                vec![
                    (
                        json!("quality"),
                        tr(zh, "高清画质（清晰文字）", "Sharp quality (Clear text)").into(),
                    ),
                    (
                        json!("smooth"),
                        tr(zh, "流畅优先（H.264 高帧率）", "Smooth H.264 (High FPS)").into(),
                    ),
                ],
                busy || settings.is_some_and(|o| o.pending.contains(&Key::Graphics)),
                |v| match v.as_str()? {
                    "quality" => Some(Action::Graphics("quality")),
                    "smooth" => Some(Action::Graphics("smooth")),
                    _ => None,
                },
            ));
        }
        panel.child(row(
            "desktop-refresh",
            tr(zh, "画面刷新上限", "Display refresh limit"),
            json!(settings.map_or(30, |s| s.rate)),
            [10, 15, 25, 30, 60]
                .into_iter()
                .map(|n| {
                    (
                        json!(n),
                        if zh {
                            format!("最多 {n} FPS")
                        } else {
                            format!("Up to {n} FPS")
                        },
                    )
                })
                .collect(),
            busy || settings.is_some_and(|o| o.pending.contains(&Key::Rate)),
            |v| Some(Action::Rate(v.as_u64()?.try_into().ok()?)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, can_apply, reconnect};

    #[gpui_kit::test]
    fn settings_nested_escape_and_protocol_fields(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for (protocol, standard) in [("rdp", false), ("rdp", true), ("vnc", false)] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.desktop_fixture(protocol, w, cx);
                    ws.sessions.snapshot["sessions"]["terminal-demo"]["rdpStandardSecurity"] =
                        standard.into();
                    ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = false.into();
                    cx.notify();
                });
                w.render_frame(cx);
                w.click("desktop-settings", cx);
                w.render_frame(cx);
                w.find("desktop-settings-retina");
                assert_eq!(
                    w.try_find("desktop-graphics").is_some(),
                    protocol == "rdp" && !standard
                );
                assert_eq!(w.try_find("desktop-scale").is_some(), protocol == "rdp");
                w.find("desktop-refresh");
                let field = if protocol == "rdp" {
                    "desktop-scale"
                } else {
                    "desktop-refresh"
                };
                w.click(field, cx);
                w.render_frame(cx);
                w.find("dropdown-checked");
                w.press("escape", cx);
                w.render_frame(cx);
                assert!(w.try_find("dropdown-checked").is_none());
                w.find(field);
                if protocol == "rdp" && !standard {
                    view.update(cx, |ws, cx| {
                        ws.desktop_action("terminal-demo", Action::Graphics("quality"), w, cx);
                        assert!(
                            ws.sessions.desktop_settings["terminal-demo"]
                                .pending
                                .is_empty()
                        );
                    });
                    w.click("desktop-readonly", cx);
                    w.render_frame(cx);
                    assert!(view.read(cx).sessions.desktop_settings["terminal-demo"].read_only);
                    w.click(field, cx);
                    w.render_frame(cx);
                    assert!(w.try_find("dropdown-checked").is_none());
                    w.click("desktop-graphics", cx);
                    w.render_frame(cx);
                    w.find("dropdown-checked");
                    w.press("escape", cx);
                    w.render_frame(cx);
                }
                w.press("escape", cx);
                w.render_frame(cx);
                assert_eq!(w.find("desktop-settings").focused(), Some(true));
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mac_layout_preserves_negative_offsets_and_per_display_scale() {
        let external = super::mac_monitor((-1920., -120.), (1920, 1080), 1., false);
        let built_in = super::mac_monitor((0., 0.), (1440, 900), 2., true);
        assert_eq!(
            (
                external.left,
                external.top,
                external.width,
                external.scale_percent
            ),
            (-1920, -120, 1920, 100)
        );
        assert_eq!(
            (built_in.width, built_in.height, built_in.scale_percent),
            (2880, 1800, 200)
        );
        assert!(!external.primary && built_in.primary);
    }

    #[gpui_kit::test]
    fn offline_display_changes_persist_without_resetting_follow(cx: &mut gpui_kit::TestAppContext) {
        use crate::visual::{open_workspace, run_until};
        use serde_json::json;
        for (action, field, value) in [
            (Action::Scale(125), "rdpDesktopScale", json!(125)),
            (Action::Rate(15), "desktopFrameRate", json!(15)),
            (Action::Layout("dual"), "rdpMonitorLayout", json!("dual")),
            (Action::Mode("actual"), "desktopViewMode", json!("actual")),
        ] {
            let (view, cx, root) = open_workspace(cx);
            let id = cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    use fileterm_lib::runtime::{AppHandle, StandaloneRuntime};
                    ws.store.app = AppHandle::from_gpui(StandaloneRuntime::new(
                        root.clone(),
                        root.clone(),
                        root.clone(),
                    ));
                    let profile = json!({
                        "name":"Preview", "group":"开发环境", "remotePath":".",
                        "type":"rdp", "host":"demo.example", "port":3389,
                        "desktopResolution":"follow"
                    });
                    let id = ws.store.save_profile(None, profile).unwrap();
                    ws.desktop_fixture("rdp", w, cx);
                    ws.store.reload().unwrap();
                    ws.sessions.tabs[0]["profileId"] = id.clone().into();
                    ws.sessions.snapshot["workspaceRevision"] = 200.into();
                    ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = false.into();
                    ws.sessions.desktop_settings.clear();
                    ws.sync_desktop(w, cx);
                    if matches!(action, Action::Rate(_)) {
                        ws.desktop_connection_task(
                            "terminal-demo",
                            async {
                                Err(fileterm_lib::AppError::Command("reconnect failed".into()))
                            },
                            w,
                            cx,
                        );
                    }
                    ws.desktop_action("terminal-demo", action, w, cx);
                    assert!(
                        !ws.sessions.desktop_settings["terminal-demo"]
                            .pending
                            .is_empty()
                    );
                    id
                })
            });
            run_until(&view, cx, std::time::Duration::from_secs(5), |_, cx| {
                let ws = view.read(cx);
                ws.sessions
                    .desktop_settings
                    .get("terminal-demo")
                    .is_none_or(|o| o.pending.is_empty())
            });
            cx.update(|_, cx| {
                view.update(cx, |ws, _| {
                    if matches!(action, Action::Rate(_)) {
                        assert!(
                            ws.error
                                .as_deref()
                                .is_some_and(|e| e.contains("reconnect failed"))
                        );
                    } else {
                        assert!(ws.error.is_none(), "{:?}", ws.error);
                    }
                    ws.store.reload().unwrap();
                    let profile = ws.store.profiles.iter().find(|p| p["id"] == id).unwrap();
                    assert_eq!(profile[field], value);
                    assert_eq!(profile["desktopResolution"], "follow");
                })
            });
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn read_only_blocks_both_live_resize_and_legacy_reconnect_after_save() {
        for action in [Action::Scale(125), Action::Layout("dual")] {
            assert!(can_apply(action, false));
            assert!(!can_apply(action, true));
        }
        assert!(can_apply(Action::Mode("fit"), true));
    }
    #[test]
    fn reconnect_only_for_mode_and_legacy_resolution_changes() {
        assert!(reconnect(Action::Graphics("quality"), false));
        for legacy in [false, true] {
            assert_eq!(reconnect(Action::Scale(125), legacy), legacy);
            assert_eq!(reconnect(Action::Layout("dual"), legacy), legacy);
            assert_eq!(reconnect(Action::Resolution("follow"), legacy), legacy);
            assert!(!reconnect(Action::Resolution("keep"), legacy));
            assert!(!reconnect(Action::Rate(25), legacy));
        }
    }
}
