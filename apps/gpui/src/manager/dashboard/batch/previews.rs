use gpui_kit::{HeadlessAppContext, px, size, test::TestWindowExt};
use serde_json::Value;
use std::time::Duration;

#[test]
#[ignore = "renders server batch filter selection with Metal"]
fn mac_server_batch_filter_preview() {
    crate::visual::region_previews::render_regions(Some(
        |app: &mut HeadlessAppContext, view, dir| {
            let data: Value =
                serde_json::from_str(include_str!("../../../visual/server_batch_filter.json"))
                    .unwrap();
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            app.update_window(main, |_, w, cx| {
                cx.set_reduce_motion(true);
                w.resize(size(px(1280.), px(800.)));
                view.update(cx, |ws, cx| {
                    ws.store.preferences["workspaceMode"] = "server-management".into();
                    ws.store.preferences["compactTabBar"] = true.into();
                    ws.store.profiles = data["profiles"].as_array().unwrap().clone();
                    ws.store.folders.clear();
                    ws.sessions.tabs = data["tabs"].as_array().unwrap().clone();
                    ws.sessions.snapshot["sessions"] = data["sessions"].clone();
                    ws.navigate(crate::Page::Overview, cx);
                });
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(400));
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                w.click("dashboard-check-a", cx);
                w.click("dashboard-tag-card-b-0", cx);
                w.render_frame(cx);
                w.click("dashboard-tag-card-b-0", cx);
                w.render_frame(cx);
                assert_eq!(w.find("dashboard-check-a").checked(), Some(true));
                w.click("dashboard-list", cx);
                w.render_frame(cx);
                w.click(("dashboard-sort", 0usize), cx);
                w.click(("dashboard-sort", 0usize), cx);
                w.render_frame(cx);
                assert!(
                    w.find("dashboard-b").bounds().top() < w.find("dashboard-a").bounds().top()
                );
                let image = w.render_to_image().unwrap();
                let top = (44. * w.scale_factor()).round() as u32;
                image::imageops::crop_imm(&image, 0, top, image.width(), image.height() - top)
                    .to_image()
                    .save(dir.join("server-batch-filter-selected.png"))
                    .unwrap();
            })
            .unwrap();
        },
    ));
}
