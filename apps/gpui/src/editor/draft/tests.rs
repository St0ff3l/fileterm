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
                e.test_id = Some("connection-test-7".into());
                e.accept_test_fingerprint(&request);
                assert!(e.form[field].is_null());
                request["port"] = port.into();
                e.accept_test_fingerprint(&request);
                assert_eq!(e.form[field], "fixture-pin");
                e.testing = false;
                e.test_id = None;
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
            for kind in ["vnc", "rdp"] {
                e.change("protocol", kind.into());
                e.change("proxyMode", "custom".into());
                e.form["proxyPassword"] = "fixture".into();
                e.change("desktopSshProfileId", "jump".into());
                assert!(e.form["proxyPassword"].is_null());
                assert!(e.form["proxyProfileId"].is_null());
                assert_eq!(e.form["proxy"]["type"], "none");
                e.change("desktopSshProfileId", "".into());
                assert!(e.form["desktopSshProfileId"].is_null());
                assert!(e.form["proxyPassword"].is_null());
            }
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
            // A manual FTPS pin remains a requirement even when the endpoint changes.
            let pin = "01".repeat(32);
            e.change("certificateFingerprint", pin.clone().into());
            e.change("host", "mirror.example".into());
            e.change("port", 9990.into());
            assert_eq!(
                e.submission(&[], true, true).unwrap()["certificateFingerprint"],
                pin
            );
            e.change("protocol", "telnet".into());
            e.change("host", "other.example".into());
            e.change("protocol", "ftp".into());
            assert_eq!(e.form["host"], "other.example");
            e.change("port", 990.into());
            e.change("name", "FTPS".into());
            assert_eq!(
                e.submission(&[], false, true).unwrap()["certificateFingerprint"],
                pin
            );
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

#[test]
fn serial_platform_capabilities_and_error_priority_match_the_form() {
    use super::serial;
    for platform in ["macos", "windows", "linux", "unknown"] {
        for bits in 5..=8 {
            for flow in ["none", "software", "hardware"] {
                let form = json!({"dataBits":bits,"flowControl":flow});
                assert_eq!(
                    serial::extended_parity_on(&form, platform),
                    matches!(platform, "windows" | "linux") || (platform == "macos" && bits == 7)
                );
                assert_eq!(
                    serial::half_duplex_on(&form, platform),
                    matches!(platform, "linux" | "macos") && flow != "hardware"
                );
            }
        }
    }
    for parity in ["mark", "space"] {
        let mut form = json!({"dataBits":8,"parity":parity,"flowControl":"hardware","rs485Mode":"half-duplex"});
        let parity_error = serial::parity_error(&form, false);
        assert_eq!(
            parity_error.is_some(),
            !cfg!(any(windows, target_os = "linux"))
        );
        let flow_error = serial::rs485_error(&form, false);
        assert!(flow_error.unwrap().contains("hardware flow control"));
        assert_eq!(serial::error(&form, false), parity_error.or(flow_error));
        form["parity"] = "odd".into();
        assert_eq!(serial::error(&form, false), flow_error);
        form["rs485Mode"] = "none".into();
        assert!(serial::error(&form, false).is_none());
    }
}

