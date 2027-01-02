use fileterm_lib::services::action_review::{
    ActionApprovalDecision, ActionApprovalDetails, ActionApprovalSource,
    request_action_approval_with_id,
};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

#[gpui_kit::test]
fn lock_hides_review_clears_consent_and_allows_expiry(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.has_lock_password = true;
            ws.queue_approval(
                json!({
                    "source":"mcp","requestId":"locked","title":"Review",
                    "requiresRiskAcknowledgement":true
                }),
                w,
                cx,
            );
        });
        w.render_frame(cx);
        w.click("approval-risk", cx);
        view.update(cx, |ws, cx| {
            assert!(ws.approvals[0].allowed());
            ws.lock(w, cx);
            assert!(!ws.approvals[0].acknowledged);
            let locked = ws.approvals[0].focus.clone();
            ws.resolve_approval(&locked, false, w, cx);
            assert!(!ws.approvals[0].busy);
        });
        w.render_frame(cx);
        assert!(w.try_find("approval-confirm").is_none());
    });
    cx.run_until_parked();
    cx.executor().advance_clock(super::ACTION_APPROVAL_TIMEOUT);
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).store.locked);
        assert!(view.read(cx).approvals.is_empty());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn approvals_are_scoped_to_the_visible_request(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let app = cx.update(|_, cx| view.read(cx).store.app.clone());
    let mut request = std::pin::pin!(request_action_approval_with_id(
        &app,
        "first".into(),
        ActionApprovalSource::Cli,
        "test",
        ActionApprovalDetails {
            title: "Review".into(),
            summary: "Example".into(),
            target: Some("Local fixture".into()),
            details: Some("Example only".into()),
            destructive: true,
            requires_risk_acknowledgement: true,
        }
    ));
    let poll =
        |request: std::pin::Pin<
            &mut dyn Future<Output = Result<ActionApprovalDecision, fileterm_lib::AppError>>,
        >| { request.poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) };
    cx.update(|_, cx| {
        let _guard = view.read(cx).store.runtime.enter();
        assert!(poll(request.as_mut()).is_pending());
    });
    for (id, source) in [
        ("first", "cli"),
        ("ignored", "ai-copilot"),
        ("second", "mcp"),
    ] {
        let payload = json!({
            "requestId":id,"source":source,"title":"Review","requiresRiskAcknowledgement":true
        });
        app.emit("action:approval-request", payload).unwrap();
    }
    cx.run_until_parked();
    let first = cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).approvals.len(), 2);
        let ring = w.find("selection-indicator").bounds();
        assert_eq!(ring.size.width, super::unit(14.));
        assert_eq!(ring.size.height, super::unit(14.));
        w.press("enter", cx);
        w.click("approval-confirm", cx);
        assert!(!view.read(cx).approvals[0].busy);
        w.click("approval-risk", cx);
        w.render_frame(cx);
        assert!(view.read(cx).approvals[0].allowed());
        view.read(cx).approvals[0].focus.clone()
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(150));
    cx.update(|w, cx| {
        w.render_frame(cx);
        let dot = w.find("selection-dot").bounds();
        assert_eq!(dot.size.width, super::unit(7.));
        assert_eq!(dot.size.height, super::unit(7.));
        w.click("approval-confirm", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let _guard = view.read(cx).store.runtime.enter();
        assert!(matches!(
            poll(request.as_mut()),
            std::task::Poll::Ready(Ok(ActionApprovalDecision::Approved))
        ));
        drop(_guard);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            assert_eq!(ws.approvals[0].id, "second");
            assert!(!ws.approvals[0].allowed());
            ws.resolve_approval(&first, false, w, cx);
            assert!(!ws.approvals[0].busy);
        });
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).approvals.is_empty()));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn rejects_once_and_never_uses_the_command_as_the_target(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let app = cx.update(|_, cx| view.read(cx).store.app.clone());
    let mut request = std::pin::pin!(request_action_approval_with_id(
        &app,
        "cancel-me".into(),
        ActionApprovalSource::Cli,
        "test",
        ActionApprovalDetails {
            title: "Update notes".into(),
            summary: "Review a change".into(),
            target: Some("Demo SSH".into()),
            details: None,
            destructive: true,
            requires_risk_acknowledgement: false,
        },
    ));
    let mut task = std::task::Context::from_waker(std::task::Waker::noop());
    cx.update(|_, cx| {
        let _guard = view.read(cx).store.runtime.enter();
        assert!(request.as_mut().poll(&mut task).is_pending());
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("approval-card").bounds().size.width,
            super::unit(540.)
        );
        assert_eq!(
            w.find("approval-confirm").bounds().size.height,
            super::unit(32.)
        );
        assert!(w.try_find("approval-target").is_some());
        assert!(w.try_find("approval-command").is_none());
        assert!(w.try_find("approval-risk").is_none());
        let source = w.find("approval-source").bounds();
        assert_eq!(source.size.height, super::unit(22.));
        assert!(source.size.width >= super::unit(42.));
        w.press("enter", cx);
        assert!(view.read(cx).approvals[0].allowed());
        w.click("approval-cancel", cx);
        view.update(cx, |ws, cx| {
            assert!(ws.approvals[0].busy);
            let focus = ws.approvals[0].focus.clone();
            ws.resolve_approval(&focus, true, w, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).approvals.is_empty());
        let _guard = view.read(cx).store.runtime.enter();
        assert!(matches!(
            request.as_mut().poll(&mut task),
            std::task::Poll::Ready(Ok(ActionApprovalDecision::Rejected))
        ));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn stale_consent_and_timeout_cannot_cross_a_reused_request_id(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let data = json!({
        "requestId":"reused", "source":"mcp","title":"Review", "summary":"Safe summary",
        "params":{"password":"never-render"}, "requiresRiskAcknowledgement":true
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            for id in ["", " bad", "tab\tinside", &"x".repeat(201)] {
                ws.queue_approval(json!({"requestId":id,"source":"cli"}), w, cx);
            }
            ws.queue_approval(json!({"requestId":"foreign","source":"unknown"}), w, cx);
            assert!(ws.approvals.is_empty());
            ws.queue_approval(data.clone(), w, cx);
            ws.queue_approval(data.clone(), w, cx);
            assert_eq!(ws.approvals.len(), 1);
            assert!(ws.approvals[0].request.details.is_none());
            assert!(ws.approvals[0].request.target.is_none());
        });
        w.render_frame(cx);
        w.click("approval-risk", cx);
        view.update(cx, |ws, cx| {
            assert!(ws.approvals[0].allowed());
            let stale = ws.approvals[0].focus.clone();
            ws.finish_approval(&stale, w, cx);
            ws.queue_approval(data, w, cx);
            assert!(!ws.approvals[0].allowed());
            ws.resolve_approval(&stale, false, w, cx);
            assert!(!ws.approvals[0].busy);
            ws.finish_approval(&stale, w, cx);
            assert_eq!(ws.approvals.len(), 1);
        });
        w.render_frame(cx);
        w.click("approval-close", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).approvals.is_empty()));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn long_commands_scroll_without_resolving_and_busy_blocks_input(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.queue_approval(json!({
                "requestId":"long","source":"mcp","title":"Review","summary":"Synthetic command",
                "details":"example line\n".repeat(60),"requiresRiskAcknowledgement":true
            }),w,cx);
        });
        w.render_frame(cx);
        w.click("approval-command", cx);
        w.press("end", cx);
        let scroll = view.read(cx).approvals[0].command_scroll.clone();
        assert!(scroll.max_offset().y > super::unit(0.));
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);
        w.press("home", cx);
        assert_eq!(scroll.offset().y, super::unit(0.));
        let confirm = w.find("approval-confirm").bounds();
        assert!(w.try_find("approval-spinner").is_none());
        view.update(cx, |ws, cx| {
            ws.approvals[0].busy = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("approval-confirm").bounds(), confirm);
        assert!(w.try_find("approval-spinner").is_some());
        w.press("escape", cx);
        w.click("approval-risk", cx);
        w.click("approval-close", cx);
        w.click("approval-cancel", cx);
        w.click("approval-confirm", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let request = &view.read(cx).approvals[0];
        assert!(request.busy);
        assert!(!request.acknowledged);
    });
    std::fs::remove_dir_all(root).unwrap();
}
