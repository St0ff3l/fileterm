use super::*;
use crate::{Page, tabs::Tab};
use serde_json::json;

pub(super) fn capture_tools(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    app.update_window(main, |_, w, _| w.resize(size(px(1280.), px(820.))))
        .unwrap();
    app.simulate_window_scale_factor_change(main, 1.25);
    app.advance_clock(Duration::from_millis(500));
    app.update_window(main, |_, w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.preferences["compactTabBar"] = false.into();
            ws.store.preferences["maskConnectionAddresses"] = false.into();
            ws.store.profiles.clear();
            ws.sessions.tabs.clear();
            ws.sessions.active = None;
            ws.sessions.snapshot = json!({"tabs":[],"sessions":{},"localPath":""});
            ws.sessions.order = vec![Tab::Home(Page::Overview)];
            ws.sessions.home = 0;
            ws.navigate(Page::Overview, cx);
        });
        w.render_frame(cx);
        w.click("sidebar-app-svn", cx);
        park_mouse(w, cx);
        capture(dir, "tool-version-home", w, cx);
        w.find("vc-empty");
        w.hover("tool-back-home", cx);
        capture(dir, "tool-version-hover", w, cx);
        w.click("session-transfers", cx);
        park_mouse(w, cx);
        capture(dir, "tool-version-tasks", w, cx);
        w.find("transfer-center");
        w.click("tasks-running", cx);
        w.click("tasks-copy", cx);
        park_mouse(w, cx);
        capture(dir, "tool-version-filter", w, cx);
        assert!(w.try_find("clear-transfer-history").is_none());
        assert_eq!(w.find("tasks-copy").selected(), Some(true));
        w.click("close-transfer-center", cx);
        w.render_frame(cx);
        w.click("tool-back-home", cx);
        w.render_frame(cx);
        w.click("sidebar-app-transfer", cx);
        w.render_frame(cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        park_mouse(w, cx);
        capture(dir, "tool-transfer-home", w, cx);
    })
    .unwrap();
    super::tasks::capture_popovers(app, view, dir);
    app.update_window(main, |_, w, cx| {
        w.hover("tool-back-home", cx);
        capture(dir, "tool-transfer-hover", w, cx);
        w.click("copy-policy", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        w.click(("dropdown-option", 1usize), cx);
    })
    .unwrap();
    app.run_until_parked();
    app.advance_clock(Duration::from_millis(350));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        park_mouse(w, cx);
        capture(dir, "tool-transfer-policy", w, cx);
        assert!(w.try_find(("dropdown-option", 1usize)).is_none());
        w.click("tool-back-home", cx);
        w.render_frame(cx);
        w.click("sidebar-app-svn", cx);
        view.update(cx, |ws, cx| ws.new_home(cx));
        w.render_frame(cx);
        w.click("sidebar-app-svn", cx);
        park_mouse(w, cx);
        assert_eq!(view.read(cx).sessions.versions.len(), 2);
        capture(dir, "tool-version-multiple", w, cx);
    })
    .unwrap();
    capture_copy(app, view, dir);
    app.update_window(main, |_, w, cx| {
        view.update(cx, |ws, cx| {
            let id = "terminal-demo";
            let s = &mut ws.sessions;
            s.active = Some(id.into());
            s.snapshot["sessions"][id]["remotePath"] = "".into();
            s.snapshot["sessions"][id]["shellCwd"] = "".into();
            ws.open_version(Some(id.into()), String::new(), w, cx);
            ws.sessions.snapshot = json!({"sessions":{},"tabs":[]});
            ws.sessions.tabs.clear();
            ws.sessions.order = vec![Tab::Home(ws.page)];
            ws.sessions.home = 0;
            cx.notify();
        });
        capture(dir, "tool-version-offline", w, cx);
        w.find("vc-disconnected");
        assert!(w.try_find("tool-back-home").is_none());
    })
    .unwrap();
    super::tasks::capture_strips(app, view, dir);
}

