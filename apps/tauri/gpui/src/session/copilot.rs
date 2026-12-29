mod activity;
mod composer;
mod context;
mod history;
mod messages;
mod reasoning;
use super::{Workspace, icon, tr};
use crate::ui::unit;
use fileterm_lib::{
    commands::{self as api},
    runtime::{AppHandle, StreamChannel},
    services::ai::{
        AiConversation, AiConversationSummary, AiProviderSummary, AiStreamEvent,
        CreateAiConversationInput, StartAiChatInput,
    },
};
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use serde_json::json;

pub(super) struct Chat {
    owner: WeakEntity<Workspace>,
    attach: bool,
    zh: bool,
    query: Entity<InputState>,
    request: Option<String>,
    stopping: bool,
    app: AppHandle,
    runtime: tokio::runtime::Handle,
    providers: Vec<AiProviderSummary>,
    provider: Option<AiProviderSummary>,
    model: Option<String>,
    effort: fileterm_lib::services::ai::AiReasoningEffort,
    conversation: Option<AiConversation>,
    history: Option<Vec<AiConversationSummary>>,
    draft: Entity<TextareaState>,
    setup: Option<[Entity<InputState>; 4]>,
    pending: Option<String>,
    output: String,
    activities: Vec<fileterm_lib::services::ai::AiToolActivity>,
    error: Option<String>,
}

