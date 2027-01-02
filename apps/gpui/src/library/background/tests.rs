use super::{Action, Page, Sort, Workspace, address, field, roots, source, state};
use crate::visual::{open_workspace, run_until};
use fileterm_lib::services::WorkspaceState;
use gpui_kit::{
    TestAppContext,
    component::WindowExt,
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use serde_json::json;
use std::time::Duration;

#[test]
fn background_visibility_and_status_follow_the_tab_and_live_session() {
    let snapshot = json!({"tabs":[
        {"id":"root","isBackground":true,"title":"First","paneRoot":{
            "kind":"split","direction":"row","weights":[0.5,0.5],
            "children":[{"kind":"leaf","tabId":"root"},{"kind":"leaf","tabId":"leaf"}]
        }},
        {"id":"root","isBackground":true,"title":"Duplicate"},
        {"id":"leaf","isBackground":true},
        {"id":"child","isBackground":true,"paneRootTabId":"root"},
        {"id":"foreground","isBackground":false},
        {"id":"other","isBackground":true,"title":"Second"}
    ]});
    assert_eq!(
        roots(&snapshot)
            .map(|tab| field(tab, "title"))
            .collect::<Vec<_>>(),
        ["First", "Second"]
    );
    for (status, online, rank) in [
        ("connected", true, 0),
        ("connected", false, 3),
        ("connecting", true, 1),
        ("connecting", false, 1),
        ("error", true, 2),
        ("closed", true, 3),
        ("idle", false, 3),
    ] {
        assert_eq!(
            state(&json!({"status":status}), &json!({"connected":online})),
            rank
        );
    }
    assert_eq!(state(&json!({"status":"connected"}), &json!(null)), 3);
    let serial = json!({"type":"serial","devicePath":"/dev/demo"});
    assert_eq!(
        address(Some(&serial), &json!({"accessHost":"   "}), false),
        "/dev/demo"
    );
    assert_eq!(
        address(Some(&serial), &json!({"accessHost":" gateway:22  "}), false),
        "gateway:22"
    );
    assert_eq!(
        address(
            Some(&json!({"host":"gateway","port":0})),
            &json!(null),
            false
        ),
        "gateway"
    );
    assert_eq!(address(None, &json!(null), false), "—");
    assert_eq!(address(Some(&serial), &json!(null), true), "••••");
    assert_eq!(source(&json!({})), "—");
}

#[gpui_kit::test]
fn background_search_and_sort_use_resolved_values_without_searching_status(
    cx: &mut TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.set_background_fixture();
            let rows = ws.library_rows("");
            assert_eq!(rows.len(), 4);
            assert_eq!(
                rows[0].cells,
                ["Demo SSH", "gateway.example:2200", "SSH", "已连接"]
            );
            assert_eq!(
                rows[1].cells,
                ["Archive", "archive.example:2222", "SFTP", "连接中"]
            );
            assert_eq!(rows[2].cells, ["Legacy", "—", "TELNET", "连接错误"]);
            assert_eq!(
                rows[3].cells,
                ["Console", "/dev/tty.demo", "SERIAL", "未连接"]
            );
            assert_eq!(rows[0].actions, [Action::Attach, Action::Close]);
            assert_eq!(rows[1].actions, [Action::Attach, Action::Close]);
            assert_eq!(rows[2].actions, [Action::Reconnect, Action::Close]);
            assert_eq!(rows[3].actions, [Action::Reconnect, Action::Close]);
            for (query, count) in [
                ("backup", 1),
                ("archive", 1),
                ("telnet", 1),
                ("demo.example", 0),
                ("gateway", 1),
                ("cli", 2),
                ("mcp", 1),
                ("tty.demo", 1),
                ("bg-serial", 1),
                ("未连接", 0),
            ] {
                assert_eq!(ws.library_rows(query).len(), count, "{query}");
            }
            for (order, first, last) in [
                ("host-asc", "Console", "Legacy"),
                ("host-desc", "Demo SSH", "Legacy"),
                ("type-asc", "Console", "Legacy"),
                ("type-desc", "Legacy", "Console"),
                ("source-asc", "Archive", "Console"),
                ("source-desc", "Demo SSH", "Console"),
                ("status-asc", "Demo SSH", "Console"),
                ("status-desc", "Console", "Demo SSH"),
                ("name-asc", "Archive", "Legacy"),
                ("name-desc", "Legacy", "Archive"),
            ] {
                ws.library.set_sort(Sort::library(order, Page::Background));
                let rows = ws.library_rows("");
                assert_eq!(rows[0].cells[0], first, "{order}");
                assert_eq!(rows[3].cells[0], last, "{order}");
            }
            ws.library.set_sort(Sort::default());
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("library-head").bounds().size.height, px(34.));
        let source = w
            .within("background-bg-ssh-01")
            .find("background-source")
            .bounds();
        assert!(source.size.width >= px(36.));
        assert_eq!(source.size.height, px(20.));
        assert_eq!(
            w.find("background-close-bg-ssh-01").bounds().size.width,
            px(28.)
        );
        assert!(!w.find("background-close-bg-ssh-01").visible());
        w.hover("background-bg-ssh-01", cx);
        w.render_frame(cx);
        assert!(w.find("background-close-bg-ssh-01").visible());
        assert!(!w.find("background-reconnect-bg-telnet-03").visible());
        w.find_by_label("重连: Legacy");
        w.find_by_label("打开会话: Demo SSH");
        w.find_by_label("关闭会话: Console");
        let base = w.find("connection-sort").bounds().size.width;
        let arrow = w
            .within("connection-sort")
            .find("dropdown-chevron")
            .bounds();
        assert_eq!(arrow.size.width, px(10.));
        for key in ["name-asc", "status-desc", "manual"] {
            view.update(cx, |ws, cx| {
                ws.library.set_sort(Sort::library(key, Page::Background));
                cx.notify();
            });
            w.render_frame(cx);
            let width = w.find("connection-sort").bounds().size.width;
            if key == "name-asc" {
                assert!(width > base);
            } else {
                assert_eq!(width, base);
            }
        }
        assert!(w.try_find("manager-search-focus-inset").is_none());
        w.click("manager-search", cx);
        w.render_frame(cx);
        let bounds = w.find("manager-search").bounds();
        let inset = w.find("manager-search-focus-inset").bounds();
        assert_eq!(inset.size.height, bounds.size.height - px(2.));
    });
    cx.simulate_input(" BACKUP ");
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("background-bg-sync-02");
        assert!(w.try_find("background-bg-ssh-01").is_none());
        assert!(w.try_find("background-bg-serial-04").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_controls_keep_enter_space_and_click_on_their_own_target(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.set_background_fixture();
            cx.notify();
        });
        w.render_frame(cx);
        w.right_click("background-bg-telnet-03", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 0);
        for (n, key) in ["enter", "space"].into_iter().enumerate() {
            let keystroke = gpui_kit::Keystroke::parse(key).unwrap();
            w.dispatch_event(
                gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }),
                cx,
            );
            w.render_frame(cx);
            assert_eq!(view.read(cx).sessions.pending_opens, n + 1);
            w.dispatch_event(
                gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }),
                cx,
            );
            w.render_frame(cx);
            assert_eq!(view.read(cx).sessions.pending_opens, n + 1);
        }
        w.focus_next(cx);
        w.render_frame(cx);
        w.press("enter", cx);
        assert_eq!(
            view.read(cx).sessions.pending_opens,
            2,
            "reconnect activated the row"
        );
        w.focus_next(cx);
        w.render_frame(cx);
        w.press("space", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert_eq!(
            view.read(cx).sessions.pending_opens,
            2,
            "close activated the row"
        );
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        w.click("background-bg-telnet-03", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 3);
    });
    std::fs::remove_dir_all(root).unwrap();
}