pub(super) fn capture_copy(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    use gpui_kit::component::WindowExt;
    let main = app.update(|cx| view.read(cx).main_window);
    app.simulate_window_scale_factor_change(main, 1.25);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.store.preferences["compactTabBar"] = false.into();
            let id = "terminal-demo";
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
            snapshot["sessions"][id]["sshConnectionId"] = "previous".into();
            ws.sessions.tabs = snapshot["tabs"].as_array().unwrap().clone();
            ws.sessions.snapshot = snapshot;
            ws.sessions.order = vec![Tab::Session(id.into())];
            ws.sessions.versions.clear();
            ws.sessions.active = Some(id.into());
            ws.open_tool_tab(Page::Transfers, cx);
        });
        w.render_frame(cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(main, |_, w, cx| {
        capture(dir, "tool-transfer-session", w, cx);
        assert!(w.try_find("tool-back-home").is_none());

        w.click(("tab", 1usize), cx);
        w.render_frame(cx);
        let tab = w.focused(cx).unwrap();
        park_mouse(w, cx);
        w.press("tab", cx);
        w.render_frame(cx);
        assert!(!tab.is_focused(w) && w.focused(cx).is_some());
        capture(dir, "tool-transfer-keyboard-session", w, cx);

        view.update(cx, |ws, cx| ws.preview_transfer_copy(cx));
        w.render_frame(cx);
        w.click(("transfer-left", 1usize), cx);
    })
    .unwrap();
    for policy in ["skip", "replace"] {
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            if policy == "replace" {
                w.click("copy-policy", cx);
                w.render_frame(cx);
                w.render_frame(cx);
                w.click(("dropdown-option", 1usize), cx);
                w.render_frame(cx);
            }
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            w.click("transfer-copy", cx);
            park_mouse(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            assert!(w.has_active_dialog(cx));
            capture(dir, &format!("tool-transfer-copy-{policy}"), w, cx);
            if policy == "skip" {
                w.press("enter", cx);
                w.render_frame(cx);
                assert!(!w.has_active_dialog(cx));
            } else {
                w.click("ok", cx);
                park_mouse(w, cx);
                w.render_frame(cx);
                w.press("escape", cx);
                capture(dir, "tool-transfer-copy-busy", w, cx);
                assert_eq!(w.find("ok").disabled(), Some(true));
                assert_eq!(w.find("cancel").disabled(), Some(true));
            }
        })
        .unwrap();
    }
    for (failed, state) in [(true, "failed"), (false, "queued")] {
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.preview_copy_reply(failed, cx));
            w.close_dialog(cx);
            park_mouse(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            capture(dir, &format!("tool-transfer-copy-{state}"), w, cx);
            if failed {
                w.click("transfer-copy", cx);
            }
        })
        .unwrap();
        if failed {
            app.run_until_parked();
            app.advance_clock(Duration::from_millis(350));
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                w.click("ok", cx);
            })
            .unwrap();
        }
    }
}

