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
    std::fs::remove_dir_all(root).unwrap();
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
    std::fs::remove_dir_all(root).unwrap();
}
