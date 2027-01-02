use super::*;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

#[test]
fn aliases_match_name_or_resolved_host_without_losing_original_index() {
    let host = serde_json::json!({"alias":"Beta","hostname":"node.example.test"});
    assert!(alias_matches(&host, "  BE "));
    assert!(alias_matches(&host, "example"));
    assert!(!alias_matches(&host, "other"));
}

#[test]
fn serial_snapshot_rejects_ambiguous_paths_and_invalid_usb_metadata() {
    for bad in [
        Value::Null,
        json!({"portName":"COM1"}),
        json!([{"portName":" "}]),
        json!([{"portName":"COM1"}, {"portName":"COM1"}]),
        json!([{"portName":"COM1","serialNumber":true}]),
        json!([{"portName":"COM1","vendorId":65536}]),
        json!([{"portName":"COM1","productId":-1}]),
    ] {
        assert!(serial_snapshot(&bad).is_none());
    }
    let no_serial = json!({"deviceSerialNumber":" ", "deviceVendorId":0});
    assert!(serial_identity_hint(&no_serial, false).contains("no serial number"));
    assert!(serial_identity_hint(&Value::Null, true).contains("设备路径"));
    assert!(
        serial_identity_hint(&json!({"deviceSerialNumber":"fixture"}), true).contains("自动匹配")
    );
}

