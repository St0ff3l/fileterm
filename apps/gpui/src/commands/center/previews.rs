use gpui_kit::{HeadlessAppContext, px, size, test::TestWindowExt};
use serde_json::json;
use std::time::Duration;

#[test]
#[ignore = "renders the command draft form with Metal"]
fn mac_command_draft_form_preview() {
    crate::visual::region_previews::render_regions(Some(
        |app: &mut HeadlessAppContext, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.update_window(main, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.open_command_form(
                        Some(json!({"command":"printf 'a&b=中'", "appendCarriageReturn":false})),
                        w,
                        cx,
                    );
                });
            })
            .unwrap();
            app.run_until_parked();
            let child = app.update(|cx| view.read(cx).forms[0].handle.unwrap());
            app.simulate_window_scale_factor_change(child, 1.25);
            app.advance_clock(Duration::from_millis(400));
            app.update_window(child, |_, w, cx| {
                w.resize(size(px(860.), px(680.)));
                w.render_frame(cx);
                assert_eq!(w.find("command-cr").checked(), Some(false));
                crate::visual::region_previews::capture(dir, "command-draft-no-cr", w, cx);
            })
            .unwrap();
        },
    ));
}
