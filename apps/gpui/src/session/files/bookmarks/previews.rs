use super::Remote;
use gpui_kit::{
    App, HeadlessAppContext, Window, component::WindowExt, px, size, test::TestWindowExt,
};
use serde_json::json;
use std::{path::Path, time::Duration};

fn capture_dialog(w: &mut Window, cx: &mut App, dir: &Path, name: &str) {
    w.render_frame(cx);
    let bounds = w.find_all("surface").last().unwrap().bounds();
    let image = w.render_to_image().unwrap();
    let scaled = |value| (f32::from(value) * w.scale_factor()).round() as u32;
    let (x, y) = (scaled(bounds.left()), scaled(bounds.top()));
    image::imageops::crop_imm(
        &image,
        x,
        y,
        scaled(bounds.right()) - x,
        scaled(bounds.bottom()) - y,
    )
    .to_image()
    .save(dir.join(format!("{name}.png")))
    .unwrap();
}

#[test]
#[ignore = "renders bookmark removal states with Metal"]
fn mac_bookmark_removal_previews() {
    crate::visual::region_previews::render_regions(Some(
        |app: &mut HeadlessAppContext, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            let panel = app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            w.resize(size(px(1280.), px(820.)));
            let panel = super::super::tests::fixture_panel(view, w, cx);
            panel.update(cx, |p, cx| {
                p.bookmark_hold = true;
                p.remote.bookmarks = vec![json!({"id":"config","scope":p.scope(Remote),"name":"config","path":"/srv/config","type":"folder"})];
                p.show_bookmarks(Remote, w, cx);
            });
            panel
        }).unwrap();
            app.advance_clock(Duration::from_millis(400));
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                w.click(("bookmark-action", 2usize), cx);
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(400));
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                w.click("ok", cx);
                assert!(panel.read(cx).bookmark_busy);
                capture_dialog(w, cx, dir, "bookmarks-remove-busy");
                panel.update(cx, |p, cx| {
                    p.finish_bookmark(
                        p.bookmark_request,
                        Remote,
                        "",
                        Err("Error: 模拟写入失败".into()),
                        cx,
                    );
                });
                capture_dialog(w, cx, dir, "bookmarks-remove-failed");
                w.close_all_dialogs(cx);
            })
            .unwrap();
        },
    ));
}
