use super::*;
use gpui_kit::{AnyWindowHandle, AsyncApp, Entity};
use serde_json::Value;

pub(super) fn fixture_data() -> Value {
    serde_json::from_str(include_str!("../server_regions.json")).unwrap()
}
pub(super) async fn record(
    window: AnyWindowHandle,
    view: &Entity<Workspace>,
    cx: &mut AsyncApp,
    shot: &mut impl FnMut(&str, &mut Window, &mut App),
) {
    let data = fixture_data();
    let settle = Duration::from_millis(380);
    window.update(cx,|_,w,cx|{
        w.resize(size(px(1280.),px(820.)));
        view.update(cx,|ws,cx|{
            let preferences=json!({"workspaceMode":"server-management","compactTabBar":true,"autoCheckUpdates":true,"updateChannel":"beta","localTerminalShells":{"win32":"pwsh.exe"}});
            ws.set_preference(preferences,w,cx);
            ws.sessions.clear_copilot();
            ws.store.profiles=data["profiles"].as_array().unwrap().clone();
            ws.store.folders.clear();
            ws.sessions.insights.config=data["config"].clone();
            ws.sessions.insights.history=data["history"].clone();
            ws.navigate(Page::Overview,cx);
        });
    }).unwrap();
    cx.background_executor().timer(settle).await;
    for name in [
        "server-overview",
        "server-list",
        "server-topology",
        "server-topology-node-remove",
        "server-topology-link-remove",
        "server-scrollback",
        "server-shell",
        "server-security",
        "server-updates",
        "server-update-available",
    ] {
        window
            .update(cx, |_, w, cx| match name {
                "server-list" => w.click("dashboard-list", cx),
                "server-topology-node-remove" => {
                    view.update(cx, |ws, cx| ws.confirm_topology_removal(false, w, cx))
                }
                "server-topology-link-remove" => view.update(cx, |ws, cx| {
                    ws.topology.select_link(0, w, cx);
                    ws.confirm_topology_removal(true, w, cx);
                }),
                "server-topology" => view.update(cx, |ws, cx| {
                    ws.preview_board(&data["board"], cx);
                    ws.navigate(Page::Topology, cx);
                    ws.select_topology_node("host0".into(), w, cx);
                }),
                "server-scrollback" | "server-security" => view.update(cx, |ws, cx| {
                    ws.navigate(Page::Settings, cx);
                    ws.settings.preview_tab(
                        if name == "server-security" {
                            "security"
                        } else {
                            "terminal"
                        },
                        &data,
                    );
                    cx.notify();
                }),
                "server-updates" | "server-update-available" => view.update(cx, |ws, cx| {
                    ws.settings.preview_tab("updates", &data);
                    assert!(ws.update_status_changed(data["updates"][name].clone(), cx));
                }),
                _ => {}
            })
            .unwrap();
        cx.background_executor().timer(settle).await;
        if matches!(
            name,
            "server-scrollback" | "server-shell" | "server-security"
        ) {
            window
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let delta = if name == "server-scrollback" {
                        w.find("history-limit").bounds().top() - px(210.)
                    } else {
                        px(4000.)
                    };
                    w.dispatch_event(
                        gpui_kit::ScrollEvent {
                            position: gpui_kit::point(px(720.), px(460.)),
                            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), -delta)),
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                    w.dispatch_event(
                        gpui_kit::MouseMoveEvent {
                            position: gpui_kit::point(px(1.), px(1.)),
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                })
                .unwrap();
            cx.background_executor().timer(settle).await;
        }
        window
            .update(cx, |_, w, cx| {
                shot(name, w, cx);
                if name.ends_with("-remove") {
                    w.press("escape", cx);
                }
            })
            .unwrap();
    }
}
