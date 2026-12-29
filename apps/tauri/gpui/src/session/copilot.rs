use super::{Workspace, icon, tr};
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
        scroll::ScrollableElement,
    },
    prelude::*,
    *,
};
use serde_json::json;

struct Chat {
    app: AppHandle,
    runtime: tokio::runtime::Handle,
    provider: Option<AiProviderSummary>,
    conversation: Option<AiConversation>,
    history: Option<Vec<AiConversationSummary>>,
    draft: Entity<TextareaState>,
    setup: Option<[Entity<InputState>; 4]>,
    pending: Option<String>,
    output: String,
    error: Option<String>,
}

impl Chat {
    fn new(
        app: AppHandle,
        runtime: tokio::runtime::Handle,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let providers = api::app_list_ai_providers(app.clone());
        let error = providers.as_ref().err().map(ToString::to_string);
        let provider = providers
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.usable && p.enabled)
            .max_by_key(|p| p.is_default);
        let draft = cx.new(|cx| TextareaState::new(w, cx).rows(3));
        Self {
            app,
            runtime,
            provider,
            conversation: None,
            history: None,
            draft,
            setup: None,
            pending: None,
            output: String::new(),
            error,
        }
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
                self.provider = Some(provider);
                self.error = None;
                self.setup = None;
                self.conversation = None;
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    fn send(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(provider) = &self.provider else {
            return;
        };
        let message = self.draft.read(cx).value().to_string();
        if message.trim().is_empty() || self.pending.is_some() || self.setup.is_some() {
            return;
        }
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
            provider_id: conversation.provider_id.clone(),
            user_message: message.clone(),
            model_override: None,
            context_snapshot_id: None,
            mode: Default::default(),
            reasoning_effort: None,
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let channel = StreamChannel::from_new_callback(move |event| {
            tx.send(event).map_err(|_| "closed".to_owned())
        });
        let task = self.runtime.spawn(api::app_start_ai_chat(
            self.app.clone(),
            "main".to_owned(),
            input,
            channel,
        ));
        self.pending = Some(message);
        self.output.clear();
        self.history = None;
        self.error = None;
        self.draft.update(cx, |s, cx| s.set_value("", w, cx));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let started = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            if let Err(error) = started {
                let _ = view.update(cx, |chat, cx| {
                    chat.pending = None;
                    chat.error = Some(error);
                    cx.notify();
                });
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
                            AiStreamEvent::Completed { conversation, .. } => {
                                chat.conversation = Some(conversation)
                            }
                            AiStreamEvent::Error { message, .. } => chat.error = Some(message),
                            _ => return,
                        }
                        if done {
                            chat.pending = None;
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
                chat.pending = None;
                cx.notify();
            });
        })
        .detach();
    }
}

