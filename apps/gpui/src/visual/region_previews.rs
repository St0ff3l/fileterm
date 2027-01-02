mod versions;
use versions::versions;
mod imports;
mod managers;
mod processes;
mod proxies;
mod tasks;
mod terminal;
mod tools;
use crate::Workspace;
use gpui_kit::component::WindowExt;
use gpui_kit::{
    App, AppContext, Context, Entity, HeadlessAppContext, InputEvent, MouseMoveEvent, ScrollDelta,
    ScrollEvent, Window, div, point,
    prelude::*,
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use serde_json::Value;
use std::{path::Path, sync::Arc, time::Duration};

pub(crate) fn scroll(w: &mut Window, cx: &mut App, dy: gpui_kit::Pixels) {
    w.dispatch_event(
        ScrollEvent {
            position: point(
                px(710.).min(w.viewport_size().width - px(40.)),
                px(400.).min(w.viewport_size().height * 0.6),
            ),
            delta: ScrollDelta::Pixels(point(px(0.), dy)),
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.render_frame(cx);
}

pub(crate) fn capture(dir: &Path, name: &str, w: &mut Window, cx: &mut App) {
    w.render_frame(cx);
    let img = w.render_to_image().unwrap();
    let viewport = w.viewport_size();
    let scaled = |n| (f32::from(n) * 1.25).round() as u32;
    assert_eq!(
        img.dimensions(),
        (scaled(viewport.width), scaled(viewport.height)),
        "{name}"
    );
    let isolated = name.starts_with("session-tunnel-delete")
        || name.starts_with("workspace-close-")
        || name.starts_with("workspace-serial-")
        || matches!(name, "key-note" | "key-import" | "file-permissions");
    if isolated || name == "home-approval-checked" {
        let card = w
            .find(if isolated { "surface" } else { "approval-card" })
            .bounds();
        let (left, top) = (scaled(card.left()), scaled(card.top()));
        image::imageops::crop_imm(
            &img,
            left,
            top,
            scaled(card.right()) - left,
            scaled(card.bottom()) - top,
        )
        .to_image()
        .save(dir.join(if isolated {
            format!("{name}.png")
        } else {
            "mcp-approval.png".into()
        }))
        .unwrap();
        if isolated {
            return;
        }
    }
    img.save(dir.join(format!("{name}.png"))).unwrap();
}

fn archive(
    app: &mut HeadlessAppContext,
    main: gpui_kit::AnyWindowHandle,
    view: &Entity<Workspace>,
    dir: &Path,
) {
    // On macOS the compact tab strip is 36 points, with a 24 point transfer strip below.
    app.update_window(main, |_, w, cx| {
        w.resize(size(px(1280.), px(780.)));
        view.update(cx, |ws, _| {
            ws.store.preferences["compactTabBar"] = true.into()
        });
        super::connected_workspace(view, w, cx);
    })
    .unwrap();
    app.simulate_window_scale_factor_change(main, 1.25);
    app.advance_clock(Duration::from_millis(500));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        w.right_click(("remote-item", 0usize), cx);
    })
    .unwrap();
    let save = |name, w: &mut Window, cx: &mut App| {
        w.render_frame(cx);
        let last = w.find_by_label("文件权限...").bounds();
        assert!(last.bottom() <= w.viewport_size().height);
        let img = w.render_to_image().unwrap();
        assert_eq!(img.dimensions(), (1600, 975));
        image::imageops::crop_imm(&img, 0, 45, 1600, 930)
            .to_image()
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    };
    app.run_until_parked();
    app.update_window(main, |_, w, cx| save("workspace-file-menu", w, cx))
        .unwrap();
    for label in ["上传", "下载", "压缩下载"] {
        app.run_until_parked();
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            let position = w
                .find_all_by_role(gpui_kit::Role::MenuItem)
                .into_iter()
                .find(|e| e.label().is_some_and(|s| s.starts_with(label)))
                .unwrap_or_else(|| panic!("missing submenu {label}"))
                .bounds()
                .center();
            w.dispatch_event(
                MouseMoveEvent {
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        if label == "上传" {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                w.find_by_label("选择文件上传…");
                save("workspace-file-upload", w, cx);
            })
            .unwrap();
        }
    }
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        w.find_by_label("系统下载目录");
        save("workspace-file-archive", w, cx);
    })
    .unwrap();
}

