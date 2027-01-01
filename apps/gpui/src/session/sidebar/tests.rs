use super::{masked, model::*, snap_heights};
use gpui_kit::{ScrollDelta, component::WindowExt, point, px, size, test::TestWindowExt};
use serde_json::{Value, json};

#[test]
fn meters_follow_profile_overrides_and_session_capability() {
    let mut profile = json!({"type":"ssh"});
    let mut session = json!({"deviceMode":"network-device"});
    let prefs = json!({"connectionDefaults":{"enableResourceMonitoring":false}});
    assert!(!show_meters(&Value::Null, &session, &Value::Null));
    assert!(show_meters(&profile, &session, &Value::Null));
    assert!(!show_meters(&profile, &session, &prefs));
    profile["enableResourceMonitoring"] = true.into();
    assert!(show_meters(&profile, &session, &prefs));
    profile["connectionOverrides"] = json!({"enableResourceMonitoring":false});
    assert!(!show_meters(&profile, &session, &prefs));
    profile["connectionOverrides"]["enableResourceMonitoring"] = true.into();
    session["capabilities"] = json!({"resourceMonitoring":false});
    assert!(!show_meters(&profile, &session, &prefs));
    session["capabilities"] = Value::Null;
    profile["deviceMode"] = "network-device".into();
    assert!(!show_meters(&profile, &session, &prefs));
}

#[test]
fn legacy_uptime_preserves_unknown_formats_and_prefers_seconds() {
    for (raw, zh, en) in [
        (" 2 Days, 03:07 ", "2天 3小时 7分钟", "2d 3h 7m"),
        ("1 day", "1天", "1d"),
        ("00:00", "刚刚", "just now"),
        ("0:08", "8分钟", "8m"),
        ("unknown", "unknown", "unknown"),
        (" ", "-", "-"),
    ] {
        let v = json!({"uptime":raw,"uptimeSeconds":0});
        assert_eq!(display_uptime(&v, true), zh);
        assert_eq!(display_uptime(&v, false), en);
    }
    let v = json!({"uptime":"1 day","uptimeSeconds":3601});
    assert_eq!(display_uptime(&v, false), "1h");
    assert_eq!(
        uptime(&json!({"uptime":"2 days, 03:07"}), true),
        "2 days, 03:07"
    );
}

fn fixture() -> Value {
    serde_json::from_str(include_str!("../fixture.json")).unwrap()
}

pub(crate) fn monitor_fixture() -> Value {
    let mut snapshot = fixture();
    snapshot["profiles"][0]["resourceMonitoringMetrics"] = json!([
        "load",
        "cpu",
        "memory",
        "swap",
        "disk",
        "gpu",
        "gpuMemory",
        "gpuTemperature",
        "gpuPower",
        "processes",
        "network"
    ]);
    let metrics = &mut snapshot["sessions"]["terminal-demo"]["systemMetrics"];
    metrics["memoryAppUsage"] = "1 GB".into();
    metrics["memoryCacheUsage"] = "512 MB".into();
    metrics["memoryKernelUsage"] = "256 MB".into();
    metrics["gpuInfoRows"] = json!([
        {"model":"Intel Corporation UHD Graphics","usagePercent":27,"memory":"4 GB",
         "memoryUsed":"2 GB","memoryPercent":50,"temperatureCelsius":51,"powerUsage":"12 W","powerLimit":"35 W"},
        {"model":"NVIDIA RTX","usagePercent":76,"memory":"8 GB","memoryUsed":"6 GB",
         "memoryPercent":75,"temperatureCelsius":72,"powerUsage":"85 W","powerLimit":"140 W"}
    ]);
    metrics["fileSystemRows"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "name":"/dev/sdb1","size":"100 GB","used":"33 GB",
            "usagePercent":"33%","available":"67 GB","mountPoint":"/mnt/data"
        }));
    metrics["topProcesses"] = [
        "postgres",
        "nginx",
        "main server",
        "worker job",
        "updater",
        "demo",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, command)| {
        json!({"pid":104+i,"command":command,"cpu":format!("{}.2",6-i),
            "memory":format!("{} MB",128-i*12),"commandOrder":i})
    })
    .collect();
    snapshot
}

