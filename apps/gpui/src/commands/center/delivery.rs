use super::*;
use fileterm_lib::runtime::AppHandle;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Target {
    pub id: String,
    root: Option<String>,
    pub local: bool,
    pub profile: String,
    pub revision: Option<String>,
    pub title: String,
    pub index: usize,
}

impl Target {
    pub(super) fn tab_id(&self) -> &str {
        self.root.as_deref().unwrap_or(&self.id)
    }

    pub(super) fn same_binding(&self, other: &Self) -> bool {
        self.id == other.id
            && self.root == other.root
            && self.local == other.local
            && self.profile == other.profile
            && self.revision == other.revision
    }
    fn from_tab(snapshot: &Value, tab: &Value) -> Option<Self> {
        let id = tab["id"].as_str().filter(|id| !id.is_empty())?;
        let session = &snapshot["sessions"][id];
        let local = tab["sessionType"] == "local";
        if tab["isBackground"] == true || (!local && tab["sessionType"] != "ssh") {
            return None;
        }
        let revision = if session["connected"] == true {
            session["aiSessionRevision"]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        } else {
            None
        };
        Some(Self {
            id: id.to_owned(),
            root: tab["paneRootTabId"].as_str().map(str::to_owned),
            local,
            revision,
            profile: tab["profileId"]
                .as_str()
                .or_else(|| session["profileId"].as_str())
                .unwrap_or_default()
                .to_owned(),
            index: 0,
            title: tab["title"].as_str().unwrap_or(id).to_owned(),
        })
    }
    pub(super) fn current(ws: &Workspace) -> Option<Self> {
        if ws.store.locked {
            return None;
        }
        let active = ws.command_pane_id()?;
        let snapshot = &ws.sessions.snapshot;
        let tab = snapshot["tabs"]
            .as_array()?
            .iter()
            .find(|v| v["id"] == active)?;
        Self::from_tab(snapshot, tab)
    }
    pub(super) fn available(ws: &Workspace, source: &Self) -> Vec<Self> {
        let snapshot = &ws.sessions.snapshot;
        let mut seen = std::collections::HashSet::new();
        let mut targets: Vec<_> = snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|tab| tab["paneRootTabId"].is_null() || source.local)
            .filter_map(|tab| Self::from_tab(snapshot, tab))
            .filter(|v| {
                v.revision.is_some()
                    && v.local == source.local
                    && (!source.local || source.id == v.id)
            })
            .filter(|v| seen.insert(v.id.clone()))
            .enumerate()
            .map(|(fallback, mut target)| {
                target.index = ws
                    .sessions
                    .order
                    .iter()
                    .position(|t| matches!(t,crate::tabs::Tab::Session(id) if id==&target.id))
                    .unwrap_or(ws.sessions.order.len() + fallback)
                    + 1;
                target
            })
            .collect();
        targets.sort_by_key(|t| t.index);
        targets
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Request {
    pub nonce: String,
    pub source: Target,
    pub targets: Vec<Target>,
    pub payload: String,
    pub temporary: Option<(String, bool)>,
}

fn selected(source: &Target, available: &[Target], prefs: &Preferences) -> Vec<Target> {
    // The active pane accepts direct writes but is not an extra broadcast tab.
    if source.root.is_some() && !source.local && prefs.send_scope == "current" {
        return if source.revision.is_some() {
            vec![source.clone()]
        } else {
            Vec::new()
        };
    }
    available
        .iter()
        .filter(|v| {
            if v.local != source.local || v.revision.is_none() {
                return false;
            }
            if source.local {
                return v.same_binding(source);
            }
            match prefs.send_scope.as_str() {
                "current" => v.same_binding(source),
                "all-ssh" => true,
                "selected-ssh" => prefs.selected_tab_ids.contains(&v.id),
                _ => false,
            }
        })
        .cloned()
        .collect()
}

fn encode(value: &str, normalize: bool, append: bool) -> String {
    let mut text = if normalize {
        value.replace("\r\n", "\r").replace('\n', "\r")
    } else {
        value.to_owned()
    };
    if append {
        text.push('\r');
    }
    text
}

impl Request {
    async fn send(self, app: AppHandle) -> Result<(), String> {
        if cfg!(test) {
            return Err("Terminal transport disabled in isolated tests".into());
        }
        let mut jobs = tokio::task::JoinSet::new();
        for target in self.targets {
            let app = app.clone();
            let data = self.payload.clone();
            jobs.spawn(async move {
                let revision = target.revision.ok_or_else(|| target.title.clone())?;
                // The template endpoint has no expected-revision argument and
                // indexes its args by n-1. Submit the text already resolved by
                // numeric index, with the same revision fence as the dock.
                commands::app_write_terminal(app, target.id, data, None, Some(revision))
                    .await
                    .map_err(|e| format!("{}: {e}", target.title))
            });
        }
        let mut failures = vec![];
        while let Some(result) = jobs.join_next().await {
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => failures.push(error),
                Err(error) => failures.push(error.to_string()),
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("\n"))
        }
    }
}

