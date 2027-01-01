use super::connections;
use crate::{
    Page,
    visual::{open_workspace, run_until},
};
use gpui_kit::{component::WindowExt, px, size, test::TestWindowExt};
use std::{fs, time::Duration};

#[gpui_kit::test]
fn submit_retries_unspent_plan_and_reloads_only_the_checked_profiles(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1040.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            let text=serde_json::json!([
            {"name":"Selected","host":"target.example","type":"ssh","username":"test","port":22},
            {"name":"Excluded","host":"skip.example","type":"ssh","username":"skip","port":22}
        ]).to_string();
            let plan = ws
                .store
                .runtime
                .block_on(connections::create_import_plan(
                    &ws.store.app,
                    &text,
                    "demo.json",
                ))
                .unwrap();
            ws.preview_import(plan, w, cx);
        })
    });
    cx.run_until_parked();
    // Fail transfer hydration before the import service consumes the plan.
    let journal = root.join("transfers.db");
    let backup = root.join("fixture-backup.db");
    cx.update(|_, cx| {
        let app = &view.read(cx).store.app;
        assert_eq!(fileterm_lib::storage::storage_root(app).unwrap(), root);
        let state = app.state::<super::WorkspaceState>();
        *state.transfer_journal_loaded.try_lock().unwrap() = false;
    });
    if journal.exists() {
        fs::rename(&journal, &backup).unwrap();
    }
    fs::create_dir(&journal).unwrap();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("import-detail", 1usize), cx);
        w.render_frame(cx);
        w.click("ok", cx);
        w.render_frame(cx);
        for id in ["ok", "cancel", "import-close"] {
            assert_eq!(w.find(id).disabled(), Some(true));
        }
        w.press("escape", cx);
        assert!(w.has_active_dialog(cx));
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        !view.read(cx).manager.exchanging
    });
    fs::remove_dir(&journal).unwrap();
    if backup.exists() {
        fs::rename(&backup, &journal).unwrap();
    }
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("import-error");
        assert_eq!(view.read(cx).store.profiles.len(), 3);
        assert_eq!(
            w.find(("connection-import-item", 1usize)).checked(),
            Some(false)
        );
        assert_ne!(w.find("ok").disabled(), Some(true));
        w.click("ok", cx);
        assert!(view.read(cx).manager.exchanging);
    });
    run_until(&view, cx, Duration::from_secs(5), |w, cx| {
        !w.has_active_dialog(cx)
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert!(!ws.manager.exchanging);
        assert_eq!(ws.store.profiles.len(), 4);
        assert!(ws.store.profiles.iter().any(|p| p["name"] == "Selected"));
        assert!(!ws.store.profiles.iter().any(|p| p["name"] == "Excluded"));
        assert!(ws.error.as_deref().unwrap().contains("新增 1"));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn spent_plan_preserves_selection_and_cannot_be_replayed(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1040.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            ws.preview_import(
                serde_json::from_str(include_str!("../../visual/import_regions.json")).unwrap(),
                w,
                cx,
            );
        })
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("import-detail", 0usize), cx);
        w.render_frame(cx);
        w.click("ok", cx);
        assert!(view.read(cx).manager.exchanging);
    });
    run_until(&view, cx, Duration::from_secs(5), |_, cx| {
        !view.read(cx).manager.exchanging
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("import-error").is_some());
        assert_eq!(
            w.find(("connection-import-item", 0usize)).checked(),
            Some(false)
        );
        assert_eq!(w.find("ok").disabled(), Some(true));
        assert_eq!(view.read(cx).store.profiles.len(), 3);
        w.click("cancel", cx);
        assert!(!w.has_active_dialog(cx));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn manager_feedback_stays_in_the_source_window_and_expires(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.open_manager_window(Page::Connections, w, cx)
        })
    });
    cx.run_until_parked();
    let child = cx.update(|_, cx| view.read(cx).forms[0].handle.unwrap());
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.exchange_notice(child, "test".into(), cx));
        w.render_frame(cx);
        assert!(view.read(cx).error.is_none());
        assert!(w.try_find("status-message").is_none());
    });
    cx.run_until_parked();
    for visible in [true, false] {
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    assert_eq!(w.try_find("status-message").is_some(), visible);
                })
                .unwrap()
        });
        if visible {
            cx.executor().advance_clock(Duration::from_secs(16));
            cx.run_until_parked();
        }
    }
    fs::remove_dir_all(root).unwrap();
}
