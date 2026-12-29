use super::*;
use gpui_kit::test::TestWindowExt;

#[gpui_kit::test]
fn selection_controls_match_connection_window(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_scale_factor_change(1.25);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|window, cx| {
        view.update(cx, |w, cx| w.edit_profile(None, false, window, cx));
        window.render_frame(cx);
        // Logical pixels in the standalone connection window at its default size.
        for (id, x, width, height) in [
            ("editor-section-general", 8., 173., 32.),
            ("editor-input-name", 307., 514., 36.),
            ("editor-protocol-ssh", 231., 114.4, 28.),
            ("editor-input-port", 307., 338., 36.),
            ("editor-target-server", 311., 84., 28.),
            ("editor-target-network-device", 397., 84., 28.),
            ("editor-target-auto", 483., 84., 28.),
            ("editor-save", 772., 68., 32.),
        ] {
            let bounds = window.find(id).bounds();
            assert!((bounds.left() - px(x)).abs() <= px(1.), "{id}: {bounds:?}");
            assert!(
                (bounds.size.width - px(width)).abs() <= px(1.),
                "{id}: {bounds:?}"
            );
            assert_eq!(bounds.size.height, px(height), "{id}");
        }
        let ssh = window.find("editor-protocol-ssh").bounds();
        let rdp = window.find("editor-protocol-rdp").bounds();
        assert_eq!(ssh.top(), rdp.top());
        assert!((rdp.left() - ssh.right() - px(4.)).abs() <= px(1.));
        assert_eq!(
            window.find("editor-input-password").bounds().top(),
            window.find("editor-input-username").bounds().top()
        );
        window.click("editor-target-network-device", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["deviceMode"],
            "network-device"
        );
        window.render_frame(cx);
        window.press("right", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["deviceMode"],
            "auto"
        );
        window.click("editor-target-server", cx);
        window.click("lowResource", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["sftpEnabled"],
            false
        );
        window.click("editor-cancel", cx);
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn scaled_window_scrolls_credentials_without_moving_actions(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px, size};
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_scale_factor_change(1.5);
    cx.simulate_resize(size(px(800.), px(540.)));
    cx.update(|window, cx| {
        view.update(cx, |w, cx| w.edit_profile(None, false, window, cx));
        window.render_frame(cx);
        let save = window.find("editor-save").bounds();
        assert!(save.bottom() <= window.viewport_size().height);
        assert!(window.find("editor-input-password").bounds().bottom() > save.top());
        window.scroll(
            "editor-input-host",
            ScrollDelta::Pixels(point(px(0.), px(-560.))),
            cx,
        );
        let password = window.find("editor-input-password").bounds();
        assert!(
            password.bottom() < save.top(),
            "password = {password:?} save = {save:?}"
        );
        assert!(password.top() > px(60.));
        assert_eq!(window.find("editor-save").bounds(), save);
        window.click("editor-input-password", cx);
        window.input("saved-test-password", cx);
    });
    cx.update(|window, cx| {
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["password"],
            "saved-test-password"
        );
        for key in [
            "advanced",
            "network",
            "files",
            "logs",
            "terminal",
            "reliability",
            "general",
        ] {
            window.click(format!("editor-section-{key}"), cx);
            assert_eq!(view.read(cx).editor.as_ref().unwrap().section, key);
        }
        window.click("editor-cancel", cx);
        assert!(view.read(cx).editor.is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn edit_and_save_a_profile(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let count = cx.update(|_, cx| view.read(cx).store.profiles.len());
    cx.update(|window, cx| {
        view.update(cx, |w, cx| w.edit_profile(None, false, window, cx));
        window.render_frame(cx);
        window.click("editor-save", cx);
        assert_eq!(view.read(cx).store.profiles.len(), count);
        assert!(matches!(
            view.read(cx).editor.as_ref().unwrap().feedback,
            Some(Err(_))
        ));
        window.click("editor-input-tags", cx);
        window.input("demo,lab，demo", cx);
    });
    cx.update(|window, cx| {
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["demo", "lab"])
        );
        window.click("editor-remove-tag-0", cx);
        window.click("editor-input-tags", cx);
        window.input("test", cx);
        window.press("enter", cx);
    });
    cx.update(|window, cx| {
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["lab", "test"])
        );
        window.click("editor-input-name", cx);
        window.input("GPUI fixture", cx);
    });
    // Input change subscriptions run when the previous event dispatch completes.
    cx.update(|window, cx| {
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["name"],
            "GPUI fixture"
        );
        window.click("editor-input-host", cx);
        window.input("[::1]", cx);
    });
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).editor.as_ref().unwrap().form["host"], "[::1]");
        window.click("editor-protocol-rdp", cx);
        assert_eq!(window.find("editor-input-port").value(), Some("3389"));
        window.click("editor-protocol-ssh", cx);
        assert_eq!(window.find("editor-input-port").value(), Some("22"));
        view.update(cx, |workspace, _| {
            let editor = workspace.editor.as_mut().unwrap();
            let mut request = json!({
                "kind":"host-verification", "authenticationTarget":"jump-host",
                "tabId":"connection-test-1", "profileId":"", "host":"::1",
                "port":22, "fingerprint":"accepted-fixture-key"
            });
            editor.accept_test_fingerprint(&request);
            assert!(editor.form["trustedHostFingerprint"].is_null());
            request["authenticationTarget"] = "target".into();
            editor.accept_test_fingerprint(&request);
            assert_eq!(
                editor.form["trustedHostFingerprint"],
                "accepted-fixture-key"
            );
        });
        window.click("editor-save", cx);
        let profiles = &view.read(cx).store.profiles;
        assert_eq!(profiles.len(), count + 1);
        assert_eq!(profiles[0]["name"], "GPUI fixture");
        assert_eq!(profiles[0]["host"], "::1");
        assert_eq!(profiles[0]["tags"], json!(["lab", "test"]));
        assert_eq!(
            profiles[0]["trustedHostFingerprint"],
            "accepted-fixture-key"
        );
        let id = profiles[0]["id"].clone();
        view.update(cx, |workspace, _| {
            let editor = workspace.editor.as_mut().unwrap();
            assert_eq!(editor.editing_id(), id.as_str());
            editor.change("host", "new.example.test".into());
        });
        window.click("editor-save", cx);
        let profiles = &view.read(cx).store.profiles;
        assert_eq!(profiles.len(), count + 1);
        assert_eq!(profiles[0]["id"], id);
        assert_eq!(profiles[0]["host"], "new.example.test");
        assert!(profiles[0]["trustedHostFingerprint"].is_null());
        window.click("editor-cancel", cx);
        assert!(view.read(cx).editor.is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn editing_legacy_credentials_ignores_empty_password_default() {
    let defaults = json!({"useEmptyPassword":true, "resourceMonitoringMetrics":["cpu"]});
    let stored = json!({"type":"ssh","hasSavedPassword":true, "trustedHostFingerprint":"old"});
    let edit = saved_form(&stored, &defaults);
    assert_eq!(edit["useEmptyPassword"], false);
    assert!(edit.get("resourceMonitoringMetrics").is_none());
    assert!(edit.get("trustedHostFingerprint").is_none());
    assert_eq!(new_form("ssh", &defaults)["useEmptyPassword"], true);
}

#[test]
fn protocols_get_their_own_defaults_and_no_inherited_login() {
    let ssh = new_form("ssh-config", &json!({}));
    assert_eq!(protocol(&ssh), "ssh-config");
    assert_eq!(ssh["type"], "ssh");
    for (kind, port) in [
        ("rdp", 3389),
        ("vnc", 5900),
        ("ssh", 22),
        ("ftp", 21),
        ("telnet", 23),
        ("sftp", 22),
        ("serial", 0),
    ] {
        let draft = new_form(kind, &json!({}));
        assert_eq!(draft["port"], port);
        assert!(draft.get("password").is_none());
        assert!(draft.get("copyPasswordFromProfileId").is_none());
    }
}
