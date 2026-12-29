//! One live turn belongs to a specific view, conversation, pane and mode.
//! Only an acknowledged request can consume its own stream.
use super::{
    Chat, CreateAiConversationInput, StartAiChatInput, StreamChannel, api, context::Target,
    stream::Transcript, tr,
};
use fileterm_lib::services::ai::{
    AiChatRequest, AiContextPreview, AiContextTarget, AiCopilotMode, AiMessageRole,
    AiReasoningEffort, RetryAiChatInput, SummarizeAiConversationTitleInput,
};
use gpui_kit::{Context, Window};

pub(super) enum Phase {
    Reading,
    Review(Box<AiContextPreview>),
    Starting,
    Streaming(AiChatRequest),
}

pub(super) struct Turn {
    pub phase: Phase,
    pub message: String,
    pub retry: bool,
    pub provider: String,
    model: Option<String>,
    effort: Option<AiReasoningEffort>,
    pub mode: AiCopilotMode,
    conversation: Option<String>,
    pane: Option<String>,
    pub target: Option<Target>,
    pub approved_target: Option<AiContextTarget>,
    pub transcript: Transcript,
    pub reviews: super::review::Reviews,
    first: bool,
}

impl Turn {
    pub(super) fn in_preview(&self) -> bool {
        matches!(self.phase, Phase::Reading | Phase::Review(_))
    }
    pub(super) fn request_id(&self) -> Option<&str> {
        if let Phase::Streaming(request) = &self.phase {
            Some(&request.request_id)
        } else {
            None
        }
    }
}

impl Chat {
    fn pane(&self, cx: &Context<Self>) -> Option<String> {
        self.owner
            .upgrade()?
            .read(cx)
            .sessions
            .pane_id()
            .map(str::to_owned)
    }

    pub(super) fn current(&self, ticket: u64, cx: &Context<Self>) -> bool {
        self.generation == ticket
            && self.live(cx)
            && self.pending.as_ref().is_some_and(|turn| {
                turn.conversation.as_deref() == self.conversation.as_ref().map(|c| c.id.as_str())
                    && self
                        .provider
                        .as_ref()
                        .is_some_and(|p| p.id == turn.provider)
                    && self.model == turn.model
                    && self.mode == turn.mode
                    && self.attach == turn.target.is_some()
                    && self.pane(cx) == turn.pane
                    && (turn.target.is_none() || self.target(cx) == turn.target)
            })
    }

    pub(super) fn observe_owner(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        if !self.live(cx) {
            self.closed = true;
            self.abandon();
            self.draft.update(cx, |s, cx| s.set_value("", w, cx));
            self.query.update(cx, |s, cx| s.set_value("", w, cx));
            if let Some(field) = self.rename.take() {
                field.update(cx, |s, cx| s.set_value("", w, cx));
            }
            self.conversation = None;
            self.history = None;
            self.providers.clear();
            self.provider = None;
            self.model = None;
            self.used_snapshots.clear();
            self.error = None;
            self.report = Default::default();
        } else if self.pending.is_some() && !self.current(self.generation, cx) {
            self.abandon();
            self.error = Some(
                tr(
                    self.zh,
                    "终端已切换或断开，请重新发送。",
                    "Terminal changed or disconnected. Send again.",
                )
                .into(),
            );
            cx.notify();
        }
    }

    fn cancel(&mut self, id: String) -> bool {
        if cfg!(test) {
            #[cfg(test)]
            self.cancelled.push(id);
            return true;
        }
        api::app_cancel_ai_chat(id).is_ok()
    }

    pub(super) fn cancel_title(&mut self) {
        if let Some(task) = self.title_task.take() {
            task.abort()
        }
    }

