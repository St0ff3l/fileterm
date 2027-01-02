use super::{PickerPlatform, Value, Workspace, hint, unit};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, size, test::TestWindowExt};
use serde_json::json;

fn hosts() -> Vec<Value> {
    vec![
        json!({"alias":"zeta","hostname":"server.example","user":"deploy","port":2222,"proxyJump":"jump"}),
        json!({"alias":"alpha","hostname":"staging.example","user":"tester","port":22}),
    ]
}

fn setup(
    cx: &mut TestAppContext,
    native: bool,
) -> (
    Entity<Workspace>,
    &mut VisualTestContext,
    std::path::PathBuf,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    cx.update(|w, cx| {
        cx.set_global(PickerPlatform(native));
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "ssh-config".into());
            let id = e.begin_scan().unwrap();
            assert!(e.finish_scan(&id, Ok(hosts())));
            assert_eq!(e.endpoints[0]["alias"], "zeta");
            cx.notify();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    (view, cx, dir)
}

#[gpui_kit::test]
fn picker_shares_host_row_and_updates_name_and_resolved_target(cx: &mut TestAppContext) {
    let (view, cx, dir) = setup(cx, true);
    cx.update(|w, cx| {
        w.render_frame(cx);
        let input = w.find("editor-input-host").bounds();
        let picker = w.find("ssh-alias-picker").bounds();
        assert_eq!(picker.size, size(unit(36.), unit(36.)));
        assert_eq!(picker.center().y, input.center().y);
        assert!(w.try_find("scan-devices").is_none());
        w.click("ssh-alias-picker", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("dropdown-option", 1usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["host"], "zeta");
        assert_eq!(e.form["name"], "zeta");
        assert_eq!(
            w.find("ssh-alias-hint").label().unwrap(),
            "将连接到 deploy@server.example:2222 经由 jump"
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn suggestions_wrap_dismiss_then_filter_by_host_and_commit_without_saving(cx: &mut TestAppContext) {
    let (view, cx, dir) = setup(cx, false);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("editor-input-host", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| w.render_frame(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.update(|w, cx| {
        w.render_frame(cx);
        let menu = w.find("ssh-alias-menu").bounds();
        let input = w.find("editor-input-host").bounds();
        assert_eq!(menu.left(), input.left());
        assert_eq!(menu.right(), input.right());
        assert_eq!(menu.top() - input.bottom(), unit(4.));
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("ssh-alias-menu").is_none());
        assert!(view.read(cx).editor.is_some());
        w.press("down", cx);
        w.render_frame(cx);
        w.press("up", cx);
        w.render_frame(cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["host"], "alpha");
        assert!(e.editing_id().is_none());
        assert!(w.try_find("ssh-alias-menu").is_none());
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.input("SERVER.", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| w.render_frame(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(("ssh-alias-option", 1usize)).is_none());
        w.click(("ssh-alias-option", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["host"], "zeta");
        assert_eq!(e.form["name"], "zeta");
        assert!(w.try_find("ssh-alias-menu").is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn failed_or_late_scan_keeps_manual_alias_and_custom_name(cx: &mut TestAppContext) {
    let (view, cx, dir) = setup(cx, true);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            let id = e.begin_scan().unwrap();
            assert!(e.finish_scan(&id, Err("unreadable".into())));
            assert!(e.endpoint_error.is_none());
            assert!(e.endpoints.is_empty());
            e.change("name", "My server".into());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("ssh-alias-picker").is_none());
        w.click("editor-input-host", cx);
        w.input("  my-server  ", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("editor-input-name", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.form["host"], "my-server");
            assert_eq!(e.form["name"], "My server");
            let id = e.begin_scan().unwrap();
            e.change("protocol", "ssh".into());
            assert!(!e.finish_scan(&id, Ok(hosts())));
            assert!(e.endpoints.is_empty());
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn masked_hint_does_not_disclose_configured_endpoint_or_jump() {
    let hosts = hosts();
    let selected = Some(&hosts[0]);
    assert_eq!(hint(selected, false, true), hint(None, false, false));
    assert_eq!(
        hint(selected, false, false),
        "Connects to deploy@server.example:2222 via jump"
    );
    assert_eq!(
        hint(Some(&hosts[1]), false, false),
        "Connects to tester@staging.example:22"
    );
}

#[gpui_kit::test]
fn returning_to_general_reloads_suggestions_without_replacing_manual_host(cx: &mut TestAppContext) {
    let (view, cx, dir) = setup(cx, true);
    let old = cx.update(|w, cx| {
        let old = view.update(cx, |ws, _| {
            let e = ws.editor.as_mut().unwrap();
            e.change("host", "ZETA".into());
            e.begin_scan().unwrap()
        });
        w.render_frame(cx);
        w.click("editor-section-advanced", cx);
        old
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, _| {
            let e = ws.editor.as_mut().unwrap();
            assert!(e.endpoints.is_empty());
            assert!(e.watch.is_none());
            assert!(!e.finish_scan(&old, Ok(hosts())));
        });
        w.render_frame(cx);
        w.click("editor-section-general", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("ssh-alias-picker").is_none());
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert!(e.watch.is_some());
            let current = e.begin_scan().unwrap();
            assert!(e.finish_scan(&current, Ok(hosts())));
            assert_eq!(e.form["host"], "ZETA");
            cx.notify();
        });
        w.render_frame(cx);
        w.find("ssh-alias-picker");
        assert!(
            w.find("ssh-alias-hint")
                .label()
                .unwrap()
                .contains("deploy@server.example:2222")
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}
