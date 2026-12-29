mod activity;
mod composer;
mod context;
mod history;
mod messages;
mod mode;
mod reasoning;
mod request;
mod review;
mod stream;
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
        input::{InputState, Textarea, TextareaState},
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
    window_label: String,
    title_task: Option<tokio::task::AbortHandle>,
    mode: fileterm_lib::services::ai::AiCopilotMode,
    mode_ready: bool,
    restricted: bool,
    closed: bool,
    scroll: ScrollHandle,
    used_snapshots: std::collections::HashMap<String, u128>,
    app: AppHandle,
    runtime: tokio::runtime::Handle,
    providers: Vec<AiProviderSummary>,
    provider: Option<AiProviderSummary>,
    model: Option<String>,
    effort: fileterm_lib::services::ai::AiReasoningEffort,
    conversation: Option<AiConversation>,
    history: Option<Vec<AiConversationSummary>>,
    draft: Entity<TextareaState>,
    rename: Option<Entity<InputState>>,
    catalog_changed: bool,
    generation: u64,
    pending: Option<request::Turn>,
    report: stream::Report,
    error: Option<String>,
    #[cfg(test)]
    submitted: Vec<StartAiChatInput>,
    #[cfg(test)]
    cancelled: Vec<String>,
    #[cfg(test)]
    decisions: Vec<(String, review::Decision)>,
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
        if let Some(workspace) = owner.upgrade() {
            cx.observe_in(&workspace, w, |chat, _, w, cx| chat.observe_owner(w, cx))
                .detach();
            cx.subscribe(
                &workspace,
                |chat, _, _: &crate::settings::providers::ProvidersChanged, cx| {
                    if !chat.live(cx) {
                        return;
                    }
                    chat.catalog_changed = true;
                    if chat.pending.as_ref().is_some_and(|turn| turn.in_preview()) {
                        chat.stop(cx);
                    }
                    if chat.pending.is_none() {
                        chat.reconcile_catalog();
                    }
                    cx.notify();
                },
            )
            .detach();
        }
        let query = cx.new(|cx| InputState::new(w, cx));
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        let effort = api::app_get_ui_state_item(app.clone(), composer::EFFORT.into())
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(json!(v)).ok())
            .unwrap_or(fileterm_lib::services::ai::AiReasoningEffort::Auto);
        let draft = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(3)
                .submit_on_enter(true)
                .placeholder(tr(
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
            attach: false,
            query,
            window_label: mode::window_label(),
            title_task: None,
            mode: Default::default(),
            mode_ready: false,
            restricted: true,
            closed: false,
            scroll: ScrollHandle::default(),
            used_snapshots: Default::default(),
            runtime,
            providers: Vec::new(),
            provider: None,
            model: None,
            effort,
            conversation: None,
            history: None,
            draft,
            rename: None,
            catalog_changed: false,
            generation: 0,
            pending: None,
            report: Default::default(),
            #[cfg(test)]
            submitted: vec![],
            #[cfg(test)]
            cancelled: vec![],
            #[cfg(test)]
            decisions: vec![],
            error: None,
        };
        chat.refresh_providers(None);
        chat.restore_mode();
        chat
    }

    fn live(&self, cx: &Context<Self>) -> bool {
        !self.closed
            && self.owner.upgrade().is_some_and(|owner| {
                let ws = owner.read(cx);
                !ws.store.locked
                    && ws.sessions.copilot_open
                    && ws.sessions.chat.as_ref() == Some(&cx.entity())
            })
    }

    fn configure(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.live(cx) {
            return;
        }
        let _ = self
            .owner
            .update(cx, |ws, cx| ws.open_provider_settings(w, cx));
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
            chat.zh = zh;
            if chat.pending.is_none() && chat.catalog_changed {
                chat.reconcile_catalog();
            }
            let busy = chat.pending.is_some();
            let mut body = div()
                .flex()
                .flex_col()
                .gap(unit(12.))
                .p(unit(18.))
                .min_h_0()
                .flex_1()
                .text_size(crate::ui::text(13.));
            if chat.history.is_some() {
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
                            .child(tr(zh, "开始使用", "Get started")),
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
                            tool(
                                "chat-settings",
                                tr(zh, "配置 AI 服务", "Provider settings"),
                                "material-settings",
                            )
                            .disabled(busy)
                            .on_click(cx.listener(|chat, _, w, cx| chat.configure(w, cx))),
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
                .when(
                    chat.history.is_none() && chat.conversation.is_some(),
                    |body| body.child(chat.chat_meta(p, zh, cx)),
                )
                .child(if chat.history.is_some() {
                    body.into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(crate::scroll::vertical(
                            div()
                                .id("copilot-body")
                                .size_full()
                                .overflow_y_scroll()
                                .child(body),
                            &chat.scroll,
                            p,
                        ))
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
                .when_some(chat.preview_controls(p, cx), |d, preview| d.child(preview))
                .when(chat.history.is_none() && chat.provider.is_some(), |d| {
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
                            .child(chat.mode_controls(p, cx))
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
                                            .accessibility_id("chat-draft")
                                            .appearance(false)
                                            .h(unit(56.))
                                            .aria_label(tr(zh, "消息", "Message"))
                                            .disabled(
                                                chat.provider.is_none() || chat.rename.is_some(),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(unit(8.))
                                    .child(chat.model_controls(p, cx))
                                    .child(if busy {
                                        tool(
                                            "stop-message",
                                            tr(zh, "停止生成", "Stop generating"),
                                            "app-stop",
                                        )
                                        .on_click(cx.listener(|chat, _, _, cx| chat.stop(cx)))
                                    } else {
                                        tool("send-message", tr(zh, "发送", "Send"), "app-arrow-up")
                                            .disabled(
                                                !chat.mode_ready
                                                    || chat.rename.is_some()
                                                    || chat
                                                        .draft
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .is_empty(),
                                            )
                                            .on_click(
                                                cx.listener(|chat, _, w, cx| chat.send(w, cx)),
                                            )
                                    }),
                            ),
                    )
                })
        })
    }
}

#[cfg(test)]
mod tests;