impl Center {
    pub(super) fn persist_targets(&mut self, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) || self.source.local || self.busy.is_some() {
            return;
        }
        let prefs = if self.preferences.remember_selection {
            self.preferences.clone()
        } else {
            Preferences::default()
        };
        if let Err(e) = commands::app_set_command_send_preferences(ws.store.app.clone(), prefs) {
            self.message = Some(Err(e.to_string()));
        }
        cx.notify();
    }
    pub(super) fn recipients(&self) -> Vec<Target> {
        selected(&self.source, &self.targets, &self.preferences)
    }
    pub(super) fn ready(&self, cx: &App) -> bool {
        self.busy.is_none()
            && !self.recipients().is_empty()
            && if self.temporary_mode() {
                !self.temporary.read(cx).value().trim().is_empty()
            } else {
                !self.editing && self.row().is_some() && !self.resolved(false, cx).trim().is_empty()
            }
    }
    pub(super) fn prepare(&self, ws: &Workspace, cx: &App) -> Option<Request> {
        if !self.current(ws) || !self.ready(cx) {
            return None;
        }
        let targets = self.recipients();
        if selected(
            &self.source,
            &Target::available(ws, &self.source),
            &self.preferences,
        ) != targets
        {
            return None;
        }
        let temporary = self.temporary_mode().then(|| {
            (
                self.temporary.read(cx).value().trim().to_owned(),
                self.append,
            )
        });
        let text = if let Some((draft, _)) = &temporary {
            draft.clone()
        } else {
            let row = self.row()?;
            if !ws.commands.templates.contains(row) {
                return None;
            }
            self.resolved(false, cx)
        };
        Some(Request {
            nonce: fileterm_lib::storage::new_id("command-request"),
            source: self.source.clone(),
            targets,
            payload: encode(&text, self.source.local || temporary.is_some(), self.append),
            temporary,
        })
    }
    pub(super) fn send(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let Some(request) = self.prepare(ws, cx) else {
            self.message = Some(Err(tr(
                self.zh,
                "请检查命令内容和可用的发送目标。",
                "Review the command and available targets.",
            )
            .into()));
            cx.notify();
            return;
        };
        self.busy = Some(request.clone());
        self.message = None;
        if cfg!(test) {
            // Fixture tests inject the completion explicitly through finish.
            cx.notify();
            return;
        }
        let nonce = request.nonce.clone();
        let job = ws.store.runtime.spawn(request.send(ws.store.app.clone()));
        cx.spawn(async move |center, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = center.update(cx, |center, cx| center.finish(&nonce, result, cx));
        })
        .detach();
        cx.notify();
    }
    pub(super) fn finish(
        &mut self,
        nonce: &str,
        result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.busy.take_if(|item| item.nonce == nonce) else {
            return;
        };
        cx.notify();
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !request.source.same_binding(&self.source) || !self.current(ws) {
            return;
        }
        let live = Target::available(ws, &self.source);
        if !request.targets.iter().all(|v| {
            v.same_binding(&self.source) || live.iter().any(|target| target.same_binding(v))
        }) {
            return;
        }
        match result {
            Ok(()) => {
                self.message = Some(Ok(tr(self.zh, "已发送", "Sent").into()));
                if let Some((draft, append)) = request.temporary {
                    self.sent_history(draft, append, cx);
                }
            }
            Err(error) => self.message = Some(Err(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Preferences, Target, encode, selected};
    use serde_json::json;
    #[test]
    fn target_scope_excludes_background_missing_and_offline_tabs_and_preserves_line_endings() {
        let snapshot = json!({"sessions":{"a":{"connected":true,"aiSessionRevision":"5"},"b":{"connected":true,"aiSessionRevision":"2"}}});
        let target = |id: &str, kind: &str, hidden: bool| {
            Target::from_tab(
                &snapshot,
                &json!({"id":id,"sessionType":kind,"isBackground":hidden}),
            )
        };
        let a = target("a", "ssh", false).unwrap();
        let b = target("b", "ssh", false).unwrap();
        let local = target("a", "local", false).unwrap();
        let mut visible = local.clone();
        visible.index = 3;
        visible.title = "renamed".into();
        assert_eq!(
            selected(
                &local,
                std::slice::from_ref(&visible),
                &Preferences::default()
            ),
            [visible]
        );
        let offline = target("c", "ssh", false).unwrap();
        assert!(target("a", "ssh", true).is_none() && target("a", "rdp", false).is_none());
        let all = vec![a.clone(), b.clone(), local.clone(), offline];
        let mut prefs = Preferences::default();
        assert_eq!(selected(&a, &all, &prefs), std::slice::from_ref(&a));
        prefs.send_scope = "all-ssh".into();
        assert_eq!(selected(&a, &all, &prefs), [a.clone(), b.clone()]);
        assert_eq!(selected(&local, &all, &prefs), [local]);
        prefs.send_scope = "selected-ssh".into();
        prefs.selected_tab_ids = vec!["b".into(), "c".into(), "b".into()];
        assert_eq!(selected(&a, &all, &prefs), [b]);
        assert_eq!(encode("a\r\nb\nc", true, true), "a\rb\rc\r");
        assert_eq!(encode("a\nb", false, false), "a\nb");
    }
}
