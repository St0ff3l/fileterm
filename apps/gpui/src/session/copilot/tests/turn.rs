use super::{cleanup, preview, ready, request};
use fileterm_lib::services::ai::{AiCopilotMode as Mode, AiMessageRole, AiStreamEvent as Event};
use gpui_kit::{TestAppContext, test::TestWindowExt};
use serde_json::json;

#[gpui_kit::test]
fn mode_restoration_never_enables_full_auto_and_preview_requires_one_fresh_confirmation(
    cx: &mut TestAppContext,
) {
    use fileterm_lib::commands as api;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat = cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        chat.update(cx, |chat, cx| {
            let app = chat.app.clone();
            let key = "ai-copilot.last-mode.v1".to_string();
            api::app_set_ui_state_item(app.clone(), key.clone(), "fully-automatic".into()).unwrap();
            chat.restore_mode();
            chat.choose_mode(Mode::FullyAutomatic, cx);
            assert_eq!(chat.mode, Mode::PureConversation);
            assert!(!chat.attach && chat.restricted);
            chat.choose_mode(Mode::SemiAutomatic, cx);
            assert_eq!(
                api::app_get_ui_state_item(app, key).unwrap().as_deref(),
                Some("semi-automatic")
            );
            chat.change_attach(cx);
            assert!(chat.attach && chat.mode_current());
            chat.draft
                .update(cx, |s, cx| s.set_value("synthetic", w, cx));
            chat.send(w, cx);
            assert!(chat.pending.is_some());
            chat.choose_mode(Mode::PureConversation, cx);
            assert_eq!(chat.mode, Mode::SemiAutomatic);
            let ticket = chat.generation;
            chat.preview_ready(ticket, Some(preview("cancel")), cx);
            assert!(chat.submitted.is_empty());
        });
        w.render_frame(cx);
        assert!(w.try_find("chat-preview-send").is_some());
        w.click("chat-preview-cancel", cx);
        assert!(chat.read(cx).pending.is_none());
        chat.update(cx, |chat, cx| {
            assert_eq!(chat.draft.read(cx).value().to_string(), "synthetic");
            chat.send(w, cx);
            chat.preview_ready(chat.generation, Some(preview("once")), cx);
        });
        w.render_frame(cx);
        w.click("chat-preview-send", cx);
        chat.update(cx, |chat, cx| {
            chat.accept_preview(chat.generation, w, cx);
            assert_eq!(chat.submitted.len(), 1);
            assert_eq!(
                chat.submitted[0].context_snapshot_id.as_deref(),
                Some("once")
            );
            assert_eq!(chat.submitted[0].mode, Mode::SemiAutomatic);
            chat.stop(cx);
            chat.send(w, cx);
            chat.preview_ready(chat.generation, Some(preview("once")), cx);
            assert!(chat.pending.is_none() && chat.error.is_some());
            assert_eq!(chat.submitted.len(), 1);
        });
        chat
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(chat.read(cx).submitted.len(), 1));
    cleanup(root);
}

#[gpui_kit::test]
fn late_expired_or_retargeted_context_never_consumes_the_draft(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat = cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        w.click("chat-reference", cx);
        chat.update(cx, |chat, cx| {
            assert!(chat.attach);
            chat.draft.update(cx, |d, cx| d.set_value("keep", w, cx));
            chat.send(w, cx);
            let old = chat.generation;
            chat.stop(cx);
            chat.send(w, cx);
            let live = chat.generation;
            chat.preview_ready(old, Some(preview("late")), cx);
            chat.accept_preview(old, w, cx);
            assert!(chat.pending.is_some());
            chat.preview_ready(live, None, cx);
            assert!(chat.pending.is_none() && chat.error.is_some());
            let mut expired = preview("expired");
            expired.expires_at = "1".into();
            let mut moved = preview("other");
            moved.target.root_tab_id = "other".into();
            for invalid in [expired, moved, preview("")] {
                chat.send(w, cx);
                chat.preview_ready(chat.generation, Some(invalid), cx);
                assert!(chat.pending.is_none() && chat.error.is_some());
            }
            chat.send(w, cx);
            chat.preview_ready(chat.generation, Some(preview("first")), cx);
            chat.draft.update(cx, |d, cx| d.set_value("changed", w, cx));
            chat.accept_preview(chat.generation, w, cx);
            assert!(chat.pending.is_none());
            chat.send(w, cx);
            chat.preview_ready(chat.generation, Some(preview("second")), cx);
            if let super::super::request::Phase::Review(preview) =
                &mut chat.pending.as_mut().unwrap().phase
            {
                preview.expires_at = "2".into();
            }
            chat.accept_preview(chat.generation, w, cx);
            assert!(chat.pending.is_none() && chat.submitted.is_empty());
            chat.send(w, cx);
            chat.preview_ready(chat.generation, Some(preview("changed")), cx);
        });
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("5");
            cx.notify();
        });
        chat
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        chat.update(cx, |chat, cx| {
            chat.accept_preview(chat.generation, w, cx);
            assert!(chat.pending.is_none() && chat.submitted.is_empty());
            assert_eq!(chat.draft.read(cx).value().to_string(), "changed");
        })
    });
    cleanup(root);
}