impl Chat {
    fn new(
        app: AppHandle,
        runtime: tokio::runtime::Handle,
        owner: WeakEntity<Workspace>,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(w, cx));
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        let effort = api::app_get_ui_state_item(app.clone(), composer::EFFORT.into())
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(json!(v)).ok())
            .unwrap_or(fileterm_lib::services::ai::AiReasoningEffort::Auto);
        let draft = cx.new(|cx| {
            TextareaState::new(w, cx).rows(3).placeholder(tr(
                zh,
                "问问当前终端，或描述想要完成的操作…",
                "Ask about the current terminal or describe what you want to do…",
            ))
        });
        cx.observe(&draft, |_, _, cx| cx.notify()).detach();
        let mut chat = Self {
            app,
            owner,
            zh,
            attach: api::app_get_ai_copilot_mode_state("main".into())
                .is_ok_and(|s| s.attach_terminal_context),
            query,
            request: None,
            stopping: false,
            runtime,
            providers: Vec::new(),
            provider: None,
            model: None,
            effort,
            conversation: None,
            history: None,
            draft,
            setup: None,
            pending: None,
            output: String::new(),
            activities: Vec::new(),
            error: None,
        };
        chat.refresh_providers(None);
        chat
    }

    fn configure(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.setup = Some(["Name", "https://…/v1", "Model", "API Key"].map(|label| {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(label)
                    .masked(label == "API Key")
            })
        }));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(fields) = &self.setup else {
            return;
        };
        let [name, url, model, key] = fields.each_ref().map(|f| f.read(cx).value().to_string());
        let input = serde_json::from_value(json!({
            "provider":{"name":name,"kind":"openai-compatible-chat","baseUrl":url,"model":model,
                "enabled":true,"isDefault":self.provider.is_none(),"allowNoAuth":false,"allowInsecureHttp":false},
            "secrets":{"apiKey":key}
        }));
        match input.map_err(|e| e.to_string()).and_then(|input| {
            api::app_save_ai_provider(self.app.clone(), input).map_err(|e| e.to_string())
        }) {
            Ok(provider) => {
                self.error = None;
                self.refresh_providers(Some(&provider.id));
                self.setup = None;
                self.conversation = None;
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.stopping = true;
        if let Some(id) = self.request.as_ref() {
            match api::app_cancel_ai_chat(id.clone()) {
                Ok(()) => self.request = None,
                Err(e) => {
                    self.stopping = false;
                    self.error = Some(e.to_string());
                }
            }
        }
        cx.notify();
    }

    fn reload_conversation(&mut self) {
        if let Some(c) = &self.conversation
            && let Ok(saved) = api::app_get_ai_conversation(self.app.clone(), c.id.clone())
        {
            self.conversation = Some(saved);
        }
    }

    fn can_retry(&self) -> bool {
        self.error.is_some()
            && self.pending.is_none()
            && self.provider.is_some()
            && self.history.is_none()
            && self.setup.is_none()
            && self
                .conversation
                .as_ref()
                .and_then(|c| c.messages.last())
                .is_some_and(|m| m.role == fileterm_lib::services::ai::AiMessageRole::User)
    }

    fn send(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.submit(false, w, cx)
    }
    fn submit(&mut self, retry: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.provider.is_none()
            || self.pending.is_some()
            || self.setup.is_some()
            || self.history.is_some()
            || retry && !self.can_retry()
        {
            return;
        }
        let message = if retry {
            String::new()
        } else {
            self.draft.read(cx).value().to_string()
        };
        if !retry && message.trim().is_empty() {
            return;
        }
        if self.attach {
            self.prepare_context(retry, message, w, cx);
        } else {
            self.start_request(retry, message, None, w, cx);
        }
    }

    fn start_request(
        &mut self,
        retry: bool,
        message: String,
        snapshot: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(provider) = &self.provider else {
            return;
        };
        if self.conversation.is_none() {
            match api::app_create_ai_conversation(
                self.app.clone(),
                CreateAiConversationInput {
                    provider_id: provider.id.clone(),
                },
            ) {
                Ok(c) => self.conversation = Some(c),
                Err(e) => {
                    self.error = Some(e.to_string());
                    cx.notify();
                    return;
                }
            }
        }
        let conversation = self.conversation.as_ref().unwrap();
        // Terminal context requires a separate, explicitly approved snapshot.
        let input = StartAiChatInput {
            conversation_id: conversation.id.clone(),
            provider_id: provider.id.clone(),
            user_message: message.clone(),
            model_override: self.model.clone(),
            context_snapshot_id: snapshot,
            mode: Default::default(),
            reasoning_effort: self.selected_effort(),
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let channel = StreamChannel::from_new_callback(move |event| {
            tx.send(event).map_err(|_| "closed".to_owned())
        });
        let app = self.app.clone();
        let task = if retry {
            let input = fileterm_lib::services::ai::RetryAiChatInput {
                conversation_id: input.conversation_id,
                provider_id: input.provider_id,
                context_snapshot_id: input.context_snapshot_id,
                mode: input.mode,
                model_override: input.model_override,
                reasoning_effort: input.reasoning_effort,
            };
            self.runtime
                .spawn(api::app_retry_ai_chat(app, "main".into(), input, channel))
        } else {
            self.runtime
                .spawn(api::app_start_ai_chat(app, "main".into(), input, channel))
        };
        self.stopping = false;
        self.pending = Some(message);
        self.output.clear();
        self.history = None;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let started = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let request = match started {
                Ok(request) => request,
                Err(error) => {
                    let _ = view.update(cx, |chat, cx| {
                        chat.pending = None;
                        chat.error = Some(error);
                        cx.notify();
                    });
                    return;
                }
            };
            if view
                .update_in(cx, |chat, w, cx| {
                    if !retry
                        && chat.pending.as_deref() == Some(chat.draft.read(cx).value().as_ref())
                    {
                        chat.draft.update(cx, |s, cx| s.set_value("", w, cx));
                    }
                    chat.request = Some(request.request_id.clone());
                    if chat.stopping {
                        chat.stop(cx);
                    }
                    cx.notify();
                })
                .is_err()
            {
                let _ = api::app_cancel_ai_chat(request.request_id);
                return;
            }
            while let Some(event) = rx.recv().await {
                let done = matches!(
                    event,
                    AiStreamEvent::Completed { .. } | AiStreamEvent::Error { .. }
                );
                if view
                    .update(cx, |chat, cx| {
                        match event {
                            AiStreamEvent::TextDelta { text } => chat.output.push_str(&text),
                            AiStreamEvent::ToolCall { proposal } => {
                                chat.activities
                                    .push(fileterm_lib::services::ai::AiToolActivity {
                                        proposal,
                                        result: None,
                                    })
                            }
                            AiStreamEvent::ToolResult { result } => {
                                activity::record(&mut chat.activities, result)
                            }
                            AiStreamEvent::Completed { conversation, .. } => {
                                chat.conversation = Some(conversation)
                            }
                            AiStreamEvent::Error { message, .. } => {
                                chat.reload_conversation();
                                chat.error = Some(message);
                            }
                            _ => return,
                        }
                        if done {
                            chat.pending = None;
                            chat.request = None;
                            chat.activities.clear();
                            chat.output.clear();
                        }
                        cx.notify();
                    })
                    .is_err()
                    || done
                {
                    return;
                }
            }
            let _ = view.update(cx, |chat, cx| {
                chat.reload_conversation();
                chat.activities.clear();
                chat.output.clear();
                chat.pending = None;
                chat.request = None;
                cx.notify();
            });
        })
        .detach();
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        if let Some(id) = self.request.take() {
            let _ = api::app_cancel_ai_chat(id);
        }
    }
}