pub(crate) fn park_mouse(w: &mut Window, cx: &mut App) {
    w.dispatch_event(
        MouseMoveEvent {
            position: point(px(2.), px(2.)),
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}

fn approvals(view: &Entity<Workspace>, dir: &Path, w: &mut Window, cx: &mut App) {
    let requests: Value = serde_json::from_str(include_str!("approval_regions.json")).unwrap();
    park_mouse(w, cx);
    view.update(cx, |ws, cx| {
        ws.queue_approval(requests["mcp"].clone(), w, cx)
    });
    capture(dir, "home-approval-pending", w, cx);
    w.click("approval-risk", cx);
    park_mouse(w, cx);
    assert!(view.read(cx).approvals.front().unwrap().acknowledged);
    capture(dir, "home-approval-checked", w, cx);
    view.update(cx, |ws, cx| {
        ws.preview_busy_approval();
        cx.notify();
    });
    capture(dir, "home-approval-busy", w, cx);
    view.update(cx, |ws, cx| {
        ws.approvals.clear();
        ws.queue_approval(requests["cli"].clone(), w, cx);
    });
    capture(dir, "home-approval-cli", w, cx);
    view.update(cx, |ws, cx| {
        ws.approvals.clear();
        cx.notify();
    });
    w.render_frame(cx);
}

fn background_sessions(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    let original = app
        .update_window(main, |_, w, cx| {
            let original = view.update(cx, |ws, cx| {
                let previous = (
                    ws.store.profiles.clone(),
                    ws.store.preferences.clone(),
                    ws.sessions.snapshot.clone(),
                );
                ws.preview_background_sessions();
                cx.notify();
                previous
            });
            park_mouse(w, cx);
            w.render_frame(cx);
            capture(dir, "home-background", w, cx);
            w.hover("background-bg-ssh-01", cx);
            w.render_frame(cx);
            w.click("background-close-bg-ssh-01", cx);
            park_mouse(w, cx);
            assert!(w.has_active_dialog(cx));
            capture(dir, "home-background-close", w, cx);
            w.close_all_dialogs(cx);
            w.render_frame(cx);
            w.click("connection-sort", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.press("end", cx);
            w.press("enter", cx);
            original
        })
        .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        park_mouse(w, cx);
        w.render_frame(cx);
        assert!(
            w.find("background-bg-serial-04").bounds().top()
                < w.find("background-bg-ssh-01").bounds().top()
        );
        capture(dir, "home-background-sort", w, cx);
        view.update(cx, |ws, cx| {
            ws.preview_background_sessions();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("manager-search", cx);
        w.input("backup", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        park_mouse(w, cx);
        w.render_frame(cx);
        w.find("background-bg-sync-02");
        assert!(w.try_find("background-bg-ssh-01").is_none());
        capture(dir, "home-background-search", w, cx);
        w.press("cmd-a", cx);
        w.input("no-match", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("background-bg-sync-02").is_none());
        capture(dir, "home-background-empty", w, cx);
        view.update(cx, |ws, cx| {
            (
                ws.store.profiles,
                ws.store.preferences,
                ws.sessions.snapshot,
            ) = original;
            ws.navigate(crate::Page::Overview, cx);
        });
    })
    .unwrap();
}

#[test]
#[ignore = "renders the region gallery with Metal"]
fn mac_region_previews() {
    render_regions(None);
}

#[test]
#[ignore = "renders connection test confirmation feedback with Metal"]
fn mac_region_previews_connection_confirmation_timeout() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let editor = app.update(|cx| view.read(cx).editor_window.unwrap());
        app.simulate_window_scale_factor_change(editor, 1.25);
        app.update_window(editor, |_, w, cx| {
            crate::editor::feedback::capture(view, w, cx, |name, w, cx| {
                if name == "connection-confirmation-timeout" {
                    capture(dir, name, w, cx);
                }
            });
        })
        .unwrap();
    }));
}

