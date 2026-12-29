use crate::{Page, Store, Workspace, initialize};
use fileterm_lib::{
    runtime::{AppHandle, WebRuntime},
    storage,
};
use gpui_kit::{App, AppContext, Window, px, size, test::TestWindowExt};
use serde_json::json;
use std::path::PathBuf;

pub(crate) fn fixture() -> (Store, PathBuf) {
    assert!(storage::portable_config_directory().is_none());
    let root = std::env::temp_dir().join(storage::new_id("gpui-workspace"));
    let mut store = Store::from_app(AppHandle::from_web(WebRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    )))
    .unwrap();
    store.preferences["locale"] = "zhCN".into();
    store.save_folder(None, "开发环境").unwrap();
    for (kind, name, port, group) in [
        ("ftp", "镜像站", 21, "默认"),
        ("telnet", "测试设备", 23, "默认"),
        ("ssh", "开发主机", 22, "开发环境"),
    ] {
        store
            .save_profile(
                None,
                json!({"type":kind,"host":format!("{kind}.example.test"),"port":port,
            "name":name,"group":group,"remotePath":"/","username":"demo","authType":"password"}),
            )
            .unwrap();
    }
    store.profiles[0]["lastUsedAt"] = 123.into();
    (store, root)
}

fn assert_home(w: &mut Window, cx: &mut App) {
    w.render_frame(cx);
    let new = w.find("overview-new").bounds();
    let manager = w.find("overview-connections").bounds();
    assert_eq!(new.size.height, px(44.));
    assert_eq!(new.origin.y, manager.origin.y);
    assert!(new.right() < manager.left());
    assert!(manager.right() < w.viewport_size().width);
}

pub(crate) fn open_workspace(
    cx: &mut gpui_kit::TestAppContext,
) -> (
    gpui_kit::Entity<Workspace>,
    &mut gpui_kit::VisualTestContext,
    PathBuf,
) {
    let (store, root) = fixture();
    cx.update(gpui_kit::init);
    let mut workspace = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut workspace = Workspace::new(store, w, cx);
            workspace.embedded_editor = true;
            workspace
        });
        workspace = Some(view.clone());
        gpui_kit::base::Root::new(view, w, cx)
    });
    (workspace.unwrap(), cx, root)
}

fn connected_workspace(view: &gpui_kit::Entity<Workspace>, w: &mut Window, cx: &mut App) {
    view.update(cx, |ws, cx| {
        let snapshot: serde_json::Value =
            serde_json::from_str(include_str!("session/fixture.json")).unwrap();
        ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
        ws.sessions.apply(snapshot, cx);
        ws.sessions.active = Some("terminal-demo".into());
        ws.sessions.focus.focus(w, cx);
    });
    w.render_frame(cx);
}

