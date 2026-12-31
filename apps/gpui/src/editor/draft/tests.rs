use super::{json, saved_form};
use crate::visual::open_workspace;

#[test]
fn legacy_ssh_form_uses_trimmed_path_and_only_supported_overrides() {
    let defaults = json!({"enableExecChannel":true,"resourceMonitoringMetrics":["cpu"]});
    for (path, follows) in [
        (" / ", true),
        ("\t. ", true),
        ("  ", true),
        (" /home ", false),
    ] {
        let mut profile = json!({
            "type":"ssh", "authType":"system", "remotePath":path, "enableExecChannel":true,
            "resourceMonitoringMetrics":["disk"], "host":"example.test",
            "connectionOverrides":{"enableExecChannel":false, "host":"other.test", "resourceMonitoringMetrics":["cpu"]}
        });
        let form = saved_form(&profile, &defaults);
        assert_eq!(form["followShellCwd"], follows);
        assert_eq!(form["authType"], "password");
        assert_eq!(form["enableExecChannel"], false);
        assert_eq!(form["host"], "example.test");
        assert_eq!(form["resourceMonitoringMetrics"], json!(["disk"]));
        profile["followShellCwd"] = (!follows).into();
        assert_eq!(saved_form(&profile, &defaults)["followShellCwd"], !follows);
    }
}

