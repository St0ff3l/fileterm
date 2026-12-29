use super::super::{Chat, review::Decision};
use super::{cleanup, preview, ready, request};
use fileterm_lib::services::ai::{AiCopilotMode, AiStreamEvent as Event, AiToolCallProposal};
use gpui_kit::{App, Entity, TestAppContext, Window, test::TestWindowExt};
use serde_json::{Value, json};

fn streaming(ws: &Entity<crate::Workspace>, w: &mut Window, cx: &mut App) -> Entity<Chat> {
    let chat = ready(ws, w, cx);
    chat.update(cx, |chat, cx| {
        chat.choose_mode(AiCopilotMode::SemiAutomatic, cx);
        chat.draft
            .update(cx, |s, cx| s.set_value("synthetic test", w, cx));
        chat.send(w, cx);
        let ticket = chat.generation;
        chat.preview_ready(ticket, Some(preview("review-context")), cx);
        chat.accept_preview(ticket, w, cx);
        assert!(chat.acknowledge(ticket, request(chat, "stream"), w, cx));
    });
    chat
}

fn proposal(id: &str, command: &str, risk: &str) -> AiToolCallProposal {
    serde_json::from_value(json!({
        "id":format!("tool-{id}"),"toolName":"fileterm_execute_remote_command",
        "command":command, "target":preview("synthetic").target, "risk":risk,
        "approvalRequestId":id,"explanation":"synthetic tool activity"
    }))
    .unwrap()
}

fn approval(id: &str, command: &str) -> Value {
    json!({
        "requestId":id,"source":"ai-copilot","operation":"ai_copilot_execute_remote_command",
        "title":"Test","summary":"Synthetic review","target":"demo",
        "details":format!("工作目录：~\n风险：合成\n超时：60 秒\n命令：\n{command}"),
        "destructive":false,"requiresRiskAcknowledgement":false
    })
}

fn publish(ws: &Entity<crate::Workspace>, data: &Value, cx: &mut App) -> bool {
    ws.update(cx, |ws, cx| ws.copilot_approval(data, cx))
}

fn call(chat: &Entity<Chat>, proposal: AiToolCallProposal, cx: &mut App) {
    chat.update(cx, |chat, cx| {
        assert!(chat.consume(chat.generation, "stream", Event::ToolCall { proposal }, cx))
    });
}

fn result(id: &str, status: &str) -> Event {
    Event::ToolResult{result:serde_json::from_value(json!({
        "proposalId":format!("tool-{id}"), "status":status, "stdout":"fixture", "stderr":"synthetic warning",
        "exitCode":0, "durationMs":10, "outputTruncated":true
    })).unwrap()}
}

