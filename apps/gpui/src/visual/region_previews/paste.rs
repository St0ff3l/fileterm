use super::*;
use gpui_kit::{ClipboardItem, EntityInputHandler};

pub(super) fn capture_paste(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    app.simulate_window_scale_factor_change(main, 1.25);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.resize(size(px(1280.), px(780.)));
        view.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
            let id = "terminal-demo";
            snapshot["sessions"][id]["deviceMode"] = "network-device".into();
            snapshot["sessions"][id]["aiSessionRevision"] = "region-preview".into();
            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some(id.into());
            ws.sessions.focus.focus(w, cx);
            cx.notify();
        });
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(400));
    app.update_window(main, |_, w, cx| {
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.paste(ClipboardItem::new_string("first\nsecond".into()), w, cx);
        });
    })
    .unwrap();
    for state in ["prompt", "error", "timed"] {
        app.advance_clock(Duration::from_millis(350));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            if state != "prompt" {
                w.click(if state == "error" { "ok" } else { "paste-wait" }, cx);
            }
            park_mouse(w, cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(view.read(cx).sessions.line_paste.is_none());
            let img = w.render_to_image().unwrap();
            assert_eq!(img.dimensions(), (1600, 975));
            image::imageops::crop_imm(&img, 0, 45, 1600, 900)
                .to_image()
                .save(dir.join(format!("workspace-paste-{state}.png")))
                .unwrap();
        })
        .unwrap();
    }
}
