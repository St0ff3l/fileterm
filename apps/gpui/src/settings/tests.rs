use super::{TABS, controls::patch};
use crate::{Page, visual::open_workspace};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

#[test]
fn search_and_patches_preserve_unrelated_terminal_options() {
    assert_eq!(
        TABS.iter()
            .find(|t| t.matches("webdav", false))
            .unwrap()
            .key,
        "sync"
    );
    assert_eq!(
        TABS.iter()
            .find(|t| t.matches("选中复制", true))
            .unwrap()
            .key,
        "terminal"
    );
    let prefs = json!({"terminalInteraction":{"scrollbackLines":6000,"rightClickPaste":true}});
    assert_eq!(
        patch(&prefs, "terminalInteraction.copyOnSelect", json!(true)),
        json!({"terminalInteraction":{"scrollbackLines":6000,"rightClickPaste":true,"copyOnSelect":true}})
    );
    assert_eq!(
        patch(&prefs, "connectionDefaults.enableExecChannel", json!(false)),
        json!({"connectionDefaults":{"enableExecChannel":false}})
    );
}

#[gpui_kit::test]
fn settings_tabs_filter_and_persist(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Settings, cx));
        w.render_frame(cx);
        assert_eq!(w.find("settings-interface").selected(), Some(true));
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"pillButtons":true}), w, cx)
        });
        w.render_frame(cx);
        assert_eq!(view.read(cx).store.preferences["pillButtons"], true);
        let first = w.find("settings-icon-glass-light").bounds();
        let second = w.find("settings-icon-glass-dark").bounds();
        let next = w.find("settings-icon-folder-straight").bounds();
        assert_eq!(second.left() - first.right(), crate::ui::unit(9.));
        assert_eq!(next.left() - second.right(), crate::ui::unit(24.));
        w.click("settings-theme-light", cx);
        assert_eq!(view.read(cx).store.preferences["theme"], "fileterm-light");
        w.click("settings-theme-dark", cx);
        view.update(cx, |ws, cx| {
            ws.settings.select("workspace");
            cx.notify();
        });
        w.render_frame(cx);
        w.click(("mode-radio", 1usize), cx);
        w.render_frame(cx);
        assert!(view.read(cx).server_mode());
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"topologyServiceProbeIntervalSeconds":120}), w, cx)
        });
        w.render_frame(cx);
        assert_eq!(
            w.find("topologyServiceProbeIntervalSeconds")
                .bounds()
                .size
                .height,
            gpui_kit::px(36.)
        );
        w.click("topologyServiceProbeIntervalSeconds", cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("end enter");
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).store.preferences["topologyServiceProbeIntervalSeconds"],
            300
        );
        w.click(("mode-radio", 0usize), cx);
        w.render_frame(cx);
        assert!(!view.read(cx).server_mode());
        assert_eq!(
            view.read(cx).store.preferences["topologyServiceProbeIntervalSeconds"],
            300
        );
        for tab in TABS {
            view.update(cx, |ws, cx| {
                ws.settings.select(tab.key);
                cx.notify();
            });
            w.render_frame(cx);
        }
        view.update(cx, |ws, cx| {
            ws.settings.search.update(cx, |i, cx| i.focus(w, cx))
        });
        w.render_frame(cx);
        w.input("选中复制", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).settings.tab, "terminal");
        assert!(w.try_find("settings-logs").is_none());
        let prefs = fileterm_lib::commands::app_get_ui_preferences(view.read(cx).store.app.clone())
            .unwrap();
        assert_eq!(prefs.theme, "fileterm-dark");
        assert!(!prefs.follow_system_theme);
        assert!(prefs.pill_buttons);
    });
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn arrow_then_enter_keeps_the_new_settings_tab(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Settings, cx));
        w.render_frame(cx);
        view.read(cx).settings.tab_focus["interface"]
            .clone()
            .focus(w, cx);
    });
    cx.simulate_keystrokes("down enter");
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).settings.tab, "workspace");
        assert!(view.read(cx).settings.tab_focus["workspace"].is_focused(w));
    });
    cleanup(root);
}

