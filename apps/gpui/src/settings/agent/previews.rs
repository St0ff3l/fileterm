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
    let profiles = view.update(cx, |ws, cx| {
        ws.settings.select("agent");
        ws.settings.pending.remove("agent");
        let setup: Value =
            serde_json::from_str(include_str!("../../visual/agent_regions.json")).unwrap();
        ws.settings.draft = json!({"loaded":true,"setup":setup});
        cx.notify();
        std::mem::take(&mut ws.store.profiles)
    });
    w.render_frame(cx);
    w.render_frame(cx);
    shot("settings-agent", w, cx);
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
    view.update(cx, |ws, _| ws.store.profiles = profiles);
    cx.set_reduce_motion(reduced);
}