#[gpui_kit::test]
fn serial_event_supersedes_pending_scan_without_rebinding_an_existing_draft(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let ports = json!([
                {"portName":"COM10","vendorId":7},
                {"portName":"COM2","portType":"usb","serialNumber":"test-id"}
            ]);
            ws.serial_ports_changed(&ports, cx);
            ws.edit_profile(None, false, w, cx);
            ws.serial_ports_changed(&ports, cx);
            let e = ws.editor.as_mut().unwrap();
            assert!(e.endpoints.is_empty());
            e.change("protocol", "serial".into());
            let scan = e.begin_scan().unwrap();
            ws.serial_ports_changed(&ports, cx);
            let e = ws.editor.as_mut().unwrap();
            assert!(e.serial_picker_disabled());
            assert!(e.begin_scan().is_none());
            e.change("endpoint", "0".into());
            assert_ne!(e.form["devicePath"], "COM2");
            assert!(e.finish_scan(&scan, Err("late".to_owned())));
            assert!(e.endpoint_error.is_none());
            assert!(!e.serial_picker_disabled());
            assert_eq!(e.endpoints[0]["portName"], "COM2");
            e.change("endpoint", "0".into());
            assert_eq!(e.serial_selection().as_deref(), Some("0"));
            let filled = e.form.clone();
            let version = e.endpoint_version.clone();
            ws.serial_ports_changed(&ports, cx);
            ws.serial_ports_changed(&json!([{"portName":3}]), cx);
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(version, e.endpoint_version);
            let scan = e.begin_scan().unwrap();
            ws.serial_ports_changed(&json!([]), cx);
            let e = ws.editor.as_mut().unwrap();
            assert!(e.finish_scan(&scan, Ok(ports.as_array().unwrap().clone())));
            assert!(e.serial_picker_disabled());
            assert_eq!(e.serial_selection(), None);
            assert_ne!(version, e.endpoint_version);
            assert_eq!(filled, e.form);
            e.testing = true;
            ws.serial_ports_changed(&ports, cx);
            assert!(ws.editor.as_ref().unwrap().endpoints.is_empty());
            ws.editor.as_mut().unwrap().testing = false;
            ws.store.locked = true;
            ws.serial_ports_changed(&ports, cx);
            assert!(ws.editor.as_ref().unwrap().endpoints.is_empty());
            ws.store.locked = false;
            ws.serial_ports_changed(&ports, cx);
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.serial_selection().as_deref(), Some("0"));
            assert_eq!(filled, e.form);
            e.change("protocol", "ssh-config".into());
            ws.serial_ports_changed(&ports, cx);
            assert!(ws.editor.as_ref().unwrap().endpoints.is_empty());
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn locking_retires_a_scan_and_unlock_resumes_only_the_open_picker(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let (first, ticket) = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor
                .as_mut()
                .unwrap()
                .change("protocol", "serial".into());
            ws.watch_endpoints(cx);
            ws.serial_ports_changed(&json!([{"portName":"COM1"}]), cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("endpoint", "0".into());
            let ticket = e.begin_scan().unwrap();
            e.picker = Some("synthetic".into());
            let first = e.watch.clone().unwrap();
            ws.store.locked = true;
            cx.notify();
            (first, ticket)
        })
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_ref().unwrap();
            assert!(e.scan.is_none() && e.watch.is_none() && e.picker.is_none());
            assert!(e.endpoints.is_empty());
            ws.store.locked = false;
            cx.notify();
        });
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert_ne!(e.watch.as_ref().unwrap(), &first);
            assert_eq!(e.form["devicePath"], "COM1");
            let new = e.begin_scan().unwrap();
            assert!(!e.finish_scan(&ticket, Err("stale".into())));
            assert!(e.finish_scan(&new, Ok(vec![json!({"portName":"COM3"})])));
            assert_eq!(e.serial_selection(), None);
            ws.close_editor(w, cx);
            assert!(ws.editor.is_none());
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn serial_picker_keyboard_selection_and_manual_path_update_the_identity_hint(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor
                .as_mut()
                .unwrap()
                .change("protocol", "serial".into());
            ws.serial_ports_changed(
                &json!([{
                    "portName":"COM3", "serialNumber":"test-device",
                    "vendorId":7, "productId":14, "portType":"usb"
                }]),
                cx,
            );
        });
        w.render_frame(cx);
        let path = w.find("editor-input-devicePath").bounds();
        let ports = w.find("serial-port-picker").bounds();
        let refresh = w.find("scan-devices").bounds();
        assert!(path.origin.y < ports.origin.y);
        assert_eq!(refresh.size.height, gpui_kit::px(36.));
        assert_eq!(refresh.left() - ports.right(), gpui_kit::px(8.));
        w.click("serial-port-picker", cx);
        w.press("down", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    let identity = cx.update(|w, cx| {
        w.render_frame(cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["devicePath"], "COM3");
        assert_eq!(e.form["deviceSerialNumber"], "test-device");
        assert_eq!(e.form["deviceVendorId"], 7);
        assert_eq!(e.form["deviceProductId"], 14);
        assert_eq!(e.form["devicePortType"], "usb");
        let identity = w.find("serial-port-identity").label().unwrap().to_owned();
        assert_eq!(identity, serial_identity_hint(&e.form, view.read(cx).zh));
        w.click("editor-input-devicePath", cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.input("COM7", cx);
        identity
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        let e = view.read(cx).editor.as_ref().unwrap();
        assert_eq!(e.form["devicePath"], "COM7");
        assert_eq!(e.serial_selection(), None);
        assert_eq!(e.form["deviceSerialNumber"], "");
        for key in ["deviceVendorId", "deviceProductId", "devicePortType"] {
            assert!(e.form[key].is_null());
        }
        assert_ne!(identity, w.find("serial-port-identity").label().unwrap());
        assert_eq!(
            w.find("serial-port-identity").label().unwrap(),
            serial_identity_hint(&e.form, view.read(cx).zh)
        );
        w.press("escape", cx);
        assert!(view.read(cx).editor.is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serial_scan_error_localization_preserves_the_underlying_driver_message() {
    assert_eq!(
        serial_error("command error: 串口设备扫描超时", true),
        "串口设备扫描失败: command error: 串口设备扫描超时，请稍后重试或手动输入设备路径。"
    );
    assert_eq!(
        serial_error("串口设备扫描失败：  Device busy", false),
        "Unable to scan serial ports: Unable to scan serial ports: Device busy"
    );
    assert_eq!(
        serial_error("Device busy", true),
        "串口设备扫描失败: Device busy"
    );
}

#[gpui_kit::test]
fn serial_refresh_keeps_its_width_and_the_latest_event_through_minimum_busy_time(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let button = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "serial".into());
            e.change("devicePath", "manual".into());
            ws.serial_ports_changed(&json!([{"portName":"COM1"}]), cx);
            let e = ws.editor.as_mut().unwrap();
            let ticket = e.begin_scan().unwrap();
            assert!(e.finish_scan(&ticket, Err("Device busy".into())));
            cx.notify();
        });
        w.render_frame(cx);
        let button = w.find("scan-devices").bounds();
        let error = w.find("serial-port-error");
        assert_eq!(
            error.label().unwrap(),
            serial_error("Device busy", view.read(cx).zh)
        );
        assert_eq!(error.bounds().top() - button.bottom(), gpui_kit::px(16.));
        assert_eq!(
            w.find("serial-port-identity").bounds().top() - error.bounds().bottom(),
            gpui_kit::px(16.)
        );
        w.click("scan-devices", cx);
        w.render_frame(cx);
        assert_eq!(button.size, w.find("scan-devices").bounds().size);
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert!(e.serial_picker_disabled() && e.begin_scan().is_none());
            assert!(e.endpoint_error.is_none());
            assert_eq!(e.endpoints[0]["portName"], "COM1");
            ws.serial_ports_changed(
                &json!([{"portName":"COM9","vendorId":0,"portType":"usb"}]),
                cx,
            );
        });
        button
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(359));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let e = view.read(cx).editor.as_ref().unwrap();
        assert!(e.serial_picker_disabled());
        assert_eq!(e.form["devicePath"], "manual");
        assert_eq!(e.endpoints[0]["portName"], "COM9");
    });
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(button.size, w.find("scan-devices").bounds().size);
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert!(!e.serial_picker_disabled());
            e.change("endpoint", "0".into());
            assert_eq!(e.form["devicePath"], "COM9");
            assert_eq!(e.form["deviceVendorId"], 0);
            assert_eq!(e.form["deviceSerialNumber"], "");
            assert_eq!(e.form["devicePortType"], "usb");
            assert_eq!(
                serial_identity_hint(&e.form, true),
                "串口设备没有序列号，端口变化后请重新选择"
            );
            ws.close_editor(w, cx);
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn empty_serial_list_distinguishes_a_manual_path_even_when_scanning(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("protocol", "serial".into());
            e.change("devicePath", "".into());
            assert!(e.begin_scan().is_some());
            cx.notify();
        });
        w.render_frame(cx);
        let zh = view.read(cx).zh;
        assert_eq!(
            w.find("dropdown-prompt").label(),
            Some(tr(
                zh,
                "未检测到串口设备，可手动输入路径",
                "No serial ports detected; enter a path manually"
            ))
        );
        w.click("editor-input-devicePath", cx);
        w.input("COM7", cx);
    });
    // InputEvent::Change is delivered when the window update returns.
    cx.run_until_parked();
    cx.update(|w, cx| {
        let zh = view.read(cx).zh;
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["devicePath"],
            "COM7"
        );
        w.render_frame(cx);
        assert_eq!(
            w.find("dropdown-prompt").label(),
            Some(tr(
                zh,
                "选择已检测到的串口设备",
                "Select a detected serial port"
            ))
        );
        assert!(
            view.read(cx)
                .editor
                .as_ref()
                .unwrap()
                .serial_picker_disabled()
        );
        view.update(cx, |ws, cx| ws.close_editor(w, cx));
    });
    std::fs::remove_dir_all(dir).unwrap();
}