#[test]
fn desktop_tabs_keep_the_renderer_order_and_search_vocabulary() {
    assert_eq!(
        TABS.iter().map(|t| t.key).collect::<Vec<_>>(),
        [
            "interface",
            "workspace",
            "terminal",
            "shortcuts",
            "ai",
            "agent",
            "connections",
            "security",
            "sync",
            "updates",
            "logs",
            "language",
            "about"
        ]
    );
    assert!(TABS[0].matches("布局 appearance", true));
    assert!(!TABS[0].matches("布局 appearance", false));
    assert!(TABS[0].matches("layout appearance", false));
    assert!(!TABS[0].matches("appearance & layout", true));
    for (query, key) in [
        ("follow system", "interface"),
        ("multi-server", "workspace"),
        ("nushell", "terminal"),
        ("分屏", "shortcuts"),
        ("anthropic", "ai"),
        ("automation", "agent"),
        ("read-ahead", "connections"),
        ("credentials", "security"),
        ("s3", "sync"),
        ("测速", "updates"),
        ("category", "logs"),
        ("english", "language"),
        ("open source", "about"),
    ] {
        assert!(
            TABS.iter().any(|t| t.key == key && t.matches(query, true)),
            "{query}"
        );
    }
    assert!(
        !TABS
            .iter()
            .any(|t| t.matches("never-a-settings-term", false))
    );
}

#[gpui_kit::test]
fn shortcut_cancel_conflict_and_empty_search_do_not_mutate_preferences(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            ws.settings.select("shortcuts");
            ws.settings
                .search
                .update(cx, |s, cx| s.set_value("zz-empty", w, cx));
            assert!(!ws.settings.move_tab("down", ws.zh, cx));
            assert_eq!(ws.settings.tab, "shortcuts");
            ws.settings.search.update(cx, |s, cx| s.focus(w, cx));
        });
        w.render_frame(cx);
        assert!(w.try_find("settings-interface").is_none());
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("settings-interface").is_some());
        let before = view.read(cx).shortcuts.model.binding("newTab").to_owned();
        w.click("newTab", cx);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.recording, None);
        assert_eq!(view.read(cx).shortcuts.model.binding("newTab"), before);
        w.click("newTab", cx);
        w.press("f8", cx);
        w.render_frame(cx);
        w.click("numbers", cx);
        w.press("f8", cx);
        w.render_frame(cx);
        assert!(view.read(cx).settings.feedback.is_some());
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.model.binding("newTab"), "F8");
        w.click("reset-newTab", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.model.binding("newTab"), before);
    });
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn shortcut_modifier_and_focus_loss_do_not_commit_or_leave_feedback(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    let before = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            ws.settings.select("shortcuts");
        });
        w.render_frame(cx);
        let before = view.read(cx).shortcuts.model.binding("numbers").to_owned();
        let numbers = w.find("numbers").bounds();
        assert_eq!(numbers.size.height, crate::ui::unit(36.));
        assert!(numbers.top() - w.find("newTab").bounds().top() >= crate::ui::unit(49.));
        w.click("numbers", cx);
        before
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.press("altgraph", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.recording, Some("numbers"));
        assert!(view.read(cx).settings.feedback.is_none());
        w.press("f7", cx);
        w.render_frame(cx);
        assert!(view.read(cx).settings.feedback.is_some());
        w.blur(cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.recording, None);
        assert!(view.read(cx).settings.feedback.is_none());
        assert_eq!(view.read(cx).shortcuts.model.binding("numbers"), before);
    });
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn record_and_disable_shortcut(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            ws.settings.select("shortcuts");
            cx.notify();
        });
        w.render_frame(cx);
        w.click("newTab", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).shortcuts.recording, Some("newTab"));
        w.press("f7", cx);
        assert_eq!(view.read(cx).shortcuts.model.binding("newTab"), "F7");
        w.render_frame(cx);
        w.click("newTab", cx);
        w.press("backspace", cx);
        assert_eq!(view.read(cx).shortcuts.model.binding("newTab"), "");
        w.render_frame(cx);
        w.click("reset-newTab", cx);
        assert_eq!(
            view.read(cx).shortcuts.model.binding("newTab"),
            crate::shortcuts::default_key("newTab")
        );
    });
    crate::settings::tests::cleanup(root);
}

