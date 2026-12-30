use super::*;
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};

// Use a private 24-bit Xvfb display. Only read pixels from the fixture window.
pub(super) fn capture(w: &Window, name: &str) {
    let id = crate::window_icon::xid(w).expect("X11 window");
    let (conn, _) = x11rb::connect(None).unwrap();
    let geo = conn.get_geometry(id).unwrap().reply().unwrap();
    let mut pixels = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            id,
            0,
            0,
            geo.width,
            geo.height,
            u32::MAX,
        )
        .unwrap()
        .reply()
        .unwrap()
        .data;
    assert_eq!(
        pixels.len(),
        usize::from(geo.width) * usize::from(geo.height) * 4
    );
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let frame = image::RgbaImage::from_raw(geo.width.into(), geo.height.into(), pixels).unwrap();
    if name == "settings" {
        // The selected navigation label has neutral foreground and background.
        let row = w.find("settings-interface").bounds();
        let at = |x| (f32::from(x) * w.scale_factor()).round() as u32;
        let mut edges = 0;
        for y in at(row.top())..at(row.bottom()) {
            for x in at(row.left() + px(35.))..at(row.right()) {
                let [r, g, b, _] = frame.get_pixel(x, y).0;
                if (60..210).contains(&g) {
                    assert!(r.abs_diff(b) <= 10, "RGB fringe at {x},{y}: {r},{g},{b}");
                    edges += 1;
                }
            }
        }
        assert!(edges > 100, "missing antialiased navigation label");
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/frames/linux");
    std::fs::create_dir_all(&dir).unwrap();
    if matches!(name, "rdp" | "vnc") {
        assert!(
            frame
                .pixels()
                .filter(|px| px[0].abs_diff(25) <= 1
                    && px[1].abs_diff(49) <= 1
                    && px[2].abs_diff(75) <= 1)
                .count()
                > 10000
        );
    }
    frame.save(dir.join(format!("{name}.png"))).unwrap();
    assert!(
        frame.pixels().filter(|px| px[0] > 175).count() > 500,
        "missing text on {name}"
    );
    assert!(
        frame.pixels().filter(|px| px[0] < 60).count() > 100000,
        "missing dark surface on {name}"
    );
}

#[test]
#[ignore = "run under xvfb-run with FILETERM_TEST_XVFB=1 and WAYLAND_DISPLAY unset"]
fn linux_native_frames() {
    assert_eq!(std::env::var("FILETERM_TEST_XVFB").as_deref(), Ok("1"));
    let (store, root) = fixture();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            let opts = crate::initialize(cx, &store);
            let opening = gpui_kit::open_window(opts, cx, move |w, cx| {
                cx.new(|cx| Workspace::new(store, w, cx))
            });
            cx.spawn(async move |cx| {
                let (window, view) = opening.await.unwrap();
                for (page, name) in [
                    (Page::Overview, "overview"),
                    (Page::Connections, "connections"),
                    (Page::Proxies, "proxies"),
                    (Page::Commands, "commands"),
                    (Page::Keys, "keys"),
                    (Page::Background, "background"),
                    (Page::Records, "records"),
                    (Page::Transfers, "transfers"),
                    (Page::Settings, "settings"),
                ] {
                    view.update(cx, |ws, cx| ws.navigate(page, cx));
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(900))
                        .await;
                    window
                        .update(cx, |_, w, cx| {
                            assert_eq!(view.read(cx).page, page);
                            capture(w, name);
                            if page == Page::Transfers {
                                w.click(("close", 1usize), cx);
                            }
                        })
                        .unwrap();
                }
                for id in [
                    "settings-workspace",
                    "settings-terminal",
                    "settings-shortcuts",
                    "settings-ai",
                    "settings-agent",
                    "settings-connections",
                    "settings-security",
                    "settings-sync",
                    "settings-updates",
                    "settings-logs",
                    "settings-language",
                    "settings-about",
                ] {
                    window
                        .update(cx, |_, w, cx| {
                            w.click(id, cx);
                            w.render_frame(cx);
                            if id == "settings-ai" {
                                view.update(cx, |ws, cx| ws.load_empty_provider_fixture(cx));
                            } else if id == "settings-updates" {
                                view.update(cx, |ws, cx| ws.load_update_fixture(cx));
                            }
                        })
                        .unwrap();
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(550))
                        .await;
                    window
                        .update(cx, |_, w, _| {
                            assert_eq!(w.find(id).selected(), Some(true));
                            if id == "settings-ai" {
                                assert!(w.find("model-candidate").bounds().size.width > px(0.));
                            }
                            capture(w, id);
                        })
                        .unwrap();
                }
                window
                    .update(cx, |_, w, cx| {
                        view.update(cx, |ws, cx| {
                            ws.navigate(Page::Connections, cx);
                            ws.edit_profile(None, false, w, cx);
                        });
                    })
                    .unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                let child = loop {
                    if let Some(child) = cx.update(|cx| view.read(cx).editor_window) {
                        break child;
                    }
                    assert!(
                        std::time::Instant::now() < deadline,
                        "missing editor window"
                    );
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                };
                child
                    .update(cx, |_, w, _| {
                        // Test windows start hidden. XGetImage requires a mapped drawable.
                        let (conn, _) = x11rb::connect(None).unwrap();
                        conn.map_window(crate::window_icon::xid(w).unwrap())
                            .unwrap()
                            .check()
                            .unwrap();
                        w.refresh();
                    })
                    .unwrap();
                for (section, name) in std::iter::once(("general", "editor")).chain(EDITOR_SECTIONS)
                {
                    let id = format!("editor-section-{section}");
                    if section != "general" {
                        child
                            .update(cx, |_, w, cx| w.click(id.clone(), cx))
                            .unwrap();
                    }
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(650))
                        .await;
                    child
                        .update(cx, |_, w, _| {
                            assert_eq!(w.find(id).selected(), Some(true), "{name}");
                            let save = w.find("editor-save").bounds();
                            assert!(
                                save.bottom() <= w.viewport_size().height
                                    && save.right() <= w.viewport_size().width
                            );
                            capture(w, name);
                        })
                        .unwrap();
                }
                child
                    .update(cx, |_, w, cx| w.click("editor-cancel", cx))
                    .unwrap();
                window
                    .update(cx, |_, w, cx| {
                        w.remove_window();
                        cx.quit();
                    })
                    .unwrap();
            })
            .detach();
        });
    std::fs::remove_dir_all(root).unwrap();
}
