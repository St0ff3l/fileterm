//! Runtime forwards live for one connected SSH session. The worker responds
//! to every operation with a full snapshot. Serialize mutations so a delayed
//! list can never replace a newer change, and never persist this draft.
mod dialog;
#[cfg(test)]
mod tests;
mod view;

use super::{Panel, View, Workspace, tr};
use fileterm_lib::commands;
use gpui_kit::{
    App, Context, Window,
    component::{WindowExt, dialog::DialogId},
};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Tunnels {
    scope: Option<u64>,
    generation: u64,
    modal_ticket: u64,
    mask: bool,
    pending: Option<Action>,
    rows: Vec<Value>,
    error: Option<Failure>,
    draft: Option<dialog::Draft>,
    modal: Option<(DialogId, Modal)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    List,
    Create(Value),
    Start(Value),
    Stop(Value),
    Delete(Value),
}

#[derive(Debug)]
enum Failure {
    Validation(String),
    Service(String),
}

enum Modal {
    Create,
    Delete { row: Value, failed: bool },
}

fn running(row: &Value) -> bool {
    matches!(row["status"].as_str(), Some("starting" | "running"))
}

fn name(row: &Value) -> String {
    row["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{} {}",
                row["kind"].as_str().unwrap_or("—").to_uppercase(),
                row["bindPort"].as_u64().unwrap_or_default()
            )
        })
}

fn endpoint(row: &Value, host: &str, port: &str) -> String {
    let host = row[host].as_str().unwrap_or("—");
    let port = row[port]
        .as_u64()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "—".into());
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

impl Tunnels {
    fn failure(&self, zh: bool) -> Option<String> {
        self.error.as_ref().map(|error| match error {
            Failure::Validation(message) => message.clone(),
            Failure::Service(message) => self.service_error(message, zh),
        })
    }

    // Bind failures can echo addresses beyond the endpoints in the last snapshot.
    fn service_error(&self, message: &str, zh: bool) -> String {
        if self.mask {
            tr(
                zh,
                "隧道操作失败。隐藏连接地址时不显示服务详情。",
                "Tunnel operation failed. Service details are hidden while addresses are masked.",
            )
            .to_owned()
        } else {
            message.to_owned()
        }
    }

    pub(super) fn scope_active(&self) -> bool {
        self.scope.is_some()
    }
    fn has_row(&self, row: &Value) -> bool {
        if row["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
            return false;
        }
        let mut matches = self.rows.iter().filter(|r| r["id"] == row["id"]);
        matches.next() == Some(row) && matches.next().is_none()
    }

    fn permits(&self, action: &Action) -> bool {
        if self.pending.is_some() {
            return false;
        }
        match (action, self.modal.as_ref().map(|(_, m)| m)) {
            (Action::List, None) | (Action::Create(_), Some(Modal::Create)) => true,
            (Action::Start(row), None) => self.has_row(row) && !running(row),
            (Action::Stop(row), None) => self.has_row(row) && running(row),
            (Action::Delete(row), Some(Modal::Delete { row: expected, .. })) => {
                row == expected && self.has_row(row) && row["runtimeOnly"] == true
            }
            _ => false,
        }
    }

    pub(super) fn invalidate(&mut self, w: &mut Window, cx: &mut App) {
        if let Some((id, _)) = self.modal.take() {
            w.defer(cx, move |w, cx| w.close_dialog_by_id(id, cx));
        }
        *self = Self {
            generation: self.generation.wrapping_add(1),
            ..Default::default()
        };
    }
}

impl Panel {
    pub(super) fn tunnel_session(&self, ws: &Workspace) -> bool {
        let session = &ws.sessions.snapshot["sessions"][&self.id];
        self.view == View::Tunnels
            && self.ssh
            && self.can_tunnel
            && self.current(ws)
            && session["connected"] == true
            && session["capabilities"]["tunnels"] == true
    }