pub(super) fn cleanup(root: std::path::PathBuf) {
    // Font imports/deletes and preference writes queue diagnostics on the
    // backend writer thread, beyond the GPUI test scheduler's lifetime.
    assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn connection_defaults_radio_keyboard_and_socket_preserve_other_values(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1450.), px(2400.)));
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    let mut before = cx.update(|w,cx| {
        view.update(cx, |ws,cx| {
            ws.navigate(Page::Settings,cx);
            ws.settings.select("connections");
            // Monitoring changes start a Tokio cleanup job outside the deterministic UI scheduler.
            ws.set_preference(json!({"connectionDefaults":{"reconnectMode":"none","terminalCommandCompletion":false}}),w,cx);
        });
        w.render_frame(cx);
        let before = view.read(cx).store.preferences["connectionDefaults"].clone();
        w.click(("global-reconnect-mode",1usize),cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).store.preferences["connectionDefaults"]["reconnectMode"],"enter");
        view.update(cx, |ws,cx| {
            ws.settings.fields["agent-socket"].update(cx, |input,cx| {
                input.focus(w,cx);
                input.set_value("  synthetic-socket  ",w,cx);
            });
        });
        w.render_frame(cx);
        w.press("enter",cx);
        w.render_frame(cx);
        before
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        // The agent path precedes the radio group in keyboard order.
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        w.focus_next(cx);
        w.render_frame(cx);
        w.press("down", cx);
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).store.preferences["connectionDefaults"]["reconnectMode"],
            "auto"
        );
    });
    cx.run_until_parked();
    before["reconnectMode"] = json!("auto");
    before["sshAgentSocketPath"] = json!("synthetic-socket");
    cx.update(|_, cx| {
        let ws = view.read(cx);
        let stored =
            json!(fileterm_lib::commands::app_get_ui_preferences(ws.store.app.clone()).unwrap());
        assert_eq!(stored["connectionDefaults"], before);
        assert_eq!(ws.settings.text("agent-socket", cx), "synthetic-socket");
    });
    cleanup(root);
}

#[gpui_kit::test]
fn icon_theme_fields_stack_at_560_logical_pixels(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| view.update(cx, |ws, cx| ws.navigate(Page::Settings, cx)));
    for scale in [1., 1.25, 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        for width in [560., 561.] {
            cx.simulate_resize(size(px(width), px(1630.)));
            cx.update(|w, cx| {
                w.render_frame(cx);
                let files = w.find("fileIconTheme").bounds();
                let version = w.find("versionControlFileIconTheme").bounds();
                if width == 560. {
                    assert_eq!(files.left(), version.left());
                    assert!(files.bottom() < version.top());
                } else {
                    assert_eq!(files.top(), version.top());
                    assert!(files.right() < version.left());
                }
            });
        }
    }
    cleanup(root);
}

