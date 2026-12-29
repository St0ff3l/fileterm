use super::{TABS, controls::patch};
use crate::{Page, visual::open_workspace};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

#[test]
fn search_and_patches_preserve_unrelated_terminal_options() {
    assert_eq!(
        TABS.iter().find(|t| t.matches("webdav")).unwrap().key,
        "sync"
    );
    assert_eq!(
        TABS.iter().find(|t| t.matches("选中复制")).unwrap().key,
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
    cx.simulate_keystrokes("down enter");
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
            TABS.iter().any(|t| t.key == key && t.matches(query)),
            "{query}"
        );
    }
    assert!(!TABS.iter().any(|t| t.matches("never-a-settings-term")));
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
            assert!(!ws.settings.move_tab("down", cx));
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
