use super::{grid_columns, recent_profiles};
use crate::Page;
use gpui_kit::{px, size, test::TestWindowExt};
use serde_json::json;
use std::time::Duration;

#[test]
fn overview_hover_never_flashes_green_on_the_way_to_blue() {
    for theme in ["fileterm-dark", "fileterm-light"] {
        let p = crate::Palette::new(theme);
        for (from, to) in [(p.border, p.outline), (p.faint, p.highlight)] {
            for step in 0..=20 {
                let color = gpui_kit::Rgba::from(p.hover_color(from, to, step as f32 / 20.));
                assert!(color.g <= color.b + 0.001, "{theme} {step} {color:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn hero_hover_moves_over_120ms_and_settles_when_pointer_leaves(cx: &mut gpui_kit::TestAppContext) {
    let (_workspace, cx, root) = crate::visual::open_workspace(cx);
    let top = cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        cx.set_reduce_motion(false);
        w.render_frame(cx);
        let top = w.find("overview-new").bounds().top();
        w.hover("overview-new", cx);
        w.render_frame(cx);
        top
    });
    cx.executor().advance_clock(Duration::from_millis(60));
    cx.update(|w, cx| {
        w.render_frame(cx);
        let middle = w.find("overview-new").bounds().top();
        assert!(middle < top && middle > top - px(2.));
    });
    cx.executor().advance_clock(Duration::from_millis(60));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("overview-new").bounds().top(), top - px(2.));
        w.hover("overview-welcome", cx);
        w.render_frame(cx);
    });
    cx.executor().advance_clock(Duration::from_millis(120));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("overview-new").bounds().top(), top);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn zoom_scales_home_geometry_independently_of_font_and_device_scale(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(2400.), px(1300.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.set_scale_factor(1.25);
        for (zoom, font, rem, height) in [
            (150, 150, 32., 66.),
            (100, 150, 24., 44.),
            (100, 100, 16., 44.),
        ] {
            workspace.update(cx, |ws, cx| {
                ws.set_preference(
                    serde_json::json!({"uiZoomPercent":zoom,"uiFontScalePercent":font}),
                    w,
                    cx,
                )
            });
            w.render_frame(cx);
            assert_eq!(w.rem_size(), px(rem));
            assert_eq!(
                crate::ui::layout(36., 32.),
                if zoom == 150 {
                    46.67
                } else if font == 150 {
                    52.
                } else {
                    36.
                }
            );
            assert!((crate::ui::design(crate::ui::unit(127.)) - 127.).abs() < 0.001);
            let new = w.find("overview-new").bounds();
            let tolerance = px(1. / w.scale_factor());
            assert!((new.size.height - px(height)).abs() <= tolerance);
            let next = w.find("overview-connections").bounds();
            assert!((next.left() - new.right() - px(12. * zoom as f32 / 100.)).abs() <= tolerance);
        }
        // The remembered session panel must not shrink buttons on Home.
        let height = w.find("overview-new").bounds().size.height;
        workspace.update(cx, |ws, cx| {
            ws.sessions.copilot_open = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("overview-new").bounds().size.height, height);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn welcome_wraps_at_measured_font_width(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(724.), px(1300.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        for font in [100, 150, 100] {
            workspace.update(cx, |ws, cx| {
                ws.set_preference(
                    json!({"uiZoomPercent":100,"uiFontScalePercent":font}),
                    w,
                    cx,
                );
                ws.zh = false;
            });
            w.render_frame(cx);
            let title = w.find("overview-welcome").bounds();
            assert_eq!(w.rem_size(), px(16. * font as f32 / 100.));
            assert_eq!(title.size.height > px(76.), font == 150, "{title:?}");
            assert!(title.bottom() < w.find("overview-new").bounds().top());
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn overview_buttons_and_cards_match_reference_spacing(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(797.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        let id = workspace.read(cx).store.profiles[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let new = w.find("overview-new").bounds();
        let manager = w.find("overview-connections").bounds();
        let terminal = w.find("overview-terminal").bounds();
        assert_eq!(manager.left() - new.right(), px(12.));
        assert_eq!(terminal.left() - manager.right(), px(12.));
        let recent = w.find(format!("recent-{id}")).bounds();
        let all = w.find(format!("allConnections-{id}")).bounds();
        let connect = w.find(format!("recent-connect-{id}")).bounds();
        let (card_height, first, next) = if cfg!(target_os = "macos") {
            (108., 239., 167.)
        } else {
            (105., 235., 160.)
        };
        assert_eq!(recent.size, size(px(370.), px(card_height)));
        assert_eq!(recent.top() - new.top(), px(first));
        assert_eq!(all.top() - recent.top(), px(next));
        assert_eq!(connect.size, size(px(28.), px(28.)));
        assert_eq!(connect.right(), recent.right());
        cx.set_reduce_motion(true);
        w.hover("overview-new", cx);
        w.render_frame(cx);
        assert_eq!(w.find("overview-new").bounds().top(), new.top() - px(2.));
        w.hover("overview-welcome", cx);
        w.set_scale_factor(1.25);
        w.render_frame(cx);
        let action = w.find("overview-new").bounds();
        let recent = w.find(format!("recent-{id}")).bounds();
        let all = w.find(format!("allConnections-{id}")).bounds();
        assert!((recent.top() - action.top() - px(first)).abs() <= px(1.));
        assert!((all.top() - recent.top() - px(next)).abs() <= px(1.));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn empty_overview_keeps_quick_actions_in_narrow_window(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(630.), px(1080.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.zh = false;
            ws.set_navigation(360.);
            ws.store.preferences["overviewShowStats"] = false.into();
            ws.store.preferences["overviewShowQuickActions"] = true.into();
            ws.store.preferences["maskConnectionAddresses"] = true.into();
            ws.store.preferences["overviewSectionOrder"] =
                json!(["recent", "quickActions", "allConnections", "stats"]);
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(workspace.read(cx).sidebar_width, 190.);
        let id = workspace.read(cx).store.profiles[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let recent = w.find(format!("recent-{id}"));
        let manager = w.find("overview-connections").bounds();
        assert!(manager.left() >= px(190.) && manager.right() <= px(630.));
        assert!(!recent.label().unwrap_or_default().contains("example.test"));
        assert!(recent.bounds().bottom() <= w.find("quick-terminal").bounds().top());
        workspace.update(cx, |ws, cx| {
            ws.store.profiles.clear();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find(format!("recent-{id}")).is_none());
        assert!(w.try_find(format!("allConnections-{id}")).is_none());
        let first = w.find("quick-terminal").bounds();
        let second = w.find("quick-commands").bounds();
        assert!(first.bottom() <= second.top());
        assert!(first.left() >= px(190.) && first.right() <= px(630.));
        w.click("quick-commands", cx);
        assert_eq!(workspace.read(cx).page, Page::Commands);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn recent_is_stable_limited_to_six_and_ignores_unused_profiles() {
    let mut profiles = vec![json!({}), json!({"lastUsedAt": null})];
    profiles.extend([0, 6, 2, 6, 3, 4, 5].map(|t| json!({"lastUsedAt": t})));
    let recent = recent_profiles(&profiles);
    assert_eq!(
        recent.iter().map(|p| &p["lastUsedAt"]).collect::<Vec<_>>(),
        [6, 6, 5, 4, 3, 2]
    );
    assert!(std::ptr::eq(recent[0], &profiles[3]));
    assert!(recent_profiles(&profiles[..2]).is_empty());
}

#[test]
fn grids_respect_card_width_and_inter_column_gap() {
    assert_eq!(grid_columns(200., 280.), 1);
    assert_eq!(grid_columns(593., 280.), 1);
    assert_eq!(grid_columns(594., 280.), 2);
    assert_eq!(grid_columns(1062., 240.), 4);
}

#[test]
fn partial_order_and_fractional_usage_follow_the_renderer() {
    assert_eq!(
        super::section_order(&json!(["quickActions", "stats", "quickActions", "unknown"])),
        ["quickActions", "stats", "recent", "allConnections"],
    );
    assert_eq!(
        super::section_order(&json!(null)),
        ["stats", "recent", "allConnections", "quickActions"],
    );
    let profiles = [
        json!({"lastUsedAt": 19}),
        json!({"lastUsedAt": 19.75}),
        json!({"lastUsedAt": 19.5}),
    ];
    assert_eq!(
        recent_profiles(&profiles),
        [&profiles[1], &profiles[2], &profiles[0]]
    );
}

fn key_phase(w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, key: &'static str, pressed: bool) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput};
    let keystroke = Keystroke::parse(key).unwrap();
    let event = if pressed {
        PlatformInput::KeyDown(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        })
    } else {
        PlatformInput::KeyUp(KeyUpEvent { keystroke })
    };
    w.dispatch_event(event, cx);
    w.render_frame(cx);
}

#[gpui_kit::test]
fn card_and_nested_connect_have_independent_activation(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(1300.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        let id = view.read(cx).store.profiles[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        // open_workspace uses a parked current-thread executor. Observe the
        // command boundary without actually starting any transport.
        let take_open =
            |cx: &mut gpui_kit::App| view.update(cx, |ws, _| ws.sessions.take_profile_request(&id));
        for section in ["recent", "allConnections"] {
            let card = format!("{section}-{id}");
            let connect = format!("{section}-connect-{id}");
            w.right_click(card.clone(), cx);
            assert!(!take_open(cx));
            for key in ["enter", "space"] {
                key_phase(w, cx, key, true);
                assert!(take_open(cx), "{section} {key} down");
                key_phase(w, cx, key, false);
                assert!(!take_open(cx), "{section} {key} up");
            }

            w.focus_next(cx);
            w.render_frame(cx);
            key_phase(w, cx, "space", true);
            assert!(!take_open(cx), "Space on a nested button reached the card");
            key_phase(w, cx, "space", false);
            assert!(
                take_open(cx),
                "Space must activate the nested button on release"
            );
            key_phase(w, cx, "enter", true);
            assert!(take_open(cx));
            key_phase(w, cx, "enter", false);
            assert!(!take_open(cx));

            w.right_click(connect.clone(), cx);
            assert!(!take_open(cx));
            w.press("escape", cx);
            assert!(!take_open(cx));
            for target in [card, connect] {
                w.click(target.clone(), cx);
                assert!(take_open(cx));
                let position = w.find(target).bounds().center();
                // Dispatch only the second half of a double click. A full
                // double click could be swallowed by the pending-open guard.
                w.dispatch_event(
                    gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                        position,
                        button: gpui_kit::MouseButton::Left,
                        click_count: 2,
                        ..Default::default()
                    }),
                    cx,
                );
                w.render_frame(cx);
                w.dispatch_event(
                    gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                        position,
                        button: gpui_kit::MouseButton::Left,
                        click_count: 2,
                        ..Default::default()
                    }),
                    cx,
                );
                assert!(!take_open(cx), "the second click opened another session");
            }
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn quick_actions_activate_at_the_native_button_phase(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(1300.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.store.preferences["overviewSectionOrder"] = json!(["quickActions"]);
            ws.store.preferences["overviewShowQuickActions"] = true.into();
            cx.notify();
        });
        w.render_frame(cx);
        w.drag_to("quick-commands", "overview-welcome", cx);
        assert_eq!(view.read(cx).page, Page::Overview);
        w.right_click("quick-commands", cx);
        assert_eq!(view.read(cx).page, Page::Overview);
        key_phase(w, cx, "enter", true);
        assert_eq!(view.read(cx).page, Page::Commands);
        key_phase(w, cx, "enter", false);
        view.update(cx, |ws, cx| ws.navigate(Page::Overview, cx));
        w.render_frame(cx);
        w.right_click("quick-connections", cx);
        key_phase(w, cx, "space", true);
        assert_eq!(view.read(cx).page, Page::Overview);
        key_phase(w, cx, "space", false);
        assert_eq!(view.read(cx).page, Page::Connections);
        view.update(cx, |ws, cx| ws.navigate(Page::Overview, cx));
        w.render_frame(cx);
        w.right_click("quick-terminal", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 0);
        w.press("enter", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn visible_sections_follow_preferences_and_profile_tree(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(1400.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.zh = false;
            ws.store.folders = vec![
                json!({"id":"root","type":"folder","order":1}),
                json!({"id":"sub","type":"folder","order":1,"parentId":"root"}),
            ];
            ws.store.profiles = vec![
                json!({"id":"direct","name":"Server","type":"ssh","host":"test.example","username":"demo","order":2}),
                json!({"id":"child","name":"Files","type":"sftp","parentId":"sub","lastUsedAt":0}),
            ];
            ws.store.preferences["overviewSectionOrder"] = json!(["quickActions","quickActions","recent"]);
            ws.store.preferences["overviewShowQuickActions"] = true.into();
            ws.store.preferences["overviewShowStats"] = true.into();
            ws.store.preferences["overviewShowAllConnections"] = true.into();
            ws.store.preferences["overviewShowRecent"] = true.into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("recent-direct").is_none());
        let quick = w.find("quick-terminal").bounds();
        let recent = w.find("recent-child").bounds();
        let stats = w.find(("overview-stat", 0usize));
        let nested = w.find("allConnections-child").bounds();
        assert!(quick.bottom() <= recent.top());
        assert!(recent.bottom() <= stats.bounds().top());
        assert!(stats.bounds().bottom() <= nested.top());
        assert!(nested.right() < w.find("allConnections-direct").bounds().left());
        assert_eq!(stats.label(), Some("2 Total Connections"));
        assert_eq!(w.find(("overview-stat", 1usize)).label(), Some("1 SSH / SFTP Connections"));
        assert_eq!(w.find("recent-connect-child").label(), Some("Connect SFTP"));
        assert_eq!(w.find("recent-address-child").bounds().right(), recent.right());
        view.update(cx, |ws, cx| {
            for key in ["overviewShowRecent", "overviewShowAllConnections", "overviewShowStats", "overviewShowQuickActions"] {
                ws.store.preferences[key] = false.into();
            }
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("recent-child").is_none());
        assert!(w.try_find("allConnections-direct").is_none());
        assert!(w.try_find(("overview-stat", 0usize)).is_none());
        assert!(w.try_find("quick-docs").is_none());
        assert!(w.try_find("overview-terminal").is_some());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn tab_reveals_overview_actions_below_the_fold(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(480.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        let id = view.read(cx).store.profiles[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let card_id = format!("recent-{id}");
        let bottom = w.viewport_size().height;
        assert!(w.find(card_id.clone()).bounds().bottom() > bottom);
        w.right_click("overview-terminal", cx);
        w.press("tab", cx);
        w.render_frame(cx);
        let card = w.find(card_id).bounds();
        assert!(
            card.bottom() <= bottom,
            "Tab left the connection card outside the window: {card:?}"
        );
        // Each of the four cards (one recent and three saved) owns two
        // stops. Walk to the first quick action and back to the hero.
        for _ in 0..8 {
            w.press("tab", cx);
        }
        w.render_frame(cx);
        assert!(w.find("quick-terminal").bounds().bottom() <= bottom);
        assert!(w.find("overview-terminal").bounds().top() < px(48.));
        for _ in 0..9 {
            w.press("shift-tab", cx);
        }
        w.render_frame(cx);
        let terminal = w.find("overview-terminal").bounds();
        assert!(
            terminal.top() >= px(48.),
            "Shift-Tab left the action above the viewport: {terminal:?}"
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}
