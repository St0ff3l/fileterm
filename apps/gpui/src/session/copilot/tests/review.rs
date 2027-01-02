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
    approval_with_risk(id, command, "只读")
}

fn approval_with_risk(id: &str, command: &str, risk: &str) -> Value {
    json!({
        "requestId":id,"source":"ai-copilot","operation":"ai_copilot_execute_remote_command",
        "title":"Test","summary":"Synthetic review","target":"demo",
        "details":format!("工作目录：~\n风险：{risk}\n超时：30 秒\n命令：\n{command}"),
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
        let event = approval_with_risk("one", "example", "需要高权限");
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
        let before = w.find("review-approve-one").bounds();
        w.click("review-approve-one", cx);
        w.render_frame(cx);
        assert_eq!(w.find("review-approve-one").bounds(), before);
        w.find("review-risk-one");
        w.click("review-reject-one", cx);
        w.click("review-handoff-one", cx);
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
            let gate = chat
                .pending
                .as_mut()
                .unwrap()
                .reviews
                .get_mut("one")
                .unwrap();
            gate.expires = std::time::Instant::now();
            assert!(!gate.waiting() && !gate.expired());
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
        assert!(publish(
            &ws,
            &approval_with_risk("multi", multi, "可能破坏数据"),
            cx
        ));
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

#[gpui_kit::test]
fn approval_requires_exact_details_and_conflicting_duplicates_stay_reject_only(
    cx: &mut TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        for id in ["suffix", "cwd", "risk", "duplicate", "proposal"] {
            let exact = approval(id, "synthetic");
            let mut event = exact.clone();
            call(&chat, proposal(id, "synthetic", "read-only"), cx);
            match id {
                "suffix" => event = approval(id, "other line\nsynthetic"),
                "cwd" => {
                    event["details"] =
                        json!("工作目录：elsewhere\n风险：只读\n超时：30 秒\n命令：\nsynthetic")
                }
                "risk" => event = approval_with_risk(id, "synthetic", "风险未知"),
                "proposal" => call(&chat, proposal(id, "changed", "read-only"), cx),
                "duplicate" => {
                    assert!(publish(&ws, &exact, cx));
                    event["requiresRiskAcknowledgement"] = json!(true);
                }
                _ => unreachable!(),
            }
            assert!(publish(&ws, &event, cx));
            chat.update(cx, |chat, cx| {
                let ticket = chat.generation;
                let before = chat.decisions.len();
                let turn = chat.pending.as_ref().unwrap();
                assert!(!turn.review(id).unwrap().matches, "{id}");
                chat.acknowledge_risk(ticket, id, true, cx);
                chat.decide(ticket, id, Decision::Approve, cx);
                chat.decide(ticket, id, Decision::Handoff, cx);
                assert_eq!(chat.decisions.len(), before);
                chat.decide(ticket, id, Decision::Reject, cx);
                assert_eq!(chat.decisions[before], (id.into(), Decision::Reject));
            });
        }
    });
    cleanup(root);
}

#[gpui_kit::test]
fn handoff_feedback_uses_a_four_second_timer_and_does_not_follow_new_chat(cx: &mut TestAppContext) {
    use std::time::Duration;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat = cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        call(&chat, proposal("first", "synthetic", "read-only"), cx);
        assert!(publish(&ws, &approval("first", "synthetic"), cx));
        chat.update(cx, |chat, cx| {
            let ticket = chat.generation;
            chat.decide(ticket, "first", Decision::Handoff, cx);
            chat.resolved(ticket, "first", Decision::Handoff, false, cx);
            assert!(matches!(chat.report.handoff, Some((false, _))));
        });
        w.render_frame(cx);
        assert!(w.try_find("handoff-feedback").is_some());
        chat
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(3000));
    cx.update(|_, cx| {
        chat.update(cx, |chat, cx| {
            let ticket = chat.generation;
            chat.decide(ticket, "first", Decision::Handoff, cx);
            chat.consume(
                ticket,
                "stream",
                result("first", "executed-in-terminal"),
                cx,
            );
            chat.resolved(ticket, "first", Decision::Handoff, false, cx);
            assert!(matches!(chat.report.handoff, Some((true, _))));
        })
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(3999));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("handoff-feedback").is_some());
    });
    cx.executor().advance_clock(Duration::from_millis(2));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("handoff-feedback").is_none());
        chat.update(cx, |chat, cx| {
            chat.stop(cx);
            chat.handoff_feedback(true, cx);
        });
        w.render_frame(cx);
        w.click("new-chat", cx);
        assert!(chat.read(cx).report.handoff.is_none());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn workspace_bus_routes_copilot_review_without_resolving_it(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat = cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        ws.read(cx)
            .store
            .app
            .emit("action:approval-request", approval("bus", "example"))
            .unwrap();
        chat
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let chat = chat.read(cx);
        assert!(chat.pending.as_ref().unwrap().reviews.contains_key("bus"));
        assert!(chat.decisions.is_empty());
        assert!(ws.read(cx).approvals.is_empty());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn cancelled_stream_rejects_waiting_review_and_ignores_late_callbacks(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        let ticket = chat.read(cx).generation;
        call(&chat, proposal("pending", "test", "read-only"), cx);
        assert!(publish(&ws, &approval("pending", "test"), cx));
        chat.update(cx, |chat, cx| {
            chat.toggle_history(chat.zh, w, cx);
            assert!(chat.history.is_none());
            assert_eq!(chat.generation, ticket);
            assert!(!chat.consume(
                ticket,
                "stream",
                Event::Error {
                    code: "AI_REQUEST_CANCELLED".into(),
                    message: "cancelled".into(),
                    retryable: true,
                },
                cx
            ));
            chat.disconnected(ticket, "stream", cx);
            chat.decide(ticket, "pending", Decision::Approve, cx);
            assert!(chat.pending.is_none());
            assert!(chat.report.stopped && chat.error.is_none() && !chat.can_retry());
            assert_eq!(
                chat.decisions,
                [(String::from("pending"), Decision::Reject)]
            );
            chat.toggle_history(chat.zh, w, cx);
            assert!(chat.history.is_some());
            chat.send(w, cx);
            assert!(chat.pending.is_none());
        });
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn tool_result_refreshes_only_the_live_windows_mode(cx: &mut TestAppContext) {
    use fileterm_lib::{
        commands as api,
        services::ai::{SetAiCopilotModeInput, SetAiDangerousCommandRestrictionsInput},
    };
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = streaming(&ws, w, cx);
        call(&chat, proposal("first", "test", "read-only"), cx);
        chat.update(cx, |chat, cx| {
            let ticket = chat.generation;
            assert!(chat.restricted);
            api::app_set_ai_dangerous_command_restrictions(
                chat.window_label.clone(),
                SetAiDangerousCommandRestrictionsInput { enabled: false },
            )
            .unwrap();
            assert!(!chat.consume(ticket, "stale", result("first", "executed"), cx));
            assert!(chat.restricted);
            assert!(chat.consume(ticket, "stream", result("first", "executed"), cx));
            assert!(!chat.restricted && chat.mode_current());
        });
        call(&chat, proposal("second", "test", "read-only"), cx);
        call(&chat, proposal("pending", "other", "read-only"), cx);
        assert!(publish(&ws, &approval("pending", "other"), cx));
        chat.update(cx, |chat, cx| {
            let ticket = chat.generation;
            api::app_set_ai_copilot_mode(
                chat.window_label.clone(),
                SetAiCopilotModeInput {
                    mode: AiCopilotMode::PureConversation,
                    confirmed: false,
                },
            )
            .unwrap();
            assert!(!chat.consume(ticket, "stream", result("second", "executed"), cx));
            assert_eq!(chat.mode, AiCopilotMode::PureConversation);
            assert!(chat.pending.is_none() && chat.error.is_some());
            assert_eq!(chat.cancelled, ["stream"]);
            assert_eq!(
                chat.decisions,
                [(String::from("pending"), Decision::Reject)]
            );
            chat.new_conversation(&Default::default(), w, cx);
            assert!(!chat.consume(ticket, "stream", result("pending", "executed"), cx));
            assert!(chat.error.is_none() && chat.conversation.is_none());
        });
    });
    cx.run_until_parked();
    cleanup(root);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders pending, acknowledged and submitting tool approvals with Metal"]
fn mac_copilot_review_previews() {
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            let chat = streaming(view, w, cx);
            let data: Value =
                serde_json::from_str(include_str!("../../../visual/copilot_review.json")).unwrap();
            assert!(publish(view, &data["approval"], cx));
            call(
                &chat,
                serde_json::from_value(data["proposal"].clone()).unwrap(),
                cx,
            );
            let part = &chat.read(cx).pending.as_ref().unwrap().transcript.segments[0];
            let id = format!("tool-{}-tool-demo", part.id);
            for state in ["pending", "checked", "busy"] {
                match state {
                    "checked" => w.click("review-risk-demo", cx),
                    "busy" => w.click("review-approve-demo", cx),
                    _ => {}
                }
                crate::visual::region_previews::park_mouse(w, cx);
                w.render_frame(cx);
                w.find("review-approve-demo");
                let b = w.find(id.clone()).bounds();
                let scale = |p: gpui_kit::Pixels| (f32::from(p) * 1.25).round() as u32;
                let (x, y) = (scale(b.left()), scale(b.top()));
                let img = w.render_to_image().unwrap();
                image::imageops::crop_imm(&img, x, y, scale(b.right()) - x, scale(b.bottom()) - y)
                    .to_image()
                    .save(dir.join(format!("copilot-review-{state}.png")))
                    .unwrap();
            }
            assert_eq!(
                chat.read(cx).decisions,
                [("demo".into(), Decision::Approve)]
            );
        })
        .unwrap();
    }));
}
