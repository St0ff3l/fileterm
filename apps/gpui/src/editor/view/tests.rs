use gpui_kit::{px, size, test::TestWindowExt};
use serde_json::{Value, json};

#[gpui_kit::test]
fn general_uses_effective_settings_and_keeps_custom_paths(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.defaults = json!({"enableExecChannel":false,"enableResourceMonitoring":false});
            for key in [
                "enableExecChannel",
                "enableResourceMonitoring",
                "followShellCwd",
            ] {
                e.form[key] = Value::Null;
            }
            e.form["connectTimeoutSeconds"] = 60.into();
            e.form["sftpEnabled"] = false.into();
            e.form["remotePath"] = "/srv/custom".into();
            assert!(e.low_resource());
            for field in [
                "enableExecChannel",
                "enableResourceMonitoring",
                "sftpEnabled",
            ] {
                e.change(field, true.into());
                assert!(!e.low_resource());
                e.change(field, false.into());
            }
            e.change("connectTimeoutSeconds", 59.into());
            assert!(!e.low_resource());
            e.change("connectTimeoutSeconds", 60.into());
            cx.notify();
        });
        w.render_frame(cx);
        w.click("lowResource", cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["sftpEnabled"], true);
        assert_eq!(e.form["connectTimeoutSeconds"], 30);
        assert_eq!(e.form["enableExecChannel"], false);
        assert_eq!(e.form["enableResourceMonitoring"], false);
        w.click("followShellCwd", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["followShellCwd"],
            true
        );
        w.click("followShellCwd", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["remotePath"],
            "/srv/custom"
        );
        w.click("editor-low-resource-help", cx);
        assert!(
            view.read(cx)
                .editor
                .as_ref()
                .unwrap()
                .show_low_resource_help
        );
        w.click("editor-target-network-device", cx);
        w.render_frame(cx);
        for id in [
            "editor-low-resource-help",
            "lowResource",
            "followShellCwd",
            "editor-input-remotePath",
        ] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        w.click("editor-target-server", cx);
        w.click("editor-section-reliability", cx);
        w.click("editor-section-general", cx);
        assert!(
            !view
                .read(cx)
                .editor
                .as_ref()
                .unwrap()
                .show_low_resource_help
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn extra_protocol_separates_general_and_auth_grids(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor.as_mut().unwrap().change("protocol", "ftp".into());
            cx.notify();
        });
        w.render_frame(cx);
        let dropdown = w.find("editor-select-protocol").bounds();
        let port = w.find("editor-input-port").bounds();
        let remote = w.find("editor-input-remotePath").bounds();
        let local = w.find("editor-input-localPath").bounds();
        let user = w.find("editor-input-username").bounds();
        assert_eq!(port.top() - dropdown.bottom(), px(14.));
        assert_eq!(remote.top() - port.bottom(), px(10.));
        assert_eq!(user.top() - local.bottom(), px(14. + 22. + 6.));
        let security = w.find("editor-select-securityMode").bounds();
        let transfer = w.find("editor-select-transferMode").bounds();
        assert_eq!(security.top(), transfer.top());
        assert_eq!(transfer.left() - security.right(), px(16.));
    });
    std::fs::remove_dir_all(dir).unwrap();
}