#[gpui_kit::test]
fn review_joins_event_and_proposal_requires_explicit_risk_and_retries_only_after_failure(
    cx: &mut TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        let ticket = chat.read(cx).generation;
        let event = approval("one", "example");
        assert!(publish(&ws, &event, cx));
        assert!(publish(&ws, &event, cx));
        w.render_frame(cx);
        assert!(w.try_find("review-approve-one").is_none());
        let item = proposal("one", "example", "privileged");
        call(&chat, item.clone(), cx);
        call(&chat, item, cx);
        chat.update(cx, |chat, cx| {
            assert_eq!(
                chat.pending
                    .as_ref()
                    .unwrap()
                    .transcript
                    .activities()
                    .count(),
                1
            );
            chat.decide(ticket, "one", Decision::Approve, cx);
            chat.decide(ticket, "one", Decision::Handoff, cx);
            assert!(chat.decisions.is_empty());
        });
        w.render_frame(cx);
        w.click("review-risk-one", cx);
        w.render_frame(cx);
        w.click("review-approve-one", cx);
        chat.update(cx, |chat, cx| {
            chat.decide(ticket, "one", Decision::Handoff, cx);
            chat.decide(ticket, "one", Decision::Reject, cx);
            assert_eq!(chat.decisions, [(String::from("one"), Decision::Approve)]);
            chat.resolved(ticket, "one", Decision::Approve, false, cx);
            chat.decide(ticket, "one", Decision::Approve, cx);
            assert_eq!(chat.decisions.len(), 1);
        });
        w.render_frame(cx);
        w.click("review-risk-one", cx);
        w.render_frame(cx);
        w.click("review-approve-one", cx);
        chat.update(cx, |chat, cx| {
            chat.resolved(ticket, "one", Decision::Approve, true, cx);
            chat.decide(ticket, "one", Decision::Handoff, cx);
            assert_eq!(chat.decisions.len(), 2);
            chat.consume(ticket, "stream", result("one", "input-required"), cx);
            chat.consume(ticket, "stream", result("one", "executed"), cx);
            chat.consume(ticket, "stream", result("one", "input-required"), cx);
            let item = chat
                .pending
                .as_ref()
                .unwrap()
                .transcript
                .activities()
                .next()
                .unwrap();
            assert_eq!(item.result.as_ref().unwrap().status, "executed");
        });
        assert!(publish(&ws, &event, cx));
        w.render_frame(cx);
        assert!(w.try_find("review-approve-one").is_none());
        chat.update(cx, |chat, cx| chat.stop(cx));
        assert_eq!(chat.read(cx).decisions.len(), 2);
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn wrong_sources_commands_expired_or_retargeted_gates_cannot_execute(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        let ticket = chat.read(cx).generation;
        for (field, value) in [
            ("source", json!("mcp")),
            ("source", json!("cli")),
            ("operation", json!("unrelated")),
            ("requestId", json!(" ")),
            ("requestId", json!("x\ny")),
            ("requiresRiskAcknowledgement", Value::Null),
        ] {
            let mut data = approval("a", "test");
            data[field] = value;
            assert!(!publish(&ws, &data, cx));
        }
        call(&chat, proposal("a", "test", "read-only"), cx);
        w.render_frame(cx);
        assert!(w.try_find("review-approve-a").is_none());
        assert!(publish(&ws, &approval("a", "different"), cx));
        let mut old = proposal("b", "test", "read-only");
        old.target.session_revision = "3".into();
        call(&chat, old, cx);
        assert!(publish(&ws, &approval("b", "test"), cx));
        let mut wrong_target = approval("c", "test");
        wrong_target["target"] = json!("other");
        assert!(publish(&ws, &wrong_target, cx));
        call(&chat, proposal("c", "test", "read-only"), cx);
        assert!(publish(&ws, &approval("d", "test"), cx));
        call(&chat, proposal("d", "test", "read-only"), cx);
        chat.update(cx, |chat, cx| {
            chat.pending
                .as_mut()
                .unwrap()
                .reviews
                .get_mut("d")
                .unwrap()
                .expires = std::time::Instant::now();
            for id in ["a", "b", "c", "d"] {
                chat.decide(ticket, id, Decision::Approve, cx);
                chat.decide(ticket, id, Decision::Handoff, cx);
            }
            assert!(chat.decisions.is_empty());
            chat.decide(ticket, "a", Decision::Reject, cx);
            chat.resolved(ticket, "a", Decision::Reject, true, cx);
            chat.stop(cx);
            assert_eq!(
                chat.decisions,
                [
                    (String::from("a"), Decision::Reject),
                    (String::from("c"), Decision::Reject)
                ]
            );
        });
        assert!(!publish(&ws, &approval("late", "test"), cx));
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn visible_terminal_handoff_is_single_use_and_multiline_is_rejected(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        let ticket = chat.read(cx).generation;
        call(&chat, proposal("single", "synthetic", "read-only"), cx);
        let mut event = approval("single", "synthetic");
        event["requiresRiskAcknowledgement"] = json!(true);
        assert!(publish(&ws, &event, cx));
        w.render_frame(cx);
        w.click("review-risk-single", cx);
        w.render_frame(cx);
        w.click("review-handoff-single", cx);
        chat.update(cx, |chat, cx| {
            chat.decide(ticket, "single", Decision::Approve, cx);
            assert_eq!(
                chat.decisions,
                [(String::from("single"), Decision::Handoff)]
            );
            chat.consume(
                ticket,
                "stream",
                result("single", "executed-in-terminal"),
                cx,
            );
            chat.resolved(ticket, "single", Decision::Handoff, false, cx);
            assert!(chat.error.is_none());
        });
        let multi = "first\nsecond";
        call(&chat, proposal("multi", multi, "destructive"), cx);
        assert!(publish(&ws, &approval("multi", multi), cx));
        chat.update(cx, |chat, cx| {
            chat.acknowledge_risk(ticket, "multi", true, cx);
            chat.decide(ticket, "multi", Decision::Handoff, cx);
            chat.acknowledge_risk(ticket, "multi", false, cx);
            assert_eq!(chat.decisions.len(), 1);
        });
        w.render_frame(cx);
        w.click("review-reject-multi", cx);
        assert_eq!(
            chat.read(cx).decisions[1],
            (String::from("multi"), Decision::Reject)
        );
        chat.update(cx, |chat, cx| {
            chat.resolved(ticket, "multi", Decision::Reject, true, cx);
            chat.consume(ticket, "stream", result("multi", "rejected"), cx);
            chat.stop(cx);
            assert_eq!(chat.decisions.len(), 2);
        });
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn pending_review_is_dismissed_on_switch_close_or_lock_and_cannot_be_replayed(
    cx: &mut TestAppContext,
) {
    for action in ["switch", "lock", "close", "split"] {
        let (ws, view, root) = crate::visual::open_workspace(cx);
        let (chat, ticket) = view.update(|w, cx| {
            let chat = streaming(&ws, w, cx);
            let ticket = chat.read(cx).generation;
            let event = approval("pending", "test");
            assert!(publish(&ws, &event, cx));
            call(&chat, proposal("pending", "test", "read-only"), cx);
            assert!(chat.read(cx).decisions.is_empty());
            ws.update(cx, |ws, cx| {
                match action {
                    "switch" => ws.sessions.active = None,
                    "split" => {
                        ws.sessions
                            .pending_panes
                            .insert("terminal-demo".into(), "other".into());
                    }
                    "lock" => {
                        ws.store.has_lock_password = true;
                        ws.lock(w, cx)
                    }
                    _ => ws.sessions.clear_copilot(),
                }
                cx.notify();
            });
            chat.update(cx, |chat, cx| {
                chat.decide(ticket, "pending", Decision::Approve, cx);
                assert!(
                    chat.decisions
                        .iter()
                        .all(|(_, choice)| *choice == Decision::Reject)
                );
            });
            (chat, ticket)
        });
        view.run_until_parked();
        view.update(|_, cx| {
            assert!(!publish(&ws, &approval("pending", "test"), cx));
            chat.update(cx, |chat, cx| {
                chat.decide(ticket, "pending", Decision::Approve, cx);
                chat.resolved(ticket, "pending", Decision::Reject, false, cx);
                assert!(chat.pending.is_none());
                assert_eq!(chat.cancelled, ["stream"]);
                assert_eq!(
                    chat.decisions,
                    [(String::from("pending"), Decision::Reject)]
                );
            });
        });
        cleanup(root);
    }
}
