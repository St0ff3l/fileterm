use super::*;

pub(super) fn capture_routes(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    let data: Value = serde_json::from_str(include_str!("../proxy_regions.json")).unwrap();
    let saved = app
        .update_window(main, |_, w, cx| {
            w.press("escape", cx);
            view.update(cx, |ws, cx| {
                let saved = (ws.store.profiles.clone(), ws.store.preferences.clone());
                ws.preview_routes(&data);
                cx.notify();
                saved
            })
        })
        .unwrap();
    for scene in data["scenes"].as_array().unwrap() {
        let name = scene.as_str().unwrap();
        let state = name.strip_prefix("home-proxy-").unwrap();
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "saved" | "stale" => {
                    if state == "saved" {
                        w.press("escape", cx);
                    }
                    view.update(cx, |ws, cx| {
                        ws.preview_assignment_notice(state == "saved");
                        cx.notify()
                    });
                }
                "list" => {}
                "pending" => w.click("library-0-StopTunnel", cx),
                "rejected" | "stopping" | "failed" => {
                    view.update(cx, |ws, cx| ws.preview_tunnel_result(state, cx))
                }
                "menu" => {
                    view.update(cx, |ws, cx| {
                        ws.preview_routes(&data);
                        cx.notify();
                    });
                    w.render_frame(cx);
                    w.right_click("library-2-cell-0", cx);
                }
                "active" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.right_click("library-0-cell-0", cx);
                }
                "assign" | "review" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.click(("proxy-assign", 2usize), cx);
                }
                "search" => {
                    w.press("tab", cx);
                    w.render_frame(cx);
                    w.input("备用出口", cx);
                }
                "empty" => w.input("no-match", cx),
                "custom" | "back" => w.press("escape", cx),
                "delete" | "tunnel" | "failure" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.right_click(
                        if state == "tunnel" {
                            "library-1-cell-0"
                        } else {
                            "library-2-cell-0"
                        },
                        cx,
                    );
                }
                _ => unreachable!(),
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        if matches!(state, "delete" | "tunnel" | "failure") {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                managers::menu_action(w, cx, "删除");
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(350));
        }
        if matches!(state, "review" | "custom" | "failure") {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                if state == "failure" {
                    w.click("ok", cx);
                    return;
                }
                for i in if state == "review" { 0usize..2 } else { 2..3 } {
                    w.click(("assignment", i), cx);
                    w.render_frame(cx);
                }
                w.click("assignment-next", cx);
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(350));
        }
        app.update_window(main, |_, w, cx| {
            park_mouse(w, cx);
            if matches!(state, "search" | "empty") {
                assert_eq!(
                    w.try_find(("assignment", 3usize)).is_some(),
                    state == "search",
                    "{state}"
                );
                assert!(w.try_find(("assignment", 0usize)).is_none());
            }
            w.render_frame(cx);
            assert_eq!(
                w.has_active_dialog(cx),
                !matches!(
                    state,
                    "list"
                        | "menu"
                        | "active"
                        | "saved"
                        | "stale"
                        | "pending"
                        | "rejected"
                        | "stopping"
                        | "failed"
                ),
                "{name}"
            );
            assert_eq!(
                w.try_find("popup-menu").is_some(),
                matches!(state, "menu" | "active"),
                "{name}"
            );
            assert_eq!(
                w.try_find("assignment-next").is_some()
                    && w.try_find("assignment-refresh").is_none(),
                matches!(state, "review" | "custom"),
                "{name}"
            );
            assert_eq!(
                w.try_find("assignment-notice").is_some(),
                matches!(state, "saved" | "stale")
            );
            assert_eq!(
                w.try_find(("tunnel-status-error", 0usize)).is_some(),
                state == "failed"
            );
            assert_eq!(
                w.try_find("standalone-error").is_some(),
                state == "rejected"
            );
            assert_eq!(
                w.try_find(("standalone-spinner", 0usize)).is_some(),
                matches!(state, "pending" | "stopping")
            );
            capture(dir, name, w, cx);
        })
        .unwrap();
    }
    app.update_window(main, |_, w, cx| {
        w.press("escape", cx);
        view.update(cx, |ws, cx| {
            (ws.store.profiles, ws.store.preferences) = saved;
            ws.preview_key_manager();
            cx.notify();
        });
    })
    .unwrap();
}

#[test]
#[ignore = "renders proxy manager and standalone tunnels with Metal"]
fn mac_region_previews_standalone_tunnels() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update(|cx| {
            view.update(cx, |ws, cx| {
                ws.store.preferences["compactTabBar"] = false.into();
                cx.notify();
            })
        });
        app.advance_clock(Duration::from_millis(400));
        capture_routes(app, view, dir);
    }));
}

#[test]
#[ignore = "renders the tunnel configuration notices with Metal"]
fn mac_region_previews_tunnel_form() {
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(crate::Page::Proxies, cx);
                ws.add_library_item(true, w, cx);
            })
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "tunnel-form")
                .and_then(|f| f.handle)
                .unwrap()
        });
        app.simulate_window_scale_factor_change(child, 1.25);
        app.update_window(child, |_, w, _| w.resize(crate::editor_window::EDITOR_SIZE))
            .unwrap();
        app.advance_clock(Duration::from_millis(300));
        app.update_window(child, |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            capture(dir, "tunnel-profile", w, cx);
        })
        .unwrap();
    }));
}
