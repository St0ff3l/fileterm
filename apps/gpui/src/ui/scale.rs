use gpui_kit::{Pixels, px};
use serde_json::Value;
use std::cell::Cell;

// All windows share one theme on GPUI's foreground thread. Device DPI remains GPUI's responsibility.
thread_local! {
    static GROWTH: Cell<f32> = const { Cell::new(0.) };
    static ZOOM: Cell<f32> = const { Cell::new(1.) };
}

pub(super) fn install(prefs: &Value) -> f32 {
    let zoom = prefs["uiZoomPercent"]
        .as_f64()
        .unwrap_or(100.)
        .clamp(80., 200.)
        / 100.;
    let font = prefs["uiFontScalePercent"]
        .as_f64()
        .unwrap_or(100.)
        .clamp(80., 150.)
        / 100.;
    ZOOM.set(zoom as f32);
    let text = (zoom * font).min(2.);
    GROWTH.set((text / zoom - 1.).max(0.) as f32);
    text as f32
}

// ui-font-scale.ts uses 16, 32, 56 and 112 for xs through lg.
pub fn layout(base: f32, extra: f32) -> f32 {
    base + (GROWTH.get() * extra * 100.).round() / 100.
}

pub fn unit(size: f32) -> Pixels {
    px(size * ZOOM.get())
}

pub fn design(size: Pixels) -> f32 {
    f32::from(size) / ZOOM.get()
}

// WebView zoom changes devicePixelRatio; the independent text scale does not.
pub(crate) fn control_dpr(display_scale: f32) -> f32 {
    display_scale * ZOOM.get()
}

#[test]
fn control_dpr_combines_window_scale_and_zoom_only() {
    use serde_json::json;
    let previous = (ZOOM.get(), GROWTH.get());
    for (display, zoom, expected) in [(1.25, 80, 1.), (1., 125, 1.25), (1.25, 120, 1.5)] {
        install(&json!({"uiZoomPercent":zoom, "uiFontScalePercent":150}));
        assert_eq!(control_dpr(display), expected);
    }
    ZOOM.set(previous.0);
    GROWTH.set(previous.1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Palette, select::select};
    use gpui_kit::{Window, div, prelude::*, size, test::TestWindowExt};
    struct Menu(usize);
    impl Render for Menu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(cx.global::<Palette>().bg)
                .flex()
                .items_end()
                .justify_end()
                .p(unit(12.))
                .child(
                    div().w(unit(180.)).child(select(
                        "long-menu",
                        self.0.into(),
                        (0..40)
                            .map(|i| (Value::from(i), format!("Option {i}")))
                            .collect(),
                        *cx.global::<Palette>(),
                        cx,
                        |menu, value, _, cx| {
                            menu.0 = value.as_u64().unwrap() as usize;
                            cx.notify();
                        },
                    )),
                )
        }
    }
    #[gpui_kit::test]
    fn open_dropdown_keeps_last_row_visible_across_display_changes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(true);
            Palette::new("fileterm-light").install(&serde_json::json!({"uiZoomPercent":125}), cx);
        });
        let (view, cx) = cx.add_window_view(|_, _| Menu(1));
        cx.simulate_resize(size(px(640.), px(520.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("long-menu", cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("end");
        for scale in [1., 1.25, 1.5, 2., 1.] {
            cx.simulate_scale_factor_change(scale);
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                let last = w.find(("dropdown-option", 39usize)).bounds();
                let trigger = w.find("long-menu").bounds();
                assert!(
                    last.bottom() <= trigger.top() && last.top() >= px(0.),
                    "{scale}: {last:?} {trigger:?}"
                );
                assert!(last.right() <= w.viewport_size().width && last.left() >= px(0.));
                assert_eq!(view.read(cx).0, 1);
            });
        }
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 39));
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("long-menu", cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("down down");
        cx.simulate_scale_factor_change(1.25);
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 2));
        install(&Value::Null);
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders a scrolled dropdown with Metal"]
    fn mac_region_previews_dropdown() {
        use crate::visual::region_previews::{capture, park_mouse, render_regions};
        use gpui_kit::AppContext;
        render_regions(Some(|app, _, dir| {
            let menu = app
                .open_window(size(px(360.), px(440.)), |w, cx| {
                    cx.set_reduce_motion(true);
                    let scene = cx.new(|_| Menu(1));
                    cx.new(|cx| gpui_kit::base::Root::new(scene, w, cx))
                })
                .unwrap();
            app.update_window(menu.into(), |_, w, cx| {
                w.render_frame(cx);
                w.click("long-menu", cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(menu.into(), |_, w, cx| {
                park_mouse(w, cx);
                w.render_frame(cx);
                w.press("end", cx);
            })
            .unwrap();
            app.run_until_parked();
            app.simulate_window_scale_factor_change(menu.into(), 1.25);
            app.run_until_parked();
            app.update_window(menu.into(), |_, w, cx| {
                w.render_frame(cx);
                assert!(
                    w.find(("dropdown-option", 39usize)).bounds().bottom()
                        <= w.find("long-menu").bounds().top()
                );
                capture(dir, "dropdown-last-visible", w, cx);
            })
            .unwrap();
        }));
    }
}
