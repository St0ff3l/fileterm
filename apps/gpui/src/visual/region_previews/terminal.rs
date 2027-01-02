use super::*;
use gpui_kit::{ClipboardItem, EntityInputHandler};

fn prepare_terminal(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
) -> gpui_kit::AnyWindowHandle {
    let main = app.update(|cx| view.read(cx).main_window);
    app.simulate_window_scale_factor_change(main, 1.25);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.resize(size(px(1280.), px(780.)));
        view.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
            let id = "terminal-demo";
            snapshot["sessions"][id]["deviceMode"] = "network-device".into();
            snapshot["sessions"][id]["aiSessionRevision"] = "region-preview".into();
            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some(id.into());
            ws.sessions.focus.focus(w, cx);
            cx.notify();
        });
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    main
}

#[test]
#[ignore = "renders file filter, mode selector and connection form with Metal"]
fn mac_region_previews_form_fields() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            w.resize(size(px(1280.), px(780.)));
            view.update(cx, |ws, _| {
                ws.store.preferences["compactTabBar"] = true.into()
            });
            super::super::connected_workspace(view, w, cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(500));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            w.click("remote-filter", cx);
            w.render_frame(cx);
            save(w, "filter-focus", dir);
            w.click("file-pane-mode", cx);
            w.render_frame(cx);
            w.hover(("dropdown-option", 1usize), cx);
            w.render_frame(cx);
            save(w, "file-mode", dir);
            w.press("escape", cx);
            w.render_frame(cx);
            w.resize(size(px(1280.), px(820.)));
            let _panel = Workspace::preview_file_dialog(view, "file-permissions", w, cx);
            w.render_frame(cx);
            w.render_frame(cx);
            capture(dir, "file-permissions", w, cx);
            w.close_all_dialogs(cx);
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
        })
        .unwrap();
        app.run_until_parked();
        let editor = app.update(|cx| view.read(cx).editor_window.unwrap());
        app.simulate_window_scale_factor_change(editor, 1.25);
        app.update_window(editor, |_, w, cx| {
            w.resize(size(px(860.), px(680.)));
            park_mouse(w, cx);
            w.render_frame(cx);
            capture(dir, "connection-editor", w, cx);
        })
        .unwrap();
    }));
}

#[test]
#[ignore = "renders a rejected device paste with Metal"]
fn mac_region_previews_paste_failure() {
    render_regions(Some(|app, view, dir| {
        let main = prepare_terminal(app, view);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.disconnect_preview_writer();
                ws.paste(ClipboardItem::new_string("first\nsecond".into()), w, cx);
            });
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            w.click("paste-wait", cx);
            w.render_frame(cx);
            w.click("ok", cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(500));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(view.read(cx).sessions.line_paste.is_none());
            assert!(view.read(cx).sessions.focus.is_focused(w));
            save(w, "paste-write-failed", dir);
        })
        .unwrap();
    }));
}

