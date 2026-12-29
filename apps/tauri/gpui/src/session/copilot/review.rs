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
        Instant::now() >= self.expires
    }
    pub(super) fn waiting(&self) -> bool {
        self.state == State::Pending && !self.expired()
    }
    pub(super) fn sending(&self) -> bool {
        matches!(self.state, State::Sending(_))
    }
    pub(super) fn risk_required(&self, p: &AiToolCallProposal) -> bool {
        self.high_risk
            || matches!(
                p.risk,
                AiCommandRisk::Destructive | AiCommandRisk::Privileged | AiCommandRisk::Unknown
            )
    }
    pub(super) fn matches(&self, proposal: &AiToolCallProposal) -> bool {
        let target = &proposal.target;
        let label = target.user.as_ref().filter(|u| !u.is_empty()).map_or_else(
            || target.display_host.clone(),
            |u| format!("{u}@{}", target.display_host),
        );
        self.target == label
            && proposal.tool_name == "fileterm_execute_remote_command"
            && !proposal.command.trim().is_empty()
            && self
                .details
                .strip_suffix(&proposal.command)
                .is_some_and(|prefix| prefix.ends_with('\n'))
    }
    pub(super) fn permits(&self, p: &AiToolCallProposal, choice: Decision) -> bool {
        self.waiting()
            && (choice == Decision::Reject
                || (self.matches(p)
                    && (!self.risk_required(p) || self.acknowledged)
                    && (choice != Decision::Handoff || !p.command.chars().any(char::is_control))))
    }
}

impl Turn {
    pub(super) fn review(&self, id: &str) -> Option<(&Gate, &AiToolCallProposal)> {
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
        Some((gate, &item.proposal))
    }
    fn pending_reviews(&self) -> Vec<String> {
        self.reviews
            .keys()
            .filter(|id| self.review(id).is_some_and(|(g, _)| g.waiting()))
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
            if turn.reviews.contains_key(&id) {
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
            .is_some_and(|(g, p)| g.waiting() && g.matches(p) && g.risk_required(p))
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
        let Some((gate, proposal)) = turn.review(id) else {
            return;
        };
        if !gate.permits(proposal, choice) {
            return;
        }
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
        cx.notify();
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
