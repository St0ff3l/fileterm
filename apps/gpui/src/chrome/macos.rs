use crate::{
    Workspace,
    ui::{mono, text, unit},
};
use gpui_kit::{prelude::*, *};

impl Workspace {
    pub(super) fn home_wordmark(&self, cx: &App) -> Div {
        let p = self.palette;
        div()
            .flex()
            .flex_col()
            .items_start()
            .flex_none()
            .overflow_hidden()
            .pl(unit(6.))
            .mb(unit(32.))
            .gap(unit(5.))
            .child(
                div()
                    .id("home-brand-title")
                    .test_support()
                    .text_color(p.text)
                    .text_size(text(21.))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(text(26.25))
                    .child("FileTerm"),
            )
            .child(
                div()
                    .id("home-brand-version")
                    .test_support()
                    .max_w_full()
                    .px(unit(6.))
                    .py(unit(2.))
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(4.))
                    .bg(p.hover)
                    .text_color(p.faint)
                    .font(mono(cx))
                    .text_size(text(10.))
                    .line_height(text(14.))
                    .truncate()
                    .child(format!("v{}", self.store.version())),
            )
    }

    pub(crate) fn sync_traffic_lights(&mut self, window: &Window) {
        // AppKit uses points. Only the tab bar scales with UI zoom, not the 14 pt buttons.
        let top = unit(self.tab_bar_height() * 0.5) - px(7.);
        if self.traffic_light_top != Some(top) {
            window.set_traffic_light_position(point(px(20.), top));
            self.traffic_light_top = Some(top);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::unit;
    use gpui_kit::{Pixels, px, size, test::TestWindowExt};
    use serde_json::json;

    #[test]
    fn appkit_appearance_tracks_explicit_theme_and_releases_system_mode() {
        use gpui_kit::WindowAppearance::{Dark, Light};
        for (theme, expected) in [("fileterm-light", Light), ("fileterm-dark", Dark)] {
            let mut prefs = serde_json::json!({"theme":theme, "followSystemTheme":false});
            assert_eq!(crate::native_appearance(&prefs), Some(expected));
            prefs["followSystemTheme"] = true.into();
            assert_eq!(crate::native_appearance(&prefs), None);
        }
    }

    #[gpui_kit::test]
    fn title_bar_and_wordmark_follow_home_geometry(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1800.), px(1280.)));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            // At 150% only 270 design pixels remain after reserving the 930 px workspace.
            for (compact, zoom, width, expected) in [(false, 100, 220., 220.), (true, 100, 260., 260.), (true, 150, 280., 270.), (false, 80, 220., 220.)] {
                view.update(cx, |ws, cx| {
                    ws.set_preference(json!({"compactTabBar":compact,"uiZoomPercent":zoom,"uiFontScalePercent":100}), w, cx);
                    ws.set_navigation(width);
                    cx.notify();
                });
                w.render_frame(cx);
                let tabs = w.find("tabs").bounds();
                let nav = w.find("nav").bounds();
                let title = w.find("home-brand-title").bounds();
                let version = w.find("home-brand-version").bounds();
                let height = if compact { 36. } else { 48. };
                let near = |a: Pixels, b: Pixels| assert!((a - b).abs() <= px(1.), "{a:?} != {b:?}");
                near(tabs.origin.x, unit(expected));
                near(tabs.origin.x, w.find("navigation-resizer").bounds().center().x);
                near(tabs.size.height, unit(height));
                near(title.origin.x, unit(22.));
                near(title.origin.y, unit(height + 24.));
                near(version.origin.y, title.bottom() + unit(5.));
                near(nav.origin.y, version.bottom() + unit(32.));
                near(nav.origin.y, unit(height + 107.25));
                near(view.read(cx).traffic_light_top.unwrap() + px(7.), tabs.size.height * 0.5);
            }
            view.update(cx, |ws, cx| {
                ws.toggle_workspace_focus();
                cx.notify();
            });
            w.render_frame(cx);
            assert!((w.find("nav").bounds().origin.y - unit(72.)).abs() <= px(1.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