#[test]
#[ignore = "renders resolved batch command with Metal"]
fn mac_region_previews_batch_resolved() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            Workspace::preview_batch_resolved(view, w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            w.find("batch-preview");
            capture(dir, "batch-preview-resolved", w, cx);
        })
        .unwrap();
    }));
}

#[test]
#[ignore = "renders key manager states with Metal"]
fn mac_region_previews_keys() {
    render_regions(Some(capture_keys));
}

fn capture_keys(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.preview_key_manager();
            cx.notify();
        });
        w.render_frame(cx);
    })
    .unwrap();
    app.simulate_window_scale_factor_change(main, 1.25);
    for state in [
        "list",
        "used",
        "menu",
        "delete",
        "failure",
        "retained",
        "folder",
        "rename",
        "expanded",
        "empty",
        "create",
        "collision",
        "remove",
        "conflict",
        "note",
        "import",
        "duplicate",
        "text",
    ] {
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "used" => w.right_click("key-row-1", cx),
                "menu" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.right_click("key-row-0", cx);
                }
                "delete" => managers::menu_action(w, cx, "删除密钥"),
                "failure" => {
                    view.update(cx, |ws, cx| {
                        let mut data: Value =
                            serde_json::from_str(include_str!("key_regions.json")).unwrap();
                        data["keys"][0]["usageCount"] = 1.into();
                        ws.key_library_changed(&data["keys"], cx);
                    });
                    w.click("ok", cx);
                }
                "retained" => w.press("escape", cx),
                "folder" => {
                    view.update(cx, |ws, cx| {
                        ws.preview_key_manager();
                        cx.notify();
                    });
                    w.render_frame(cx);
                    w.right_click("key-folder-demo", cx);
                }
                "rename" => managers::menu_action(w, cx, "重命名文件夹"),
                "expanded" | "empty" | "create" | "remove" => {
                    w.press("escape", cx);
                    view.update(cx, |ws, cx| {
                        ws.preview_key_folders(state == "empty", state == "remove");
                        cx.notify();
                    });
                    w.render_frame(cx);
                    match state {
                        "create" => {
                            w.click("manager-actions", cx);
                            w.render_frame(cx);
                            w.click("新建文件夹", cx);
                        }
                        "remove" => {
                            w.click("folder-delete-demo", cx);
                        }
                        _ => w.click("key-folder-demo", cx),
                    }
                }
                "collision" => {
                    w.input("测试", cx);
                    w.press("enter", cx);
                }
                "conflict" => w.click("ok", cx),
                "note" | "import" | "duplicate" | "text" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    assert!(!w.has_active_dialog(cx));
                    view.update(cx, |ws, cx| {
                        if state == "note" {
                            ws.preview_key_manager();
                        }
                        ws.preview_key_form(state, w, cx)
                    });
                    w.render_frame(cx);
                    if state == "text" {
                        w.click("key-text-mode", cx);
                    }
                }
                _ => {}
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            assert_eq!(
                w.has_active_dialog(cx),
                matches!(
                    state,
                    "delete"
                        | "failure"
                        | "note"
                        | "import"
                        | "duplicate"
                        | "text"
                        | "remove"
                        | "conflict"
                ),
                "{state}"
            );
            assert_eq!(
                w.try_find("popup-menu").is_some(),
                matches!(state, "used" | "menu" | "folder"),
                "{state}"
            );
            if matches!(state, "import" | "duplicate" | "text" | "note") {
                assert_eq!(
                    w.try_find("key-choose-file").is_some(),
                    matches!(state, "import" | "duplicate")
                );
            }
            if state == "conflict" {
                assert!(w.try_find("ok").is_some());
            }
            capture(dir, &format!("home-keys-{state}"), w, cx);
        })
        .unwrap();
    }
}

