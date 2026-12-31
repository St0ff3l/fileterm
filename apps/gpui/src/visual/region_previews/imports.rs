use super::*;

pub(super) fn imports(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    child: gpui_kit::AnyWindowHandle,
    dir: &Path,
) {
    for state in [
        "",
        "-overwrite",
        "-create",
        "-none",
        "-invalid",
        "-busy",
        "-scroll",
        "-narrow",
    ] {
        let width = if state == "-narrow" { 600. } else { 1040. };
        let mut plan: Value = serde_json::from_str(include_str!("../import_regions.json")).unwrap();
        if state == "-invalid" {
            plan["items"].as_array_mut().unwrap().drain(..2);
        } else if state == "-scroll" {
            plan["items"] = Value::Array(
                (0..18)
                    .map(|i| {
                        let mut item = plan["items"][i % 3].clone();
                        item["id"] = i.to_string().into();
                        item["name"] = format!("Server {}", i + 1).into();
                        item
                    })
                    .collect(),
            );
        }
        if state == "-narrow" {
            app.update_window(child, |_, w, _| w.resize(size(px(width), px(680.))))
                .unwrap();
            app.simulate_window_scale_factor_change(child, 1.25);
            app.run_until_parked();
        }
        app.update_window(child, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.manager.hold_import = true;
                ws.preview_import(plan, w, cx);
            });
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(260));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            if matches!(state, "-overwrite" | "-busy" | "-create") {
                w.click("import-strategy", cx);
                w.render_frame(cx);
                w.render_frame(cx);
                w.click(
                    (
                        "dropdown-option",
                        if state == "-create" { 2usize } else { 1usize },
                    ),
                    cx,
                );
            }
            park_mouse(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(240));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            if matches!(state, "-overwrite" | "-busy" | "-none") {
                w.click(("import-detail", 0usize), cx);
                w.render_frame(cx);
                assert_eq!(
                    w.find(("connection-import-item", 0usize)).checked(),
                    Some(false)
                );
            }
            match state {
                "-none" => w.click(("import-detail", 1usize), cx),
                "-busy" => w.click("ok", cx),
                "-scroll" => scroll(w, cx, px(-1600.)),
                _ => {}
            }
            park_mouse(w, cx);
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(320));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            let card = w.find("import-card").bounds();
            let footer = w.find("import-actions").bounds();
            assert_eq!(w.viewport_size().width, px(width));
            assert!(
                card.size.width >= px(width.min(792.) - 35.) && card.size.width <= px(760.),
                "{state} {card:?}"
            );
            assert!(
                footer.bottom() <= px(665.)
                    && footer.top() >= w.find("import-list").bounds().bottom() - px(1.),
                "{state} {footer:?}"
            );
            assert_eq!(
                w.find("ok").disabled() == Some(true),
                matches!(state, "-none" | "-invalid" | "-busy"),
                "{state}"
            );
            if state == "-busy" {
                for id in ["import-close", "cancel"] {
                    assert_eq!(w.find(id).disabled(), Some(true));
                }
            }
            if state == "-scroll" {
                let last = w.find(("import-row", 17usize)).bounds();
                assert!(
                    last.bottom() <= footer.top() + px(1.),
                    "{last:?} {footer:?}"
                );
            }
            if state == "-narrow" {
                assert!(w.try_find(("import-status", 0usize)).is_none());
                assert!((card.left() - px(25.)).abs() <= px(1.), "{card:?}");
            }
            capture(dir, &format!("connection-import{state}"), w, cx);
            w.close_all_dialogs(cx);
            view.update(cx, |ws, cx| {
                ws.manager.hold_import = false;
                cx.notify();
            });
        })
        .unwrap();
        app.run_until_parked();
    }
}
