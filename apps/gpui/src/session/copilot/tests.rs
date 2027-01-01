use super::AiConversationSummary;
#[gpui_kit::test]
fn history_filters_local_titles_and_requires_confirmation(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::component::WindowExt;
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let snapshot = serde_json::from_str(include_str!("../fixture.json")).unwrap();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
            ws.sessions.copilot_open = true;
            cx.notify();
        });
        w.render_frame(cx);
        w.click("app-server", cx);
        w.render_frame(cx);
        assert!(view.read(cx).sessions.copilot_open);
        assert!(view.read(cx).sessions.host_tools_open);
        w.click("app-server", cx);
        w.render_frame(cx);
        assert!(view.read(cx).sessions.copilot_open);
        w.click("chat-history", cx);
        w.render_frame(cx);
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        chat.update(cx, |chat, cx| {
            let items = ["First", "Second"].map(|title| AiConversationSummary {
                id: title.into(),
                title: title.into(),
                provider_id: "test".into(),
                message_count: 2,
                created_at: String::new(),
                updated_at: String::new(),
            });
            chat.history = Some(items.to_vec());
            chat.query.update(cx, |s, cx| s.set_value(" sec ", w, cx));
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("open-chat-First").is_none());
        assert!(w.try_find("open-chat-Second").is_some());
        w.click("delete-chat-Second", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert_eq!(chat.read(cx).history.as_ref().unwrap().len(), 2);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w,cx|{
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        w.render_frame(cx);
        w.click("ok",cx);
        w.render_frame(cx);
        assert!(chat.read(cx).error.is_some());
        assert!(w.has_active_dialog(cx));
        w.close_all_dialogs(cx);
        w.render_frame(cx);
        w.click("open-chat-Second",cx);
        w.render_frame(cx);
        assert!(chat.read(cx).history.is_none());
        assert!(chat.read(cx).error.is_some());
        w.click("chat-history",cx);
        w.render_frame(cx);
        w.click("history-new-chat", cx);
        assert!(chat.read(cx).query.read(cx).value().is_empty());
        assert!(chat.read(cx).history.is_none());
        chat.update(cx,|chat,cx|{
            chat.conversation=Some(serde_json::from_value(serde_json::json!({
                "id":"test","title":"Test","providerId":"test","createdAt":"","updatedAt":"","messageCount":1,
                "messages":[{"id":"answer","role":"assistant","content":"**hello**\n\n```text\nexample\n```","createdAt":"","toolActivities":[{"proposal":{"id":"a","toolName":"example","command":"example","risk":"read-only","target":{"tabId":"1","rootTabId":"1","sessionType":"local","sessionRevision":"1","displayHost":"fixture","connected":false}},"result":{"proposalId":"a","status":"executed","stdout":"example"}}]}]
            })).unwrap());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("copy-message").is_some());
        assert!(w.try_find("copy-tool").is_some());
        let mut items=chat.read(cx).conversation.as_ref().unwrap().messages[0].tool_activities.clone();
        let mut result=items[0].result.take().unwrap();
        super::activity::record(&mut items,result.clone());
        result.proposal_id="other".into();
        result.status="rejected".into();
        super::activity::record(&mut items,result);
        assert_eq!(items[0].result.as_ref().unwrap().status,"executed");
        assert!(w.try_find("send-message").is_none());
        w.click("delete-message",cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        w.render_frame(cx);
        w.click("ok", cx);
        w.render_frame(cx);
        assert!(chat.read(cx).error.is_some());
        assert!(w.has_active_dialog(cx));
        w.close_all_dialogs(cx);
        assert_eq!(
            chat.read(cx).conversation.as_ref().unwrap().messages.len(),
            1
        );
        chat.update(cx, super::Chat::use_test_provider);
        w.render_frame(cx);
        assert_eq!(w.find("chat-model").bounds().size.height, gpui_kit::px(27.));
        w.click("chat-model", cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("down enter");
    cx.update(|w, cx| {
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        assert_eq!(chat.read(cx).model.as_deref(), Some("second"));
        chat.update(cx, |chat, cx| {
            chat.error = Some("fixture failure".into());
            assert!(!chat.can_retry());
            chat.conversation.as_mut().unwrap().messages[0].role =
                fileterm_lib::services::ai::AiMessageRole::User;
            assert!(chat.can_retry());
            chat.submit(true, w, cx);
            assert!(chat.pending.is_some());
            assert!(!chat.can_retry());
            chat.stop(cx);
            assert!(!chat.can_retry());
            chat.error = Some("fixture failure".into());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("retry-chat").is_some());
        assert_eq!(w.find("chat-reference").selected(), Some(false));
        view.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = false.into();
            cx.notify();
        });
        chat.update(cx, |chat, cx| {
            chat.attach = true;
            chat.draft
                .update(cx, |s, cx| s.set_value("offline draft", w, cx));
            chat.send(w, cx);
            assert!(chat.pending.is_none());
            assert!(chat.error.is_some());
            assert_eq!(chat.draft.read(cx).value().to_string(), "offline draft");
        });
        w.click("close-copilot", cx);
        assert!(view.read(cx).sessions.chat.is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

fn local_chat(ws: &mut crate::Workspace, cx: &mut gpui_kit::Context<crate::Workspace>) -> String {
    use fileterm_lib::{commands as api, services::ai::CreateAiConversationInput};
    use serde_json::json;
    let app = ws.store.app.clone();
    let provider=api::app_save_ai_provider(app.clone(),serde_json::from_value(json!({
        "provider":{"name":"Synthetic","kind":"openai-compatible-chat","baseUrl":"http://127.0.0.1:1/v1",
        "model":"first","models":["first","second"],"enabled":true,"isDefault":true,"allowNoAuth":true,
        "allowInsecureHttp":true,"modelCapabilities":{"second":{"reasoning":{"mode":"budget","efforts":["low","high"]}}}}
    })).unwrap()).unwrap();
    let c = api::app_create_ai_conversation(
        app,
        CreateAiConversationInput {
            provider_id: provider.id,
        },
    )
    .unwrap();
    ws.sessions.apply(
        serde_json::from_str(include_str!("../fixture.json")).unwrap(),
        cx,
    );
    ws.sessions.active = Some("terminal-demo".into());
    ws.sessions.copilot_open = true;
    cx.notify();
    c.id
}

#[gpui_kit::test]
fn title_search_provider_change_and_deletion_are_scoped_to_the_local_chat(
    cx: &mut gpui_kit::TestAppContext,
) {
    use fileterm_lib::{commands as api, services::ai::AiReasoningEffort};
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let (chat, id) = cx.update(|w, cx| {
        let id = view.update(cx, local_chat);
        w.render_frame(cx);
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        assert!(chat.read(cx).conversation.is_none());
        w.click("chat-history", cx);
        w.render_frame(cx);
        w.click(format!("open-chat-{id}"), cx);
        w.render_frame(cx);
        w.click("rename-chat", cx);
        w.render_frame(cx);
        let field = chat.read(cx).rename.clone().unwrap();
        field.update(cx, |s, cx| s.set_value("  Saved  title ", w, cx));
        w.press("enter", cx);
        assert_eq!(
            chat.read(cx).conversation.as_ref().unwrap().title,
            "Saved title"
        );
        let app = view.read(cx).store.app.clone();
        assert_eq!(
            api::app_get_ai_conversation(app.clone(), id.clone())
                .unwrap()
                .title,
            "Saved title"
        );
        w.render_frame(cx);
        w.click("delete-current-chat", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        w.click("cancel-delete-chat", cx);
        w.render_frame(cx);
        w.click("chat-history", cx);
        w.render_frame(cx);
        w.click("chat-search", cx);
        w.input("No match", cx);
        w.render_frame(cx);
        assert!(w.try_find("history-empty").is_some());
        w.click("clean", cx);
        w.render_frame(cx);
        assert!(chat.read(cx).query.read(cx).value().is_empty());
        assert!(w.try_find("history-empty").is_none());
        w.input("No match", cx);
        w.press("escape", cx);
        assert!(chat.read(cx).query.read(cx).value().is_empty());
        w.input("saved", cx);
        w.render_frame(cx);
        w.press("enter", cx);
        assert!(chat.read(cx).history.is_some());
        chat.read(cx)
            .draft
            .clone()
            .update(cx, |s, cx| s.set_value("keep draft", w, cx));
        w.click(format!("open-chat-{id}"), cx);
        w.render_frame(cx);
        assert_eq!(chat.read(cx).draft.read(cx).value(), "keep draft");
        w.click("chat-history", cx);
        w.render_frame(cx);
        assert_eq!(chat.read(cx).query.read(cx).value(), "saved");
        w.click(format!("open-chat-{id}"), cx);
        assert!(chat.read(cx).history.is_none());
        chat.update(cx, |s, _| {
            s.model = Some("second".into());
            s.effort = AiReasoningEffort::High;
            assert_eq!(s.selected_effort(), Some(AiReasoningEffort::High));
            s.effort = AiReasoningEffort::Max;
            assert_eq!(s.selected_effort(), None);
        });
        let provider = chat.read(cx).provider.as_ref().unwrap().id.clone();
        api::app_delete_ai_provider(app.clone(), provider).unwrap();
        view.update(cx, |_, cx| {
            cx.emit(crate::settings::providers::ProvidersChanged)
        });
        (chat, id)
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(chat.read(cx).provider.is_none());
        assert_eq!(chat.read(cx).conversation.as_ref().unwrap().id, id);
        w.click("delete-current-chat", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert!(w.try_find("confirm-delete-chat").is_some());
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("confirm-delete-chat", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert!(chat.read(cx).conversation.is_none());
        assert!(
            api::app_list_ai_conversations(view.read(cx).store.app.clone())
                .unwrap()
                .is_empty()
        );
        w.render_frame(cx);
        w.click("configure-provider", cx);
        assert!(view.read(cx).sessions.active.is_some());
    });
    cx.run_until_parked();
    cx.update(|main, cx| {
        let child = view
            .read(cx)
            .forms
            .iter()
            .find(|f| f.kind == "settings")
            .unwrap()
            .handle
            .unwrap();
        assert_ne!(child, main.window_handle());
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                assert!(w.try_find("load-providers").is_some());
                w.click("settings-close", cx);
            })
            .unwrap();
        assert!(view.read(cx).sessions.copilot_open);
    });
    cx.run_until_parked();
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn synthetic_copy_feedback_restarts_and_expires_per_button(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    use std::time::Duration;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let label = cx.update(|w, cx| {
        let chat = ready(&ws, w, cx);
        chat.update(cx, |chat, cx| {
            let mut saved = super::api::app_list_ai_conversations(chat.app.clone()).unwrap();
            let mut c =
                super::api::app_get_ai_conversation(chat.app.clone(), saved.pop().unwrap().id)
                    .unwrap();
            c.messages.push(
                serde_json::from_value(serde_json::json!({
                    "id":"sample","role":"user","content":"synthetic text","createdAt":""
                }))
                .unwrap(),
            );
            c.message_count = 1;
            chat.conversation = Some(c);
            cx.notify();
        });
        w.render_frame(cx);
        let label = w.find("copy-message").label().unwrap().to_owned();
        w.click("copy-message", cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
            Some("synthetic text")
        );
        label
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_ne!(w.find("copy-message").label(), Some(label.as_str()));
        w.click("copy-message", cx);
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_ne!(w.find("copy-message").label(), Some(label.as_str()));
    });
    cx.executor().advance_clock(Duration::from_millis(901));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("copy-message").label(), Some(label.as_str()));
    });
    cleanup(root);
}

mod review;
mod turn;

fn ready(
    ws: &gpui_kit::Entity<crate::Workspace>,
    w: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> gpui_kit::Entity<super::Chat> {
    use gpui_kit::test::TestWindowExt;
    ws.update(cx, |ws, cx| {
        local_chat(ws, cx);
        ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "4".into();
    });
    w.render_frame(cx);
    ws.read(cx).sessions.chat.clone().unwrap()
}

fn preview(id: &str) -> fileterm_lib::services::ai::AiContextPreview {
    serde_json::from_value(serde_json::json!({
        "snapshotId":id,"expiresAt":"4102444800000","mode":"L2",
        "target":{"tabId":"terminal-demo","rootTabId":"terminal-demo","sessionType":"ssh","sessionRevision":"4","displayHost":"demo","connected":true},
        "redactions":[{"kind":"authorization","count":2}],"truncated":true,"preview":"Synthetic preview"
    })).unwrap()
}

fn request(chat: &super::Chat, id: &str) -> fileterm_lib::services::ai::AiChatRequest {
    fileterm_lib::services::ai::AiChatRequest {
        request_id: id.to_owned(),
        conversation_id: chat.conversation.as_ref().unwrap().id.clone(),
        user_message_id: "user-1".into(),
        assistant_message_id: "assistant-1".into(),
    }
}

fn cleanup(root: std::path::PathBuf) {
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

impl super::Chat {
    fn use_test_provider(&mut self, cx: &mut gpui_kit::Context<Self>) {
        use fileterm_lib::services::ai::{AiProviderKind, AiProviderSummary};
        let provider = AiProviderSummary {
            id: "test".into(),
            name: "Local".into(),
            kind: AiProviderKind::OpenaiCompatibleChat,
            base_url: "https://example.invalid".into(),
            model: "first".into(),
            models: vec!["first".into(), "second".into()],
            model_capabilities: Default::default(),
            enabled: true,
            has_api_key: false,
            usable: true,
            is_default: true,
            allow_no_auth: false,
            allow_insecure_http: false,
        };
        self.providers = vec![provider.clone()];
        self.provider = Some(provider);
        cx.notify();
    }
}

#[cfg(windows)]
impl crate::Workspace {
    pub(crate) fn preview_conversation(
        view: &gpui_kit::Entity<Self>,
        history: bool,
        cx: &mut gpui_kit::App,
    ) {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../../visual/workspace_regions.json")).unwrap();
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        chat.update(cx, |chat, cx| {
            chat.conversation =
                (!history).then(|| serde_json::from_value(data["conversation"].clone()).unwrap());
            chat.history = history
                .then(|| vec![serde_json::from_value(data["conversation"].clone()).unwrap()]);
            cx.notify();
        });
    }

    pub(crate) fn preview_composer(view: &gpui_kit::Entity<Self>, cx: &mut gpui_kit::App) {
        let chat = view.read(cx).sessions.chat.clone().unwrap();
        chat.update(cx, super::Chat::use_test_provider);
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders the local chat and message deletion controls with Metal"]
fn mac_chat_deletion_previews() {
    use gpui_kit::test::TestWindowExt;
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            let chat = ready(view, w, cx);
            let data: serde_json::Value =
                serde_json::from_str(include_str!("../../visual/workspace_regions.json")).unwrap();
            chat.update(cx, |chat, cx| {
                chat.use_test_provider(cx);
                chat.conversation =
                    Some(serde_json::from_value(data["conversation"].clone()).unwrap());
                cx.notify();
            });
            w.render_frame(cx);
            w.click("delete-current-chat", cx);
        })
        .unwrap();
        for (name, target) in [
            ("copilot-delete-current", "copilot-panel"),
            ("copilot-delete-message", "surface"),
            ("copilot-history-empty", "copilot-panel"),
        ] {
            app.run_until_parked();
            app.advance_clock(std::time::Duration::from_millis(500));
            app.update_window(main, |_, w, cx| {
                capture_chat(dir, name, target, w, cx);
                if name == "copilot-delete-message" {
                    use gpui_kit::component::WindowExt;
                    w.close_all_dialogs(cx);
                    w.render_frame(cx);
                    w.click("chat-history", cx);
                    w.render_frame(cx);
                    w.click("chat-search", cx);
                    w.input("missing", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("history-empty").is_some());
                } else if name == "copilot-delete-current" {
                    w.click("cancel-delete-chat", cx);
                    w.render_frame(cx);
                    w.within("message-a").click("delete-message", cx);
                }
            })
            .unwrap();
        }
    }));
}

#[cfg(target_os = "macos")]
fn capture_chat(
    dir: &std::path::Path,
    name: &str,
    target: &'static str,
    w: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    use gpui_kit::test::TestWindowExt;
    w.render_frame(cx);
    let bounds = w.find(target).bounds();
    let px = |p: gpui_kit::Pixels| (f32::from(p) * 1.25).round() as u32;
    let (x, y) = (px(bounds.left()), px(bounds.top()));
    let img = w.render_to_image().unwrap();
    image::imageops::crop_imm(&img, x, y, px(bounds.right()) - x, px(bounds.bottom()) - y)
        .to_image()
        .save(dir.join(format!("{name}.png")))
        .unwrap();
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders interrupted, retried and cancelled chat turns with Metal"]
fn mac_chat_stream_previews() {
    use fileterm_lib::services::ai::AiStreamEvent as Event;
    use gpui_kit::test::TestWindowExt;
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        let chat = app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            let chat = ready(view, w, cx);
            let data: serde_json::Value =
                serde_json::from_str(include_str!("../../visual/workspace_regions.json")).unwrap();
            chat.update(cx, |chat, cx| {
                chat.use_test_provider(cx);
                chat.conversation =
                    Some(serde_json::from_value(data["conversation"].clone()).unwrap());
                let prompt = "哪些目录占用最多？";
                chat.draft.update(cx, |s, cx| s.set_value(prompt, w, cx));
                chat.send(w, cx);
                // The test transport does not persist the submitted user turn.
                let c = chat.conversation.as_mut().unwrap();
                let user = serde_json::json!({
                    "id":"user-1", "role":"user", "content":prompt, "createdAt":"2026-12-01T10:31:00Z"
                });
                c.messages.push(serde_json::from_value(user).unwrap());
                c.message_count = 3;
            });
            chat
        }).unwrap();
        for (name, id) in [
            ("copilot-stream-error", "initial"),
            ("copilot-stream-retry", "retry"),
            ("copilot-stream-stop", ""),
        ] {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                if id.is_empty() {
                    w.click("stop-message", cx);
                    let c = chat.read(cx);
                    assert!(c.pending.is_none() && c.error.is_none() && !c.can_retry());
                    assert_eq!(c.cancelled, ["retry"]);
                    return;
                }
                if id == "retry" {
                    w.click("retry-chat", cx);
                }
                chat.update(cx, |chat, cx| {
                    let ticket = chat.generation;
                    assert!(chat.acknowledge(ticket, request(chat, id), w, cx));
                    assert!(chat.consume(
                        ticket,
                        id,
                        Event::Started {
                            request_id: id.into(),
                            message_id: "assistant-1".into()
                        },
                        cx
                    ));
                    assert!(chat.consume(
                        ticket,
                        id,
                        Event::TextDelta {
                            text: "正在分析目录用量…".into()
                        },
                        cx
                    ));
                    if id == "initial" {
                        assert!(!chat.consume(
                            ticket,
                            id,
                            Event::Error {
                                code: "AI_PROVIDER_TIMEOUT".into(),
                                message: "生成中断，请检查连接后重试。".into(),
                                retryable: true
                            },
                            cx
                        ));
                        assert!(chat.can_retry());
                    } else {
                        assert!(chat.submitted[1].user_message.is_empty());
                    }
                });
            })
            .unwrap();
            app.run_until_parked();
            app.advance_clock(std::time::Duration::from_millis(350));
            app.update_window(main, |_, w, cx| {
                assert_eq!(
                    chat.read(cx).conversation.as_ref().unwrap().messages.len(),
                    3
                );
                crate::visual::region_previews::park_mouse(w, cx);
                capture_chat(dir, name, "copilot-panel", w, cx);
            })
            .unwrap();
        }
    }));
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders terminal context and local history after provider removal with Metal"]
fn mac_chat_provider_previews() {
    use fileterm_lib::commands as api;
    use gpui_kit::test::TestWindowExt;
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        let chat = app
            .update_window(main, |_, w, cx| {
                cx.set_reduce_motion(true);
                let chat = ready(view, w, cx);
                let data: serde_json::Value =
                    serde_json::from_str(include_str!("../../visual/workspace_regions.json"))
                        .unwrap();
                chat.update(cx, |chat, cx| {
                    let mut saved: super::AiConversation =
                        serde_json::from_value(data["conversation"].clone()).unwrap();
                    saved.provider_id = chat.provider.as_ref().unwrap().id.clone();
                    chat.conversation = Some(saved);
                    cx.notify();
                });
                w.render_frame(cx);
                w.click("chat-reference", cx);
                chat
            })
            .unwrap();
        app.run_until_parked();
        app.update_window(main, |_, w, cx| {
            assert!(chat.read(cx).attach && chat.read(cx).submitted.is_empty());
            crate::visual::region_previews::park_mouse(w, cx);
            capture_chat(dir, "copilot-context-on", "copilot-panel", w, cx);
            w.click("chat-reference", cx);
            let provider = chat.read(cx).provider.as_ref().unwrap().id.clone();
            api::app_delete_ai_provider(view.read(cx).store.app.clone(), provider).unwrap();
            view.update(cx, |_, cx| {
                cx.emit(crate::settings::providers::ProvidersChanged)
            });
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(main, |_, w, cx| {
            assert!(chat.read(cx).provider.is_none() && !chat.read(cx).attach);
            crate::visual::region_previews::park_mouse(w, cx);
            capture_chat(dir, "copilot-orphan", "copilot-panel", w, cx);
            w.find("delete-current-chat");
            assert!(w.try_find("send-message").is_none());
        })
        .unwrap();
    }));
}
