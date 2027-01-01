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
                w.close_dialog(cx);
            }
        })
        .unwrap();
    }
}
