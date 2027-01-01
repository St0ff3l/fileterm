use crate::ui::PanelButton as _;
mod activity;
mod composer;
mod context;
mod history;
mod messages;
mod mode;
mod panel;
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
        Sizable,
        button::ButtonVariants,
        input::{InputState, TextareaState},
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
    opened: std::time::Instant,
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
    prompt_enabled: bool,
    rename: Option<Entity<InputState>>,
    deleting: Option<(String, String)>,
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
            opened: std::time::Instant::now(),
            used_snapshots: Default::default(),
            runtime,
            providers: Vec::new(),
            provider: None,
            model: None,
            effort,
            conversation: None,
            history: None,
            draft,
            prompt_enabled: true,
            rename: None,
            deleting: None,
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
        let height = if self.store.preferences["compactTabBar"] == true {
            36.
        } else {
            48.
        };
        state.update(cx, |chat, cx| {
            if chat.pending.is_none() && chat.catalog_changed {
                chat.reconcile_catalog();
            }
            let can_chat = chat.provider.is_some();
            if chat.zh != zh || chat.prompt_enabled != can_chat {
                chat.zh = zh;
                chat.prompt_enabled = can_chat;
                chat.draft.update(cx, |s, cx| {
                    s.set_placeholder(
                        if can_chat {
                            tr(
                                zh,
                                "问问当前终端，或描述想要完成的操作…",
                                "Ask about the current terminal or describe what you want to do…",
                            )
                        } else {
                            tr(
                                zh,
                                "配置 AI Provider 后即可开始对话",
                                "Configure an AI Provider to start a conversation",
                            )
                        },
                        w,
                        cx,
                    )
                });
                chat.query.update(cx, |s, cx| {
                    s.set_placeholder(tr(zh, "按标题筛选历史", "Filter history by title"), w, cx)
                });
            }
            let retry = chat.can_retry();
            let mut notice = chat.error.clone().map(|e| {
                crate::ui::inline_notice(div())
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .when(!retry, |d| d.mx(unit(14.)))
                    .px(unit(9.))
                    .py(unit(8.))
                    .border_color(p.border.blend(p.danger.opacity(0.48)))
                    .bg(p.danger.opacity(0.08))
                    .text_size(crate::ui::text(10.))
                    .line_height(crate::ui::text(14.5))
                    .text_color(p.danger)
                    .child(div().flex_1().min_w_0().whitespace_normal().child(e))
                    .when(retry, |d| {
                        d.child(
                            p.action_button("retry-chat")
                                .ghost()
                                .small()
                                .child(icon("app-refresh", 14., p.muted))
                                .compact_label(tr(zh, "重试", "Retry"))
                                .on_click(cx.listener(|chat, _, w, cx| chat.submit(true, w, cx))),
                        )
                    })
            });
            let body = if chat.history.is_some() {
                chat.history_page(p, zh, w, cx)
            } else if can_chat || chat.conversation.is_some() {
                chat.messages(p, zh, cx)
                    .when(retry, |list| list.children(notice.take()))
            } else {
                chat.setup(p, cx)
            };
            let elapsed = chat.opened.elapsed().as_secs_f32();
            let show_meta =
                chat.history.is_none() && (chat.conversation.is_some() || chat.provider.is_some());
            div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .bg(p.card)
                .when(!cx.reduce_motion() && elapsed < 0.2, |d| {
                    w.request_animation_frame();
                    let t = crate::motion::ease_out(elapsed / 0.2);
                    d.relative().left(unit((1. - t) * 8.)).opacity(t)
                })
                .border_l_1()
                .border_color(p.border)
                .child(chat.header(p, height, show_meta, cx))
                .when(show_meta, |body| body.child(chat.chat_meta(p, zh, w, cx)))
                .when(show_meta, |d| {
                    d.when_some(chat.report.handoff.as_ref(), |d, (ok, _)| {
                        d.child(
                            div()
                                .id("handoff-feedback")
                                .test_support()
                                .flex_none()
                                .text_size(crate::ui::text(11.))
                                .px(unit(12.))
                                .py(unit(4.))
                                .text_color(if *ok { p.success } else { p.danger })
                                .child(if *ok {
                                    tr(
                                        zh,
                                        "命令已交给目标终端执行。",
                                        "Command handed to the target terminal.",
                                    )
                                } else {
                                    tr(
                                        zh,
                                        "无法交给目标终端执行。",
                                        "Unable to hand off to the target terminal.",
                                    )
                                }),
                        )
                    })
                })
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
                .children(notice)
                .when_some(chat.usage_bar(p), |d, usage| d.child(usage))
                .when_some(chat.preview_controls(p, cx), |d, preview| d.child(preview))
                .when(
                    chat.history.is_none() && (can_chat || chat.conversation.is_none()),
                    |d| d.child(chat.compose(p, available, w, cx)),
                )
                .when(chat.history.is_none(), |d| d.child(chat.guard_dock(p, cx)))
        })
    }
}

#[cfg(test)]
mod tests;
