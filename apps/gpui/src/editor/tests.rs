use super::*;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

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
        window.click("editor-section-reliability", cx);
        window.render_frame(cx);
        let connect = window.find("editor-input-connectTimeoutSeconds").bounds();
        let keepalive = window
            .find("editor-input-keepaliveIntervalSeconds")
            .bounds();
        assert!(
            (keepalive.top() - connect.top() - px(122.4)).abs() <= px(2.),
            "{connect:?} {keepalive:?}"
        );
        window.click("editor-section-general", cx);
        window.render_frame(cx);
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
        window.click("editor-protocol-rdp", cx);
        for kind in ["rdp", "vnc"] {
            window.render_frame(cx);
            assert_eq!(view.read(cx).editor.as_ref().unwrap().form["type"], kind);
            let caption = window.find("editor-label-desktopClipboard").bounds();
            let password = window.find("editor-input-password").bounds();
            assert!(
                (caption.left() - password.left()).abs() <= px(1.),
                "{kind} {caption:?} {password:?}"
            );
            window.press("right", cx);
        }
        window.click("editor-cancel", cx);
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn monitoring_editor_only_changes_the_live_ssh_draft(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let defaults = ws.store.preferences["connectionDefaults"].clone();
            let editor = ws.editor.as_mut().unwrap();
            let revision = editor.revision.clone();
            let field = "resourceMonitoringMetrics";
            editor.section = "advanced";
            editor.change("enableResourceMonitoring", true.into());
            assert!(editor.change_metric(&revision, field, serde_json::json!(["gpu", "network"])));
            assert_eq!(editor.form[field], serde_json::json!(["gpu", "network"]));
            assert!(!editor.change_metric("old", field, serde_json::json!([])));
            editor.change("enableResourceMonitoring", false.into());
            assert!(!editor.change_metric(&revision, field, serde_json::json!([])));
            assert_eq!(defaults, ws.store.preferences["connectionDefaults"]);
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let editor = ws.editor.as_mut().unwrap();
            editor.change("enableResourceMonitoring", true.into());
            cx.notify();
        });
        w.render_frame(cx);
    });
    for (width, columns) in [(901., 3usize), (900., 2), (420., 1)] {
        cx.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(1200.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let card = |i: usize| w.find(("resourceMonitoringMetricOrder", i)).bounds();
            let first = card(0);
            assert_eq!(first.top(), card(columns - 1).top());
            assert!(first.bottom() < card(columns).top());
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn standalone_connection_draft_never_leaks_into_the_reopened_overlay(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.embedded_editor = false;
            ws.edit_profile(None, false, w, cx);
        })
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let child = view.read(cx).editor_window.unwrap();
        w.render_frame(cx);
        assert!(w.try_find("editor-input-name").is_none());
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                w.click("editor-input-name", cx);
                w.input("discarded", cx);
            })
            .unwrap();
    });
    cx.update(|w, cx| {
        let child = view.read(cx).editor_window.unwrap();
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["name"],
            "discarded"
        );
        view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
        assert_eq!(view.read(cx).editor_window, Some(child));
        child.update(cx, |_, w, cx| w.press("escape", cx)).unwrap();
        assert!(view.read(cx).editor.is_none());
        view.update(cx, |ws, cx| {
            ws.embedded_editor = true;
            ws.edit_profile(None, false, w, cx);
        });
        w.render_frame(cx);
        assert_eq!(view.read(cx).editor.as_ref().unwrap().form["name"], "");
        assert_ne!(w.find("editor-input-name").value(), Some("discarded"));
        w.click("editor-cancel", cx);
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn all_protocols_save_reopen_and_keep_optional_fields_in_fixture(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let initial = ws.store.profiles.len();
            for (key, port) in [
                ("ssh", 22),
                ("ssh-config", 22),
                ("sftp", 22),
                ("ftp", 990),
                ("svn", 3690),
                ("telnet", 23),
                ("serial", 0),
                ("rdp", 3389),
                ("vnc", 5900),
            ] {
                ws.edit_profile(None, false, w, cx);
                let e = ws.editor.as_mut().unwrap();
                e.change("protocol", key.into());
                e.change("name", format!("Mock {key}").into());
                e.change("host", "alias.test".into());
                e.change("note", "round trip".into());
                match key {
                    "svn" => {
                        e.change("remotePath", "svn://test:secret@example.org/project".into());
                        assert!(e.payload(false).is_err());
                        e.change("remotePath", "svn://example.org/project".into());
                    }
                    "ftp" => {
                        e.change("port", "21".into());
                        e.change("securityMode", "implicit".into());
                        e.change("certificateFingerprint", "invalid".into());
                        assert!(
                            ws.store
                                .profile_input(None, e.payload(false).unwrap())
                                .is_err()
                        );
                        e.change("certificateFingerprint", "01".repeat(32).into());
                        e.change("proxyMode", "custom".into());
                        e.change("proxyHost", "proxy.test".into());
                        assert!(e.payload(false).is_err());
                        e.change("proxyMode", "none".into());
                    }
                    "serial" => {
                        e.change("devicePath", "fixture-only".into());
                        e.change("baudRate", "9600".into());
                    }
                    "ssh" => {
                        e.change("jumpProfileIds", json!([""]));
                        assert!(e.payload(false).is_err());
                        e.change("jumpProfileIds", json!([]));
                    }
                    "ssh-config" => {
                        e.endpoints = vec![json!({"alias":"fixture-alias"})];
                        e.change("endpoint", "0".into());
                    }
                    "telnet" => e.change("loginScript", "fixture".into()),
                    "rdp" => e.change("rdpMode", "tls-prompt".into()),
                    "vnc" => e.change("desktopClipboard", true.into()),
                    _ => {}
                }
                ws.submit_editor(false, cx);
                let e = ws.editor.as_ref().unwrap();
                assert!(matches!(e.feedback, Some(Ok(_))), "{key} {:?}", e.feedback);
                let id = e.editing_id().unwrap().to_string();
                ws.close_editor(w, cx);
                ws.edit_profile(Some(id), false, w, cx);
                let e = ws.editor.as_ref().unwrap();
                assert_eq!(protocol(&e.form), key);
                assert_eq!(e.form["port"], port, "{key}");
                assert_eq!(e.form["note"], "round trip");
                match key {
                    "ftp" => assert_eq!(e.form["securityMode"], "implicit"),
                    "serial" => assert_eq!(e.form["baudRate"], 9600),
                    "telnet" => assert_eq!(e.form["loginScript"], "fixture"),
                    "rdp" => assert_eq!(super::options::rdp_mode(&e.form), "tls-prompt"),
                    "vnc" => assert_eq!(e.form["desktopClipboard"], true),
                    "ssh-config" => assert_eq!(e.form["host"], "fixture-alias"),
                    "sftp" => assert_eq!(e.form["enableExecChannel"], false),
                    _ => {}
                }
                ws.close_editor(w, cx);
            }
            assert_eq!(ws.store.profiles.len(), initial + 9);
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn simulated_test_blocks_mutation_and_rejects_late_feedback(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("host", "offline.test".into());
            e.change("name", "Test".into());
            ws.submit_editor(true, cx);
            let e = ws.editor.as_mut().unwrap();
            assert!(e.testing);
            assert!(!e.finish_test("old", false, Err("late".into())));
            e.change("protocol", "rdp".into());
            assert_eq!(protocol(&e.form), "ssh");
            ws.close_editor(w, cx);
            assert!(ws.editor.is_some());
            ws.submit_editor(false, cx);
            assert!(ws.editor.as_ref().unwrap().editing_id().is_none());
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_ref().unwrap();
            assert!(!e.testing && e.cooldown);
            assert!(matches!(e.feedback, Some(Ok(_))));
            ws.submit_editor(true, cx);
            assert!(!ws.editor.as_ref().unwrap().testing);
        })
    });
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(!view.read(cx).editor.as_ref().unwrap().cooldown);
        w.render_frame(cx);
        w.click("editor-input-name", cx);
        w.press("enter", cx);
    });
    cx.update(|_, cx| {
        let e = view.read(cx).editor.as_ref().unwrap();
        assert!(e.editing_id().is_some());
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
            editor.testing = true;
            editor.test_id = Some("connection-test-1".into());
            editor.accept_test_fingerprint(&request);
            assert!(editor.form["trustedHostFingerprint"].is_null());
            request["authenticationTarget"] = "target".into();
            editor.accept_test_fingerprint(&request);
            editor.testing = false;
            editor.test_id = None;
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
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(2400));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(matches!(
            view.read(cx).editor.as_ref().unwrap().feedback,
            Some(Ok(_))
        ));
    });
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert!(view.read(cx).editor.as_ref().unwrap().feedback.is_none());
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