pub(super) fn capture_terminal(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = prepare_terminal(app, view);
    for state in ["menu", "empty", "hit", "regex", "miss"] {
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "menu" => w.right_click("terminal-viewport", cx),
                "empty" => managers::menu_action(w, cx, "查找"),
                "hit" => w.input("Ubuntu", cx),
                "regex" => {
                    w.click("find-case", cx);
                    w.render_frame(cx);
                    w.click("find-regex", cx);
                    w.render_frame(cx);
                    w.press("cmd-a", cx);
                    w.input("Ubu[a-z]+", cx);
                }
                "miss" => {
                    w.click("find-case", cx);
                    w.render_frame(cx);
                    w.click("find-regex", cx);
                    w.render_frame(cx);
                    w.press("cmd-a", cx);
                    w.input("no-match", cx);
                }
                _ => unreachable!(),
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(500));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            assert_eq!(w.try_find("find-close").is_some(), state != "menu");
            assert_eq!(
                w.try_find("find-count").is_some(),
                matches!(state, "hit" | "regex")
            );
            assert_eq!(w.try_find("find-miss").is_some(), state == "miss");
            save(w, &format!("find-{state}"), dir);
        })
        .unwrap();
    }
    app.update_window(main, |_, w, cx| {
        w.click("find-close", cx);
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.paste(ClipboardItem::new_string("first\nsecond".into()), w, cx);
        });
    })
    .unwrap();
    for state in ["prompt", "error", "timed"] {
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            if state != "prompt" {
                w.click(if state == "error" { "ok" } else { "paste-wait" }, cx);
            }
            park_mouse(w, cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(view.read(cx).sessions.line_paste.is_none());
            save(w, &format!("paste-{state}"), dir);
        })
        .unwrap();
    }
    app.update_window(main, |_, w, cx| {
        w.press("escape", cx);
        view.update(cx, |ws, cx| {
            let mut snapshot = ws.sessions.snapshot.clone();
            let root = "terminal-demo";
            let mut tab = snapshot["tabs"][0].clone();
            tab["id"] = "right".into();
            tab["paneRootTabId"] = root.into();
            snapshot["tabs"].as_array_mut().unwrap().push(tab);
            let mut child = snapshot["sessions"][root].clone();
            child["terminalTranscript"] = "demo@dev-server:right$ ".into();
            child["aiSessionRevision"] = "right".into();
            snapshot["sessions"]["right"] = child;
            let regions: Value =
                serde_json::from_str(include_str!("../workspace_regions.json")).unwrap();
            snapshot["tabs"][0]["paneRoot"] = regions["pair"].clone();
            snapshot["activePaneTabIdByRoot"][root] = "right".into();
            snapshot["workspaceRevision"] =
                (snapshot["workspaceRevision"].as_u64().unwrap_or(200) + 1).into();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some(root.into());
            ws.sessions.focus.focus(w, cx);
            cx.notify();
        });
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(500));
    for state in ["divider", "hover", "menu", "search"] {
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "divider" => w.hover("pane-divider-[]-0", cx),
                "hover" => w.hover("pane-terminal-demo", cx),
                "menu" => w.right_click("pane-right", cx),
                "search" => managers::menu_action(w, cx, "查找"),
                _ => unreachable!(),
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(400));
        app.update_window(main, |_, w, cx| {
            if matches!(state, "menu" | "search") {
                park_mouse(w, cx);
            }
            w.render_frame(cx);
            assert_eq!(w.try_find("popup-menu").is_some(), state == "menu");
            assert_eq!(w.try_find("find-case").is_some(), state == "search");
            save(w, &format!("pane-{state}"), dir);
            if state == "search" {
                w.click("find-close", cx);
                w.render_frame(cx);
                assert!(w.try_find("find-case").is_none());
                assert!(view.read(cx).sessions.focus.is_focused(w));
            }
        })
        .unwrap();
    }
    app.update_window(main, |_, w, cx| {
        w.click("file-tab-commands", cx);
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        w.click(("cmd-folder", 0usize), cx);
        w.render_frame(cx);
        w.click("cmd-targets", cx);
        w.render_frame(cx);
        w.click("cmd-choose", cx);
        w.render_frame(cx);
        w.click("cmd-select-all-targets", cx);
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    app.update_window(main, |_, w, cx| {
        park_mouse(w, cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).command_pane_id(), Some("right"));
        save(w, "send-split", dir);
    })
    .unwrap();
}

fn save(w: &mut Window, name: &str, dir: &Path) {
    let img = w.render_to_image().unwrap();
    assert_eq!(img.dimensions(), (1600, 975));
    image::imageops::crop_imm(&img, 0, 45, 1600, 900)
        .to_image()
        .save(dir.join(format!("workspace-{name}.png")))
        .unwrap();
}

pub(super) fn capture_commands(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    app.simulate_window_scale_factor_change(main, 1.25);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        super::super::connected_workspace(view, w, cx);
        view.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "1".into();
            cx.notify();
        });
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        let b = w.find("session-file-region").bounds();
        let from = point(b.center().x, b.top());
        w.drag(from, point(from.x, b.bottom() - px(427.)), cx);
        w.render_frame(cx);
        w.click("file-tab-commands", cx);
        let data: Value = serde_json::from_str(include_str!("../session_regions.json")).unwrap();
        view.update(cx, |ws, cx| {
            ws.commands.folders = data["folders"].as_array().unwrap().clone();
            ws.commands.templates = data["params"].as_array().unwrap().clone();
            cx.notify();
        });
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    for state in ["empty", "focus", "clear", "many", "blocked"] {
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "empty" => w.click(("cmd-item", 0usize), cx),
                "focus" => {
                    w.click(("cmd-param", 1usize), cx);
                    w.input("100", cx);
                }
                "clear" => w.click(("param-clear", 1usize), cx),
                "many" => w.click(("cmd-item", 1usize), cx),
                "blocked" => {
                    let data: Value =
                        serde_json::from_str(include_str!("../session_regions.json")).unwrap();
                    view.update(cx, |ws, cx| {
                        ws.commands.templates.push(data["blocked"].clone());
                        cx.notify();
                    });
                    w.render_frame(cx);
                    w.click(("cmd-item", 2usize), cx);
                }
                _ => unreachable!(),
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(400));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            assert_eq!(
                w.try_find(("param-clear", 1usize)).is_some(),
                state == "focus"
            );
            w.find((
                "cmd-param",
                match state {
                    "many" => 8usize,
                    "blocked" => 3usize,
                    _ => 2usize,
                },
            ));
            let b = w.find("session-file-region").bounds();
            let scale = |v| (f32::from(v) * 1.25).round() as u32;
            let img = w.render_to_image().unwrap();
            assert_eq!((scale(b.size.width), scale(b.size.height)), (1310, 534));
            image::imageops::crop_imm(
                &img,
                scale(b.left()),
                scale(b.top()),
                scale(b.size.width),
                scale(b.size.height),
            )
            .to_image()
            .save(dir.join(format!("session-command-param-{state}.png")))
            .unwrap();
        })
        .unwrap();
    }
}