#[gpui_kit::test]
fn serial_numeric_edits_clamp_without_discarding_unrelated_drafts(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("reconnectMode", "auto".into());
            e.change("reconnectMaxAttempts", 20.into());
            e.change("protocol", "serial".into());
            assert_eq!(e.form["reconnectMode"], "auto");
            assert_eq!(e.form["reconnectMaxAttempts"], 20);
            e.change("name", "Serial".into());
            e.change("devicePath", "test-device".into());
            for (key, min, max) in [
                ("serialCharDelayMs", 0, 60_000u64),
                ("serialLineDelayMs", 0, 60_000),
                ("rs485DelayRtsBeforeSendMs", 0, 60_000),
                ("rs485DelayRtsAfterSendMs", 0, 60_000),
                ("serialReceiveIdleTimeoutMs", 250, 600_000),
                ("serialWriteTimeoutMs", 250, 600_000),
                ("serialTransferMaxFiles", 1, 4096),
                ("reconnectMaxAttempts", 0, 4_294_967_295),
            ] {
                for raw in ["", "-9"] {
                    e.serial_input(key, raw);
                    assert_eq!(e.form[key], min);
                }
                for n in [max - 1, max, max + 1] {
                    e.serial_input(key, &n.to_string());
                    assert_eq!(e.form[key], n.min(max));
                }
            }
            e.serial_input("serialTransferMaxFileBytes", "1");
            assert_eq!(e.form["serialTransferMaxFileBytes"], 1 << 20);
            e.serial_input("serialTransferMaxBatchBytes", "0");
            assert_eq!(e.form["serialTransferMaxBatchBytes"], 1 << 20);
            e.serial_input("serialTransferMaxFileBytes", "999999999999");
            assert_eq!(e.form["serialTransferMaxFileBytes"], 64u64 << 30);
            assert_eq!(e.form["serialTransferMaxBatchBytes"], 64u64 << 30);
            e.serial_input("serialTransferMaxBatchBytes", "1");
            assert_eq!(e.form["serialTransferMaxBatchBytes"], 64u64 << 30);
            e.serial_input("serialTransferMaxBatchBytes", "999999999999");
            assert_eq!(e.form["serialTransferMaxBatchBytes"], 256u64 << 30);
            e.change("protocol", "ssh".into());
            assert_eq!(e.form["reconnectMaxAttempts"], 20);
            e.change("protocol", "serial".into());
            assert_eq!(e.form["reconnectMaxAttempts"], u32::MAX);
            ws.submit_editor(false, cx);
            let id = ws.editor.as_ref().unwrap().editing_id().unwrap().to_owned();
            ws.close_editor(w, cx);
            ws.store.reload().unwrap();
            ws.edit_profile(Some(id), false, w, cx);
            let form = &ws.editor.as_ref().unwrap().form;
            assert_eq!(form["serialTransferMaxBatchBytes"], 256u64 << 30);
            assert_eq!(form["serialWriteTimeoutMs"], 600_000);
            assert_eq!(form["reconnectMaxAttempts"], u32::MAX);
            assert_eq!(form["rtsOnOpen"], false);
            assert!(form.get("rtsOnClose").is_none());
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn serial_baud_input_limits_and_test_vs_save_errors(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "serial".into());
            e.serial_input("baudRate", "");
            assert_eq!(e.form["baudRate"], 0);
            assert_eq!(
                e.submission(&[], true, false).unwrap_err(),
                "A serial device path is required"
            );
            e.change("devicePath", "test-device".into());
            assert_eq!(
                e.submission(&[], true, false).unwrap_err(),
                "Serial baud rate must be greater than 0"
            );
            for rate in ["-1", "0.2", "1e4", "text", "１２", "42949672955"] {
                e.serial_input("baudRate", rate);
                assert_eq!(e.form["baudRate"], 0);
            }
            e.serial_input("baudRate", "4294967296");
            assert_eq!(
                e.submission(&[], false, true).unwrap_err(),
                "串口波特率超出支持范围"
            );
            e.serial_input("baudRate", "4294967295");
            assert_eq!(
                e.submission(&[], true, false).unwrap()["baudRate"],
                u32::MAX
            );
            assert_eq!(
                e.submission(&[], false, true).unwrap_err(),
                "请填写连接名称并选择分组。"
            );
            e.serial_input("baudRate", "00009600");
            assert_eq!(e.form["baudRate"], 9600);
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn serial_number_fields_reflect_clamp_and_step_with_the_same_focus(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{ScrollDelta, point, px, size, test::TestWindowExt};
    let (view, cx, dir) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "serial".into());
            e.serial_input("baudRate", "");
            e.change("rs485Mode", "half-duplex".into());
        });
        w.render_frame(cx);
        w.scroll(
            "editor-input-devicePath",
            ScrollDelta::Pixels(point(px(0.), px(-280.))),
            cx,
        );
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let center = w.find("editor-input-baudRate").bounds().center().y;
        assert!(center > px(90.) && center < px(600.), "{center:?}");
        w.click("editor-input-baudRate", cx);
        w.input("00009600", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["baudRate"],
            9600
        );
        assert_eq!(w.find("editor-input-baudRate").value(), Some("9600"));
        w.input("abc", cx);
        w.press("up", cx);
    });
    const DELAY: &str = "editor-input-rs485DelayRtsBeforeSendMs";
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("editor-input-baudRate").value(), Some("9600"));
        let center = w.find(DELAY).bounds().center().y;
        assert!(center > px(90.) && center < px(600.), "{center:?}");
        w.click(DELAY, cx);
        w.input("999999", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(DELAY).value(), Some("60000"));
        w.press("down", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(DELAY).value(), Some("59999"));
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["rs485DelayRtsBeforeSendMs"],
            59999
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serial_legacy_profiles_preserve_explicit_settings_and_fill_missing_values() {
    let profile = json!({
        "type":"serial", "devicePath":"test-device", "password":"legacy",
        "baudRate":null, "rtsOnOpen":true, "rs485RtsOnSend":false,
        "reconnectInitialDelayMs":3456, "dtrOnClose":false,
        "deviceVendorId":412, "sessionLogIncludeInput": true, "vendorExtension":"kept"
    });
    let defaults = json!({"reconnectMode":"auto", "useEmptyPassword":true});
    let form = saved_form(&profile, &defaults);
    let expected = json!({
        "baudRate":115200, "dataBits":8, "stopBits":1, "parity":"none", "flowControl":"none",
        "devicePath":"test-device", "deviceSerialNumber":"", "deviceVendorId":412,
        "dtrOnOpen":true, "rtsOnOpen":true, "dtrOnClose":false, "rs485RtsOnSend":false,
        "rs485Mode":"none", "rs485DelayRtsBeforeSendMs":0,"rs485DelayRtsAfterSendMs":0,
        "encoding":"UTF-8", "newlineMode":"none", "inputMode":"text", "outputMode":"text",
        "lineMode":false, "localEcho":false,"serialCharDelayMs":0, "serialLineDelayMs":0,
        "serialWriteTimeoutMs":30000, "serialReceiveIdleTimeoutMs":5000,
        "serialTransferMaxFileBytes":4294967296u64, "serialTransferMaxBatchBytes":17179869184u64,
        "serialTransferMaxFiles":128, "reconnectMode":"none", "reconnectMaxAttempts":0,
        "reconnectInitialDelayMs":3456, "reconnectMaxDelayMs":30000,
        "sessionLogEnabled":false, "sessionLogDirectory":"", "sessionLogIncludeInput":true,
        "sessionLogTimestamps":false, "sessionLogRaw":false, "password":"", "vendorExtension":"kept"
    });
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&form[key], value, "{key}");
    }
    assert!(form.get("rtsOnClose").is_none());
    assert!(form.get("deviceProductId").is_none());
}