#[test]
fn copy_separates_login_reference_from_other_secrets_and_trust() {
    let mut copy = json!({"id":"source","type":"ftp","name":"Lab","hasSavedPassword":true,
        "hasSavedOtpSecret":true,"password":"fixture","otpSecret":"fixture","passphrase":"fixture",
        "proxy":{"type":"http","password":"fixture"},"certificateFingerprint":"fixture",
        "trustedHostFingerprint":"fixture","rdpFingerprint":"fixture","sudoPassword":"fixture"});
    draft::prepare_copy(&mut copy, false);
    assert_eq!(copy["name"], "Lab (Copy)");
    assert_eq!(copy["copyPasswordFromProfileId"], "source");
    assert_eq!(copy["hasSavedOtpSecret"], false);
    assert!(!copy.to_string().contains("fixture"));
}

#[gpui_kit::test]
fn protocol_drafts_keep_endpoint_choices_but_isolate_login_and_test_identity(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.editing = Some(("fixture".into(), "ssh".into()));
            for (key, val) in [
                ("host", "first.test"),
                ("name", "Box"),
                ("username", "user"),
                ("port", "2222"),
                ("remotePath", "/share"),
                ("password", "synthetic"),
                ("trustedHostFingerprint", "fixture-pin"),
                ("copyPasswordFromProfileId", "source"),
            ] {
                e.change(key, val.into());
            }
            e.change("protocol", "ssh-config".into());
            assert_eq!(e.editing_id(), Some("fixture"));
            assert_eq!(e.form["port"], "2222");
            e.change("protocol", "sftp".into());
            assert!(e.editing_id().is_none());
            assert_eq!(e.form["port"], 2222);
            assert_eq!(e.form["name"], "Box · SFTP");
            assert_eq!(e.form["remotePath"], "/share");
            assert_eq!(e.form["username"], "");
            for key in [
                "password",
                "trustedHostFingerprint",
                "copyPasswordFromProfileId",
                "privateKeyId",
                "otpSecret",
            ] {
                assert!(e.form[key].is_null(), "{key}");
            }
            e.change("host", "second.test".into());
            e.change("jumpProfileId", "invalid".into());
            e.change("enableExecChannel", true.into());
            let sent = e.payload(false).unwrap();
            assert!(sent["jumpProfileId"].is_null());
            assert_eq!(sent["enableExecChannel"], false);
            e.change("protocol", "rdp".into());
            assert_eq!(e.form["port"], 3389);
            e.change("rdpMode", "tls-prompt".into());
            assert_eq!(super::options::rdp_mode(&e.form), "tls-prompt");
            e.change("protocol", "ssh".into());
            assert_eq!(e.form["host"], "second.test");
            assert_eq!(e.form["username"], "user");
            assert!(e.form["trustedHostFingerprint"].is_null());
            assert_eq!(e.editing_id(), Some("fixture"));
            e.change("authType", "privateKey".into());
            assert!(e.payload(false).is_err());
            e.change("privateKeyPath", "fixture-reference".into());
            assert!(e.payload(false).is_ok());
            e.change("privateKeyId", "selected".into());
            assert!(e.form["privateKeyPath"].is_null());
            e.change("connectTimeoutSeconds", "120".into());
            e.change("lowResource", true.into());
            assert_eq!(e.form["connectTimeoutSeconds"], 120);
            assert_eq!(e.form["sftpEnabled"], false);
            e.change("lowResource", false.into());
            assert_eq!(e.form["connectTimeoutSeconds"], 30);
            e.change("deviceMode", "network-device".into());
            e.change("lowResource", true.into());
            assert_eq!(e.form["sftpEnabled"], true);
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn serial_refresh_reentry_selection_limits_and_rts(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "serial".into());
            let old = e.begin_scan().unwrap();
            e.change("protocol", "vnc".into());
            e.change("protocol", "serial".into());
            let new = e.begin_scan().unwrap();
            assert!(!e.finish_scan(&old, Err("obsolete".into())));
            assert!(e.begin_scan().is_none());
            assert!(e.finish_scan(
                &new,
                Ok(vec![
                    json!({"portName":"COM10"}),
                    json!({"portName":"COM2","serialNumber":"fixture","vendorId":4}),
                    Value::Null
                ])
            ));
            assert_eq!(e.endpoints.len(), 2);
            e.change("endpoint", "0".into());
            assert_eq!(e.form["devicePath"], "COM2");
            assert_eq!(e.form["deviceSerialNumber"], "fixture");
            e.change("devicePath", "fixture-serial".into());
            assert!(e.form["deviceVendorId"].is_null());
            let retry = e.begin_scan().unwrap();
            assert!(e.finish_scan(&retry, Err("busy".into())));
            assert_eq!(e.endpoints.len(), 2);
            assert_eq!(e.endpoint_error.as_deref(), Some("busy"));
            e.change("rs485DelayRtsAfterSendMs", "60001".into());
            assert!(e.payload(false).is_err());
            e.change("rs485DelayRtsAfterSendMs", "60000".into());
            assert_eq!(e.payload(false).unwrap()["rs485DelayRtsAfterSendMs"], 60000);
            e.change("rs485Mode", "half-duplex".into());
            e.change("flowControl", "hardware".into());
            e.change("name", "Serial".into());
            e.change("group", "Test".into());
            assert_eq!(
                e.submission(&[], false, false).unwrap_err(),
                "RS-485 half duplex cannot be combined with hardware flow control."
            );
            // A test must reach device resolution without silently changing the settings.
            let test = e.submission(&[], true, false).unwrap();
            assert_eq!(test["rs485Mode"], "half-duplex");
            assert_eq!(test["flowControl"], "hardware");
            assert_eq!(test["devicePath"], "fixture-serial");
            e.change("flowControl", "none".into());
            assert_eq!(
                e.submission(&[], false, false).is_ok(),
                cfg!(any(target_os = "macos", target_os = "linux"))
            );
        });
        w.render_frame(cx);
        assert!(
            w.try_find("editor-input-rs485DelayRtsBeforeSendMs")
                .is_some()
        );
        w.click("editor-section-terminal", cx);
        w.click("rtsOnOpen", cx);
        assert_ne!(
            view.read(cx).editor.as_ref().unwrap().form["rtsOnOpen"],
            true
        );
        w.press("escape", cx);
        assert!(view.read(cx).editor.is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn connection_error_floats_above_actions_and_can_be_dismissed(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let save = cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
        w.render_frame(cx);
        let save = w.find("editor-save").bounds();
        w.click("editor-save", cx);
        w.render_frame(cx);
        let bubble = w.find("editor-error-bubble").bounds();
        assert!(bubble.bottom() < save.top(), "{bubble:?} {save:?}");
        assert!(bubble.size.width <= gpui_kit::px(400.));
        assert_eq!(bubble.right(), save.right());
        assert_eq!(w.find("editor-save").bounds(), save);
        w.hover("editor-error-bubble", cx);
        save
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(view.read(cx).editor.as_ref().unwrap().feedback.is_some());
        w.click("editor-dismiss-error", cx);
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(view.read(cx).editor.as_ref().unwrap().feedback.is_none());
        w.render_frame(cx);
        assert_eq!(w.find("editor-save").bounds(), save);
        w.click("editor-save", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).editor.as_ref().unwrap().feedback.is_none()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn svn_cli_hint_accepts_only_missing_executable_errors() {
    for message in [
        "svn not found.",
        "svn.exe not found. Check PATH.",
        "Command Error:SVN.EXE not found.",
        "command error:  \tsvn not found.",
    ] {
        assert!(svn_cli::is_missing(message), "{message}");
    }
    for message in [
        "svn not found",
        "repository svn not found.",
        "svn.exe: authentication failed",
        "svn not foundX",
    ] {
        assert!(!svn_cli::is_missing(message), "{message}");
    }
}

#[gpui_kit::test]
fn svn_form_follows_protocol_and_binds_password_to_url_and_user(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(860.), gpui_kit::px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("host", "ssh.example".into());
            e.change("port", 2222.into());
            e.change("localPath", "/ssh".into());
            e.switch_protocol("svn");
            assert_eq!(e.form["host"], "");
            assert_eq!(e.form["port"], 443);
            assert_eq!(e.form["localPath"], "");
            e.change("remotePath", "https://example.org/svn".into());
            e.change("localPath", " /work/svn ".into());
            assert_eq!(e.payload(false).unwrap()["localPath"], "/work/svn");
            e.change("username", "demo".into());
            e.form["hasSavedPassword"] = true.into();
            e.form["id"] = "svn-demo".into();
            e.editing = Some(("svn-demo".into(), "svn".into()));
            ws.store.profiles.push(e.form.clone());
            e.change("password", "temporary".into());
            e.change("remotePath", "https://EXAMPLE.org:443/svn".into());
            e.change("username", " demo ".into());
            assert!(!e.svn_credentials_changed(&ws.store.profiles));
            assert_eq!(e.form["password"], "temporary");
            e.change("username", "other".into());
            assert_eq!(e.form["password"], "");
            assert!(e.svn_credentials_changed(&ws.store.profiles));
            e.change("username", "demo".into());
            e.change("password", "temporary".into());
            e.change("remotePath", "https://example.org/manual".into());
            assert_eq!(e.form["password"], "");
            assert!(e.svn_credentials_changed(&ws.store.profiles));
            e.switch_protocol("ssh");
            assert_eq!(e.form["host"], "ssh.example");
            assert_eq!(e.form["port"], 2222);
            assert_eq!(e.form["localPath"], "/ssh");
            e.switch_protocol("svn");
            assert_eq!(e.form["remotePath"], "https://example.org/manual");
            cx.notify();
        });
        w.render_frame(cx);
        let protocol = w.find("editor-protocol-ssh-config").bounds();
        let url = w.find("editor-input-remotePath").bounds();
        let copy = w.find("editor-input-localPath").bounds();
        let user = w.find("editor-input-username").bounds();
        let password = w.find("editor-input-password").bounds();
        assert!(protocol.bottom() < url.top() && url.bottom() < copy.top());
        assert!(copy.bottom() < user.top() && user.right() < password.left());
        assert_eq!(user.top(), password.top());
        assert_eq!(url.size.width, copy.size.width);
        w.find("svn-credentials-changed");
        w.click("editor-input-password", cx);
        w.input("placeholder", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["password"],
            "placeholder"
        );
        assert!(w.try_find("svn-credentials-changed").is_none());
        w.click("editor-input-remotePath", cx);
        w.input("s", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("svn-credentials-changed");
        let editor = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(editor.form["password"], "");
        assert_eq!(editor.payload(false).unwrap()["password"], "");
        w.click("editor-cancel", cx);
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn completed_connection_test_waits_for_its_host_decision_and_clears_stale_prompts(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let editor = ws.editor.as_mut().unwrap();
            editor.form["host"] = "example.test".into();
            editor.form["port"] = 22.into();
            editor.testing = true;
            editor.test_id = Some("connection-test-current".into());
            let revision = editor.revision.clone();
            let request = json!({"requestId":"prompt", "tabId":"connection-test-current", "kind":"host-verification", "host":"example.test", "port":22, "profileId":"", "fingerprint":"synthetic"});
            ws.request_interaction(request.clone(), w, cx);
            ws.interactions.front_mut().unwrap().hold_response_for_test();
            ws.finish_editor_test(revision, Ok("completed".into()), cx);
            assert!(ws.editor.as_ref().unwrap().testing);
            let mut stale = request.clone();
            stale["tabId"] = "connection-test-old".into();
            ws.editor.as_mut().unwrap().accept_test_fingerprint(&stale);
            assert!(ws.editor.as_ref().unwrap().form["trustedHostFingerprint"].is_null());
            ws.editor.as_mut().unwrap().accept_test_fingerprint(&request);
            ws.end_test_interactions("connection-test-current", w, cx);
            ws.finish_pending_editor_test(cx);
            let editor = ws.editor.as_ref().unwrap();
            assert!(!editor.testing);
            assert_eq!(editor.form["trustedHostFingerprint"], "synthetic");
            assert!(editor.test_id.is_none());
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let editor = ws.editor.as_mut().unwrap();
            editor.testing = true;
            editor.test_id = Some("connection-test-late".into());
            let revision = editor.revision.clone();
            ws.request_interaction(json!({"requestId":"late", "tabId":"connection-test-late", "kind":"host-verification"}), w, cx);
            ws.finish_editor_test(revision, Err("failed".into()), cx);
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| assert!(view.read(cx).active_prompt(w.window_handle()).is_none()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn completed_connection_test_releases_a_stuck_host_response(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let editor = ws.editor.as_mut().unwrap();
            editor.testing = true;
            editor.test_id = Some("connection-test-stuck".into());
            let revision = editor.revision.clone();
            ws.request_interaction(json!({"requestId":"stuck", "tabId":"connection-test-stuck", "kind":"host-verification"}), w, cx);
            ws.interactions.front_mut().unwrap().hold_response_for_test();
            ws.finish_editor_test(revision, Err("test ended".into()), cx);
        });
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(30));
    cx.run_until_parked();
    cx.update(|w, cx| {
        let ws = view.read(cx);
        assert!(ws.active_prompt(w.window_handle()).is_none());
        assert!(!ws.editor.as_ref().unwrap().testing);
        assert!(matches!(&ws.editor.as_ref().unwrap().feedback, Some(Err(message)) if message.contains("确认") || message.contains("confirmation")));
    });
    std::fs::remove_dir_all(dir).unwrap();
}
