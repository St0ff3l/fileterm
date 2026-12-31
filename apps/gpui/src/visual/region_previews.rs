use crate::Workspace;
use gpui_kit::{AppContext, px, size, test::TestWindowExt};

#[test]
#[ignore = "renders the region gallery with Metal"]
fn mac_region_previews() {
    use gpui_kit::HeadlessAppContext;
    use std::sync::Arc;
    for variant in ["dark", "light", "dark-classic", "light-classic"] {
        let mut app = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(gpui_kit::assets::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        let (mut store, root) = crate::visual::fixture();
        store.preferences["followSystemTheme"] = false.into();
        store.preferences["theme"] = if variant.starts_with("dark") {
            "fileterm-dark"
        } else {
            "fileterm-light"
        }
        .into();
        store.preferences["pillButtons"] = (!variant.ends_with("classic")).into();
        app.update(|cx| {
            crate::initialize(cx, &store);
        });
        let mut view = None;
        let main = app
            .open_window(size(px(1280.), px(820.)), |w, cx| {
                let ws = cx.new(|cx| Workspace::new(store, w, cx));
                view = Some(ws.clone());
                cx.new(|cx| gpui_kit::base::Root::new(ws, w, cx))
            })
            .unwrap();
        let view = view.unwrap();
        app.update_window(main.into(), |_, w, cx| {
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "settings")
                .and_then(|f| f.handle)
                .unwrap()
        });
        app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
            .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/dialog-previews")
            .join(variant);
        std::fs::create_dir_all(&dir).unwrap();
        app.update_window(child, |_, w, cx| {
            crate::settings::agent::previews::capture(&view, w, cx, |name, w, cx| {
                w.render_frame(cx);
                let img = w.render_to_image().unwrap();
                assert_eq!(img.dimensions(), (1300, 850));
                img.save(dir.join(format!("{name}.png"))).unwrap();
            })
        })
        .unwrap();
        app.update_window(main.into(), |_, w, cx| {
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let editor = app.update(|cx| view.read(cx).editor_window.unwrap());
        app.update_window(editor, |_, w, _| {
            w.resize(crate::editor_window::EDITOR_SIZE)
        })
        .unwrap();
        app.simulate_window_scale_factor_change(editor, 1.25);
        app.run_until_parked();
        app.update_window(editor, |_, w, cx| {
            crate::editor::feedback::capture(&view, w, cx, |name, w, cx| {
                w.render_frame(cx);
                let img = w.render_to_image().unwrap();
                assert_eq!(img.dimensions(), (1075, 850));
                img.save(dir.join(format!("{name}.png"))).unwrap();
            })
        })
        .unwrap();
        drop(app);
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }
}