fn capture_call_records(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    app.simulate_window_scale_factor_change(main, 1.25);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.preview_call_records();
            cx.notify();
        });
        capture(dir, "home-call-records", w, cx);
        for (row, scene) in [
            ("record-0", "home-call-detail"),
            ("record-1", "home-call-error"),
        ] {
            if scene == "home-call-detail" {
                w.right_click(row, cx);
                assert!(!w.has_active_dialog(cx));
                w.press("enter", cx);
            } else {
                w.click(row, cx);
            }
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            capture(dir, scene, w, cx);
            if scene == "home-call-detail" {
                let before = w.find("record-detail").bounds().top();
                scroll(w, cx, px(-1600.));
                capture(dir, "home-call-params", w, cx);
                assert!(w.find("record-detail").bounds().top() < before);
            }
            w.close_all_dialogs(cx);
            w.render_frame(cx);
        }
        w.click("record-0", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        w.click("ok", cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("other".into()));
        w.simulate_next_frame(cx);
        park_mouse(w, cx);
        capture(dir, "home-call-copy-failed", w, cx);
        w.find("ssh-error");
        w.close_all_dialogs(cx);
        w.render_frame(cx);
        let previous = view.update(cx, |ws, cx| {
            cx.notify();
            std::mem::replace(
                &mut ws.store.preferences["maskConnectionAddresses"],
                true.into(),
            )
        });
        w.render_frame(cx);
        w.click("record-0", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert!(w.try_find("record-command").is_none());
        assert!(w.try_find("record-params").is_none());
        park_mouse(w, cx);
        capture(dir, "home-call-masked", w, cx);
        w.close_all_dialogs(cx);
        view.update(cx, |ws, cx| {
            ws.store.preferences["maskConnectionAddresses"] = previous;
            ws.navigate(crate::Page::Overview, cx);
        });
    })
    .unwrap();
}

#[test]
#[ignore = "renders call records and copy failure with Metal"]
fn mac_region_previews_call_records() {
    render_regions(Some(capture_call_records));
}

#[test]
#[ignore = "renders terminal states with Metal"]
fn mac_region_previews_terminal() {
    render_regions(Some(terminal::capture_terminal));
}

#[test]
#[ignore = "renders command parameters with Metal"]
fn mac_region_previews_commands() {
    render_regions(Some(terminal::capture_commands));
}

#[test]
#[ignore = "renders editor save and discard states with Metal"]
fn mac_region_previews_file_editor() {
    render_regions(Some(crate::file_editor::capture_states));
}

#[test]
#[ignore = "renders transfer copy policy and submitting states with Metal"]
fn mac_region_previews_copy() {
    render_regions(Some(tools::capture_copy));
}

#[test]
#[ignore = "renders monitoring states with Metal"]
fn mac_region_previews_process() {
    render_regions(Some(processes::capture_processes));
}

#[test]
#[ignore = "renders tmux confirmation with Metal"]
fn mac_region_previews_tmux() {
    render_regions(Some(tools::capture_tmux));
}

#[test]
#[ignore = "renders the network notice with Metal"]
fn mac_region_previews_network() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let editor = app.update(|cx| view.read(cx).editor_window.unwrap());
        capture_connection_forms(app, view, editor, dir);
        app.update_window(editor, |_, w, _| w.resize(size(px(900.), px(672.))))
            .unwrap();
        app.simulate_window_scale_factor_change(editor, 1.25);
        app.run_until_parked();
        app.update_window(editor, |_, w, cx| {
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(300));
        app.update_window(editor, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            w.find("editor-select-proxyMode");
            capture(dir, "connection-network", w, cx);
        })
        .unwrap();
    }));
}

fn capture_connection_forms(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    editor: gpui_kit::AnyWindowHandle,
    dir: &Path,
) {
    app.update_window(editor, |_, w, _| {
        w.resize(crate::editor_window::EDITOR_SIZE)
    })
    .unwrap();
    app.simulate_window_scale_factor_change(editor, 1.25);
    app.run_until_parked();
    crate::editor::profile_previews::capture(app, view, editor, |name, w, cx| {
        park_mouse(w, cx);
        w.render_frame(cx);
        if matches!(
            name,
            "profile-alias-auth" | "profile-ftp-auth" | "profile-ftps"
        ) {
            scroll(w, cx, px(-1600.));
        }
        capture(dir, name, w, cx);
        if matches!(
            name,
            "profile-alias-auth" | "profile-ftp-auth" | "profile-ftps" | "profile-paths"
        ) {
            scroll(w, cx, px(1600.));
        }
    });
    crate::editor::profile_previews::auth::capture(app, view, editor, |name, w, cx| {
        if name != "auth-ssh-hover" {
            park_mouse(w, cx);
        }
        capture(dir, name, w, cx);
    });
}