#[test]
#[ignore = "renders keyboard close confirmations with Metal"]
fn mac_region_previews_close_shortcut() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            crate::visual::connected_workspace(view, w, cx);
        })
        .unwrap();
        for (state, title) in [
            ("connecting", "连接尚未完成"),
            ("last", "关闭当前连接"),
            ("active", "关闭活跃连接"),
        ] {
            app.update_window(main, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.tabs[0]["status"] = if state == "connecting" {
                        "connecting"
                    } else {
                        "connected"
                    }
                    .into();
                    if state == "active" {
                        let mut other = ws.sessions.tabs[0].clone();
                        other["id"] = "second".into();
                        ws.sessions.tabs.push(other);
                    }
                    ws.sessions.focus.focus(w, cx);
                });
                w.render_frame(cx);
                w.press("cmd-w", cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                park_mouse(w, cx);
                w.render_frame(cx);
                assert_eq!(w.find("confirmation-title").label(), Some(title));
                w.press("enter", cx);
                assert!(w.has_active_dialog(cx));
                capture(dir, &format!("workspace-close-{state}"), w, cx);
                if state == "active" {
                    view.update(cx, |ws, cx| {
                        let prefs = &ws.store.preferences;
                        let patch = serde_json::json!({
                            "locale": "enUS",
                            "theme": prefs["theme"],
                            "followSystemTheme": false,
                            "pillButtons": prefs["pillButtons"]
                        });
                        let dark = ws.palette.dark;
                        ws.set_preference(patch.clone(), w, cx);
                        assert_eq!(ws.palette.dark, dark);
                        assert_eq!(ws.store.preferences["pillButtons"], patch["pillButtons"]);
                    });
                    w.render_frame(cx);
                    assert_eq!(
                        w.find("confirmation-title").label(),
                        Some("Close Active Connection")
                    );
                    w.press("enter", cx);
                    assert!(w.has_active_dialog(cx));
                    capture(dir, "workspace-close-active-en", w, cx);
                }
                w.press("escape", cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                assert!(!w.has_active_dialog(cx));
                assert!(view.read(cx).sessions.focus.is_focused(w));
            })
            .unwrap();
        }
    }));
}

#[test]
#[ignore = "renders session log status banners with Metal"]
fn mac_region_previews_log_status() {
    render_regions(Some(|app, view, dir| {
        let main = prepare_terminal(app, view);
        for state in ["log-saved", "log-failed"] {
            app.update_window(main, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    if state == "log-failed" {
                        ws.log_export_failed("Session disconnected".into(), cx);
                    } else {
                        ws.show_error("终端内容日志已保存: /demo/session.log".into(), cx);
                    }
                });
                park_mouse(w, cx);
                w.render_frame(cx);
                save(w, state, dir);
            })
            .unwrap();
        }
    }));
}

#[test]
#[ignore = "renders terminal search after clearing the viewport with Metal"]
fn mac_region_previews_find_clear() {
    render_regions(Some(|app, view, dir| {
        let main = prepare_terminal(app, view);
        for action in ["open", "find", "query", "menu", "clear"] {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                match action {
                    "open" | "menu" => w.right_click("terminal-viewport", cx),
                    "find" => managers::menu_action(w, cx, "查找"),
                    "query" => w.input("Ubuntu", cx),
                    "clear" => managers::menu_action(w, cx, "清屏"),
                    _ => unreachable!(),
                }
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(500));
        }
        app.advance_clock(Duration::from_millis(500));
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            w.find("find-close");
            w.find("find-miss");
            assert!(view.read(cx).sessions.focus.is_focused(w));
            save(w, "find-clear", dir);
        })
        .unwrap();
    }));
}