impl Workspace {
    pub(super) fn copilot(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let app = self.store.app.clone();
        let runtime = self.store.runtime.handle().clone();
        let state = w.use_keyed_state("copilot", cx, |w, cx| Chat::new(app, runtime, w, cx));
        let owner = cx.weak_entity();
        state.update(cx, |chat, cx| {
            let busy = chat.pending.is_some();
            let mut body = div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(18.))
                .min_h_0()
                .flex_1()
                .text_size(px(13.));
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
            } else if let Some(items) = &chat.history {
                for item in items {
                    let id = item.id.clone();
                    body = body.child(
                        Button::new(id.clone())
                            .ghost()
                            .label(item.title.clone())
                            .on_click(cx.listener(move |chat, _, _, cx| {
                                match api::app_get_ai_conversation(chat.app.clone(), id.clone()) {
                                    Ok(c) => {
                                        chat.conversation = Some(c);
                                        chat.history = None;
                                    }
                                    Err(e) => chat.error = Some(e.to_string()),
                                }
                                cx.notify();
                            })),
                    );
                }
                if items.is_empty() {
                    body = body.child(tr(zh, "暂无对话", "No conversations"));
                }
            } else if let Some(provider) = &chat.provider {
                body = body.child(
                    div()
                        .text_color(p.muted)
                        .child(format!("{} · {}", provider.name, provider.model)),
                );
                if let Some(conversation) = &chat.conversation {
                    for item in &conversation.messages {
                        body = body.child(div().whitespace_normal().child(item.content.clone()));
                    }
                }
                body = body
                    .children(chat.pending.clone())
                    .child(chat.output.clone());
            } else {
                body = body
                    .items_center()
                    .justify_center()
                    .text_center()
                    .child(
                        div()
                            .size(px(48.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(16.))
                            .bg(p.highlight.opacity(0.1))
                            .child(icon("material-auto_awesome", 22., p.highlight)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.highlight)
                            .child(tr(zh, "界面预览", "Preview")),
                    )
                    .child(
                        div()
                            .text_size(px(18.))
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
                            .w(px(300.))
                            .max_w_full()
                            .h(px(38.))
                            .rounded(px(10.))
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
                            .mt(px(12.))
                            .text_left()
                            .child(tr(zh, "上下文始终由你授权", "You control the context"))
                            .child(div().text_size(px(12.)).text_color(p.muted).child(tr(
                                zh,
                                "默认不读取、不上传终端内容。",
                                "Terminal contents stay private by default.",
                            ))),
                    )
                    .child(
                        div()
                            .text_left()
                            .child(tr(zh, "执行权限由模式决定", "Execution permissions"))
                            .child(div().text_size(px(12.)).text_color(p.muted).child(tr(
                                zh,
                                "纯对话模式不会执行终端命令。",
                                "Chat mode cannot run terminal commands.",
                            ))),
                    );
            }
            let tool = |id: &'static str, label: &'static str, name: &'static str| {
                Button::new(id)
                    .ghost()
                    .small()
                    .size(px(28.))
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
                        .h(px(48.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .px(px(12.))
                        .border_b_1()
                        .border_color(p.border)
                        .child(icon("material-auto_awesome", 18., p.highlight))
                        .child(div().flex_1().ml(px(8.)).child("AI Copilot"))
                        .child(
                            tool("new-chat", tr(zh, "新建对话", "New chat"), "app-plus")
                                .disabled(busy)
                                .on_click(cx.listener(|chat, _, _, cx| {
                                    chat.conversation = None;
                                    chat.history = None;
                                    chat.setup = None;
                                    chat.error = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            tool("chat-history", tr(zh, "历史", "History"), "app-history")
                                .disabled(busy)
                                .on_click(cx.listener(|chat, _, _, cx| {
                                    if chat.history.take().is_none() {
                                        chat.setup = None;
                                        match api::app_list_ai_conversations(chat.app.clone()) {
                                            Ok(items) => chat.history = Some(items),
                                            Err(e) => chat.error = Some(e.to_string()),
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            tool("close-copilot", tr(zh, "关闭", "Close"), "app-close").on_click(
                                move |_, _, cx| {
                                    let _ = owner.update(cx, |ws, cx| {
                                        ws.sessions.copilot_open = false;
                                        cx.notify()
                                    });
                                },
                            ),
                        ),
                )
                .child(body.overflow_y_scrollbar().id("copilot-body"))
                .children(
                    chat.error
                        .clone()
                        .map(|e| div().px_3().text_color(p.danger).child(e)),
                )
                .child(
                    div()
                        .flex_none()
                        .mx_3()
                        .mb_3()
                        .p_2()
                        .bg(p.panel)
                        .border_1()
                        .border_color(p.border_default)
                        .rounded(px(12.))
                        .child(
                            Textarea::new(&chat.draft)
                                .appearance(false)
                                .h(px(72.))
                                .aria_label(tr(zh, "消息", "Message"))
                                .disabled(chat.provider.is_none() || chat.setup.is_some()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_color(p.muted).text_size(px(12.)).child(tr(
                                    zh,
                                    "纯对话",
                                    "Chat",
                                )))
                                .child(
                                    tool("send-message", tr(zh, "发送", "Send"), "app-arrow-up")
                                        .disabled(
                                            chat.provider.is_none() || busy || chat.setup.is_some(),
                                        )
                                        .on_click(cx.listener(|chat, _, w, cx| chat.send(w, cx))),
                                ),
                        ),
                )
        })
    }
}