#[test]
#[ignore = "renders the manager search and toolbar previews"]
fn mac_region_previews_managers() {
    render_regions(Some(managers::managers));
}

#[test]
#[ignore = "renders security and execution policy notices with Metal"]
fn mac_region_previews_notices() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "settings")
                .and_then(|f| f.handle)
                .unwrap()
        });
        app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
            .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            w.click("settings-security", cx);
            let fixture = serde_json::from_str(include_str!("server_regions.json")).unwrap();
            view.update(cx, |ws, cx| {
                ws.settings.preview_tab("security", &fixture);
                cx.notify();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(400));
        app.update_window(child, |_, w, cx| {
            park_mouse(w, cx);
            capture(dir, "settings-security", w, cx);
            scroll(w, cx, px(-4000.));
            capture(dir, "settings-security-actions", w, cx);
            scroll(w, cx, px(4000.));
            crate::settings::agent::previews::capture(view, w, cx, |name, w, cx| {
                capture(dir, name, w, cx)
            });
        })
        .unwrap();
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.store.preferences["compactTabBar"] = false.into();
                ws.preview_key_manager();
                ws.preview_key_form("duplicate", w, cx);
                cx.notify();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.find("key-choose-file");
            capture(dir, "home-keys-duplicate", w, cx);
        })
        .unwrap();
    }));
}

