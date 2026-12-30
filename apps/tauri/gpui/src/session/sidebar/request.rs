//! Monitor controls are scoped to a tab and collector generation. The UI
//! deadline releases the pending indicator without cancelling accepted work.
use super::{Selection, Workspace, capable, monitor_source, peers, tr};
use fileterm_lib::commands;
use gpui_kit::{Context, Entity};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Start,
    Stop,
    Retry,
    Refresh,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Intent {
    tab: String,
    profile: String,
    session: String,
    active_generation: u64,
    source: String,
    generation: u64,
    target: String,
    peers: Vec<(String, u64)>,
    action: Action,
}

impl Intent {
    pub(super) fn capture(snapshot: &Value, id: &str, action: Action) -> Option<Self> {
        let sessions = &snapshot["sessions"];
        let own = &sessions[id];
        let (source, session) = monitor_source(sessions, id);
        let status = &session["monitoring"];
        let phase = status["phase"].as_str()?;
        if !capable(own) || !capable(session) {
            return None;
        }
        let peers = match action {
            Action::Start | Action::Stop if (phase == "stopped") == (action == Action::Start) => {
                let targets = peers(sessions, source, action == Action::Start);
                if targets.is_empty() {
                    return None;
                }
                targets
            }
            Action::Retry if matches!(phase, "paused" | "waiting" | "failed" | "disconnected") => {
                vec![]
            }
            Action::Refresh if matches!(phase, "starting" | "recovering") => vec![],
            _ => return None,
        };
        Some(Self {
            tab: id.to_owned(),
            source: source.to_owned(),
            profile: own["profileId"].as_str().unwrap_or_default().to_owned(),
            session: own["aiSessionRevision"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            active_generation: own["monitoring"]["generation"].as_u64()?,
            generation: status["generation"].as_u64()?,
            target: status["targetKey"].as_str().unwrap_or_default().to_owned(),
            peers,
            action,
        })
    }
    fn current(&self, ws: &Workspace) -> bool {
        ws.can_navigate()
            && ws.sessions.active.as_deref() == Some(&self.tab)
            && Self::capture(&ws.sessions.snapshot, &self.tab, self.action).as_ref() == Some(self)
    }
    // A follower may already have stopped. Compare the next target against the
    // original consent instead of recomputing a (now smaller) group.
    fn matches_target(&self, snapshot: &Value, id: &str, generation: u64) -> bool {
        let own = &snapshot["sessions"][&self.tab];
        let target = &snapshot["sessions"][id];
        capable(own)
            && capable(target)
            && own["aiSessionRevision"].as_str().unwrap_or_default() == self.session
            && own["profileId"].as_str().unwrap_or_default() == self.profile
            && target["profileId"].as_str().unwrap_or_default() == self.profile
            && target["monitoring"]["targetKey"]
                .as_str()
                .unwrap_or_default()
                == self.target
            && target["monitoring"]["generation"] == generation
    }
}

#[derive(Default)]
pub(super) struct Request {
    next: u64,
    pending: Option<u64>,
    pub(super) error: Option<Action>,
    clock: bool,
    poll: Option<String>,
}
impl Request {
    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn begin(&mut self) -> Option<u64> {
        if self.busy() {
            return None;
        }
        self.next += 1;
        self.pending = Some(self.next);
        self.error = None;
        self.pending
    }
    fn finish(&mut self, token: u64, error: Option<Action>) -> bool {
        if self.pending != Some(token) {
            return false;
        }
        self.pending = None;
        self.error = error;
        true
    }
    pub(super) fn message(&self, zh: bool) -> Option<&'static str> {
        self.error.map(|a| {
            if a == Action::Retry {
                tr(
                    zh,
                    "监控重试失败，请稍后重试。",
                    "Failed to retry monitoring. Try again later.",
                )
            } else {
                tr(
                    zh,
                    "无法更改监控状态，请稍后重试。",
                    "Could not change monitoring. Try again later.",
                )
            }
        })
    }
}