#[gpui_kit::test]
fn settings_use_full_width_fields_and_inline_languages(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1440.), gpui_kit::px(1450.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Settings, cx));
        w.render_frame(cx);
        let zoom = w.find("uiZoomPercent").bounds();
        assert!(zoom.size.width > gpui_kit::px(400.));
        let files = w.find("fileIconTheme").bounds();
        let version = w.find("versionControlFileIconTheme").bounds();
        assert_eq!(zoom.left(), files.left());
        assert_eq!(zoom.right(), version.right());
        assert_eq!(files.top(), version.top());
        assert_eq!(version.left() - files.right(), gpui_kit::px(12.));
        assert!((files.size.width - version.size.width).abs() <= gpui_kit::px(1.));
        let old = view.read(cx).store.preferences["uiZoomLocked"] == true;
        w.click("uiZoomLocked", cx);
        assert_eq!(view.read(cx).store.preferences["uiZoomLocked"], !old);
        w.click("settings-language", cx);
        w.render_frame(cx);
        let zh = w.find("zhCN").bounds();
        let en = w.find("enUS").bounds();
        assert_eq!(zh.top(), en.top());
        assert!(zh.right() < en.left());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn sidebar_metrics_grid_collapses_without_hiding_independent_panels(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1450.), px(1800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            ws.settings.select("connections");
        });
        w.render_frame(cx);
        let first = w.find("load").bounds();
        assert_eq!(
            w.find("reset-metrics").bounds().size.height,
            crate::ui::unit(26.)
        );
        assert_eq!(first.origin.y, w.find("memory").bounds().origin.y);
        assert!(first.origin.y < w.find("swap").bounds().origin.y);
        w.click("all-meters", cx);
        w.render_frame(cx);
        assert!(w.try_find("cpu").is_none());
        assert!(w.try_find("processes").is_some() && w.try_find("network").is_some());
        let prefs = &view.read(cx).store.preferences["connectionDefaults"];
        assert_eq!(
            prefs["resourceMonitoringMetrics"],
            json!(["processes", "network"])
        );
        assert_eq!(prefs["enableResourceMonitoring"], true);
        w.click("all-meters", cx);
        w.render_frame(cx);
        assert!(w.try_find("cpu").is_some());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn theme_toolbar_stacks_at_the_desktop_breakpoint(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| view.update(cx, |ws, cx| ws.navigate(Page::Settings, cx)));
    for width in [1440., 760., 680.] {
        cx.simulate_resize(size(px(width), px(1450.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let preset = w.find("theme-family").bounds();
            let save = w.find("save-theme").bounds();
            let hint = w.find("theme-config-hint").bounds();
            let toolbar = w.find("theme-config-toolbar").bounds();
            assert!((toolbar.top() - hint.bottom() - crate::ui::unit(18.)).abs() <= px(1.));
            if width <= 760. {
                assert!(preset.bottom() < save.top());
                assert!((preset.size.width - save.size.width).abs() <= px(1.));
            } else {
                assert_eq!(preset.top(), save.top());
                assert!(preset.right() < save.left());
            }
        });
    }
    cleanup(root);
}

#[gpui_kit::test]
fn settings_scrollbar_space_tracks_content_overflow(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("updates");
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| ws.load_update_fixture(cx));
    });
    let mut positions = Vec::new();
    for height in [1400., 410., 1400.] {
        cx.simulate_resize(size(px(1280.), px(height)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            positions.push(w.find("updateChannel").bounds().right());
        });
    }
    assert_eq!(positions[0] - positions[1], px(8.), "{positions:?}");
    assert_eq!(positions[0], positions[2]);
    cleanup(root);
}

#[gpui_kit::test]
fn workspace_modes_stack_at_640(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("workspace");
            cx.notify();
        })
    });
    for width in [1280., 640., 641.] {
        cx.simulate_resize(size(px(width), px(1000.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let a = w.find(("mode-radio", 0usize)).bounds();
            let b = w.find(("mode-radio", 1usize)).bounds();
            assert!(a.size.height > px(80.));
            if width <= 640. {
                assert!(a.bottom() < b.top());
            } else {
                assert!(a.right() < b.left());
            }
        });
    }
    cleanup(root);
}

#[gpui_kit::test]
fn overview_sort_buttons_do_not_toggle_the_card(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(1500.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("workspace");
            cx.notify();
        });
        w.render_frame(cx);
        let before = view.read(cx).store.preferences["overviewShowStats"].clone();
        let first = w.find(("overviewSectionOrder", 0usize)).bounds();
        let second = w.find(("overviewSectionOrder", 1usize)).bounds();
        assert_eq!(second.top() - first.bottom(), crate::ui::unit(10.));
        w.hover(("overviewSectionOrder", 0usize), cx);
        w.render_frame(cx);
        w.click(("app-arrow-down", 0usize), cx);
        w.render_frame(cx);
        let prefs = &view.read(cx).store.preferences;
        assert_eq!(prefs["overviewSectionOrder"][1], "stats");
        assert_eq!(prefs["overviewShowStats"], before);
        w.click("overviewShowStats", cx);
        w.render_frame(cx);
        assert_ne!(view.read(cx).store.preferences["overviewShowStats"], before);
    });
    cleanup(root);
}