#[gpui_kit::test]
fn compact_header_and_composer_fit_the_narrow_wing_and_disable_missing_context(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{px, size};
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        for (compact, height) in [(false, 48.), (true, 36.)] {
            ws.update(cx, |ws, cx| {
                ws.set_preference(json!({"compactTabBar":compact}), w, cx)
            });
            w.render_frame(cx);
            let header = w.find("copilot-header").bounds();
            assert_eq!(header.size.height, px(height));
            assert_eq!(w.find("chat-guard-dock").bounds().size.height, px(24.));
            assert_eq!(w.find("chat-reference").bounds().size.height, px(26.));
            let mode = w.find("chat-mode").bounds();
            assert!(mode.right() + px(20.) < w.find("send-message").bounds().left());
            let mut start = header.left();
            for id in [
                "chat-provider",
                "chat-model",
                "chat-reasoning",
                "chat-mode",
                "send-message",
            ] {
                let control = w.find(id).bounds();
                assert!(
                    control.size.width >= px(20.)
                        && control.left() >= start
                        && control.right() <= header.right(),
                    "{id} {control:?} {header:?}"
                );
                start = control.right();
            }
        }
        chat.update(cx, |chat, cx| {
            chat.choose_mode(Mode::SemiAutomatic, cx);
            chat.draft.update(cx, |s, cx| s.set_value("draft", w, cx));
        });
        w.render_frame(cx);
        w.click("send-message", cx);
        w.render_frame(cx);
        assert!(
            chat.read(cx)
                .pending
                .as_ref()
                .is_some_and(|t| t.in_preview())
        );
        w.click("stop-message", cx);
        w.render_frame(cx);
        assert!(chat.read(cx).pending.is_none());
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("");
            cx.notify();
        });
        w.render_frame(cx);
        w.click("send-message", cx);
        w.render_frame(cx);
        assert!(chat.read(cx).pending.is_none() && chat.read(cx).error.is_none());
        chat.update(cx, |chat, cx| {
            chat.send(w, cx);
            assert!(chat.error.is_some() && chat.pending.is_none() && chat.submitted.is_empty());
        });
        chat.update(cx, |chat, cx| {
            chat.provider.as_mut().unwrap().name = "Provider with a long display name".into();
            chat.model = Some("model-with-a-long-version-and-deployment-name".into());
            cx.notify();
        });
        w.render_frame(cx);
        let mode = w.find("chat-mode").bounds();
        assert!(w.find("chat-model").bounds().right() < mode.left());
        assert!(mode.right() < w.find("send-message").bounds().left());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn blank_chat_keeps_model_and_effective_reasoning_matches_storage_and_request(
    cx: &mut TestAppContext,
) {
    use fileterm_lib::{
        commands as api,
        services::ai::{AiProviderKind, AiReasoningEffort as Effort},
    };
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        chat.update(cx, |chat, cx| {
            chat.model = Some("second".into());
            chat.effort = Effort::High;
            chat.draft
                .update(cx, |s, cx| s.set_value("discard this draft", w, cx));
            cx.notify();
        });
        w.render_frame(cx);
        w.click("new-chat", cx);
        w.render_frame(cx);
        chat.update(cx, |chat, cx| {
            assert!(chat.draft.read(cx).value().is_empty());
            assert_eq!(chat.model.as_deref(), Some("second"));
            assert_eq!(chat.selected_effort(), Some(Effort::High));
            chat.reconcile_catalog();
            assert_eq!(chat.model.as_deref(), Some("second"));
            let id = chat.provider.as_ref().unwrap().id.clone();
            chat.refresh_providers(Some(&id));
            assert_eq!(chat.model, None);
            assert_eq!(chat.effort, Effort::Auto);
            // Only the in-memory capability identity changes. Requests are collected by the test sink.
            let provider = chat.provider.as_mut().unwrap();
            provider.kind = AiProviderKind::OpenaiResponses;
            provider.name = "OpenAI Responses".into();
            provider.model = "gpt-5.6-pro".into();
            provider.models = vec![provider.model.clone()];
            chat.effort = Effort::Max;
            chat.reconcile_effort();
            assert_eq!(chat.effort, Effort::Medium);
            assert_eq!(
                api::app_get_ui_state_item(chat.app.clone(), super::super::composer::EFFORT.into())
                    .unwrap()
                    .as_deref(),
                Some("medium")
            );
            chat.draft
                .update(cx, |d, cx| d.set_value("synthetic", w, cx));
            chat.send(w, cx);
            assert_eq!(chat.submitted.len(), 1);
            assert_eq!(chat.submitted[0].reasoning_effort, Some(Effort::Medium));
            chat.stop(cx);
            chat.provider.as_mut().unwrap().model = "unknown".into();
            chat.reconcile_effort();
            assert_eq!(chat.effort, Effort::Medium);
            assert_eq!(chat.selected_effort(), None);
        });
    });
    cleanup(root);
}