impl super::Sessions {
    pub(crate) fn clear_copilot(&mut self) {
        self.copilot_open = false;
        self.chat = None;
    }
}

impl Workspace {
    pub(super) fn copilot(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let app = self.store.app.clone();
        let runtime = self.store.runtime.handle().clone();
        let owner = cx.weak_entity();
        let state = self
            .sessions
            .chat
            .get_or_insert_with(|| {
                let chat = cx.new(|cx| Chat::new(app, runtime, owner.clone(), zh, w, cx));
                cx.observe(&chat, |_, _, cx| cx.notify()).detach();
                chat
            })
            .clone();
        let available = context::Target::current(self).is_some();
        state.update(cx, |chat, cx| {
            let busy = chat.pending.is_some();
            let mut body = div()
                .flex()
                .flex_col()
                .gap(unit(12.))
                .p(unit(18.))
                .min_h_0()
                .flex_1()
                .text_size(crate::ui::text(13.));
            if let Some(fields) = &chat.setup {
                body = body.child("OpenAI Compatible Chat");
                for (i, field) in fields.iter().enumerate() {
                    body = body.child(
                        Input::new(field).aria_label(["Name", "URL", "Model", "API Key"][i]),
                    );
                }
                body = body
                    .child(
                        Button::new("save-provider")
                            .primary()
                            .label(tr(zh, "保存", "Save"))
                            .on_click(cx.listener(|chat, _, _, cx| chat.save(cx))),
                    )
                    .child(
                        Button::new("cancel-provider")
                            .ghost()
                            .label(tr(zh, "取消", "Cancel"))
                            .on_click(cx.listener(|chat, _, _, cx| {
                                chat.setup = None;
                                chat.error = None;
                                cx.notify();
                            })),
                    );
            } else if chat.history.is_some() {
                body = chat.history_page(p, zh, cx);
            } else if chat.provider.is_some() || chat.conversation.is_some() {
                body = chat.messages(p, zh, cx);
            } else {
                body = body
                    .items_center()
                    .justify_center()
                    .text_center()
                    .child(
                        div()
                            .size(unit(48.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(unit(16.))
                            .bg(p.highlight.opacity(0.1))
                            .child(icon("material-auto_awesome", 22., p.highlight)),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.highlight)
                            .child(tr(zh, "界面预览", "Preview")),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(zh, "还没有配置 AI 服务", "No AI provider configured")),
                    )
                    .child(div().text_color(p.muted).child(tr(
                        zh,
                        "添加你自己的 API Provider 后，再决定是否让 AI 协助处理当前会话。",
                        "Add an API provider to get started.",
                    )))
                    .child(
                        Button::new("configure-provider")
                            .ghost()
                            .w(unit(300.))
                            .max_w_full()
                            .h(unit(38.))
                            .rounded(unit(10.))
                            .bg(p.highlight.opacity(0.1))
                            .child(div().text_color(p.highlight).child(tr(
                                zh,
                                "配置 AI Provider",
                                "Configure AI Provider",
                            )))
                            .on_click(cx.listener(|chat, _, w, cx| chat.configure(w, cx))),
                    )
                    .child(
                        div()
                            .mt(unit(12.))
                            .text_left()
                            .child(tr(zh, "上下文始终由你授权", "You control the context"))
                            .child(
                                div()
                                    .text_size(crate::ui::text(12.))
                                    .text_color(p.muted)
                                    .child(tr(
                                        zh,
                                        "默认不读取、不上传终端内容。",
                                        "Terminal contents stay private by default.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_left()
                            .child(tr(zh, "执行权限由模式决定", "Execution permissions"))
                            .child(
                                div()
                                    .text_size(crate::ui::text(12.))
                                    .text_color(p.muted)
                                    .child(tr(
                                        zh,
                                        "纯对话模式不会执行终端命令。",
                                        "Chat mode cannot run terminal commands.",
                                    )),
                            ),
                    );
            }
            let tool = |id: &'static str, label: &'static str, name: &'static str| {
                Button::new(id)
                    .ghost()
                    .small()
                    .size(unit(28.))
                    .p_0()
                    .tooltip(label)
                    .accessibility_label(label)
                    .child(icon(name, 15., p.faint))
            };

            div()
                .flex()
                .flex_col()
                .size_full()
                .bg(p.sidebar)
                .border_l_1()
                .border_color(p.border)
                .child(
                    div()
                        .h(unit(48.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(unit(4.))
                        .px(unit(12.))
                        .border_b_1()
                        .border_color(p.border)
                        .child(icon("material-auto_awesome", 18., p.highlight))
                        .child(div().flex_1().ml(unit(8.)).child("AI Copilot"))
                        .child(
                            tool("new-chat", tr(zh, "新建对话", "New chat"), "app-plus")
                                .disabled(busy)
                                .on_click(cx.listener(Chat::new_conversation)),
                        )
                        .child(
                            tool(
                                "chat-history",
                                tr(zh, "本地对话", "Local chat"),
                                "app-history",
                            )
                            .disabled(busy)
                            .on_click(
                                cx.listener(move |chat, _, w, cx| chat.toggle_history(zh, w, cx)),
                            ),
                        )
                        .child(
                            tool("close-copilot", tr(zh, "关闭", "Close"), "app-close").on_click(
                                move |_, _, cx| {
                                    let _ = owner.update(cx, |ws, cx| {
                                        ws.sessions.clear_copilot();
                                        cx.notify()
                                    });
                                },
                            ),
                        ),
                )
                .child(if chat.history.is_some() {
                    body.into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(crate::scroll::pane("copilot-body".into(), body, p))
                        .into_any_element()
                })
                .children(chat.error.clone().map(|e| {
                    div()
                        .px_3()
                        .text_color(p.danger)
                        .child(e)
                        .when(chat.can_retry(), |d| {
                            d.child(
                                p.action_button("retry-chat")
                                    .ghost()
                                    .small()
                                    .label(tr(zh, "重试", "Retry"))
                                    .on_click(
                                        cx.listener(|chat, _, w, cx| chat.submit(true, w, cx)),
                                    ),
                            )
                        })
                }))
                .when(
                    chat.history.is_none() && chat.setup.is_none() && chat.provider.is_some(),
                    |d| {
                        d.child(
                            div()
                                .flex_none()
                                .flex()
                                .flex_col()
                                .gap(unit(8.))
                                .mx(unit(12.))
                                .my(unit(10.))
                                .pt(unit(9.))
                                .pb(unit(10.))
                                .px(unit(10.))
                                .bg(p.panel)
                                .border_1()
                                .border_color(p.border_default)
                                .rounded(unit(12.))
                                .child(chat.context_switch(p, available, cx))
                                .child(
                                    div()
                                        .capture_key_down(cx.listener(
                                            |chat, event: &KeyDownEvent, w, cx| {
                                                if matches!(
                                                    event.keystroke.key.as_str(),
                                                    "enter" | "return"
                                                ) && !event.keystroke.modifiers.shift
                                                    && !event.prefer_character_input
                                                    && !chat.draft.read(cx).is_composing()
                                                {
                                                    cx.stop_propagation();
                                                    w.prevent_default();
                                                    if !event.is_held {
                                                        chat.send(w, cx);
                                                    }
                                                }
                                            },
                                        ))
                                        .child(
                                            Textarea::new(&chat.draft)
                                                .appearance(false)
                                                .h(unit(56.))
                                                .aria_label(tr(zh, "消息", "Message"))
                                                .disabled(
                                                    chat.provider.is_none() || chat.setup.is_some(),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(unit(8.))
                                        .child(chat.model_controls(p, zh, cx))
                                        .child(if busy {
                                            tool(
                                                "stop-message",
                                                tr(zh, "停止生成", "Stop generating"),
                                                "app-stop",
                                            )
                                            .disabled(chat.stopping)
                                            .on_click(cx.listener(|chat, _, _, cx| chat.stop(cx)))
                                        } else {
                                            tool(
                                                "send-message",
                                                tr(zh, "发送", "Send"),
                                                "app-arrow-up",
                                            )
                                            .disabled(chat.draft.read(cx).value().trim().is_empty())
                                            .on_click(
                                                cx.listener(|chat, _, w, cx| chat.send(w, cx)),
                                            )
                                        }),
                                ),
                        )
                    },
                )
        })
    }
}

#[cfg(test)]
mod tests;
