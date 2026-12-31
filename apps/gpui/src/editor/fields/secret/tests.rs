use super::Secret;
use crate::visual::open_workspace;
use gpui_kit::{TestAppContext, px, size, test::TestWindowExt};
use serde_json::json;

#[gpui_kit::test]
fn rdp_saved_password_clear_and_undo_keep_input_and_clipboard_independent(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(800.)));
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    cx.update(|w,cx| {
        view.update(cx, |ws,cx| {
            ws.store.profiles.push(json!({
                "id":"desktop","name":"Remote","type":"rdp","host":"rdp.example","port":3389,
                "username":"operator","rdpDomain":"LAB","hasSavedPassword":true,"desktopClipboard":false
            }));
            ws.edit_profile(Some("desktop".into()), false,w,cx);
        });
        w.render_frame(cx);
        let user = w.find("editor-input-username").bounds();
        let domain = w.find("editor-input-rdpDomain").bounds();
        assert_eq!(user.top(),domain.top());
        let password = w.find("editor-input-password").bounds();
        let clear = w.find("clear-password").bounds();
        assert_eq!(user.left(), password.left());
        assert_eq!(password.top(),clear.top());
        assert_eq!(clear.left() - password.right(), px(8.));
        assert_eq!(clear.size.height,px(36.));
        assert_eq!(w.find("clear-password").label(),Some("清除已保存的密码"));
        assert!(w.try_find("editor-eye-password").is_none());
        w.click("editor-input-password",cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let eye = w.find("editor-eye-password");
        assert_eq!(eye.label(), Some("显示密码"));
        assert_eq!(eye.bounds().size, size(px(24.), px(24.)));
        assert_eq!(
            w.find("editor-input-password").bounds().right() - eye.bounds().right(),
            px(6.)
        );
        w.input("fixture", cx);
        w.click("editor-eye-password", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("editor-eye-password").label(), Some("隐藏密码"));
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["password"],
            "fixture"
        );
        w.click("editor-label-desktopClipboard", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["desktopClipboard"],
            true
        );
        assert!(w.try_find("editor-eye-password").is_none());
        w.click("clear-password", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let ws = view.read(cx);
        let editor = ws.editor.as_ref().unwrap();
        assert_eq!(editor.form.get("password"), Some(&serde_json::Value::Null));
        assert!(Secret::new(editor, &ws.store.profiles, "password", "Password").disabled);
        w.find("editor-pending-password");
        assert_eq!(w.find("clear-password").label(), Some("撤销"));
        w.click("clear-password", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["password"], "");
        assert_eq!(form["desktopClipboard"], true);
        assert_eq!(form["rdpDomain"], "LAB");
        assert!(w.try_find("editor-pending-password").is_none());
        assert_eq!(w.find("clear-password").label(), Some("清除已保存的密码"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn desktop_optional_label_and_standard_mode_match_authentication(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.switch_protocol("rdp");
            for (tls, prompt, optional) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (true, true, true),
            ] {
                e.form["rdpTlsOnly"] = tls.into();
                e.form["rdpPromptForLogin"] = prompt.into();
                assert_eq!(
                    Secret::new(e, &ws.store.profiles, "password", "Password").optional,
                    optional
                );
            }
            e.form["rdpStandardSecurity"] = true.into();
            cx.notify();
        });
        w.render_frame(cx);
        w.find("editor-standard-hint");
        assert!(w.try_find("editor-secret-password").is_none());
        assert!(w.try_find("desktopClipboard").is_none());
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            e.switch_protocol("vnc");
            assert!(Secret::new(e, &ws.store.profiles, "password", "Password").optional);
            cx.notify();
        });
        w.render_frame(cx);
        for id in [
            "editor-input-username",
            "editor-input-rdpDomain",
            "editor-standard-hint",
            "clear-password",
        ] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        w.find("desktopClipboard");
        w.find("editor-desktop-trust");
        w.find("editor-input-password");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn saved_secrets_follow_profile_source_empty_password_and_network_device(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles.push(json!({
                "type":"ssh","id":"ssh-fixture","name":"SSH","host":"host.example",
                "group":"test","port":22,"authType":"password","username":"operator",
                "hasSavedPassword":true,"hasSavedSuPassword":true,"hasSavedSudoPassword":true,
                "hasSavedOtpSecret":true,"useEmptyPassword":true
            }));
            ws.edit_profile(Some("ssh-fixture".into()), false, w, cx);
        });
        w.render_frame(cx);
        w.scroll(
            "editor-input-host",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-440.))),
            cx,
        );
        assert!(w.find("clear-password").bounds().bottom() < w.find("editor-save").bounds().top());
        assert_eq!(
            w.find("editor-annotation-password").label(),
            Some("(空密码)")
        );
        for id in [
            "clear-password",
            "clear-suPassword",
            "clear-sudoPassword",
            "clear-otpSecret",
        ] {
            w.find(id);
        }
        w.click("clear-password", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["useEmptyPassword"],
            false
        );
        w.find("editor-pending-password");
        w.click("clear-sudoPassword", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("editor-pending-sudoPassword");
        w.find("editor-pending-password");
        assert!(w.try_find("editor-pending-suPassword").is_none());
        w.click("clear-sudoPassword", cx);
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.form["sudoPassword"], "");
            e.change("deviceMode", "network-device".into());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("editor-input-sudoPassword").is_none());
        assert!(w.try_find("editor-input-suPassword").is_none());
        w.find("editor-input-otpSecret");
        view.update(cx, |ws, cx| {
            ws.close_editor(w, cx);
            ws.edit_profile(Some("ssh-fixture".into()), true, w, cx);
        });
        w.render_frame(cx);
        w.find("clear-password");
        for id in ["clear-suPassword", "clear-sudoPassword", "clear-otpSecret"] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        view.update(cx, |ws, cx| {
            ws.store
                .profiles
                .retain(|profile| profile["id"] != "ssh-fixture");
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("clear-password").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn inline_password_for_telnet_and_serial_does_not_add_a_login_or_desktop_row(
    cx: &mut TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
        for kind in ["telnet", "serial"] {
            view.update(cx, |ws, cx| {
                let editor = ws.editor.as_mut().unwrap();
                editor.switch_protocol(kind);
                assert_eq!(editor.form["authType"], "password");
                let field = Secret::new(editor, &ws.store.profiles, "password", "Password");
                assert!(field.inline && !field.optional && !field.disabled);
                cx.notify();
            });
            w.render_frame(cx);
            let secret = w.find("editor-secret-password").bounds();
            let input = w.find("editor-input-password").bounds();
            assert_eq!(input.left() - secret.left(), px(78.));
            assert_eq!(input.right(), secret.right());
            for id in [
                "editor-input-username",
                "editor-input-rdpDomain",
                "desktopClipboard",
                "editor-desktop-trust",
                "clear-password",
            ] {
                assert!(w.try_find(id).is_none(), "{kind} {id}");
            }
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}