#[gpui_kit::test]
fn switch_from_alias_keeps_current_name_and_only_shared_settings(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.editing = Some(("source".into(), "ssh".into()));
            e.change("protocol", "ssh-config".into());
            e.change("name", "Alias".into());
            e.change("protocol", "ssh".into());
            e.change("name", "Current".into());
            e.change("host", "sample.example".into());
            e.change("port", "2222".into());
            e.change("connectTimeoutSeconds", "85".into());
            e.change("keepaliveEnabled", false.into());
            e.change("reconnectMode", "always".into());
            e.change("transferSidebarCollapsedByDefault", true.into());
            e.change("sftpNoDelete", true.into());
            e.change("disableChecksumTimeoutCap", true.into());
            e.change("password", "fixture-only".into());
            e.change("trustedHostFingerprint", "fixture-only".into());
            e.form["proxy"] =
                json!({"type":"http","host":"proxy.example","port":8080,"password":"fixture-only"});
            e.form["proxyPassword"] = "fixture-only".into();
            e.change("protocol", "sftp".into());
            assert!(e.editing_id().is_none());
            let input = e.submission(&[], false, false).unwrap();
            assert_eq!(input["name"], "Current · SFTP");
            assert_eq!(input["port"], 2222);
            assert_eq!(input["connectTimeoutSeconds"], 85);
            assert_eq!(input["keepaliveEnabled"], false);
            assert_eq!(input["reconnectMode"], "always");
            assert_eq!(input["transferSidebarCollapsedByDefault"], true);
            assert_eq!(input["sftpNoDelete"], true);
            assert_eq!(input["disableChecksumTimeoutCap"], true);
            assert_eq!(input["proxy"]["host"], "proxy.example");
            assert!(!input.to_string().contains("fixture-only"));
            e.change("protocol", "ssh".into());
            assert_eq!(e.form["password"], "fixture-only");
            assert_eq!(e.form["name"], "Current");
            e.change("protocol", "ssh-config".into());
            assert_eq!(e.form["name"], "Alias");
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn defaults_and_save_as_new_follow_the_current_protocol(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.zh = false;
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.form["group"], "Default");
            e.change("host", "test.example".into());
            e.change("remotePath", "".into());
            assert!(e.submission(&[], true, false).is_ok());
            assert_eq!(
                e.submission(&[], false, false).unwrap_err(),
                "Enter a connection name and select a group."
            );
            e.change("name", "Lab".into());
            assert_eq!(
                e.submission(&[], false, false).unwrap_err(),
                "Enter a remote path."
            );
            e.change("remotePath", ".".into());
            ws.submit_editor(false, cx);
            let e = ws.editor.as_mut().unwrap();
            let source = e.editing_id().unwrap().to_owned();
            // With no folder named "Default", both clients receive the
            // runtime's canonical root group after reading the saved snapshot.
            assert_eq!(e.form["group"], "默认");
            e.change("group", "开发环境".into());
            e.change("protocol", "sftp".into());
            assert!(e.editing_id().is_none());
            ws.submit_editor(false, cx);
            let e = ws.editor.as_ref().unwrap();
            assert_ne!(e.editing_id().unwrap(), source);
            assert!(e.drafts.is_empty());
            assert_eq!(e.form["group"], "开发环境");
            assert_eq!(e.form["name"], "Lab · SFTP");
            assert!(
                ws.store
                    .profiles
                    .iter()
                    .any(|p| p["id"] == source && p["type"] == "ssh")
            );
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn test_trust_checks_the_effective_port_without_accepting_another_endpoint(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            for (kind, port, field) in [
                ("ssh", 22, "trustedHostFingerprint"),
                ("sftp", 22, "trustedHostFingerprint"),
                ("rdp", 3389, "rdpFingerprint"),
            ] {
                e.change("protocol", kind.into());
                e.change("host", "[::1]".into());
                e.change("port", "".into());
                let mut request = json!({
                    "kind": "host-verification",
                    "protocol": kind,
                    "authenticationTarget": "target",
                    "tabId": "connection-test-7",
                    "profileId": "",
                    "host": "::1",
                    "port": port + 1,
                    "fingerprint": "fixture-pin"
                });
                assert_eq!(e.payload(false).unwrap()["port"], port);
                e.testing = true;
                e.accept_test_fingerprint(&request);
                assert!(e.form[field].is_null());
                request["port"] = port.into();
                e.accept_test_fingerprint(&request);
                assert_eq!(e.form[field], "fixture-pin");
                e.testing = false;
                e.change("port", port.into());
                e.change("host", "::1".into());
                assert_eq!(e.form[field], "fixture-pin");
                e.change("port", (port + 1).into());
                assert!(e.form[field].is_null());
            }
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn save_validation_targets_the_offending_section_and_svn_excludes_transport_data(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "ftp".into());
            e.change("securityMode", "implicit".into());
            e.change("proxyMode", "custom".into());
            e.change("certificateFingerprint", "bad".into());
            e.section = "advanced";
            assert!(e.submission(&[], false, true).unwrap_err().contains("代理"));
            assert_eq!(e.section, "network");
            e.change("proxyMode", "none".into());
            assert!(
                e.submission(&[], false, true)
                    .unwrap_err()
                    .contains("证书指纹")
            );
            assert_eq!(e.section, "general");
            e.change("securityMode", "none".into());
            assert_eq!(e.form["certificateFingerprint"], "");
            assert_eq!(e.form["port"], 21);
            e.change("protocol", "serial".into());
            e.change("flowControl", "hardware".into());
            e.change("rs485Mode", "half-duplex".into());
            e.section = "terminal";
            assert!(
                e.submission(&[], false, false)
                    .unwrap_err()
                    .contains("hardware flow control")
            );
            assert_eq!(e.section, "general");
            e.change("protocol", "svn".into());
            e.change("remotePath", "https://EXAMPLE.test:443/repo".into());
            e.change("username", " demo ".into());
            e.form["privateKeyId"] = "fixture-only".into();
            e.form["proxyPassword"] = "fixture-only".into();
            let input = e.submission(&[], true, false).unwrap();
            assert_eq!(input["remotePath"], "https://example.test/repo");
            assert_eq!(input["username"], "demo");
            assert!(!input.to_string().contains("fixture-only"));
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn every_protocol_pair_round_trips_the_original_draft(cx: &mut gpui_kit::TestAppContext) {
    // Keys, default ports, edit identity and names from the same 72 transitions
    // evaluated against connection-modal-utils.ts at 321d4f8f.
    let keys = [
        ("ssh", 22),
        ("ssh-config", 22),
        ("sftp", 22),
        ("ftp", 21),
        ("telnet", 23),
        ("serial", 0),
        ("rdp", 3389),
        ("vnc", 5900),
        ("svn", 443),
    ];
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            for (from, port) in keys {
                let kind = if from == "ssh-config" { "ssh" } else { from };
                let profile = json!({
                    "type": kind, "name": "Original", "host": "test.example", "port": port,
                    "username": "demo", "group": "Default",
                    "authType": if from == "ssh-config" { "sshConfig" } else { "password" },
                    "remotePath": if from == "svn" { "https://test.example/repo" } else { "/work" },
                    "connectTimeoutSeconds": 85, "keepaliveEnabled": false
                });
                let original = saved_form(&profile, &e.defaults);
                for (to, target_port) in keys {
                    if from == to {
                        continue;
                    }
                    e.editing = Some(("id".into(), kind.into()));
                    e.form = original.clone();
                    e.drafts.clear();
                    e.switch_protocol(to);
                    assert_eq!(super::protocol(&e.form), to, "{from} → {to}");
                    assert_eq!(e.form["port"], target_port, "{from} → {to}");
                    let same = e.form["type"] == kind;
                    assert_eq!(e.editing_id().is_some(), same);
                    assert_eq!(e.form["username"], if same { "demo" } else { "" });
                    let svn = from == "svn" || to == "svn";
                    assert_eq!(e.form["host"], if svn { "" } else { "test.example" });
                    let expected_name = if same {
                        "Original".to_string()
                    } else {
                        format!(
                            "Original · {}",
                            e.form["type"].as_str().unwrap().to_uppercase()
                        )
                    };
                    assert_eq!(e.form["name"], expected_name);
                    if to == "ssh" && matches!(from, "rdp" | "vnc" | "svn") {
                        for key in [
                            "sftpEnabled",
                            "enableExecChannel",
                            "enableResourceMonitoring",
                        ] {
                            assert_eq!(e.form[key], false);
                        }
                    }
                    e.switch_protocol(from);
                    assert_eq!(e.form, original, "{from} → {to} → {from}");
                }
            }
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn retry_delay_starts_after_route_checks_and_is_scoped_to_the_open_form(
    cx: &mut gpui_kit::TestAppContext,
) {
    use std::time::Duration;
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.zh = false;
            ws.edit_profile(None, false, w, cx);
            ws.editor.as_mut().unwrap().replace_hops(vec!["".into()]);
            ws.submit_editor(true, cx);
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.section, "network");
            assert!(!e.cooldown && !e.testing);
            e.replace_hops(vec![]);
            ws.submit_editor(true, cx);
            let e = ws.editor.as_ref().unwrap();
            assert!(e.cooldown && !e.testing);
            assert_eq!(
                e.feedback,
                Some(Err("Enter a host name or IP address.".into()))
            );
        })
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.close_editor(w, cx);
            ws.edit_profile(None, false, w, cx);
            assert!(!ws.editor.as_ref().unwrap().cooldown);
            ws.submit_editor(true, cx);
            assert!(ws.editor.as_ref().unwrap().cooldown);
        })
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).editor.as_ref().unwrap().cooldown));
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).editor.as_ref().unwrap().cooldown));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn inline_terminal_password_can_be_saved_kept_and_removed(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            for kind in ["telnet", "serial"] {
                ws.edit_profile(None, false, w, cx);
                let e = ws.editor.as_mut().unwrap();
                e.change("protocol", kind.into());
                assert_eq!(e.form["authType"], "password");
                e.change("name", "Inline".into());
                if kind == "serial" {
                    e.change("devicePath", "test-device".into());
                } else {
                    e.change("host", "test.example".into());
                }
                e.change("password", "fixture-only".into());
                ws.submit_editor(false, cx);
                let saved = ws.editor.as_ref().unwrap();
                assert_eq!(saved.form["authType"], "password");
                assert_eq!(saved.form["password"], "");
                assert_eq!(saved.form["hasSavedPassword"], true);
                ws.submit_editor(false, cx);
                assert_eq!(ws.editor.as_ref().unwrap().form["hasSavedPassword"], true);
                ws.editor
                    .as_mut()
                    .unwrap()
                    .change("password", serde_json::Value::Null);
                ws.submit_editor(false, cx);
                assert_eq!(ws.editor.as_ref().unwrap().form["hasSavedPassword"], false);
                ws.close_editor(w, cx);
            }
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}
