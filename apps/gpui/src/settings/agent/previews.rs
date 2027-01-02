//! Match the synthetic settings window in the renderer preview gallery.
use super::{Value, Workspace, json};
use gpui_kit::InputEvent;
use gpui_kit::{App, Entity, Window, point, px};
use gpui_kit::{ScrollDelta, ScrollEvent, test::TestWindowExt};

pub(crate) fn capture(
    view: &Entity<Workspace>,
    w: &mut Window,
    cx: &mut App,
    mut shot: impl FnMut(&str, &mut Window, &mut App),
) {
    let reduced = cx.reduce_motion();
    cx.set_reduce_motion(true);
    let preferences = view.update(cx, |ws, cx| {
        ws.settings.select("agent");
        ws.settings.pending.remove("agent");
        let setup: Value =
            serde_json::from_str(include_str!("../../visual/agent_regions.json")).unwrap();
        ws.settings.draft = json!({"loaded":true,"setup":setup,"profiles":[]});
        cx.notify();
        ws.store.preferences["mcpAgent"].clone()
    });
    w.render_frame(cx);
    w.render_frame(cx);
    shot("settings-agent", w, cx);
    // Render synthetic states without saving permissions or using the OS clipboard.
    view.update(cx, |ws, cx| {
        ws.store.preferences["mcpAgent"]["operationPolicy"] = "full-access".into();
        cx.notify();
    });
    shot("settings-agent-full", w, cx);
    view.update(cx, |ws, cx| {
        ws.store.preferences["mcpAgent"] = preferences.clone();
        cx.notify();
    });
    w.render_frame(cx);
    let scroll = |w: &mut Window, cx: &mut App, dy| {
        w.dispatch_event(
            ScrollEvent {
                position: point(px(800.), px(400.)),
                delta: ScrollDelta::Pixels(point(px(0.), dy)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
    };
    let y = w.find(("agent-scope", 0usize)).bounds().top();
    scroll(w, cx, px(130.) - y);
    shot("settings-agent-scope", w, cx);
    view.update(cx, |ws, cx| {
        ws.settings.draft["profiles"] = json!([
            {"id":"agent-ssh","name":"Demo SSH","type":"ssh","host":"demo.example","port":22,"hasSavedPassword":true},
            {"id":"agent-ftp","name":"Archive FTP","type":"ftp","host":"archive.example","port":2121,"hasSavedPassword":false}
        ]);
        ws.store.preferences["mcpAgent"]["allowedProfileIds"] = json!(["agent-ssh"]);
        cx.notify();
    });
    w.render_frame(cx);
    shot("settings-agent-profiles", w, cx);
    view.update(cx, |ws, cx| {
        ws.store.preferences["mcpAgent"] = preferences;
        ws.settings.draft["profiles"] = json!([]);
        cx.notify();
    });
    w.render_frame(cx);
    let y = w.find("agent-mcp-tab").bounds().top();
    scroll(w, cx, px(72.) - y);
    shot("settings-agent-mcp", w, cx);
    scroll(w, cx, px(-1600.));
    shot("settings-agent-config", w, cx);
    view.update(cx, |ws, cx| {
        ws.settings.draft["cli"] = true.into();
        cx.notify();
    });
    w.render_frame(cx);
    scroll(w, cx, px(-1600.));
    shot("settings-agent-cli", w, cx);
    view.update(cx, |ws, cx| {
        ws.settings.draft["message"] = "常驻 CLI JSONL 命令已复制".into();
        cx.notify();
    });
    w.render_frame(cx);
    scroll(w, cx, px(-1600.));
    shot("settings-agent-copied", w, cx);
    view.update(cx, |ws, _| ws.settings.draft["message"] = Value::Null);
    cx.set_reduce_motion(reduced);
}
