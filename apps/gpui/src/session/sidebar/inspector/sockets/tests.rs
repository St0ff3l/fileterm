use super::{Network, Workspace, related, traffic};
use crate::session::MonitorPage;
use gpui_kit::{component::WindowExt, px, size, test::TestWindowExt};
use serde_json::{Value, json};

fn rows() -> Value {
    json!({"sockets":[
        {"protocol":"tcp","listening":true,"localPort":80,"pid":1,"localAddress":"0.0.0.0","process":"fixture"},
        {"protocol":"tcp","listening":false,"localPort":80,"remotePort":5021,"remoteAddress":"192.0.2.9","localAddress":"192.0.2.1","txBytes":10,"rxBytes":null},
        {"protocol":"tcp","listening":false,"localPort":80,"remotePort":5022,"remoteAddress":"2001:db8::1","localAddress":"::1","txBytes":12,"rxBytes":6},
        {"protocol":"udp","listening":false,"localPort":80,"localAddress":"::1","txBytes":90}
    ],"source":"netstat","truncated":true})
}

fn network(ws: &Workspace) -> &Network {
    &ws.sessions.inspector.as_ref().unwrap().network
}

#[test]
fn wildcard_address_families_and_partial_traffic_are_distinct() {
    let data = rows();
    let sockets = data["sockets"].as_array().unwrap();
    let mut listener = sockets[0].clone();
    let v4 = related(&listener, sockets);
    assert_eq!(v4, vec![&sockets[1]]);
    assert_eq!(traffic(&v4, "rxBytes"), None);
    listener["localAddress"] = "::".into();
    assert_eq!(related(&listener, sockets), vec![&sockets[2]]);
    listener["localAddress"] = "*".into();
    let peers = related(&listener, sockets);
    assert_eq!(traffic(&peers, "txBytes"), Some(22.));
    assert_eq!(traffic(&peers, "rxBytes"), None);
}

#[gpui_kit::test]
fn one_collector_per_scope_manual_retry_and_stale_results(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.apply(crate::session::monitor_fixture(), cx);
            ws.sessions.active = Some("terminal-demo".into());
            ws.network_details(w, cx);
            let scope = ws.socket_scope().unwrap();
            assert!(network(ws).busy);
            ws.refresh_sockets(cx);
            assert_eq!(network(ws).sequence, 1);
            assert!(ws.finish_sockets(&scope, 1, Ok(rows()), cx));
            ws.start_sockets(false, cx);
            assert!(!network(ws).busy && network(ws).pending);
            ws.refresh_sockets(cx);
            assert_eq!(network(ws).sequence, 2);
            assert!(!ws.finish_sockets(&scope, 2, Err("SS_REQUIRED".into()), cx));
            assert!(network(ws).error.is_some());
            assert_eq!(network(ws).snapshot, rows());
            ws.start_sockets(false, cx);
            assert!(!network(ws).pending);
        });
        w.render_frame(cx);
        assert!(w.try_find(("network-peers-row", 0usize)).is_some());
        w.click(("network-peers-row", 0usize), cx);
        w.render_frame(cx);
        assert!(w.try_find(("network-peers-row", 0usize)).is_some());
        w.click("network-peers-body", cx);
        w.render_frame(cx);
        assert!(w.try_find(("network-peers-row", 0usize)).is_none());
        w.click(("network-sockets-select", 0usize), cx);
        w.render_frame(cx);
        assert!(w.try_find(("network-peers-row", 0usize)).is_some());
        w.click("socket-access", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.click("cancel", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        w.click("socket-refresh", cx);
        view.update(cx, |ws, cx| {
            let scope = ws.socket_scope().unwrap();
            assert_eq!(network(ws).sequence, 3);
            assert!(!ws.finish_sockets(&scope, 1, Ok(rows()), cx));
            assert!(network(ws).busy);
            ws.sessions.snapshot["sessions"]["terminal-demo"]["fileAccessMode"] = "root".into();
            assert!(!ws.finish_sockets(&scope, 3, Ok(rows()), cx));
            assert!(network(ws).snapshot.is_null());
            let root_scope = ws.socket_scope().unwrap();
            assert!(ws.finish_sockets(&root_scope, 4, Ok(json!({"sockets":[]})), cx));
            ws.start_sockets(false, cx);
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                "replaced".into();
            assert!(!ws.finish_sockets(&root_scope, 5, Ok(rows()), cx));
            assert!(network(ws).snapshot.is_null());
            let latest = ws.socket_scope().unwrap();
            ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = false.into();
            assert!(!ws.finish_sockets(&latest, 6, Ok(rows()), cx));
            assert!(!network(ws).pending && !network(ws).busy);
        });
        w.render_frame(cx);
        assert!(w.try_find(("network-peers-row", 0usize)).is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn process_column_keyboard_size_is_restored_on_reopen(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.apply(crate::session::monitor_fixture(), cx);
            ws.sessions.active = Some("terminal-demo".into());
            ws.show_monitor(MonitorPage::Processes, None, w, cx);
        });
        w.render_frame(cx);
        let handle = ("processes-resize", 0usize);
        let first = ("processes", 0usize);
        let before = w.find(first).bounds().size.width;
        w.click(handle, cx);
        w.press("shift-right", cx);
        w.press("left", cx);
        w.render_frame(cx);
        assert_eq!(w.find(first).bounds().size.width, before + px(10.));
        view.update(cx, |ws, cx| {
            assert_eq!(ws.sessions.inspector.as_ref().unwrap().sort[0], (3, true));
            ws.system_details(w, cx);
            ws.show_monitor(MonitorPage::Processes, None, w, cx);
        });
        w.render_frame(cx);
        assert_eq!(w.find(first).bounds().size.width, before + px(10.));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
impl Workspace {
    pub(crate) fn preview_sockets(&mut self, state: &str, cx: &mut gpui_kit::Context<Self>) {
        if matches!(state, "loading" | "disconnected") {
            return;
        }
        let scope = self.socket_scope().unwrap();
        let result = match state {
            "denied" => Err("SS_REQUIRED".into()),
            "unsupported" => Err("PLATFORM_UNSUPPORTED".into()),
            "failure" => Err("NETWORK_SESSION_UNAVAILABLE".into()),
            _ => {
                let mut sockets: Vec<Value> =
                    serde_json::from_str(include_str!("../../../../visual/socket_rows.json"))
                        .unwrap();
                let legacy = state == "netstat";
                for row in &mut sockets {
                    if legacy {
                        row["rxBytes"] = Value::Null;
                        row["txBytes"] = Value::Null;
                    } else {
                        row["txBytesSource"] = "acked".into();
                    }
                }
                Ok(
                    json!({"sockets":sockets,"source":if legacy{"netstat"}else{"ss"},"truncated":legacy}),
                )
            }
        };
        let success = result.is_ok();
        assert_eq!(
            self.finish_sockets(&scope, network(self).sequence, result, cx),
            success
        );
    }
}