type Capture = fn(&mut HeadlessAppContext, &Entity<Workspace>, &Path);
pub(crate) fn render_regions(focused: Option<Capture>) {
    for variant in ["dark", "light", "dark-classic", "light-classic"] {
        let mut app = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(gpui_kit::assets::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        let (mut store, root) = crate::visual::fixture();
        store.preferences["followSystemTheme"] = false.into();
        store.preferences["theme"] = if variant.starts_with("dark") {
            "fileterm-dark"
        } else {
            "fileterm-light"
        }
        .into();
        store.preferences["pillButtons"] = (!variant.ends_with("classic")).into();
        if focused.is_some() {
            store.preferences["compactTabBar"] = true.into();
            store.preferences["maskConnectionAddresses"] = false.into();
        }
        app.update(|cx| {
            crate::initialize(cx, &store);
        });
        let mut view = None;
        let main = app
            .open_window(size(px(1280.), px(820.)), |w, cx| {
                let ws = cx.new(|cx| Workspace::new(store, w, cx));
                view = Some(ws.clone());
                cx.new(|cx| gpui_kit::base::Root::new(ws, w, cx))
            })
            .unwrap();
        let view = view.unwrap();
        // With PingFang the English action row needs 599.6 of the available 600 points.
        if focused.is_none()
            && variant == "dark"
            && crate::ui::ui_font(&Value::Null).family.as_ref() == "PingFang SC"
        {
            for scale in [1., 1.25, 1.5, 2.] {
                app.simulate_window_scale_factor_change(main.into(), scale);
                app.update_window(main.into(), |_, w, cx| {
                    cx.set_reduce_motion(true);
                    view.update(cx, |ws, cx| {
                        ws.zh = false;
                        cx.notify();
                    });
                    w.render_frame(cx);
                    let first = w.find("overview-new").bounds();
                    let last = w.find("overview-terminal").bounds();
                    assert_eq!(first.top(), last.top(), "English actions at {scale}x");
                })
                .unwrap();
            }
            app.update(|cx| {
                view.update(cx, |ws, cx| {
                    ws.zh = true;
                    cx.notify();
                })
            });
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/dialog-previews")
            .join(variant);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(capture_group) = focused {
            capture_group(&mut app, &view, &dir);
            drop(app);
            fileterm_lib::services::logging::flush();
            std::fs::remove_dir_all(root).unwrap();
            continue;
        }
        capture_keys(&mut app, &view, &dir);
        proxies::capture_routes(&mut app, &view, &dir);
        for name in ["key-note", "key-import"] {
            app.update_window(main.into(), |_, w, cx| {
                w.press("escape", cx);
                w.render_frame(cx);
                view.update(cx, |ws, cx| ws.preview_library_dialog(name, w, cx));
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(350));
            app.update_window(main.into(), |_, w, cx| capture(&dir, name, w, cx))
                .unwrap();
        }
        app.update_window(main.into(), |_, w, cx| {
            w.press("escape", cx);
            view.update(cx, |ws, cx| {
                ws.page = crate::Page::Overview;
                cx.notify();
            });
        })
        .unwrap();
        crate::interaction::previews::capture(&mut app, &view, |name, w, cx| {
            capture(&dir, name, w, cx)
        });
        app.simulate_window_scale_factor_change(main.into(), 1.25);
        app.update_window(main.into(), |_, w, cx| {
            cx.set_reduce_motion(true);
            let snapshot: Value =
                serde_json::from_str(include_str!("../session/fixture.json")).unwrap();
            view.update(cx, |ws, cx| {
                ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                let scenes: Value =
                    serde_json::from_str(include_str!("version_regions.json")).unwrap();
                let mut svn = scenes["version-svn-repository"]["profile"].clone();
                svn["id"] = "docs".into();
                svn["type"] = "svn".into();
                svn["lastUsedAt"] = 122.into();
                svn["order"] = 0.into();
                ws.store.profiles.push(svn);
                cx.notify();
            });
            w.render_frame(cx);
            capture(&dir, "home-overview", w, cx);
            w.hover("recent-docs", cx);
            w.render_frame(cx);
            w.hover("recent-connect-docs", cx);
            capture(&dir, "home-card-hover", w, cx);
            view.update(cx, |ws, cx| {
                ws.store.profiles.clear();
                cx.notify();
            });
            w.render_frame(cx);
            approvals(&view, &dir, w, cx);
            w.hover("quick-commands", cx);
            capture(&dir, "home-quick-hover", w, cx);
            w.right_click("quick-terminal", cx);
            park_mouse(w, cx);
            w.press("tab", cx);
            capture(&dir, "home-quick-focus", w, cx);
            assert!(
                w.find("overview-focus-ring")
                    .bounds()
                    .contains(&w.find("quick-commands").bounds().center())
            );
        })
        .unwrap();

        capture_call_records(&mut app, &view, &dir);
        background_sessions(&mut app, &view, &dir);
        app.update_window(main.into(), |_, w, cx| {
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "settings")
                .and_then(|f| f.handle)
                .unwrap()
        });
        app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
            .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            let y = w.find("fileIconTheme").bounds().top();
            scroll(w, cx, px(377.) - y);
            w.dispatch_event(
                MouseMoveEvent {
                    position: point(px(2.), px(2.)),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            capture(&dir, "settings-file-icons", w, cx);
            crate::settings::capture_icon_choices(&view, w, cx, |name, w, cx| {
                capture(&dir, name, w, cx)
            });
            crate::settings::agent::previews::capture(&view, w, cx, |name, w, cx| {
                capture(&dir, name, w, cx)
            });
        })
        .unwrap();
        app.update_window(main.into(), |_, w, cx| {
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let editor = app.update(|cx| view.read(cx).editor_window.unwrap());
        capture_connection_forms(&mut app, &view, editor, &dir);
        app.update_window(editor, |_, w, cx| {
            crate::editor::feedback::capture(&view, w, cx, |name, w, cx| {
                capture(&dir, name, w, cx)
            });
            for (name, edit) in [("connection-svn", false), ("connection-svn-edit", true)] {
                view.update(cx, |ws, cx| ws.preview_svn_editor(edit, w, cx));
                w.render_frame(cx);
                w.render_frame(cx);
                if edit {
                    scroll(w, cx, px(-1200.));
                }
                capture(&dir, name, w, cx);
            }
        })
        .unwrap();
        versions(&mut app, &view, &dir);
        archive(&mut app, main.into(), &view, &dir);
        managers::managers(&mut app, &view, &dir);
        tools::capture_tools(&mut app, &view, &dir);
        processes::capture_processes(&mut app, &view, &dir);
        tools::capture_tmux(&mut app, &view, &dir);
        drop(app);
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }
}
