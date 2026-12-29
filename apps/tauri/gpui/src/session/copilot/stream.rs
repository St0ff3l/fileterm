use super::{AiStreamEvent, Chat, activity, request::Phase, tr};
use fileterm_lib::services::ai::{AiToolActivity, AiToolCallProposal, AiToolCallResult};
use gpui_kit::Context;

#[derive(Default)]
pub(super) struct Report {
    pub title: Option<String>,
    pub retryable: Option<bool>,
    pub stopped: bool,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub finish: Option<String>,
}

#[derive(Default)]
pub(super) struct Segment {
    pub id: String,
    pub text: String,
    pub activities: Vec<AiToolActivity>,
}

#[derive(Default)]
pub(super) struct Transcript {
    pub segments: Vec<Segment>,
}

impl Transcript {
    pub(super) fn begin(&mut self, id: String) {
        if !id.is_empty() && !self.segments.iter().any(|part| part.id == id) {
            self.segments.push(Segment {
                id,
                ..Default::default()
            });
        }
    }

    pub(super) fn activities(&self) -> impl Iterator<Item = &AiToolActivity> {
        self.segments.iter().flat_map(|s| s.activities.iter())
    }

    fn proposal(&mut self, proposal: AiToolCallProposal) {
        if proposal.id.is_empty()
            || self.activities().any(|item| {
                item.proposal.id == proposal.id
                    || (proposal.approval_request_id.is_some()
                        && item.proposal.approval_request_id == proposal.approval_request_id)
            })
        {
            return;
        }
        if let Some(segment) = self.segments.last_mut() {
            segment.activities.push(AiToolActivity {
                proposal,
                result: None,
            });
        }
    }

    fn record(&mut self, result: AiToolCallResult) {
        if let Some(segment) = self.segments.iter_mut().find(|s| {
            s.activities
                .iter()
                .any(|a| a.proposal.id == result.proposal_id)
        }) {
            activity::record(&mut segment.activities, result);
        }
    }
}

impl Chat {
    fn accepts(&self, ticket: u64, id: &str, cx: &Context<Self>) -> bool {
        self.current(ticket, cx) && self.pending.as_ref().and_then(|t| t.request_id()) == Some(id)
    }

    pub(super) fn disconnected(&mut self, ticket: u64, id: &str, cx: &mut Context<Self>) {
        if !self.accepts(ticket, id, cx) {
            return;
        }
        self.abandon();
        self.reload_conversation();
        self.report.retryable = Some(true);
        self.error = Some(
            tr(
                self.zh,
                "生成中断，请检查连接后重试。",
                "Stream interrupted. Check the connection and retry.",
            )
            .into(),
        );
        cx.notify();
    }

    // The transport owns one channel per request. Ignore callbacks from a previous channel.
    pub(super) fn consume(
        &mut self,
        ticket: u64,
        id: &str,
        event: AiStreamEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.accepts(ticket, id, cx) {
            return false;
        }
        let turn = self.pending.as_mut().unwrap();
        let Phase::Streaming(request) = &turn.phase else {
            return false;
        };
        let transcript = &mut turn.transcript;
        let terminal = matches!(
            event,
            AiStreamEvent::Completed { .. } | AiStreamEvent::Error { .. }
        );
        match event {
            AiStreamEvent::Started {
                request_id,
                message_id,
            } => {
                if request_id != request.request_id || message_id != request.assistant_message_id {
                    self.disconnected(ticket, id, cx);
                    return false;
                }
            }
            AiStreamEvent::AssistantMessageStarted { message_id } => transcript.begin(message_id),
            AiStreamEvent::TextDelta { text } => {
                if let Some(segment) = transcript.segments.last_mut() {
                    segment.text.push_str(&text);
                }
            }
            AiStreamEvent::Usage {
                input_tokens,
                output_tokens,
            } => {
                self.report.input = input_tokens;
                self.report.output = output_tokens;
            }
            AiStreamEvent::ToolCall { proposal } => transcript.proposal(proposal),
            AiStreamEvent::ToolResult { result } => transcript.record(result),
            AiStreamEvent::Completed {
                mut conversation,
                finish_reason,
            } => {
                if conversation.id != request.conversation_id {
                    self.disconnected(ticket, id, cx);
                    return false;
                }
                if let Some(title) = &self.report.title {
                    conversation.title = title.clone()
                }
                self.report.finish = finish_reason;
                self.conversation = Some(conversation);
                self.error = None;
            }
            AiStreamEvent::Error {
                code,
                message,
                retryable,
            } => {
                self.reload_conversation();
                self.report.stopped = code == "AI_REQUEST_CANCELLED";
                self.report.retryable = Some(retryable && !self.report.stopped);
                self.error = (!self.report.stopped).then_some(message);
            }
        }
        if terminal {
            self.dismiss_reviews();
            self.pending = None;
            if self.catalog_changed {
                self.reconcile_catalog();
            }
        }
        self.scroll.scroll_to_bottom();
        cx.notify();
        !terminal
    }
}