#[gpui_kit::test]
fn scrolling_gpu_metrics_keeps_percentages_clear_and_process_tabs_fixed(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(920.), px(540.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            let snapshot = crate::session::monitor_fixture();
            ws.store.profiles = list(&snapshot, "profiles").to_vec();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
        });
        w.render_frame(cx);
        let first = w.find(("metric", 0usize)).bounds();
        let cpu = w.find(("metric", 2usize)).bounds();
        let tabs = w.find("process-tabs").bounds();
        assert!(w.try_find("memory-composition").is_some());
        assert_eq!(cpu.top() - first.top(), px(40.));
        assert_eq!(tabs.top() - first.top(), px(171.));
        assert_eq!(cpu.right(), px(207.));
        w.scroll(
            ("metric", 2usize),
            ScrollDelta::Pixels(point(px(0.), px(-152.))),
            cx,
        );
        w.render_frame(cx);
        let gpu = w.find(("metric", 6usize)).bounds();
        assert_eq!(gpu.top(), first.top());
        assert_eq!(gpu.right(), cpu.right());
        assert_eq!(w.find(("metric", 10usize)).bounds().size.height, px(28.));
        assert_eq!(w.find("process-tabs").bounds(), tabs);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn partial_samples_keep_disks_pad_empty_interfaces_and_bound_history() {
    let mut s = fixture();
    let id = "terminal-demo";
    let before = &mut s["sessions"][id]["systemMetrics"];
    before["diskRows"] = json!([{"name":"one"}]);
    before["fileSystemRows"] = json!([{"mountPoint":"/","size":"1G"}]);
    before["networkSamples"] = json!(vec![json!({"rx":2,"tx":1}); 600]);
    before["networkSamplesByInterface"] = json!({"eth0":[{"rx":5,"tx":1}],"old":[{"rx":1}]});
    let event = json!({"tabId":id,"mode":"append","monitoring":{"phase":"healthy","generation":1,"revision":2},
        "systemMetrics":{"networkSamples":[],"networkSamplesByInterface":{"eth0":[],"eth1":[{"rx":2},{"rx":4}]},"diskRows":[]}});
    assert!(merge_event(&mut s, event.clone()));
    let metrics = &s["sessions"][id]["systemMetrics"];
    assert_eq!(metrics["diskRows"][0]["name"], "one");
    assert_eq!(metrics["fileSystemRows"][0]["size"], "1G");
    assert_eq!(metrics["networkSamples"].as_array().unwrap().len(), 600);
    assert_eq!(metrics["networkSamples"][599], json!({"rx":0,"tx":0}));
    assert_eq!(
        metrics["networkSamplesByInterface"]["eth0"][1],
        json!({"rx":0,"tx":0})
    );
    assert_eq!(
        metrics["networkSamplesByInterface"]["eth1"],
        json!([{"rx":4}])
    );
    assert!(metrics["networkSamplesByInterface"].get("old").is_none());
    let mut newer = event.clone();
    newer["monitoring"]["generation"] = json!(2);
    s["sessions"][id]["connected"] = json!(false);
    assert!(!merge_event(&mut s, newer.clone()));
    s["sessions"][id]["connected"] = json!(true);
    assert!(!merge_event(&mut s, json!({"tabId":id,"systemMetrics":{}})));
    assert!(merge_event(&mut s, newer.clone()));
    assert_eq!(s["sessions"][id]["systemMetrics"]["diskRows"], json!([]));
    s["sessions"][id]["monitoring"] = Value::Null;
    assert!(!merge_event(&mut s, newer));
    assert!(merge_event(
        &mut s,
        json!({"tabId":id,"systemMetrics":{"cpuPercent":16}})
    ));
    assert_eq!(s["sessions"][id]["systemMetrics"]["cpuPercent"], 16);
}