#[gpui_kit::test]
fn connected_workspace_restores_files_and_preserves_the_active_tab(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        connected_workspace(&view, w, cx);
        assert_eq!(w.find(("tab", 1usize)).selected(), Some(true));
        assert_eq!(w.find("file-panel-drawer-toggle").selected(), Some(false));
        let original = w.find("terminal-area").bounds();
        assert_eq!(original.left(), px(220.));
        w.click("file-panel-drawer-toggle", cx);
        assert!(w.find("terminal-area").bounds().size.height > original.size.height);
        assert_eq!(w.find("file-panel-drawer-toggle").selected(), Some(true));
        w.click("file-panel-drawer-toggle", cx);
        assert_eq!(w.find("terminal-area").bounds(), original);
        w.click("dock-history", cx);
        assert_eq!(w.find("dock-history").selected(), Some(true));
        w.click("dock-options", cx);
        assert_eq!(w.find("dock-history").selected(), Some(false));
        assert_eq!(w.find("dock-options").selected(), Some(true));
        assert_eq!(
            view.read(cx).sessions.active.as_deref(),
            Some("terminal-demo")
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn navigate_to_connections(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        assert_home(w, cx);
        let home = w.find("sidebar-material-dashboard");
        assert_eq!(home.selected(), Some(true));
        assert_eq!(home.bounds().size, size(px(187.), px(40.)));
        assert_eq!(
            w.find(("tab", 0usize)).bounds().size,
            size(px(132.), px(48.))
        );
        w.click("overview-connections", cx);
        assert_eq!(w.find("sidebar-material-dashboard").selected(), Some(false));
        assert_eq!(
            w.find("sidebar-material-settings_ethernet").selected(),
            Some(true)
        );
        assert_eq!(workspace.read(cx).page, Page::Connections);
        assert_eq!(workspace.read(cx).store.profiles.len(), 3);
        workspace.update(cx, |s, cx| s.navigate(Page::Overview, cx));
        w.render_frame(cx);
        w.click("overview-new", cx);
        assert!(workspace.read(cx).editor.is_some());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn independent_home_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        w.click("overview-connections", cx);
        w.click("app-plus", cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        assert_eq!(workspace.read(cx).sessions.order.len(), 2);
        w.press("ctrl-shift-tab", cx);
        assert_eq!(workspace.read(cx).page, Page::Connections);
        w.press("ctrl-tab", cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-shift-w"
            },
            cx,
        );
        assert_eq!(workspace.read(cx).page, Page::Connections);
        assert_eq!(workspace.read(cx).sessions.order.len(), 1);
        w.click(("close", 0usize), cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        assert_eq!(workspace.read(cx).sessions.order.len(), 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn scale_and_preference_changes(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1024.), px(640.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.set_preference(
                json!({
                    "theme":"fileterm-light", "followSystemTheme":false, "locale":"enUS",
                    "compactTabBar":true, "maskConnectionAddresses":true
                }),
                w,
                cx,
            )
        });
        assert!(!workspace.read(cx).zh);
        assert!(!workspace.read(cx).palette.dark);
        let prefs =
            fileterm_lib::commands::app_get_ui_preferences(workspace.read(cx).store.app.clone())
                .unwrap();
        assert!(prefs.compact_tab_bar && prefs.mask_connection_addresses);
        for factor in [1., 1.25, 1.5] {
            w.set_scale_factor(factor);
            assert_home(w, cx);
            w.click("overview-connections", cx);
            let actions = w.find("manager-actions").bounds();
            assert!(actions.right() <= w.viewport_size().width);
            assert!(actions.bottom() <= w.viewport_size().height);
            workspace.update(cx, |s, cx| s.navigate(Page::Overview, cx));
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

// Run on a desktop with GPU support. The fixture never reads the installed library.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "requires a native Windows graphics session"]
fn native_frames() {
    let (store, root) = fixture();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/frames");
    std::fs::create_dir_all(&dir).unwrap();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            let mut options = initialize(cx, &store);
            options.show = false;
            options.focus = false;
            let opening = gpui_kit::open_window(options, cx, move |w, cx| {
                cx.new(|cx| Workspace::new(store, w, cx))
            });
            cx.spawn(async move |cx| {
                let (window, view) = opening.await.unwrap();
                let capture = |name: &str, w: &mut Window, cx: &mut App| {
                    w.render_frame(cx);
                    let image = w.render_to_image().unwrap();
                    image.save(dir.join(format!("{name}.png"))).unwrap();
                    // Sample solid fills away from glyphs and rounded corners. Expected
                    // RGBs come from the rendered FileTerm theme at rest.
                    let fill = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>, expected: [u8; 3]| {
                        let at = |v| (f32::from(v) * w.scale_factor()).round() as u32;
                        let pixel =
                            image.get_pixel(at(bounds.left() + px(5.)), at(bounds.center().y));
                        // The floating menu casts a translucent shadow on the active dock button.
                        let tolerance = if matches!(name,"session-history"|"session-options") {2} else {0};
                        assert!(pixel.0[..3].iter().zip(expected).all(|(a,b)|a.abs_diff(b)<=tolerance),
                            "{name} / {bounds:?}: {:?}, expected {expected:?}",pixel.0);
                    };
                    let check = |id: &'static str, expected: [u8;3]|fill(w.find(id).bounds(),expected);
                    match name {
                        "session" => {
                            check("file-tab-files",[42;3]);
                            check("file-tab-commands",[36;3]);
                            fill(w.find(("process-sort",1usize)).bounds(),[41,63,95]);
                            fill(w.find(("tab",1usize)).bounds(),[30;3]);
                        }
                        "session-selected" => {
                            fill(w.find(("process-sort",0usize)).bounds(),[41,63,95]);
                            let mut row = w.find(("remote-item",0usize)).bounds();
                            row.origin.x += px(132.);
                            fill(row,[58,61,66]);
                        }
                        "session-history" => check("dock-history",[56,58,64]),
                        "session-options" => check("dock-options",[55,58,65]),
                        "overview" => {
                            check("sidebar-material-dashboard", [48; 3]);
                            check("sidebar-material-settings_ethernet", [36; 3]);
                            check("overview-new", [231; 3]);
                        }
                        "connections" => {
                            check("sidebar-material-dashboard", [36; 3]);
                            check("sidebar-material-settings_ethernet", [48; 3]);
                            check("nav-", [42; 3]);
                        }
                        "editor" => {
                            check("editor-section-general", [42; 3]);
                            check("editor-protocol-ssh", [36; 3]);
                            check("editor-protocol-rdp", [21; 3]);
                            check("editor-target-server", [39, 107, 204]);
                            check("editor-target-network-device", [21; 3]);
                            check("editor-save", [39, 107, 204]);
                        }
                        "editor-network" => {
                            check("editor-target-server", [21; 3]);
                            check("editor-target-network-device", [39, 107, 204]);
                        }
                        "editor-rdp" => {
                            check("editor-protocol-ssh", [21; 3]);
                            check("editor-protocol-rdp", [36; 3]);
                        }
                        "editor-advanced" => {
                            check("editor-section-general", [36; 3]);
                            check("editor-section-advanced", [42; 3]);
                        }
                        "editor-light" => {
                            check("editor-section-general", [239; 3]);
                            check("editor-protocol-ssh", [235, 235, 238]);
                            check("editor-protocol-rdp", [250; 3]);
                            check("editor-target-network-device", [22, 94, 194]);
                        }
                        "connections-light" => check("sidebar-material-settings_ethernet", [231, 231, 234]),
                        "overview-light" => check("sidebar-material-dashboard", [231, 231, 234]),
                        _ => {}
                    }
                };
                let settle = std::time::Duration::from_millis(220);
                let entrance = std::time::Duration::from_millis(720);
                window.update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let fonts = cx.text_system();
                    for family in ["HarmonyOS Sans","HarmonyOS Sans SC"] {
                        let id = fonts.resolve_font(&gpui_kit::font(family));
                        assert_eq!(fonts.get_font_for_id(id).unwrap().family.as_ref(),family);
                    }
                }).unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        assert_home(w, cx);
                        w.hover("overview-welcome", cx);
                        capture("overview", w, cx);
                        w.click("overview-connections", cx);
                        assert_eq!(view.read(cx).page, Page::Connections);
                        w.hover("manager-head", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("connections", w, cx);
                        view.update(cx, |s, cx| s.edit_profile(None, false, w, cx));
                    })
                    .unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                let child = loop {
                    if let Some(child) = cx.update(|cx| view.read(cx).editor_window) {
                        break child;
                    }
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Connection window did not open"
                    );
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                };
                // On Windows the requested bounds of a hidden window are applied on show.
                let requested = size(px(860.), px(680.));
                child.update(cx, |_, w, _| w.resize(requested)).unwrap();
                while child
                    .update(cx, |_, w, _| {
                        let actual = w.viewport_size();
                        (actual.width - requested.width).abs() > px(1.)
                            || (actual.height - requested.height).abs() > px(1.)
                    })
                    .unwrap()
                {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Connection window did not resize"
                    );
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                }
                child
                    .update(cx, |_, w, cx| {
                        capture("editor", w, cx);
                        w.click("editor-target-network-device", cx);
                        w.hover("editor-input-name", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-network", w, cx);
                        w.click("editor-protocol-rdp", cx);
                        w.hover("editor-input-name", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-rdp", w, cx);
                        w.click("editor-protocol-ssh", cx);
                        w.click("editor-section-advanced", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-advanced", w, cx);
                        w.click("editor-section-general", cx);
                        w.hover("editor-input-name", cx);
                        view.update(cx, |s, cx| {
                            s.set_preference(json!({"theme":"fileterm-light","followSystemTheme":false}), w, cx);
                        });
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-light", w, cx);
                        view.read(cx).store.app.emit("ssh:interaction", json!({
                            "requestId":"fixture", "flowId":"test", "kind":"credentials", "passwordOnly":true
                        })).unwrap();
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        let ws = view.read(cx);
                        assert_eq!(ws.interactions.len(), 1);
                        assert_ne!(w.focused(cx), Some(ws.editor.as_ref().unwrap().focus.clone()));
                        assert!(w.focused(cx).is_some());
                        ws.store.app.emit("ssh:interaction-flow-ended", "test").unwrap();
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        assert!(view.read(cx).interactions.is_empty());
                        w.click("editor-cancel", cx);
                    })
                    .unwrap();
                window
                    .update(cx, |_, w, cx| {
                        assert!(view.read(cx).editor.is_none());
                        view.update(cx, |s, cx| {
                            s.set_preference(
                                json!({
                                    "theme":"fileterm-light", "followSystemTheme":false,
                                    "locale":"enUS", "maskConnectionAddresses":true
                                }),
                                w,
                                cx,
                            )
                        });
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("connections-light", w, cx);
                        view.update(cx, |s, cx| s.navigate(Page::Overview, cx));
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("overview-light", w, cx);
                        connected_workspace(&view,w,cx);
                        capture("session-light",w,cx);
                        view.update(cx, |s,cx|s.set_preference(json!({
                            "theme":"fileterm-dark","locale":"zhCN","followSystemTheme":false,"maskConnectionAddresses":false
                        }),w,cx));
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("session",w,cx);
                        w.click("dock-history",cx);
                        w.hover("file-tab-files",cx);
                        capture("session-history",w,cx);
                        w.click("dock-options",cx);
                        w.hover("file-tab-files",cx);
                        capture("session-options",w,cx);
                        w.click("dock-options",cx);
                        w.click("file-panel-drawer-toggle",cx);
                        capture("session-collapsed",w,cx);
                        w.click("file-panel-drawer-toggle",cx);
                        w.click("app-server",cx);
                        assert!(view.read(cx).sessions.host_tools_open);
                        capture("session-host",w,cx);
                        w.click("material-auto_awesome",cx);
                        assert!(view.read(cx).sessions.copilot_open);
                        capture("session-ai",w,cx);
                        w.click("close-copilot",cx);
                        assert!(!view.read(cx).sessions.copilot_open);
                        w.render_frame(cx);
                        w.click(("process-sort",0usize),cx);
                        w.click(("remote-item",0usize),cx);
                        w.hover("file-tab-files",cx);
                        assert_eq!(w.find(("remote-item",0usize)).selected(),Some(true));
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        capture("session-selected",w,cx);
                        w.click("remote-capabilities",cx);
                        w.render_frame(cx);
                        assert_eq!(w.find("capability-body").bounds().size.width,px(300.));
                        capture("capabilities",w,cx);
                        w.click("remote-capabilities",cx);
                        view.update(cx,|ws,cx|{
                            let snapshot = crate::session::monitor_fixture();
                            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                            ws.sessions.apply(snapshot,cx);
                            ws.sessions.active=Some("terminal-demo".into());
                        });
                        w.render_frame(cx);
                        capture("monitor",w,cx);
                        w.scroll(("metric",2usize),gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.),px(-152.))),cx);
                        w.render_frame(cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        capture("monitor-scrolled",w,cx);
                        w.click("system-info",cx);
                        capture("details-system",w,cx);
                        w.click(("process-row",0usize),cx);
                        capture("details-process",w,cx);
                        w.click("network-rates",cx);
                        capture("details-network",w,cx);
                    }).unwrap();
                for (page,name) in [(Page::Keys,"keys-data"),(Page::Proxies,"proxies"),(Page::Records,"records-data"),(Page::Settings,"settings-interface")] {
                    window.update(cx,|_,w,cx|{
                        view.update(cx,|s,cx|{
                            if page == Page::Settings {s.navigate(page,cx);} else {s.set_library_fixture(page);}
                            cx.notify();
                        });
                        w.render_frame(cx);
                    }).unwrap();
                    cx.background_executor().timer(entrance).await;
                    window.update(cx,|_,w,cx|capture(name,w,cx)).unwrap();
                }
                window.update(cx,|_,w,cx|{
                        w.click("view",cx);
                        w.render_frame(cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx,|_,w,cx|{
                        capture("menu-view",w,cx);
                        w.remove_window();
                        cx.quit();
                    })
                    .unwrap();
            })
            .detach();
        });
    std::fs::remove_dir_all(root).unwrap();
}
