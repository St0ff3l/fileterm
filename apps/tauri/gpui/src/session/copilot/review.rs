//! The workspace event and stream proposal can arrive in either order. An event
//! alone never authorizes anything. The backend owns the one-use approval gate.
use super::{Chat, Workspace, api, context::Target, request::Turn};
use fileterm_lib::services::{
    action_review::ACTION_APPROVAL_TIMEOUT,
    ai::{AiCommandRisk, AiCopilotMode, AiToolCallProposal},
};
use gpui_kit::Context;
use serde_json::Value;
use std::{collections::HashMap, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Reject,
    Approve,
    Handoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Pending,
    Sending(Decision),
    Sent(Decision),
}

pub(super) struct Gate {
    pub target: String,
    pub summary: String,
    details: String,
    high_risk: bool,
    pub acknowledged: bool,
    pub expires: Instant,
    state: State,
    pub failed: bool,
}

impl Gate {
    fn parse(data: &Value) -> Option<(String, Self)> {
        if data["source"] != "ai-copilot"
            || data["operation"] != "ai_copilot_execute_remote_command"
        {
            return None;
        }
        let id = data["requestId"].as_str()?;
        if id.trim() != id || id.is_empty() || id.len() > 200 || id.chars().any(char::is_control) {
            return None;
        }
        let destructive = data["destructive"].as_bool()?;
        let requires_ack = data["requiresRiskAcknowledgement"].as_bool()?;
        Some((
            id.into(),
            Self {
                target: data["target"].as_str()?.to_owned(),
                summary: data["summary"].as_str()?.to_owned(),
                details: data["details"].as_str()?.to_owned(),
                high_risk: destructive || requires_ack,
                acknowledged: false,
                expires: Instant::now() + ACTION_APPROVAL_TIMEOUT,
                state: State::Pending,
                failed: false,
            },
        ))
    }
    pub(super) fn expired(&self) -> bool {
        self.state == State::Pending && Instant::now() >= self.expires
    }
    pub(super) fn waiting(&self) -> bool {
        self.state == State::Pending && !self.expired()
    }
    pub(super) fn sending(&self) -> bool {
        matches!(self.state, State::Sending(_))
    }
    pub(super) fn sending_handoff(&self) -> bool {
        self.state == State::Sending(Decision::Handoff)
    }
    pub(super) fn risk_required(&self, p: &AiToolCallProposal) -> bool {
        self.high_risk
            || matches!(
                p.risk,
                AiCommandRisk::Destructive | AiCommandRisk::Privileged | AiCommandRisk::Unknown
            )
    }
    fn matches(&self, proposal: &AiToolCallProposal) -> bool {
        let target = &proposal.target;
        let label = target.user.as_ref().filter(|u| !u.is_empty()).map_or_else(
            || target.display_host.clone(),
            |u| format!("{u}@{}", target.display_host),
        );
        // ActionApprovalRequest keeps the typed target binding on the server.
        // Match the exact chat_runtime.rs details layout until it is also
        // exposed to the view. A shared last line is not a command match.
        let risk = match proposal.risk {
            AiCommandRisk::ReadOnly => "只读",
            AiCommandRisk::Mutating => "会修改状态",
            AiCommandRisk::Destructive => "可能破坏数据",
            AiCommandRisk::Privileged => "需要高权限",
            AiCommandRisk::Unknown => "风险未知",
        };
        let cwd = target.cwd.as_deref().unwrap_or("~");
        let prefix = format!("工作目录：{cwd}\n风险：{risk}\n超时：");
        self.target == label
            && proposal.tool_name == "fileterm_execute_remote_command"
            && !proposal.command.trim().is_empty()
            && self
                .details
                .strip_prefix(&prefix)
                .and_then(|body| body.split_once(" 秒\n命令：\n"))
                .is_some_and(|(timeout, command)| {
                    timeout.parse::<u64>().is_ok_and(|seconds| seconds > 0)
                        && command == proposal.command
                })
    }
}

pub(super) struct Review<'a> {
    pub gate: &'a Gate,
    pub proposal: &'a AiToolCallProposal,
    pub matches: bool,
}

impl Review<'_> {
    pub(super) fn permits(&self, choice: Decision) -> bool {
        self.gate.waiting()
            && (choice == Decision::Reject
                || (self.matches
                    && (!self.gate.risk_required(self.proposal) || self.gate.acknowledged)
                    && (choice != Decision::Handoff
                        || !self.proposal.command.chars().any(char::is_control))))
    }
}

impl Turn {
    pub(super) fn review(&self, id: &str) -> Option<Review<'_>> {
        if self.mode != AiCopilotMode::SemiAutomatic || self.request_id().is_none() {
            return None;
        }
        let gate = self.reviews.get(id)?;
        let item = self
            .transcript
            .activities()
            .find(|a| a.proposal.approval_request_id.as_deref() == Some(id))?;
        if item.result.is_some() || Some(&item.proposal.target) != self.approved_target.as_ref() {
            return None;
        }
        Some(Review {
            gate,
            proposal: &item.proposal,
            matches: !self.transcript.conflicts.contains(id) && gate.matches(&item.proposal),
        })
    }
    fn pending_reviews(&self) -> Vec<String> {
        self.reviews
            .keys()
            .filter(|id| self.review(id).is_some_and(|r| r.gate.waiting()))
            .cloned()
            .collect()
    }
}