#[gpui_kit::test]
fn enter_shift_enter_stop_before_ack_and_multimessage_stream_are_request_scoped(
    cx: &mut TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat=cx.update(|w,cx|{
        let chat=ready(&ws,w,cx);
        chat.read(cx).draft.clone().update(cx,|s,cx|s.focus(w,cx));
        w.render_frame(cx);
        w.press("enter",cx);
        assert!(chat.read(cx).submitted.is_empty());
        w.input("line",cx);
        assert_eq!(chat.read(cx).draft.read(cx).value().to_string(),"line");
        w.press("shift-enter",cx);
        w.input("next",cx);
        assert_eq!(chat.read(cx).draft.read(cx).value().to_string(),"line\nnext");
        assert!(chat.read(cx).submitted.is_empty());
        w.press("enter",cx);
        w.press("enter",cx);
        assert_eq!(chat.read(cx).submitted.len(),1,"error {:?} current value {:?}",chat.read(cx).error,chat.read(cx).draft.read(cx).value());
        assert_eq!(chat.read(cx).submitted[0].user_message,"line\nnext");
        assert!(chat.read(cx).submitted[0].context_snapshot_id.is_none());
        let old=chat.read(cx).generation;
        w.render_frame(cx);
        w.click("stop-message",cx);
        chat.update(cx,|chat,cx|{
            assert!(chat.report.stopped && chat.error.is_none());
            chat.send(w,cx);
            let ticket=chat.generation;
            assert!(!chat.acknowledge(old,request(chat,"obsolete"),w,cx));
            assert_eq!(chat.cancelled,["obsolete"]);
            chat.draft.update(cx,|s,cx|s.set_value("next turn",w,cx));
            assert!(chat.acknowledge(ticket,request(chat,"live"),w,cx));
            assert_eq!(chat.draft.read(cx).value().to_string(),"next turn");
            assert!(!chat.consume(old,"obsolete",Event::TextDelta{text:"ignored".into()},cx));
            assert!(!chat.consume(ticket,"other",Event::TextDelta{text:"ignored".into()},cx));
            for event in [
                Event::Started{request_id:"live".into(),message_id:"assistant-1".into()},
                Event::TextDelta{text:"first".into()},
                Event::AssistantMessageStarted{message_id:"assistant-2".into()},
                Event::TextDelta{text:"sec".into()},
                Event::AssistantMessageStarted{message_id:"assistant-2".into()},
                Event::TextDelta{text:"ond".into()},
            Event::AssistantMessageStarted{message_id:"".into()},
            Event::TextDelta{text:"orphan".into()},
            Event::AssistantMessageStarted{message_id:"assistant-1".into()},
            Event::TextDelta{text:" again".into()},
                Event::Usage{input_tokens:Some(13),output_tokens:Some(21)}
            ]{assert!(chat.consume(ticket,"live",event,cx));}
            let parts=&chat.pending.as_ref().unwrap().transcript.segments;
            assert_eq!(parts.len(),2);
        assert_eq!(parts[0].text,"first again");
            assert_eq!(parts[1].text,"second");
            let mut completed=chat.conversation.clone().unwrap();
            let mut summary=completed.clone();
            summary.title="summarized".into();
            chat.title_ready(ticket,summary,cx);
            completed.messages.push(serde_json::from_value(json!({"id":"assistant-2","role":"assistant","createdAt":"","content":"second"})).unwrap());
            completed.message_count=1;
            assert!(!chat.consume(ticket,"live",Event::Completed{conversation:completed,finish_reason:Some("length".into())},cx));
            assert!(!chat.consume(ticket,"live",Event::TextDelta{text:"ignored".into()},cx));
            assert_eq!(chat.conversation.as_ref().unwrap().title,"summarized");
            assert_eq!(chat.conversation.as_ref().unwrap().messages.len(),1);
            assert_eq!((chat.report.input,chat.report.output),(Some(13),Some(21)));
            assert!(chat.pending.is_none());
        });
        w.render_frame(cx);
        chat
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(chat.read(cx).error.is_none()));
    cleanup(root);
}

#[gpui_kit::test]
fn retry_reuses_the_last_user_message_and_ignores_unrelated_completion(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        chat.update(cx, |chat, cx| {
            chat.draft.update(cx, |s, cx| s.set_value("one", w, cx));
            chat.send(w, cx);
            let ticket = chat.generation;
            assert!(chat.acknowledge(ticket, request(chat, "initial"), w, cx));
            assert!(chat.draft.read(cx).value().is_empty());
            let c = chat.conversation.as_mut().unwrap();
            c.messages.push(
                serde_json::from_value(
                    json!({"id":"user-1","role":"user","createdAt":"","content":"one"}),
                )
                .unwrap(),
            );
            c.message_count = 1;
            let failure = |retryable| Event::Error {
                code: "AI_PROVIDER_TIMEOUT".into(),
                message: "Synthetic timeout".into(),
                retryable,
            };
            assert!(!chat.consume(ticket, "initial", failure(true), cx));
            assert!(chat.can_retry());
            chat.draft.update(cx, |s, cx| s.set_value("next", w, cx));
            chat.submit(true, w, cx);
            assert_eq!(
                chat.submitted[0].conversation_id,
                chat.submitted[1].conversation_id
            );
            assert!(
                chat.pending.as_ref().unwrap().retry && chat.submitted[1].user_message.is_empty()
            );
            let retry = chat.generation;
            assert!(chat.acknowledge(retry, request(chat, "retry"), w, cx));
            assert_eq!(chat.draft.read(cx).value().to_string(), "next");
            let mut foreign = chat.conversation.clone().unwrap();
            foreign.id = "foreign".into();
            chat.consume(
                retry,
                "retry",
                Event::Completed {
                    conversation: foreign,
                    finish_reason: None,
                },
                cx,
            );
            assert_eq!(
                chat.conversation.as_ref().unwrap().messages[0].role,
                AiMessageRole::User
            );
            assert!(chat.can_retry());
            chat.submit(true, w, cx);
            let last = chat.generation;
            assert!(chat.acknowledge(last, request(chat, "last"), w, cx));
            chat.consume(last, "last", failure(false), cx);
            assert!(!chat.can_retry());
            chat.submit(true, w, cx);
            assert!(chat.pending.is_none());
            assert_eq!(chat.cancelled, ["retry"]);
        });
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn relaxing_guardrails_requires_confirmation_and_is_bound_to_the_mode(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let chat = cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        chat.update(cx, |chat, cx| chat.choose_mode(Mode::SemiAutomatic, cx));
        w.render_frame(cx);
        w.click("chat-guard", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx) && chat.read(cx).restricted);
        w.click("cancel", cx);
        w.render_frame(cx);
        assert!(chat.read(cx).restricted);
        w.click("chat-guard", cx);
        chat
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(!chat.read(cx).restricted);
        w.render_frame(cx);
        w.click("chat-guard", cx);
        assert!(chat.read(cx).restricted);
        w.render_frame(cx);
        w.click("chat-guard", cx);
        chat.update(cx, |chat, cx| chat.choose_mode(Mode::PureConversation, cx));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
        assert!(chat.read(cx).restricted);
        assert!(!chat.read(cx).attach);
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn lock_purges_retained_view_and_late_stream_and_title_updates(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let (chat, ticket, saved) = cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        let (ticket, saved) = chat.update(cx, |chat, cx| {
            chat.draft.update(cx, |d, cx| d.set_value("one", w, cx));
            chat.send(w, cx);
            let ticket = chat.generation;
            assert!(chat.acknowledge(ticket, request(chat, "to-lock"), w, cx));
            chat.consume(
                ticket,
                "to-lock",
                Event::TextDelta {
                    text: "synthetic segment".into(),
                },
                cx,
            );
            chat.draft.update(cx, |d, cx| d.set_value("two", w, cx));
            chat.query.update(cx, |d, cx| d.set_value("query", w, cx));
            (ticket, chat.conversation.clone().unwrap())
        });
        ws.update(cx, |ws, cx| {
            ws.store.has_lock_password = true;
            ws.lock(w, cx);
            assert!(ws.sessions.chat.is_none() && ws.store.locked);
        });
        (chat, ticket, saved)
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        chat.update(cx, |chat, cx| {
            assert!(chat.closed);
            assert_eq!(chat.cancelled, ["to-lock"]);
            assert!(
                chat.query.read(cx).value().is_empty() && chat.draft.read(cx).value().is_empty()
            );
            assert!(chat.pending.is_none() && chat.history.is_none() && chat.provider.is_none());
            chat.title_ready(ticket, saved.clone(), cx);
            assert!(!chat.consume(
                ticket,
                "to-lock",
                Event::Completed {
                    conversation: saved,
                    finish_reason: None
                },
                cx
            ));
            assert!(chat.conversation.is_none() && chat.error.is_none());
        })
    });
    cleanup(root);
}
