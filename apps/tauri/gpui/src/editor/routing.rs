//! One SSH server policy within a connection form. New hosts carry a rule in
//! the profile. Existing hosts use the policy service's compare-and-save API.
mod rules;
mod status;
#[cfg(test)]
mod tests;
mod view;

use super::{
    Editor,
    network::{candidates, jumps, route_rule},
};
use crate::{Workspace, tr};
use fileterm_lib::{runtime::AppHandle, storage};
use gpui_kit::{Context, Global};
use serde_json::Value;
use std::{future::Future, pin::Pin};

pub(crate) type Reply = Pin<Box<dyn Future<Output = Result<Value, String>> + Send>>;
pub(crate) struct RouteService(pub fn(AppHandle, Request) -> Reply);
impl Global for RouteService {}

pub(crate) enum Request {
    Read,
    Save { expected: Value, policy: Value },
    Probe { profile_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Read,
    Save,
    Probe,
}

#[derive(Default)]
pub(super) struct State {
    policy: Value,
    draft: Option<Value>,
    empty_mode: Option<String>,
    pending: Option<String>,
    feedback: Option<Result<String, String>>,
    changed: bool,
    reload: bool,
    activity: Vec<Value>,
}

impl State {
    pub(super) fn suspend(&mut self) {
        if self.pending.take().is_some() {
            // A pending save can still reach storage. Keep the local draft and
            // require a fresh comparison before using a delayed response.
            self.changed = true;
        }
        self.reload = false;
        self.activity.clear();
        self.feedback = None;
    }

    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn push(&mut self, event: &Value) {
        if event["id"].as_u64().is_none()
            || !event["profileId"].is_string()
            || rules::key(&event["route"]).is_none()
            || self.activity.iter().any(|v| v["id"] == event["id"])
        {
            return;
        }
        self.activity.insert(0, event.clone());
        self.activity
            .sort_by_key(|v| std::cmp::Reverse(v["id"].as_u64()));
        self.activity.truncate(160);
    }
    fn apply(&mut self, action: Action, snapshot: Value, zh: bool) -> Result<(), String> {
        if action != Action::Probe {
            let policy = &snapshot["policy"];
            if !policy["servers"].is_object() || !policy["tags"].is_object() {
                return Err(tr(
                    zh,
                    "无法识别线路策略。已保留上次读取的内容。",
                    "Invalid route policy. The previous snapshot is unchanged.",
                )
                .into());
            }
            self.policy = policy.clone();
            self.changed = false;
            if action == Action::Save {
                self.draft = None;
                self.empty_mode = None;
            }
        }
        for row in snapshot["activity"]
            .as_array()
            .into_iter()
            .flatten()
            .take(160)
        {
            self.push(row);
        }
        Ok(())
    }
}

impl Editor {
    pub(super) fn base_rule(&self) -> &Value {
        self.editing_id()
            .and_then(|id| self.routing.policy["servers"].get(id))
            .unwrap_or(&Value::Null)
    }
    pub(super) fn current_rule(&self) -> &Value {
        if self.editing_id().is_some() {
            self.routing
                .draft
                .as_ref()
                .unwrap_or_else(|| self.base_rule())
        } else {
            &self.form["sshRouteRule"]
        }
    }
    pub(super) fn route_mode(&self) -> &str {
        self.routing
            .empty_mode
            .as_deref()
            .or_else(|| self.current_rule()["mode"].as_str())
            .unwrap_or("inherit")
    }
    pub(super) fn routing_ready(&self) -> bool {
        self.routing.policy.is_object()
    }
    pub(super) fn route_pending(&self) -> bool {
        self.routing.draft.is_some() || self.routing.empty_mode.is_some()
    }
    fn write_rule(&mut self, mode: &str, paths: &[Value]) {
        if self.routing.busy() || self.testing {
            return;
        }
        let rule = route_rule(mode, paths);
        if !rules::valid(&rule) {
            return;
        }
        self.routing.empty_mode = (mode != "inherit" && paths.is_empty()).then(|| mode.to_string());
        if self.editing_id().is_some() {
            if !self.routing_ready() {
                return;
            }
            self.routing.draft = (self.base_rule() != &rule).then_some(rule);
        } else {
            self.form["sshRouteRule"] = rule;
        }
        self.routing.feedback = None;
        self.revision = storage::new_id("draft");
    }
    pub(super) fn set_mode(&mut self, mode: &str) {
        if matches!(mode, "inherit" | "auto" | "preferred" | "fixed") {
            self.write_rule(mode, &candidates(self.current_rule()));
        }
    }
    pub(super) fn set_candidate(&mut self, index: usize, value: &str) {
        let mut paths = candidates(self.current_rule());
        let mode = self.route_mode().to_string();
        if mode == "inherit" || index > paths.len() || index >= 4 || (mode == "fixed" && index > 0)
        {
            return;
        }
        let next = if value == "direct" {
            serde_json::json!({"type":"direct"})
        } else if let Some(id) = value
            .strip_prefix("proxy:")
            .filter(|id| self.proxies.iter().any(|p| p["id"] == *id))
        {
            serde_json::json!({"type":"proxy","proxyId":id})
        } else if let Some(adapter) = value
            .strip_prefix("interface:")
            .and_then(|id| self.interfaces.candidate(&self.form, id))
        {
            adapter
        } else {
            return;
        };
        if index == paths.len() {
            paths.push(next)
        } else {
            paths[index] = next
        }
        self.write_rule(&mode, &paths);
    }
    fn adjust(&mut self, index: usize, delta: isize) {
        let mode = self.route_mode().to_string();
        let mut paths = candidates(self.current_rule());
        if index >= paths.len() {
            return;
        }
        if delta == 0 {
            paths.remove(index);
        } else if let Some(to) = index.checked_add_signed(delta).filter(|&i| i < paths.len()) {
            paths.swap(index, to);
        } else {
            return;
        }
        self.write_rule(&mode, &paths);
    }
    fn route_request(&self, action: Action) -> Option<Request> {
        if self.network_revision().is_none()
            || self.routing.busy()
            || self.form["type"] != "ssh"
            || self.form["authType"] == "sshConfig"
            || !jumps(&self.form).is_empty()
        {
            return None;
        }
        match action {
            Action::Read => {
                (!self.route_pending() || self.editing_id().is_none()).then_some(Request::Read)
            }
            Action::Probe => {
                let id = self.editing_id()?;
                let (_, rule) = rules::resolve(&self.form, &self.routing.policy, Some(id));
                (!rule.is_null() && rules::valid(rule)).then(|| Request::Probe {
                    profile_id: id.to_owned(),
                })
            }
            Action::Save => {
                let expected = &self.routing.policy;
                let rule = self.routing.draft.as_ref()?;
                let policy = rules::change(expected, self.editing_id()?, rule)?;
                Some(Request::Save {
                    expected: expected.clone(),
                    policy,
                })
            }
        }
    }