impl Workspace {
    pub(super) fn submit_monitor(
        &mut self,
        intent: Intent,
        state: &Entity<Selection>,
        cx: &mut Context<Self>,
    ) {
        if !intent.current(self) {
            return;
        }
        let action = intent.action;
        let automatic = action == Action::Refresh;
        let token = if automatic {
            None
        } else {
            let Some(token) = state.update(cx, |s, _| s.request.begin()) else {
                return;
            };
            cx.notify();
            Some(token)
        };
        if cfg!(test) {
            return;
        }
        let state = state.downgrade();
        if let Some(token) = token {
            let weak = state.clone();
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(20))
                    .await;
                let _ = view.update(cx, |_, cx| {
                    if let Some(state) = weak.upgrade()
                        && state.update(cx, |s, _| s.request.finish(token, Some(action)))
                    {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        let app = self.store.app.clone();
        let runtime = self.store.runtime.handle().clone();
        cx.spawn(async move |view, cx| {
            let mut error = None;
            let mut targets = intent.peers.clone();
            if targets.is_empty() {
                targets.push((intent.source.clone(), intent.generation));
            }
            for (id, generation) in targets {
                let allowed = view
                    .update(cx, |ws, cx| {
                        !ws.store.locked
                            && ws.sessions.active.as_deref() == Some(&intent.tab)
                            && intent.matches_target(&ws.sessions.snapshot, &id, generation)
                            && state
                                .upgrade()
                                .is_some_and(|s| s.read(cx).request.pending == token)
                    })
                    .unwrap_or(false);
                if !allowed {
                    error = Some(action);
                    break;
                }
                let target = id.clone();
                let app = app.clone();
                let result = runtime
                    .spawn(async move {
                        match action {
                            Action::Start | Action::Stop => {
                                commands::app_set_monitoring_enabled(
                                    app,
                                    id,
                                    generation,
                                    action == Action::Start,
                                )
                                .await
                            }
                            Action::Retry => {
                                commands::app_retry_monitoring(app.clone(), id, generation).await?;
                                commands::app_get_snapshot(app).await
                            }
                            Action::Refresh => commands::app_get_snapshot(app).await,
                        }
                    })
                    .await;
                let Ok(Ok(mut snapshot)) = result else {
                    error = Some(action);
                    break;
                };
                if view
                    .update(cx, |ws, cx| {
                        if ws.store.locked
                            || ws.sessions.active.as_deref() != Some(&intent.tab)
                            || !intent.matches_target(&ws.sessions.snapshot, &target, generation)
                            || !state
                                .upgrade()
                                .is_some_and(|s| s.read(cx).request.pending == token)
                        {
                            return false;
                        }
                        ws.sessions.merge_monitoring_snapshot(&mut snapshot);
                        ws.sessions.apply(snapshot, cx);
                        true
                    })
                    .ok()
                    != Some(true)
                {
                    break;
                }
            }
            if let Some(token) = token {
                let _ = view.update(cx, |ws, cx| {
                    if let Some(state) = state.upgrade()
                        && state.update(cx, |s, _| s.request.finish(token, error))
                        && !ws.store.locked
                        && ws.sessions.active.as_deref() == Some(&intent.tab)
                    {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn monitor_clock(
        &self,
        id: &str,
        state: &Entity<Selection>,
        status: &Value,
        visible: bool,
        cx: &mut Context<Self>,
    ) {
        let phase = status["phase"].as_str().unwrap_or_default();
        let poll =
            (visible && matches!(phase, "starting" | "recovering")).then(|| phase.to_owned());
        let (tick, refresh) = state.update(cx, |s, _| {
            let request = &mut s.request;
            let tick = visible
                && !request.clock
                && (status["lastSampleAt"].is_number() || status["nextRetryAt"].is_number());
            let refresh = poll.is_some() && request.poll != poll;
            request.poll = poll.clone();
            if tick {
                request.clock = true;
            }
            (tick, refresh)
        });
        if cfg!(test) {
            return;
        }
        let weak = state.downgrade();
        if tick {
            let state = weak.clone();
            cx.spawn(async move |view, cx| {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let _ = view.update(cx, |ws, cx| {
                    if let Some(state) = state.upgrade() {
                        state.update(cx, |s, _| s.request.clock = false);
                        if !ws.store.locked {
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        if refresh
            && let Some(intent) = Intent::capture(&self.sessions.snapshot, id, Action::Refresh)
        {
            cx.spawn(async move |view, cx| {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let _ = view.update(cx, |ws, cx| {
                    if let Some(state) = weak.upgrade()
                        && state.read(cx).request.poll == poll
                        && !state.read(cx).request.busy()
                    {
                        ws.submit_monitor(intent, &state, cx);
                    }
                });
            })
            .detach();
        }
    }
}

pub(super) fn timing(status: &Value, phase: &str, now: i64, zh: bool) -> Vec<String> {
    let mut messages = Vec::new();
    let max = status["maxAttempts"].as_u64().unwrap_or_default();
    let attempt = status["attempt"].as_u64().unwrap_or_default();
    if phase != "starting"
        && let Some(at) = status["lastSampleAt"].as_i64()
    {
        if phase != "stopped" {
            let age = now.saturating_sub(at).max(0) / 1000;
            messages.push(if zh {
                format!("上次采样距今 {age} 秒")
            } else {
                format!("Sample age {age}s")
            });
        }
        if let Some(stamp) = chrono::DateTime::from_timestamp_millis(at) {
            let time = stamp
                .with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string();
            messages.push(format!("{} {time}", tr(zh, "最后更新", "Last update")));
        }
    }
    if matches!(phase, "paused" | "waiting" | "failed" | "disconnected")
        && let Some(at) = status["nextRetryAt"].as_i64()
    {
        let seconds = at.saturating_sub(now).max(0).saturating_add(999) / 1000;
        let next = attempt.saturating_add(1);
        messages.push(if zh {
            format!("{seconds} 秒后重试 ({next}/{max})")
        } else {
            format!("Retry in {seconds}s ({next}/{max})")
        });
    }
    if phase == "recovering" && attempt > 0 {
        messages.push(format!("{} {attempt}/{max}", tr(zh, "正在尝试", "Attempt")));
    }
    if phase == "failed" && max > 0 {
        messages.push(if zh {
            format!("已用尽 {max} 次重试")
        } else {
            format!("All {max} retries used")
        });
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::{Action, Intent, Request, timing};
    use serde_json::json;
    #[test]
    fn confirmation_tracks_leader_peers_and_reconnects() {
        let mut s = json!({"sessions":{
            "a":{"profileId":"p","connected":true,"aiSessionRevision":"r","monitoring":{"generation":1,"phase":"shared","sharedFromTabId":"b","targetKey":"x"}},
            "b":{"profileId":"p","connected":true,"monitoring":{"generation":2,"phase":"healthy","targetKey":"x"}}
        }});
        let original = Intent::capture(&s, "a", Action::Stop).unwrap();
        assert_eq!(original.source, "b");
        assert!(original.matches_target(&s, "b", 2));
        assert!(!original.matches_target(&s, "b", 1));
        assert_eq!(original.peers, vec![("a".into(), 1), ("b".into(), 2)]);
        assert!(Intent::capture(&s, "a", Action::Start).is_none());
        assert!(Intent::capture(&s, "a", Action::Retry).is_none());
        s["sessions"]["a"]["aiSessionRevision"] = json!("new");
        assert!(!original.matches_target(&s, "b", 2));
        assert_ne!(Intent::capture(&s, "a", Action::Stop).unwrap(), original);
        s["sessions"]["b"]["monitoring"]["phase"] = json!("recovering");
        assert!(Intent::capture(&s, "a", Action::Refresh).is_some());
        s["sessions"]["b"]["monitoring"]["phase"] = json!("paused");
        assert!(Intent::capture(&s, "a", Action::Retry).is_some());
        s["sessions"]["a"]["connected"] = json!(false);
        assert!(Intent::capture(&s, "a", Action::Retry).is_none());
    }
    #[test]
    fn pending_timeout_releases_ui_and_old_completion_cannot_clear_a_retry() {
        let mut request = Request::default();
        let old = request.begin().unwrap();
        assert!(request.begin().is_none());
        assert!(request.finish(old, Some(Action::Retry)));
        assert!(request.message(false).is_some());
        let current = request.begin().unwrap();
        assert!(!request.finish(old, None));
        assert!(request.busy());
        assert!(request.finish(current, None));
        assert!(request.message(true).is_none());
        let status = json!({"lastSampleAt":1,"nextRetryAt":4001,"attempt":2,"maxAttempts":6});
        let labels = timing(&status, "waiting", 2000, false);
        assert_eq!(labels[0], "Sample age 1s");
        assert_eq!(labels[2], "Retry in 3s (3/6)");
        assert_eq!(timing(&status, "stopped", 2000, true).len(), 1);
        assert!(timing(&status, "starting", 2000, false).is_empty());
    }
}