#[test]
fn serial_test_errors_translate_dynamic_paths_and_respect_address_masking() {
    use super::serial::test_failure;
    let busy = "command error: 串口设备 fixture 已被其他程序占用。";
    assert_eq!(
        test_failure(busy, false, false),
        "Test connection failed: Serial device fixture is already in use by another program."
    );
    assert_eq!(
        test_failure(busy, true, true),
        "测试连接失败：串口设备 •••• 已被其他程序占用。"
    );
    assert_eq!(
        test_failure("串口设备身份扫描超时", false, true),
        "Test connection failed: Serial device identity scan timed out."
    );
    let conflict = "command error: 串口 RS-485 半双工不能与硬件流控同时启用";
    assert_eq!(
        test_failure(conflict, false, true),
        "Test connection failed: RS-485 half duplex cannot be combined with hardware flow control."
    );
    assert_eq!(
        test_failure(conflict, true, false),
        "测试连接失败：RS-485 半双工不能与硬件流控同时启用。"
    );
    for fixed in [
        "Connection test already in progress",
        "Connection test cooldown active; please wait before retrying",
    ] {
        for zh in [true, false] {
            assert_eq!(
                test_failure(fixed, zh, true),
                test_failure(fixed, zh, false)
            );
        }
    }
    for message in [
        busy,
        "Connection test failed: fixture",
        "Connection test already in progress: fixture",
        "Connection test cooldown active; please wait before retrying fixture",
        "串口设备 fixture 不存在、不可用或已断开。",
        "串口设备身份未找到匹配端口（当前配置：fixture）",
        "串口设备身份匹配到多个端口，请在连接设置中重新选择（fixture1、fixture2）",
        "串口设备身份扫描失败：failed on fixture",
        "串口 fixture：fixture is unavailable",
        "应用 Linux RS-485 配置失败：fixture",
        "配置 macOS RS-485 软件 RTS 失败：fixture",
    ] {
        assert!(test_failure(message, false, false).contains("fixture"));
        for zh in [true, false] {
            assert!(!test_failure(message, zh, true).contains("fixture"));
        }
    }
}

#[test]
fn legacy_protocol_defaults_preserve_explicit_terminal_and_tls_choices() {
    let restore = |profile| saved_form(&profile, &json!({}));
    let telnet = restore(json!({"type":"telnet","deviceRole":"database"}));
    assert_eq!(telnet["deviceRole"], "database");
    assert_eq!(telnet["newlineMode"], "crlf");
    assert_eq!(telnet["terminalType"], "xterm-256color");
    assert_eq!(telnet["crNul"], true);
    let custom = restore(
        json!({"type":"telnet","newlineMode":"none","crNul":false,"terminalType":"vt220","loginScript":"show version"}),
    );
    assert_eq!(custom["newlineMode"], "none");
    assert_eq!(custom["crNul"], false);
    assert_eq!(custom["terminalType"], "vt220");
    assert_eq!(custom["loginScript"], "show version");
    let ftp = restore(json!({"type":"ftp","secure":true,"port":2121}));
    assert_eq!(ftp["securityMode"], "explicit");
    assert_eq!(ftp["transferMode"], "passive");
    assert_eq!(ftp["port"], 2121);
    let vnc = restore(json!({"type":"vnc"}));
    assert_eq!(vnc["port"], 5900);
    assert!(vnc["terminalType"].is_null());
}