#[gpui_kit::test]
fn icon_theme_controls_distinguish_scopes_persist_and_follow_external_changes(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{px, size, test::TestQueryExt};
    let (view, cx, root) = open_workspace(cx);
    for term in [
        "jetbrains",
        "file icon theme",
        "版本控制图标主题",
        "文件图标主题",
        "单色",
    ] {
        assert!(
            TABS.iter()
                .any(|tab| tab.key == "interface" && tab.matches(term, true))
        );
    }
    cx.simulate_resize(size(px(1440.), px(1480.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            ws.set_preference(json!({"locale":"zhCN"}), w, cx);
        });
        w.render_frame(cx);
        let files = w.find_by_label("文件区域图标主题");
        let vcs = w.find_by_label("版本控制图标主题");
        assert_eq!(files.author_id(), Some("fileIconTheme"));
        assert_eq!(vcs.author_id(), Some("versionControlFileIconTheme"));
        assert_eq!(files.value(), Some("FileTerm（单色）"));
        assert_eq!(vcs.value(), Some("JetBrains（彩色）"));
        w.click("versionControlFileIconTheme", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.find_by_label("版本控制图标主题").expanded(), Some(true));
        assert!(
            w.find(("dropdown-option", 1usize))
                .bounds()
                .contains(&w.find("dropdown-checked").bounds().center())
        );
    });
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_by_label("版本控制图标主题").expanded(), Some(false));
        assert_eq!(
            view.read(cx).store.preferences["versionControlFileIconTheme"],
            "jetbrains"
        );
        w.click("fileIconTheme", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        w.click(("dropdown-option", 1usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(view.read(cx).palette.jetbrains_icons);
        for label in ["文件区域图标主题", "版本控制图标主题"] {
            assert_eq!(w.find_by_label(label).value(), Some("JetBrains（彩色）"));
        }
        w.click("versionControlFileIconTheme", cx);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("home enter");
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(ws.palette.jetbrains_icons);
            let stored = json!(
                fileterm_lib::commands::app_get_ui_preferences(ws.store.app.clone()).unwrap()
            );
            assert_eq!(stored["fileIconTheme"], "jetbrains");
            assert_eq!(stored["versionControlFileIconTheme"], "fileterm");
            ws.navigate(Page::Overview, cx);
            ws.navigate(Page::Settings, cx);
        });
        w.render_frame(cx);
        assert_eq!(
            w.find_by_label("版本控制图标主题").value(),
            Some("FileTerm（单色）")
        );
        let ws = view.read(cx);
        let _runtime = ws.store.runtime.enter();
        fileterm_lib::commands::app_set_ui_preferences(
            ws.store.app.clone(),
            serde_json::from_value(json!({"fileIconTheme":"fileterm", "locale":"enUS"})).unwrap(),
        )
        .unwrap();
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!view.read(cx).palette.jetbrains_icons);
        for label in ["File panel icon theme", "Version control icon theme"] {
            assert_eq!(
                w.find_by_label(label).value(),
                Some("FileTerm (monochrome)")
            );
        }
    });
    cleanup(root);
}

#[gpui_kit::test]
fn icon_theme_save_errors_restore_selection_without_touching_another_field(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{component::WindowExt, px, size, test::TestQueryExt};
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(1480.)));
    let path = cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Settings, cx);
            fileterm_lib::storage::state_path(&ws.store.app).unwrap()
        })
    });
    cx.run_until_parked();
    // A malformed preferences file in the isolated fixture fails the real command
    // on all platforms, including where read-only flags are unreliable.
    assert!(path.starts_with(&root));
    std::fs::write(&path, "{").unwrap();
    for (key, index, failures) in [
        ("fileIconTheme", 0usize, 0),
        ("fileIconTheme", 1, 1),
        ("versionControlFileIconTheme", 0, 2),
    ] {
        cx.update(|w, cx| {
            w.click(key, cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.click(("dropdown-option", index), cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.notifications(cx).len(), failures);
            assert_eq!(
                w.find_by_label("文件区域图标主题").value(),
                Some("FileTerm（单色）")
            );
            assert_eq!(
                w.find_by_label("版本控制图标主题").value(),
                Some("JetBrains（彩色）")
            );
            assert!(view.read(cx).error.is_none());
            assert!(!view.read(cx).palette.jetbrains_icons);
        });
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{");
    cleanup(root);
}