fn seed_background(ws: &mut Workspace) {
    ws.set_background_fixture();
    let mut tabs = ws.sessions.snapshot["tabs"].clone();
    for tab in tabs.as_array_mut().unwrap() {
        tab["layout"] = "terminal-file".into();
    }
    let state = ws.store.app.state::<WorkspaceState>();
    *state.tabs.try_write().unwrap() = serde_json::from_value(tabs).unwrap();
}

#[gpui_kit::test]
fn background_reconnect_stays_hidden_and_attach_promotes_the_existing_tab(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            seed_background(ws);
            cx.notify();
        });
        w.render_frame(cx);
        // "old" has no saved profile. The command returns a fresh snapshot
        // without starting a network worker or activating the tab.
        w.hover("background-bg-telnet-03", cx);
        w.render_frame(cx);
        w.click("background-reconnect-bg-telnet-03", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 0);
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        view.read(cx).sessions.snapshot["workspaceRevision"].is_number()
    });
    cx.update(|w, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.page, Page::Background);
        assert!(ws.sessions.active.is_none());
        assert_eq!(ws.library_rows("").len(), 4);
        w.render_frame(cx);
        w.hover("background-bg-sync-02", cx);
        w.render_frame(cx);
        w.click("background-attach-bg-sync-02", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 1);
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.sessions.active.as_deref(), Some("bg-sync-02"));
        assert_eq!(roots(&ws.sessions.snapshot).count(), 3);
        assert_eq!(ws.sessions.snapshot["tabs"].as_array().unwrap().len(), 4);
        assert!(ws.error.is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_close_cancel_and_confirmation_recheck_visibility(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            seed_background(ws);
            cx.notify();
        });
        w.render_frame(cx);
        w.hover("background-bg-ssh-01", cx);
        w.render_frame(cx);
        w.click("background-close-bg-ssh-01", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert_eq!(view.read(cx).sessions.pending_opens, 0);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(view.read(cx).library_rows("").len(), 4);
        w.hover("background-bg-ssh-01", cx);
        w.render_frame(cx);
        w.click("background-close-bg-ssh-01", cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.sessions.snapshot["tabs"][0]["isBackground"] = false.into();
            assert!(!ws.background_can_execute(Action::Close, "bg-ssh-01"));
            cx.notify();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.click("ok", cx);
        view.read(cx)
            .store
            .runtime
            .block_on(tokio::task::yield_now());
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        let ws = view.read(cx);
        let state = ws.store.app.state::<WorkspaceState>();
        assert_eq!(state.tabs.try_read().unwrap().len(), 4);
        assert_eq!(ws.sessions.pending_opens, 0);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_close_only_removes_the_confirmed_session(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            seed_background(ws);
            cx.notify();
        });
        w.render_frame(cx);
        w.hover("background-bg-telnet-03", cx);
        w.render_frame(cx);
        w.click("background-close-bg-telnet-03", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        let ws = view.read(cx);
        ws.sessions.snapshot["tabs"]
            .as_array()
            .is_some_and(|tabs| tabs.len() == 3)
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.page, Page::Background);
        let tabs = ws.store.app.state::<WorkspaceState>();
        let tabs = tabs.tabs.try_read().unwrap();
        assert_eq!(tabs.len(), 3);
        assert!(tabs.iter().any(|t| t.id == "bg-ssh-01"));
        assert!(!tabs.iter().any(|t| t.id == "bg-telnet-03"));
        assert!(ws.sessions.active.is_none());
        assert!(ws.error.is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_search_follows_home_identity_and_clears_on_page_exit(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    let first = cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        let home = view.update(cx, |ws, cx| {
            ws.set_background_fixture();
            ws.navigate(Page::Background, cx);
            ws.sessions.home
        });
        w.render_frame(cx);
        w.click("manager-search", cx);
        w.input("backup", cx);
        home
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("background-bg-sync-02");
        assert!(w.try_find("background-bg-ssh-01").is_none());
        view.update(cx, |ws, cx| {
            ws.new_home(cx);
            ws.navigate(Page::Background, cx);
            assert_ne!(ws.sessions.home, first);
        });
        w.render_frame(cx);
        w.find("background-bg-ssh-01");
        w.click("manager-search", cx);
        w.input("legacy", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("background-bg-telnet-03");
        assert!(w.try_find("background-bg-sync-02").is_none());
        view.update(cx, |ws, cx| {
            ws.sessions.home = first;
            ws.navigate(Page::Background, cx);
        });
        w.render_frame(cx);
        w.find("background-bg-sync-02");
        assert!(w.try_find("background-bg-telnet-03").is_none());
        view.update(cx, |ws, cx| ws.navigate(Page::Overview, cx));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).library.background_searches.len(), 1);
        view.update(cx, |ws, cx| ws.navigate(Page::Background, cx));
        w.render_frame(cx);
        w.find("background-bg-sync-02");
        w.find("background-bg-telnet-03");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_missing_target_reports_failure_without_leaving_home(cx: &mut TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1440.), px(800.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            // Leave the runtime empty to model a session closed elsewhere
            // immediately before the stale list dispatches its attach command.
            ws.set_background_fixture();
            ws.store.locked = true;
            for action in [Action::Attach, Action::Reconnect, Action::Close] {
                ws.library_action(action, "bg-telnet-03", w, cx);
            }
            assert_eq!(ws.sessions.pending_opens, 0);
            assert!(!w.has_active_dialog(cx));
            ws.store.locked = false;
            assert!(!ws.background_can_execute(Action::Reconnect, "bg-sync-02"));
            ws.sessions.snapshot["tabs"][3]["id"] = "temporary-ssh-demo".into();
            assert!(!ws.background_can_execute(Action::Reconnect, "temporary-ssh-demo"));
            cx.notify();
        });
        w.render_frame(cx);
        w.click("background-bg-telnet-03", cx);
        assert_eq!(view.read(cx).sessions.pending_opens, 1);
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert!(
            ws.error
                .as_deref()
                .is_some_and(|error| error.contains("bg-telnet-03"))
        );
        assert_eq!(ws.page, Page::Background);
        assert!(ws.sessions.active.is_none());
        assert_eq!(ws.library_rows("").len(), 4);
    });
    std::fs::remove_dir_all(root).unwrap();
}