    pub(super) fn abandon(&mut self) {
        self.cancel_title();
        self.dismiss_reviews();
        if let Some(turn) = self.pending.take()
            && let Some(id) = turn.request_id()
        {
            self.cancel(id.to_owned());
        }
        self.generation += 1;
    }

    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(turn) = self.pending.as_ref() else {
            return;
        };
        let sent = !turn.in_preview();
        if let Some(id) = turn.request_id().map(str::to_owned) {
            if !self.cancel(id) {
                self.error =
                    Some(tr(self.zh, "停止失败，请重试。", "Failed to stop. Try again.").into());
                cx.notify();
                return;
            }
            self.reload_conversation();
        }
        self.cancel_title();
        self.dismiss_reviews();
        self.generation += 1;
        self.pending = None;
        self.error = None;
        self.report.stopped = sent;
        if self.catalog_changed {
            self.reconcile_catalog();
        }
        cx.notify();
    }

    pub(super) fn reload_conversation(&mut self) {
        if !cfg!(test)
            && let Some(c) = &self.conversation
            && let Ok(saved) = api::app_get_ai_conversation(self.app.clone(), c.id.clone())
        {
            self.conversation = Some(saved);
        }
    }

    pub(super) fn can_retry(&self) -> bool {
        self.error.is_some()
            && self.report.retryable != Some(false)
            && self.pending.is_none()
            && self.mode_ready
            && self.provider.is_some()
            && self.history.is_none()
            && self.rename.is_none()
            && self
                .conversation
                .as_ref()
                .and_then(|c| c.messages.last())
                .is_some_and(|m| m.role == AiMessageRole::User)
    }

    pub(super) fn send(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.submit(false, w, cx)
    }
    pub(super) fn submit(&mut self, retry: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some()
            || self.rename.is_some()
            || self.history.is_some()
            || !self.live(cx)
            || (retry && !self.can_retry())
        {
            return;
        }
        let Some(provider) = &self.provider else {
            return;
        };
        let message = if retry {
            String::new()
        } else {
            self.draft.read(cx).value().to_string()
        };
        if !retry && message.trim().is_empty() {
            return;
        }
        if !self.mode_current() {
            self.restore_mode();
            self.error = Some(
                tr(
                    self.zh,
                    "模式已变更，请核对后重新发送。",
                    "Mode changed. Check it and resend.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let target = self.attach.then(|| self.target(cx)).flatten();
        if self.attach && target.is_none() {
            self.error = Some(
                tr(
                    self.zh,
                    "当前终端不可用，未发送消息。",
                    "Current terminal unavailable. Message not sent.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        self.generation += 1;
        self.pending = Some(Turn {
            phase: if self.attach {
                Phase::Reading
            } else {
                Phase::Starting
            },
            message,
            retry,
            provider: provider.id.clone(),
            model: self.model.clone(),
            effort: self.selected_effort(),
            mode: self.mode,
            conversation: self.conversation.as_ref().map(|c| c.id.clone()),
            first: !retry
                && self
                    .conversation
                    .as_ref()
                    .is_none_or(|c| c.messages.is_empty()),
            pane: self.pane(cx),
            target,
            approved_target: None,
            transcript: Default::default(),
            reviews: Default::default(),
        });
        self.scroll.scroll_to_bottom();
        self.error = None;
        self.report = Default::default();
        cx.notify();
        if self.attach {
            self.prepare_context(self.generation, w, cx)
        } else {
            self.start_request(self.generation, None, w, cx)
        }
    }

    pub(super) fn fail_start(&mut self, ticket: u64, message: String, cx: &mut Context<Self>) {
        if ticket != self.generation || self.pending.is_none() {
            return;
        }
        self.abandon();
        self.error = Some(message);
        cx.notify();
    }

    pub(super) fn start_request(
        &mut self,
        ticket: u64,
        snapshot: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.current(ticket, cx) || self.attach != snapshot.is_some() || !self.mode_current() {
            self.fail_start(
                ticket,
                tr(
                    self.zh,
                    "发送条件已变更，请重新确认。",
                    "Conditions changed. Confirm again.",
                )
                .into(),
                cx,
            );
            return;
        }
        let Some(turn) = self
            .pending
            .as_mut()
            .filter(|t| matches!(t.phase, Phase::Starting))
        else {
            return;
        };
        if self.conversation.is_none() {
            match api::app_create_ai_conversation(
                self.app.clone(),
                CreateAiConversationInput {
                    provider_id: turn.provider.clone(),
                },
            ) {
                Ok(c) => {
                    turn.conversation = Some(c.id.clone());
                    self.conversation = Some(c);
                }
                Err(_) => {
                    self.fail_start(
                        ticket,
                        tr(
                            self.zh,
                            "无法创建本地对话。",
                            "Could not create local chat.",
                        )
                        .into(),
                        cx,
                    );
                    return;
                }
            }
        }
        let input = StartAiChatInput {
            conversation_id: turn.conversation.clone().expect("created conversation"),
            provider_id: turn.provider.clone(),
            user_message: turn.message.trim().into(),
            model_override: turn.model.clone(),
            context_snapshot_id: snapshot,
            mode: turn.mode,
            reasoning_effort: turn.effort,
        };
        if cfg!(test) {
            #[cfg(test)]
            self.submitted.push(input);
            return;
        }
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let channel = StreamChannel::from_new_callback(move |event| {
            tx.send(event).map_err(|_| "closed".to_owned())
        });
        let app = self.app.clone();
        let label = self.window_label.clone();
        let task = if turn.retry {
            let input = RetryAiChatInput {
                conversation_id: input.conversation_id,
                provider_id: input.provider_id,
                context_snapshot_id: input.context_snapshot_id,
                mode: input.mode,
                model_override: input.model_override,
                reasoning_effort: input.reasoning_effort,
            };
            self.runtime
                .spawn(api::app_retry_ai_chat(app, label, input, channel))
        } else {
            self.runtime
                .spawn(api::app_start_ai_chat(app, label, input, channel))
        };
        cx.spawn_in(w, async move |view, cx| {
            let Ok(Ok(request)) = task.await else {
                let _ = view.update(cx, |chat, cx| {
                    chat.fail_start(
                        ticket,
                        tr(
                            chat.zh,
                            "发送失败，草稿已保留。请检查服务与会话后重试。",
                            "Could not start. Draft retained. Check provider and conversation.",
                        )
                        .into(),
                        cx,
                    )
                });
                return;
            };
            let id = request.request_id.clone();
            match view.update_in(cx, |chat, w, cx| chat.acknowledge(ticket, request, w, cx)) {
                Ok(true) => {}
                Ok(false) => return,
                Err(_) => {
                    let _ = api::app_cancel_ai_chat(id);
                    return;
                }
            }
            while let Some(event) = rx.recv().await {
                if !view
                    .update(cx, |chat, cx| chat.consume(ticket, &id, event, cx))
                    .unwrap_or(false)
                {
                    return;
                }
            }
            let _ = view.update(cx, |chat, cx| chat.disconnected(ticket, &id, cx));
        })
        .detach();
    }

    pub(super) fn acknowledge(
        &mut self,
        ticket: u64,
        request: AiChatRequest,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.current(ticket, cx)
            || !self.mode_current()
            || !self.pending.as_ref().is_some_and(|turn| {
                matches!(turn.phase, Phase::Starting)
                    && turn.conversation.as_ref() == Some(&request.conversation_id)
            })
            || request.request_id.is_empty()
            || request.assistant_message_id.is_empty()
            || request.user_message_id.is_empty()
        {
            self.cancel(request.request_id);
            self.fail_start(
                ticket,
                tr(self.zh, "请求已失效。", "Request no longer active.").into(),
                cx,
            );
            return false;
        }
        let turn = self.pending.as_mut().unwrap();
        if !turn.retry && turn.message == self.draft.read(cx).value().as_ref() {
            self.draft.update(cx, |s, cx| s.set_value("", w, cx));
        }
        let summarize = turn.first.then(|| SummarizeAiConversationTitleInput {
            conversation_id: request.conversation_id.clone(),
            provider_id: turn.provider.clone(),
            model_override: turn.model.clone(),
        });
        turn.transcript.begin(request.assistant_message_id.clone());
        turn.phase = Phase::Streaming(request);
        if !cfg!(test)
            && let Some(input) = summarize
        {
            self.cancel_title();
            let task = self.runtime.spawn(api::app_summarize_ai_conversation_title(
                self.app.clone(),
                input,
            ));
            self.title_task = Some(task.abort_handle());
            cx.spawn(async move |view, cx| {
                if let Ok(Ok(saved)) = task.await {
                    let _ = view.update(cx, |chat, cx| chat.title_ready(ticket, saved, cx));
                }
            })
            .detach();
        }
        cx.notify();
        true
    }

    pub(super) fn title_ready(
        &mut self,
        ticket: u64,
        saved: super::AiConversation,
        cx: &mut Context<Self>,
    ) {
        if self.generation == ticket
            && self.live(cx)
            && self.rename.is_none()
            && let Some(current) = self.conversation.as_mut().filter(|c| c.id == saved.id)
        {
            current.title = saved.title.clone();
            self.report.title = Some(saved.title);
            cx.notify();
        }
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        self.abandon()
    }
}
