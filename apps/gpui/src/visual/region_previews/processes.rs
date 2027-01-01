use super::*;

struct MonitorRegion(Entity<Workspace>);

impl Render for MonitorRegion {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.update(cx, |ws, cx| {
            div()
                .size_full()
                .font(crate::ui::ui_font(&ws.store.preferences))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(20.))
                .text_color(ws.palette.text)
                .bg(ws.palette.bg)
                .child(ws.preview_monitor(w, cx))
        })
    }
}

pub(super) fn capture_processes(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    dir: &Path,
) {
    // Render the inspector alone. The full workspace enforces the main window minimum.
    let main = app.update(|cx| view.read(cx).main_window);
    app.update_window(main, |_, w, cx| {
        w.close_all_dialogs(cx);
        w.remove_window();
    })
    .unwrap();
    app.run_until_parked();
    let rows: Value = serde_json::from_str(include_str!("../process_rows.json")).unwrap();
    let process_states = [
        "list",
        "selected",
        "filter",
        "empty",
        "delayed",
        "starting",
        "stopped",
        "disconnected",
        "unsupported",
        "narrow",
    ];
    let socket_states = [
        "listeners",
        "masked",
        "netstat",
        "denied",
        "unsupported",
        "failure",
        "loading",
        "disconnected",
        "narrow",
    ];
    for (network, state) in process_states
        .into_iter()
        .map(|state| (false, state))
        .chain(socket_states.into_iter().map(|state| (true, state)))
    {
        let width = if state == "narrow" { 560. } else { 1120. };
        let selected = matches!(state, "selected" | "narrow");
        let build = |w: &mut Window, cx: &mut App| {
            view.update(cx, |ws, cx| {
                let id = "terminal-demo";
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
                let session = &mut snapshot["sessions"][id];
                session["connected"] = (state != "disconnected").into();
                session["capabilities"]["resourceMonitoring"] =
                    (network || state != "unsupported").into();
                let phase = if matches!(state, "starting" | "stopped" | "delayed") {
                    state
                } else {
                    "healthy"
                };
                session["monitoring"] = serde_json::json!({"phase":phase});
                session["systemMetrics"]["topProcesses"] = rows.clone();
                ws.sessions.snapshot = snapshot;
                ws.sessions.order = vec![crate::tabs::Tab::Session(id.into())];
                ws.sessions.active = Some(id.into());
                ws.sessions.inspector = None;
                ws.store.preferences["maskConnectionAddresses"] =
                    (network && state == "masked").into();
                if network {
                    ws.show_monitor(crate::session::MonitorPage::Network, None, w, cx);
                    ws.preview_sockets(state, cx);
                    return;
                }
                ws.show_monitor(
                    crate::session::MonitorPage::Processes,
                    selected.then_some(218),
                    w,
                    cx,
                );
                if matches!(state, "filter" | "empty") {
                    let query = if state == "filter" {
                        "deploy"
                    } else {
                        "missing"
                    };
                    let search = &ws.sessions.inspector.as_ref().unwrap().search;
                    search.update(cx, |s, cx| s.set_value(query, w, cx));
                }
            });
            let scene = cx.new(|_| MonitorRegion(view.clone()));
            cx.new(|cx| gpui_kit::base::Root::new(scene, w, cx))
        };
        let region = app.open_window(size(px(width), px(720.)), build).unwrap();
        app.simulate_window_scale_factor_change(region.into(), 1.25);
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            park_mouse(w, cx);
            w.render_frame(cx);
            if network {
                let loaded = matches!(state, "listeners" | "masked" | "netstat" | "narrow");
                assert_eq!(
                    w.try_find(("network-sockets-row", 0usize)).is_some(),
                    loaded,
                    "{state}"
                );
                assert_eq!(
                    w.try_find(("network-peers-row", 1usize)).is_some(),
                    loaded,
                    "{state}"
                );
                capture(dir, &format!("sockets-{state}"), w, cx);
                w.remove_window();
                return;
            }
            let count = match state {
                "list" | "selected" | "narrow" => 4,
                "filter" => 2,
                _ => 0,
            };
            for i in 0..4usize {
                assert_eq!(
                    w.try_find(("processes-row", i)).is_some(),
                    i < count,
                    "{state}"
                );
            }
            capture(dir, &format!("process-{state}"), w, cx);
            w.remove_window();
        })
        .unwrap();
    }
}