    fn tunnels_live(&self, cx: &App) -> bool {
        self.tunnels.scope == Some(self.connection)
            && self
                .owner
                .upgrade()
                .is_some_and(|ws| self.tunnel_session(ws.read(cx)))
    }

    pub(super) fn sync_tunnels(&mut self, ws: &Workspace, w: &mut Window, cx: &mut Context<Self>) {
        let scope = self.tunnel_session(ws).then_some(self.connection);
        let mask = ws.store.preferences["maskConnectionAddresses"] == true;
        if self.tunnels.scope == scope {
            self.tunnels.mask = mask;
            return;
        }
        self.tunnels.invalidate(w, cx);
        self.tunnels.mask = mask;
        self.tunnels.scope = scope;
        if scope.is_some() {
            let generation = self.tunnels.generation;
            cx.defer_in(w, move |panel, w, cx| {
                if panel.tunnels.generation == generation {
                    panel.begin_tunnel(Action::List, w, cx);
                }
            });
        }
    }

    fn begin_tunnel(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        if !self.tunnels_live(cx) || !self.tunnels.permits(&action) {
            return;
        }
        if let Some((id, _)) = &self.tunnels.modal
            && w.active_dialog(cx) != Some(*id)
        {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let tab = self.id.clone();
        self.tunnels.generation = self.tunnels.generation.wrapping_add(1);
        let ticket = self.tunnels.generation;
        self.tunnels.pending = Some(action.clone());
        if matches!(action, Action::Create(_)) {
            self.tunnels.error = None;
        }
        if let Some((_, Modal::Delete { failed, .. })) = &mut self.tunnels.modal {
            *failed = false;
        }
        let app = ws.store.app.clone();
        let runtime = ws.store.runtime.handle().clone();
        cx.notify();
        if cfg!(test) {
            #[cfg(all(test, windows))]
            if matches!(action, Action::List) && cx.has_global::<crate::visual::PreviewDialogs>() {
                let rows = owner.read(cx).sessions.snapshot["previewTunnels"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                self.finish_tunnel(ticket, Ok(rows), w, cx);
            }
            return;
        }
        let job = runtime.spawn(async move {
            let id = |row: Value| row["id"].as_str().unwrap_or_default().to_owned();
            match action {
                Action::List => commands::app_list_ssh_tunnels(app, tab).await,
                Action::Create(draft) => commands::app_create_ssh_tunnel(app, tab, draft).await,
                Action::Start(row) => commands::app_start_ssh_tunnel(app, tab, id(row)).await,
                Action::Stop(row) => commands::app_stop_ssh_tunnel(app, tab, id(row)).await,
                Action::Delete(row) => commands::app_delete_ssh_tunnel(app, tab, id(row)).await,
            }
        });
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |panel, w, cx| {
                panel.finish_tunnel(ticket, result, w, cx)
            });
        })
        .detach();
    }

    fn finish_tunnel(
        &mut self,
        ticket: u64,
        result: Result<Vec<Value>, String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ticket != self.tunnels.generation || self.tunnels.pending.is_none() {
            return;
        }
        if !self.tunnels_live(cx) {
            self.tunnels.invalidate(w, cx);
            cx.notify();
            return;
        }
        let action = self.tunnels.pending.take();
        match result {
            Ok(rows) => {
                self.tunnels.rows = rows;
                self.tunnels.error = None;
                if matches!(action, Some(Action::Create(_))) {
                    self.tunnels.draft = None;
                }
                if let Some((id, _)) = self.tunnels.modal.take() {
                    w.defer(cx, move |w, cx| w.close_dialog_by_id(id, cx));
                }
            }
            Err(error) => {
                if let Some((_, Modal::Delete { failed, .. })) = &mut self.tunnels.modal {
                    *failed = true;
                }
                self.tunnels.error = Some(Failure::Service(error));
            }
        }
        cx.notify();
    }
}