struct HostRegion {
    workspace: Entity<Workspace>,
    filter: Option<&'static str>,
    reply: Option<&'static str>,
}
impl Render for HostRegion {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.workspace.update(cx, |ws, cx| {
            if self.filter.is_some() || self.reply.is_some() {
                Workspace::preview_tool_action(self.filter.take(), self.reply.take(), w, cx);
            }
            div()
                .size_full()
                .flex()
                .justify_end()
                .bg(ws.palette.bg)
                .font(crate::ui::ui_font(&ws.store.preferences))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(20.))
                .text_color(ws.palette.text)
                .child(div().w(crate::ui::unit(320.)).h_full().child(ws.host_tools(
                    "terminal-demo",
                    w,
                    cx,
                )))
        })
    }
}
pub(super) fn capture_tmux(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    let _ = app.update_window(main, |_, w, _| w.remove_window());
    app.run_until_parked();
    let mut host = None;
    let region = app
        .open_window(size(px(1120.), px(720.)), |w, cx| {
            view.update(cx, |ws, cx| {
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
                let s = &mut snapshot["sessions"]["terminal-demo"];
                s["aiSessionRevision"] = "region-preview".into();
                s["connected"] = true.into();
                s["capabilities"]["shellIntegration"] = true.into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                ws.sessions.host_tools_open = true;
                ws.store.preferences["compactTabBar"] = true.into();
            });
            let scene = cx.new(|_| HostRegion {
                workspace: view.clone(),
                filter: None,
                reply: None,
            });
            host = Some(scene.clone());
            cx.new(|cx| gpui_kit::base::Root::new(scene, w, cx))
        })
        .unwrap();
    app.simulate_window_scale_factor_change(region.into(), 1.25);
    app.run_until_parked();
    let host = host.unwrap();
    app.update_window(region.into(), |_, w, _| w.resize(size(px(320.), px(808.))))
        .unwrap();
    app.simulate_window_scale_factor_change(region.into(), 1.25);
    for (module, query, row, name) in [
        (
            0usize,
            "OpenSSH  server",
            Some(1usize),
            "tools-services-filter",
        ),
        (1, "18 MiB", None, "tools-containers-filter"),
        (2, "root", Some(2), "tools-processes-filter"),
    ] {
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(("host-module", module), cx);
            w.render_frame(cx);
            host.update(cx, |h, cx| {
                h.filter = Some(query);
                cx.notify();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find(("host-tool-row", 0usize)).is_none(), "{name}");
            if let Some(index) = row {
                w.click(("host-tool-row", index), cx);
            }
            park_mouse(w, cx);
            capture(dir, name, w, cx);
        })
        .unwrap();
    }
    app.update_window(region.into(), |_, w, cx| {
        w.click(("host-module", 1usize), cx);
        w.click(("host-tool-row", 0usize), cx);
        w.click("host-details", cx);
        park_mouse(w, cx);
        capture(dir, "tools-containers-output-busy", w, cx);
    })
    .unwrap();
    for state in ["failure", "empty", "truncated", "ready"] {
        app.update_window(region.into(), |_, w, cx| {
            if state != "failure" {
                w.click("host-details", cx);
            }
            host.update(cx, |h, cx| {
                h.reply = Some(state);
                cx.notify();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            park_mouse(w, cx);
            capture(dir, &format!("tools-containers-output-{state}"), w, cx);
            assert_eq!(
                w.try_find("host-detail-alert").is_some(),
                matches!(state, "failure" | "truncated")
            );
        })
        .unwrap();
    }
    app.update_window(region.into(), |_, w, cx| {
        use gpui_kit::base::TextSelection;
        w.click("host-logs", cx);
        park_mouse(w, cx);
        capture(dir, "tools-containers-logs", w, cx);
        let b = w.find("host-detail-text").bounds();
        let y = b.top() + px(13.);
        let first = "10:32:06 GET /health 200";
        let mut style = w.text_style();
        style.font_family = "JetBrains Mono".into();
        let width = w
            .text_system()
            .shape_line(
                first.into(),
                crate::ui::text(12.).to_pixels(w.rem_size()),
                &[style.to_run(first.len())],
                None,
            )
            .width();
        w.drag(
            point(b.left() + px(1.), y),
            point(b.left() + width - px(1.), y),
            cx,
        );
        assert_eq!(
            TextSelection::selected_text(w, cx),
            "10:32:06 GET /health 200"
        );
        capture(dir, "tools-containers-output-selected", w, cx);
        TextSelection::clear(w, cx);
        w.click(("host-tool-row", 0usize), cx);
    })
    .unwrap();
    for (module, state) in [
        ("containers", "list-stats"),
        ("containers", "list-denied"),
        ("containers", "list-missing"),
        ("tmux", "list-missing"),
    ] {
        app.update_window(region.into(), |_, w, cx| {
            if module == "tmux" {
                w.click(("host-module", 3usize), cx);
            }
            host.update(cx, |h, cx| {
                h.reply = Some(state);
                cx.notify();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            if state == "list-stats" {
                w.find("host-stats-error");
                w.click(("host-tool-row", 0usize), cx);
            } else {
                w.find("host-list-error");
                assert!(w.try_find(("host-tool-row", 0usize)).is_none());
            }
            park_mouse(w, cx);
            capture(dir, &format!("tools-{module}-{state}"), w, cx);
        })
        .unwrap();
    }
    app.update_window(region.into(), |_, w, cx| {
        w.click(("host-module", 0usize), cx);
    })
    .unwrap();
    app.update_window(region.into(), |_, w, _| w.resize(size(px(1120.), px(720.))))
        .unwrap();
    app.simulate_window_scale_factor_change(region.into(), 1.25);
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.store.profiles = vec![json!({"id":"id0","type":"ssh","hasSavedSudoPassword":true})];
            cx.notify();
        });
        w.click(("host-module", 1usize), cx);
        w.click("host-access", cx);
        park_mouse(w, cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        w.activate_window();
        assert!(Workspace::preview_authorization(w, cx, false));
        capture(dir, "tools-containers-auth-saved", w, cx);
        w.click("host-sudo-password", cx);
        park_mouse(w, cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        assert!(!Workspace::preview_authorization(w, cx, false));
        capture(dir, "tools-containers-auth-replace", w, cx);
        w.click("cancel", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        w.click("host-access", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
        park_mouse(w, cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        capture(dir, "tools-containers-auth-busy", w, cx);
        assert!(Workspace::preview_authorization(w, cx, true));
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        capture(dir, "tools-containers-auth-failure", w, cx);
        w.click("cancel", cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        assert!(!w.has_active_dialog(cx));
        w.click(("host-module", 3usize), cx);
        w.render_frame(cx);
        w.click(("host-tool-row", 0usize), cx);
        w.render_frame(cx);
        w.click("host-attach", cx);
        park_mouse(w, cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        assert!(w.has_active_dialog(cx));
        capture(dir, "tools-tmux-attach", w, cx);
        w.click("ok", cx);
        park_mouse(w, cx);
    })
    .unwrap();
    app.update_window(region.into(), |_, w, cx| {
        capture(dir, "tools-tmux-attach-busy", w, cx);
        host.update(cx, |h, cx| {
            h.reply = Some("failure");
            cx.notify()
        });
        w.render_frame(cx);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(region.into(), |_, w, cx| {
        assert!(w.has_active_dialog(cx));
        capture(dir, "tools-tmux-attach-error", w, cx);
        w.remove_window();
    })
    .unwrap();
}