    fn finish_policy(
        &mut self,
        key: &str,
        profile: Option<&str>,
        action: Action,
        result: Result<Value, String>,
        zh: bool,
    ) -> bool {
        if self.routing.pending.as_deref() != Some(key) {
            return false;
        }
        self.routing.pending = None;
        if self.editing_id() != profile || self.form["type"] != "ssh" {
            return false;
        }
        self.routing.feedback =
            match result.and_then(|snapshot| self.routing.apply(action, snapshot, zh)) {
                Ok(()) if action == Action::Save => {
                    Some(Ok(tr(zh, "线路策略已保存", "Route policy saved").into()))
                }
                Ok(()) => None,
                Err(error) => Some(Err(error)),
            };
        if action != Action::Probe {
            self.revision = storage::new_id("draft");
        }
        true
    }
}

impl Workspace {
    pub(super) fn run_route(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let Some(RouteService(call)) = cx.try_global::<RouteService>() else {
            return;
        };
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let Some(request) = editor.route_request(action) else {
            return;
        };
        let profile = editor.editing_id().map(str::to_owned);
        match &request {
            Request::Read => {}
            Request::Save { expected, policy } => {
                if &editor.routing.policy != expected || policy == expected {
                    return;
                }
            }
            Request::Probe { profile_id } => {
                let Some(saved) = self.store.profiles.iter().find(|v| v["id"] == *profile_id)
                else {
                    return;
                };
                let (_, rule) = rules::resolve(saved, &editor.routing.policy, Some(profile_id));
                if rule.is_null() || !rules::valid(rule) {
                    return;
                }
            }
        }
        editor.routing.reload = false;
        let future = call(self.store.app.clone(), request);
        let task: Reply = if cfg!(test) {
            future
        } else {
            let join = self.store.runtime.spawn(future);
            Box::pin(async move { join.await.map_err(|error| error.to_string())? })
        };
        let key = storage::new_id("policy");
        editor.routing.pending = Some(key.clone());
        editor.routing.feedback = None;
        cx.notify();
        cx.spawn(async move |ws, cx| {
            let result = cx.background_executor().spawn(task).await;
            let _ = ws.update(cx, |ws, cx| {
                let Some(e) = ws.editor.as_mut() else { return };
                if e.routing.pending.as_deref() != Some(key.as_str()) {
                    return;
                }
                if ws.store.locked {
                    e.routing.suspend();
                    return;
                }
                if e.finish_policy(&key, profile.as_deref(), action, result, ws.zh) {
                    if e.routing.reload && !e.route_pending() {
                        ws.run_route(Action::Read, cx);
                    }
                    cx.notify()
                }
            });
        })
        .detach();
    }

    // session.rs owns the shared IPC loop.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn editor_route_event(&mut self, event: &str, data: &Value, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        match event {
            "ssh-route:policy-changed" => {
                editor.routing.changed = true;
                if editor.routing.busy() {
                    editor.routing.reload = true
                } else if !editor.route_pending() {
                    self.run_route(Action::Read, cx);
                }
            }
            "ssh-route:activity"
                if editor
                    .editing_id()
                    .is_some_and(|id| data["profileId"] == id) =>
            {
                editor.routing.push(data)
            }
            _ => return,
        }
        cx.notify();
    }
}
