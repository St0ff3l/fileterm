use super::{masked, model::*, snap_heights};
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../fixture.json")).unwrap()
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
fn sidebar_collapses_and_stale_controls_are_removed(cx: &mut gpui_kit::TestAppContext) {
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
        for button in ["system-info", "toggle-monitoring"] {
            w.click(button, cx);
            w.render_frame(cx);
            assert!(w.active_dialog(cx).is_some());
            w.close_all_dialogs(cx);
            w.render_frame(cx);
        }
        assert_eq!(w.find(("process-sort", 1usize)).selected(), Some(true));
        w.click(("process-sort", 0usize), cx);
        assert_eq!(w.find(("process-sort", 0usize)).selected(), Some(true));
        assert_eq!(w.find(("process-sort", 1usize)).selected(), Some(false));
        w.click("toggle-system-sidebar", cx);
        w.render_frame(cx);
        assert!(w.try_find("system-info").is_none());
        assert!(workspace.read(cx).sessions.sidebar_collapsed);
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
        assert!(w.try_find("network-panel").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}
