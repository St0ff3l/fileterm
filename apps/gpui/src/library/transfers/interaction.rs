use super::*;
use gpui_kit::{App, Entity, px, size, test::TestWindowExt};
use serde_json::json;

fn show(view: &Entity<Workspace>, name: &str, w: &mut Window, cx: &mut App) {
    let fixtures: Value =
        serde_json::from_str(include_str!("../../visual/transfer_regions.json")).unwrap();
    view.update(cx, |ws, cx| {
        ws.navigate(Page::Transfers, cx);
        ws.preview_transfer_tasks(fixtures[name].clone(), cx);
    });
    w.render_frame(cx);
    if w.try_find("transfer-center").is_none() {
        w.click("session-transfers", cx);
        w.render_frame(cx);
    }
    w.find("transfer-center");
}

#[gpui_kit::test]
fn independent_actions_release_after_error_and_allow_retry(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        show(&view, "active", w, cx);
        w.find("queue-progress-up");
        assert!(w.try_find("queue-progress-stream").is_none());
        w.click("queue-Pause-up", cx);
        w.click("queue-Discard-stream", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(w.find("queue-Pause-up").disabled(), Some(true));
        assert_eq!(w.find("queue-Discard-stream").disabled(), Some(true));
        view.update(cx, |ws, cx| {
            assert_eq!(ws.library.transfers.pending["up"], Action::Pause);
            assert_eq!(ws.library.transfers.pending["stream"], Action::Discard);
            ws.finish_transfer_action(vec!["up".into()], Err("test pause error".into()), cx);
            assert_eq!(ws.error.as_deref(), Some("test pause error"));
            ws.error = None;
        });
        w.render_frame(cx);
        assert_ne!(w.find("queue-Pause-up").disabled(), Some(true));
        assert_eq!(w.find("queue-Discard-stream").disabled(), Some(true));
        w.click("queue-Pause-up", cx);
        assert_eq!(view.read(cx).library.transfers.pending.len(), 2);
        show(&view, "recovery", w, cx);
        assert_eq!(w.find("clear-transfer-history").disabled(), Some(true));
        w.click("queue-Discard-old", cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(
            view.read(cx).library.transfers.pending["old"],
            Action::Discard
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn force_discard_defaults_to_cancel_and_rechecks_task(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    for case in ["cancel", "stale", "closed", "confirm"] {
        cx.update(|w, cx| {
            show(&view, "warning", w, cx);
            w.click("queue-ForceDiscard-stale", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(view.read(cx).library.transfers.pending.is_empty());
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            if case == "cancel" {
                w.press("enter", cx);
                return;
            }
            view.update(cx, |ws, _| match case {
                "stale" => ws.sessions.snapshot["transfers"][0]["cleanupPending"] = false.into(),
                "closed" => ws.library.transfers.open = false,
                _ => {}
            });
            w.click("ok", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert_eq!(
                view.read(cx)
                    .library
                    .transfers
                    .pending
                    .get("stale")
                    .copied(),
                (case == "confirm").then_some(Action::ForceDiscard),
                "{case}"
            );
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn clear_only_visible_history_and_keep_busy_width(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    for (zh, scale, width) in [
        (true, 1., 640.),
        (false, 1.25, 1280.),
        (true, 1.5, 1280.),
        (false, 2., 640.),
    ] {
        cx.simulate_scale_factor_change(scale);
        cx.simulate_resize(size(px(width), px(820.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, _| ws.zh = zh);
            show(&view, "history", w, cx);
            w.click("tasks-completed", cx);
            w.render_frame(cx);
            w.find("queue-name-failed");
            assert!(w.try_find("queue-name-queued").is_none());
            let clear = "clear-transfer-history";
            let before = w.find(clear).bounds();
            w.click(clear, cx);
            w.render_frame(cx);
            assert_eq!(w.find(clear).bounds(), before);
            assert_eq!(w.find(clear).disabled(), Some(true));
            assert_eq!(
                view.read(cx).library.transfers.pending,
                HashMap::from([("done".into(), Action::Clear)])
            );
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["transfers"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":"late","status":"done"}));
                ws.run_transfer(Action::Clear, vec!["late".into()], cx);
                assert!(!ws.library.transfers.pending.contains_key("late"));
            });
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn desktop_sessions_open_their_own_transfers(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w,cx|{
        crate::visual::connected_workspace(&view,w,cx);
        for protocol in ["rdp","vnc"]{
            view.update(cx,|ws,cx|{
                ws.sessions.tabs[0]["sessionType"]=protocol.into();
                ws.store.profiles[0]["type"]=protocol.into();
                ws.preview_transfer_tasks(json!([{"id":"own","name":"file","tabId":"terminal-demo","direction":"download","status":"done"}]),cx);
            });
            w.render_frame(cx);
            w.click("session-transfers",cx);
            w.render_frame(cx);
            w.find("queue-name-own");
            w.click("close-transfer-center",cx);
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn clear_retry_preserves_progress_received_before_the_reply(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        show(&view, "history", w, cx);
        let clear = "clear-transfer-history";
        w.click(clear, cx);
        view.update(cx, |ws, cx| {
            assert_eq!(ws.library.transfers.pending["done"], Action::Clear);
            ws.finish_transfer_action(vec!["done".into()], Err("clear failed".into()), cx);
            assert_eq!(ws.error.take().as_deref(), Some("clear failed"));
            assert!(ws.transfer_by_id("done").is_some());
        });
        w.render_frame(cx);
        w.click(clear, cx);
        view.update(cx, |ws, cx| {
            assert_eq!(ws.library.transfers.pending["done"], Action::Clear);
            ws.sessions.snapshot["workspaceRevision"] = 10.into();
            let mut reply = ws.sessions.snapshot.clone();
            reply["workspaceRevision"] = 11.into();
            let tasks = reply["transfers"].as_array_mut().unwrap();
            tasks.retain(|t| t["id"] != "done");
            let mut progress = tasks.iter().find(|t| t["id"] == "queued").unwrap().clone();
            progress["updatedAt"] = (progress["updatedAt"].as_u64().unwrap() + 1).into();
            progress["status"] = "running".into();
            ws.update_transfer(progress.clone(), cx);
            ws.finish_transfer_action(vec!["done".into()], Ok(reply), cx);
            assert!(ws.library.transfers.pending.is_empty());
            assert!(ws.transfer_by_id("done").is_none());
            assert_eq!(ws.transfer_by_id("queued"), Some(&progress));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn closing_and_reopening_keeps_inflight_action_locked(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        show(&view, "active", w, cx);
        w.click("queue-Pause-up", cx);
        w.render_frame(cx);
        assert_eq!(w.find("queue-Pause-up").disabled(), Some(true));
        w.click("close-transfer-center", cx);
        w.click("session-transfers", cx);
        w.render_frame(cx);
        assert_eq!(w.find("queue-Pause-up").disabled(), Some(true));
        assert_eq!(view.read(cx).library.transfers.pending["up"], Action::Pause);
        view.update(cx, |ws, cx| {
            ws.finish_transfer_action(vec!["up".into()], Err("synthetic failure".into()), cx);
        });
        w.render_frame(cx);
        assert_ne!(w.find("queue-Pause-up").disabled(), Some(true));
        w.click("queue-Pause-up", cx);
        assert_eq!(view.read(cx).library.transfers.pending["up"], Action::Pause);
        show(&view, "history", w, cx);
        w.click("clear-transfer-history", cx);
        w.render_frame(cx);
        w.click("close-transfer-center", cx);
        w.click("session-transfers", cx);
        w.render_frame(cx);
        assert_eq!(w.find("clear-transfer-history").disabled(), Some(true));
        assert_eq!(
            view.read(cx).library.transfers.pending["done"],
            Action::Clear
        );
        view.update(cx, |ws, cx| {
            ws.finish_transfer_action(vec!["done".into()], Err("synthetic failure".into()), cx);
        });
        w.render_frame(cx);
        assert_ne!(w.find("clear-transfer-history").disabled(), Some(true));
    });
    std::fs::remove_dir_all(root).unwrap();
}