pub(super) type Reviews = HashMap<String, Gate>;

impl Workspace {
    /// Mainline dispatch in session.rs, for action:approval-request only.
    #[allow(dead_code)]
    pub(crate) fn copilot_approval(&mut self, data: &Value, cx: &mut Context<Self>) -> bool {
        let Some((id, gate)) = Gate::parse(data) else {
            return false;
        };
        let Some(target) = Target::current(self) else {
            return false;
        };
        let Some(view) = self.sessions.chat.clone() else {
            return false;
        };
        view.update(cx, |chat, cx| {
            if chat.closed || !chat.mode_current() {
                return false;
            }
            let Some(turn) = &mut chat.pending else {
                return false;
            };
            if turn.mode != AiCopilotMode::SemiAutomatic
                || turn.approved_target.is_none()
                || turn.target.as_ref() != Some(&target)
            {
                return false;
            }
            if let Some(previous) = turn.reviews.get(&id) {
                if previous.details != gate.details
                    || previous.target != gate.target
                    || previous.summary != gate.summary
                    || previous.high_risk != gate.high_risk
                {
                    turn.transcript.conflicts.insert(id);
                    cx.notify();
                }
                return true;
            }
            turn.reviews.insert(id.clone(), gate);
            chat.scroll.scroll_to_bottom();
            if !cfg!(test) {
                let timer = cx.background_executor().timer(ACTION_APPROVAL_TIMEOUT);
                let ticket = chat.generation;
                cx.spawn(async move |view, cx| {
                    timer.await;
                    let _ = view.update(cx, |chat, cx| {
                        if ticket == chat.generation
                            && chat
                                .pending
                                .as_ref()
                                .is_some_and(|t| t.review(&id).is_some())
                        {
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            cx.notify();
            true
        })
    }
}

impl Chat {
    pub(super) fn acknowledge_risk(
        &mut self,
        ticket: u64,
        id: &str,
        checked: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.current(ticket, cx) || !self.mode_current() {
            return;
        }
        let Some(turn) = &mut self.pending else {
            return;
        };
        if turn
            .review(id)
            .is_some_and(|r| r.gate.waiting() && r.matches && r.gate.risk_required(r.proposal))
            && let Some(gate) = turn.reviews.get_mut(id)
        {
            gate.acknowledged = checked;
            cx.notify();
        }
    }

    pub(super) fn decide(
        &mut self,
        ticket: u64,
        id: &str,
        choice: Decision,
        cx: &mut Context<Self>,
    ) {
        if !self.current(ticket, cx) || !self.mode_current() {
            return;
        }
        let Some(turn) = &mut self.pending else {
            return;
        };
        let Some(review) = turn.review(id) else {
            return;
        };
        if !review.permits(choice) {
            return;
        }
        let proposal = review.proposal;
        let command = proposal.command.clone();
        let tab = proposal.target.tab_id.clone();
        let gate = turn.reviews.get_mut(id).unwrap();
        gate.state = State::Sending(choice);
        gate.failed = false;
        let id = id.to_owned();
        cx.notify();
        if cfg!(test) {
            #[cfg(test)]
            self.decisions.push((id, choice));
            return;
        }
        let app = self.app.clone();
        let action = id.clone();
        let task = self.runtime.spawn(async move {
            match choice {
                Decision::Handoff => {
                    api::app_execute_ai_terminal_handoff(app, action, tab, command).await
                }
                Decision::Reject => api::app_resolve_action_approval(app, action, false).await,
                Decision::Approve => api::app_resolve_action_approval(app, action, true).await,
            }
        });
        cx.spawn(async move |view, cx| {
            let success = matches!(task.await, Ok(Ok(())));
            let _ = view.update(cx, |chat, cx| {
                chat.resolved(ticket, &id, choice, success, cx)
            });
        })
        .detach();
    }

    pub(super) fn resolved(
        &mut self,
        ticket: u64,
        id: &str,
        choice: Decision,
        success: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.current(ticket, cx) {
            return;
        }
        let Some(turn) = &mut self.pending else {
            return;
        };
        if turn.review(id).is_none() {
            return;
        }
        let Some(gate) = turn
            .reviews
            .get_mut(id)
            .filter(|g| g.state == State::Sending(choice))
        else {
            return;
        };
        gate.acknowledged = false;
        gate.failed = !success;
        gate.state = if success {
            State::Sent(choice)
        } else {
            State::Pending
        };
        if choice == Decision::Handoff {
            self.handoff_feedback(success, cx);
        }
        cx.notify();
    }

    pub(super) fn handoff_feedback(&mut self, success: bool, cx: &mut Context<Self>) {
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(4));
        // Replacing the task cancels the previous timer. Clearing the turn's
        // report on lock, chat switch or a new message drops the timer too.
        let timer = cx.spawn(async move |view, cx| {
            delay.await;
            let _ = view.update(cx, |chat, cx| {
                chat.report.handoff = None;
                cx.notify();
            });
        });
        self.report.handoff = Some((success, timer));
    }

    pub(super) fn dismiss_reviews(&mut self) {
        let Some(turn) = &self.pending else { return };
        for id in turn.pending_reviews() {
            if cfg!(test) {
                #[cfg(test)]
                self.decisions.push((id, Decision::Reject));
            } else {
                self.runtime.spawn(api::app_resolve_action_approval(
                    self.app.clone(),
                    id,
                    false,
                ));
            }
        }
    }
}