#[gpui_kit::test]
fn monitoring_snapshots_reject_previous_revisions_but_allow_explicit_clear_and_reconnect(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| {
        owner.update(cx, |ws, cx| {
            let mut prior = fixture();
            let id = "terminal-demo";
            let mut incoming = prior.clone();
            prior["sessions"][id]["monitoring"]["revision"] = json!(8);
            prior["sessions"][id]["monitoring"]["phase"] = json!("unsupported");
            prior["sessions"][id]["systemMetrics"]["cpuPercent"] = json!(77);
            prior["workspaceRevision"] = json!(1);
            ws.sessions.snapshot = prior;
            incoming["workspaceRevision"] = json!(2);
            ws.sessions.apply(incoming, cx);
            let mut incoming = ws.sessions.snapshot.clone();
            assert_eq!(incoming["workspaceRevision"], 2);
            assert_eq!(incoming["sessions"][id]["monitoring"]["revision"], 8);
            assert_eq!(incoming["sessions"][id]["systemMetrics"]["cpuPercent"], 77);
            incoming["sessions"][id]["systemMetrics"] = Value::Null;
            ws.sessions.merge_monitoring_snapshot(&mut incoming);
            assert!(incoming["sessions"][id]["systemMetrics"].is_null());
            incoming["sessions"][id]["monitoring"]["revision"] = json!(1);
            incoming["sessions"][id]["aiSessionRevision"] = json!("reconnected");
            ws.sessions.merge_monitoring_snapshot(&mut incoming);
            assert_eq!(incoming["sessions"][id]["monitoring"]["revision"], 1);
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn metrics_order_and_history_follow_session_revisions() {
    let mut snapshot = fixture();
    let sample = |generation, revision| {
        json!({
            "tabId":"terminal-demo","mode":"append",
            "monitoring":{"generation":generation,"revision":revision,"phase":"healthy"},
            "systemMetrics":{
                "networkSamples":[{"tx":revision,"rx":2}],
                "networkSamplesByInterface":{"eth0":[{"tx":revision,"rx":2}]}
            }
        })
    };
    assert!(merge_event(&mut snapshot, sample(1, 2)));
    assert!(!merge_event(&mut snapshot, sample(1, 2)));
    assert!(!merge_event(&mut snapshot, sample(1, 1)));
    assert!(merge_event(&mut snapshot, sample(1, 3)));
    let current = &snapshot["sessions"]["terminal-demo"]["systemMetrics"];
    assert_eq!(list(current, "networkSamples").len(), 22);
    assert_eq!(list(&current["networkSamplesByInterface"], "eth0").len(), 2);
    assert!(merge_event(&mut snapshot, sample(2, 1)));
    assert!(!merge_event(&mut snapshot, sample(1, 4)));
    assert_eq!(
        list(
            &snapshot["sessions"]["terminal-demo"]["systemMetrics"],
            "networkSamples"
        )
        .len(),
        1
    );
    assert!(!merge_event(
        &mut snapshot,
        json!({"tabId":"closed","monitoring":{"generation":8,"revision":1}})
    ));
    assert!(snapshot["sessions"].get("closed").is_none());
}

#[test]
fn shared_metrics_stay_within_profile_and_target() {
    let session = |profile, phase, key| json!({"profileId":profile,"connected":true,"monitoring":{"generation":5,"phase":phase,"targetKey":key}});
    let sessions = json!({"active":session("p","shared","x"),"leader":session("p","healthy","x"),"other":session("q","healthy","x"),"different":session("p","healthy","y")});
    assert_eq!(monitor_source(&sessions, "active").1, &sessions["leader"]);
    assert_eq!(
        peers(&sessions, "leader", false),
        vec![("active".into(), 5), ("leader".into(), 5)]
    );
}

#[test]
fn selected_metrics_process_sorting_and_disk_fallback() {
    assert_eq!(snap_heights(697.), [158.5, 606., 404., 279.]);
    assert_eq!(masked("private.example", true), "••••••••");
    let profile = json!({"resourceMonitoringMetrics":["disk","cpu"],"resourceMonitoringMetricOrder":["cpu","memory","disk"]});
    assert_eq!(visible(&profile, &Value::Null), vec!["cpu", "disk"]);
    let data = json!({"topProcesses":[{"pid":1,"memory":"123 MB","cpu":"3.3%","commandOrder":1},{"pid":2,"memory":"1 GB","cpu":"0.3%","commandOrder":0}],
        "diskRows":[{"path":"/","usage":"1/2"}]});
    assert_eq!(processes(&data, Sort::Cpu)[0]["pid"], 1);
    assert_eq!(processes(&data, Sort::Memory)[0]["pid"], 2);
    assert_eq!(processes(&data, Sort::Command)[0]["pid"], 2);
    assert_eq!(disks(&data), vec![("/", "1/2".to_owned())]);
}

#[gpui_kit::test]
fn sidebar_collapses_and_monitor_overlay_tracks_connection_state(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            let snapshot = fixture();
            ws.store.profiles = list(&snapshot, "profiles").to_vec();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
        });
        w.render_frame(cx);
        assert!(w.try_find("network-panel").is_some());
        assert!(w.try_find("disk-header").is_some());
        w.click("toggle-monitoring", cx);
        w.render_frame(cx);
        assert!(w.active_dialog(cx).is_some());
        w.close_all_dialogs(cx);
        w.render_frame(cx);
        assert_eq!(w.find(("process-sort", 1usize)).selected(), Some(true));
        w.click(("process-sort", 0usize), cx);
        assert_eq!(w.find(("process-sort", 0usize)).selected(), Some(true));
        assert_eq!(w.find(("process-sort", 1usize)).selected(), Some(false));
        w.click("toggle-system-sidebar", cx);
        w.render_frame(cx);
        assert!(w.try_find("system-info").is_none());
        assert!(workspace.read(cx).sessions.sidebar_collapsed);
        assert!(
            w.find(("compact-meter", 2usize))
                .label()
                .unwrap()
                .ends_with("38%")
        );
        assert_eq!(w.find("terminal-area").bounds().left(), px(44.));
        assert_eq!(
            w.find("toggle-system-sidebar").bounds().center().x,
            px(21.5)
        );
        w.click("toggle-system-sidebar", cx);
        workspace.update(cx, |ws, cx| {
            let event = json!({
                "tabId":"terminal-demo",
                "monitoring":{"generation":1,"revision":2,"phase":"paused"}
            });
            ws.apply_session_metrics(event, cx);
        });
        w.render_frame(cx);
        assert!(w.try_find("retry-monitoring").is_some());
        assert!(w.try_find("network-panel").is_some());
        assert!(w.try_find("monitor-spinner").is_none());
        let sort = w.find(("process-sort", 0usize)).selected();
        w.click(("process-sort", 1usize), cx);
        w.render_frame(cx);
        assert_eq!(w.find(("process-sort", 0usize)).selected(), sort);
        for phase in ["starting", "recovering", "healthy"] {
            workspace.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["monitoring"]["phase"] =
                    json!(phase);
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.try_find("monitor-spinner").is_some(), phase != "healthy");
            assert_eq!(w.try_find("monitor-status").is_some(), phase != "healthy");
            assert!(w.try_find("network-panel").is_some());
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn monitor_tabs_follow_their_session_and_do_not_disconnect_it(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            let snapshot = monitor_fixture();
            ws.store.profiles = list(&snapshot, "profiles").to_vec();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
        });
        w.render_frame(cx);
        w.click("system-info", cx);
        w.render_frame(cx);
        assert!(w.active_dialog(cx).is_none());
        assert_eq!(workspace.read(cx).sessions.selected(), 2);
        assert!(w.try_find(("system-cpu", 0usize)).is_some());
        w.click(("process-row", 0usize), cx);
        w.render_frame(cx);
        assert_eq!(workspace.read(cx).sessions.selected(), 3);
        assert_eq!(w.find(("processes-row", 0usize)).selected(), Some(true));
        assert!(w.try_find(("processes-row", 1usize)).is_some());
        w.click(("processes", 3usize), cx);
        w.render_frame(cx);
        assert_eq!(w.find(("processes-row", 5usize)).selected(), Some(true));
        w.click("network-rates", cx);
        w.render_frame(cx);
        assert_eq!(workspace.read(cx).sessions.selected(), 4);
        assert!(w.try_find(("network-sockets", 0usize)).is_some());
        w.click("system-info", cx);
        w.render_frame(cx);
        assert_eq!(workspace.read(cx).sessions.order.len(), 5);
        assert_eq!(workspace.read(cx).sessions.selected(), 2);
        workspace.update(cx, |ws, cx| ws.close_tab(2, w, cx));
        w.render_frame(cx);
        // Closing a monitor selects its right neighbor until only the terminal remains.
        assert_eq!(workspace.read(cx).sessions.selected(), 2);
        assert!(w.try_find(("processes-row", 0usize)).is_some());
        workspace.update(cx, |ws, cx| ws.close_tab(2, w, cx));
        w.render_frame(cx);
        assert!(w.try_find(("network-sockets", 0usize)).is_some());
        workspace.update(cx, |ws, cx| ws.close_tab(2, w, cx));
        w.render_frame(cx);
        assert!(w.try_find("terminal-area").is_some());
        assert_eq!(workspace.read(cx).sessions.selected(), 1);
        workspace.update(cx, |ws, cx| {
            ws.sessions.apply(
                json!({"workspaceRevision": 9999,"sessions":{},"tabs":[]}),
                cx,
            );
            assert_eq!(ws.sessions.order.len(), 1);
            assert!(ws.sessions.active.is_none());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}
