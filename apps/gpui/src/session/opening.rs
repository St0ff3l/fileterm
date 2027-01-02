use crate::{Workspace, settings::agent::AgentLaunch};
use fileterm_lib::{AppError, commands, sessions::local_terminal::LocalTerminalLaunchOptions};
use gpui_kit::{prelude::*, *};
use serde_json::Value;

enum Action {
    Update,
    BusyUpdate,
    DesktopConnection(String, tokio::sync::OwnedMutexGuard<()>),
    Activate,
    Select(String),
    Attach,
    ReplaceHome,
}

struct LocalTerminal {
    id: String,
    command: Option<String>,
}

impl Workspace {
    pub(crate) fn finish_open(
        &mut self,
        active: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.store.locked {
            if let Err(e) = self.store.reload() {
                self.show_error(e, cx);
            }
            if active
                .as_ref()
                .is_some_and(|id| !self.sessions.tabs.iter().any(|t| t["id"] == *id))
            {
                return;
            }
            self.sessions.activation_request += 1;
            self.sessions.active = active;
            self.sessions.stop_stale_paste();
            if let Some(id) = self.sessions.active.clone() {
                self.remember_host(&id);
            }
            self.sessions.inspector = None;
            self.reveal_tab(self.sessions.selected());
            if self.can_navigate() {
                self.sessions.focus.focus(w, cx);
            }
        }
    }

    pub(crate) fn snapshot_task(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        open: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Pane changes and explicit reconnects operate on the current tab.
        if open && self.sessions.pending_opens != 0 {
            return;
        }
        self.run_snapshot(
            task,
            if open {
                Action::Activate
            } else {
                Action::Update
            },
            None,
            window,
            cx,
        );
    }

    pub(crate) fn busy_snapshot(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.run_snapshot(task, Action::BusyUpdate, None, window, cx);
    }

    pub(super) fn desktop_connection_task(
        &mut self,
        id: &str,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.sessions.active.as_deref() != Some(id) {
            return;
        }
        let Some(tab) = self
            .sessions
            .tabs
            .iter()
            .find(|tab| tab["id"] == id && tab["status"] != "connecting")
        else {
            return;
        };
        let profile = tab["profileId"].clone();
        let revision = self.sessions.snapshot["sessions"][id]["aiSessionRevision"].clone();
        let Some(options) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        if options.connection_busy || options.connection_pending {
            return;
        }
        let queue = options.actions.clone();
        if let Ok(turn) = queue.clone().try_lock_owned() {
            return self.start_desktop_connection(id, turn, task, window, cx);
        }
        options.connection_pending = true;
        cx.notify();
        let id = id.to_owned();
        cx.spawn_in(window, async move |view, cx| {
            let turn = queue.lock_owned().await;
            let _ = view.update_in(cx, |ws, w, cx| {
                let Some(options) = ws.sessions.desktop_settings.get_mut(&id) else {
                    return;
                };
                if !options.owns_action(&turn) {
                    return;
                }
                options.connection_pending = false;
                cx.notify();
                if !ws.store.locked
                    && ws.sessions.snapshot["sessions"][&id]["aiSessionRevision"] == revision
                    && ws.sessions.active.as_ref() == Some(&id)
                    && ws.sessions.tabs.iter().any(|tab| {
                        tab["id"] == id
                            && tab["profileId"] == profile
                            && tab["status"] != "connecting"
                    })
                {
                    ws.start_desktop_connection(&id, turn, task, w, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn start_desktop_connection(
        &mut self,
        id: &str,
        turn: tokio::sync::OwnedMutexGuard<()>,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(options) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        if !options.owns_action(&turn) {
            return;
        }
        options.connection_error = None;
        options.connection_busy = true;
        self.release_desktop_input();
        cx.notify();
        self.run_snapshot(
            task,
            Action::DesktopConnection(id.to_owned(), turn),
            None,
            window,
            cx,
        );
    }

    pub(crate) fn connect_server(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if !self.server_mode()
            || self
                .store
                .profiles
                .iter()
                .any(|p| p["id"] == id && matches!(p["type"].as_str(), Some("rdp" | "vnc" | "svn")))
        {
            return self.open_profile(id, w, cx);
        }
        let existing = self
            .sessions
            .tabs
            .iter()
            .find(|t| {
                t["profileId"] == id && matches!(t["status"].as_str(), Some("closed" | "error"))
            })
            .and_then(|t| t["id"].as_str())
            .map(str::to_owned);
        let app = self.store.app.clone();
        let profile = id.clone();
        self.run_snapshot(
            async move {
                match existing {
                    Some(tab) => commands::app_reconnect_tab(app, tab).await,
                    None => commands::app_open_profile_background(app, profile).await,
                }
            },
            Action::Update,
            Some(id),
            w,
            cx,
        );
    }

    fn run_snapshot(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        action: Action,
        connecting: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_snapshot(
            async move { Ok((task.await?, None)) },
            action,
            connecting,
            window,
            cx,
        );
    }

    fn submit_snapshot(
        &mut self,
        task: impl Future<Output = Result<(Value, Option<LocalTerminal>), AppError>> + Send + 'static,
        action: Action,
        connecting: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let open = !matches!(
            action,
            Action::Update | Action::BusyUpdate | Action::DesktopConnection(..)
        );
        if (open || connecting.is_some()) && self.store.locked {
            return;
        }
        // All profile entry points share Tauri's per-window runProfileOpenOnce
        // guard. Local terminals have no profile and each launch is intentional.
        if let Some(profile) = &connecting
            && !self.sessions.connecting_profiles.insert(profile.clone())
        {
            return;
        }
        if open {
            self.sessions.pending_opens += 1;
        }
        if matches!(action, Action::BusyUpdate) {
            self.sessions.pending_updates += 1;
        }
        if open || connecting.is_some() || matches!(action, Action::BusyUpdate) {
            cx.notify();
        }
        let origin = if matches!(action, Action::ReplaceHome) {
            self.sessions.open_origin()
        } else {
            None
        };
        let rollback = if let Action::Select(id) = &action {
            let previous = self.sessions.active.replace(id.clone());
            self.remember_host(id);
            self.sessions.stop_stale_paste();
            Some((previous, self.sessions.inspector.take()))
        } else {
            None
        };
        if matches!(action, Action::Select(_) | Action::Attach) {
            self.sessions.activation_request += 1;
        }
        let request = self.sessions.activation_request;
        let job = self.store.runtime.spawn(task);
        cx.spawn_in(window, async move |this, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |this, w, cx| {
                if let Action::DesktopConnection(id, turn) = &action {
                    let options = this
                        .sessions
                        .desktop_settings
                        .get_mut(id)
                        .filter(|o| o.owns_action(turn));
                    if let Some(options) = options {
                        options.connection_busy = false;
                        if !this.store.locked {
                            options.connection_error = result.as_ref().err().cloned();
                        }
                        cx.notify();
                    }
                    if result.is_err() {
                        return;
                    }
                }
                if let Some(profile) = &connecting {
                    this.sessions.connecting_profiles.remove(profile);
                }
                if open {
                    this.sessions.pending_opens -= 1;
                }
                if matches!(action, Action::BusyUpdate) {
                    this.sessions.pending_updates -= 1;
                }
                match result {
                    Err(e) => {
                        // Only roll back the optimistic selection that actually failed.
                        if let (Action::Select(id), Some((previous, inspector))) =
                            (&action, rollback)
                            && request == this.sessions.activation_request
                            && !this.store.locked
                            && this.sessions.active.as_ref() == Some(id)
                            && previous
                                .as_ref()
                                .map_or(this.sessions.home < this.sessions.order.len(), |key| {
                                    this.sessions.tabs.iter().any(|t| t["id"] == *key)
                                })
                        {
                            if let Some(key) = &previous {
                                this.remember_host(key);
                            }
                            this.sessions.active = previous;
                            this.sessions.inspector = inspector;
                            this.sessions.stop_stale_paste();
                            this.reveal_tab(this.sessions.selected());
                        }
                        this.show_error(e, cx)
                    }
                    Ok((snapshot, startup)) => {
                        let active = startup
                            .as_ref()
                            .map(|local| local.id.clone())
                            .or_else(|| snapshot["activeTabId"].as_str().map(str::to_owned));
                        let revision = snapshot["workspaceRevision"].as_u64().unwrap_or_default();
                        if (matches!(action, Action::ReplaceHome) || connecting.is_some())
                            && revision >= this.sessions.last_open_revision
                        {
                            this.error = None;
                        }
                        this.sessions.apply(snapshot, cx);
                        // A slower response still owns its originating home, but
                        // must not reactivate an older session over a newer open.
                        if open
                            && !matches!(action, Action::Select(_))
                            && (!matches!(action, Action::Attach | Action::Activate)
                                || request == this.sessions.activation_request)
                            && (!matches!(action, Action::Activate)
                                || revision
                                    >= this.sessions.snapshot["workspaceRevision"]
                                        .as_u64()
                                        .unwrap_or_default())
                        {
                            if !this.store.locked
                                && let (Some(origin), Some(id)) = (origin, active.as_deref())
                            {
                                this.replace_open_home(origin, id);
                            }
                            if revision >= this.sessions.last_open_revision {
                                this.sessions.last_open_revision = revision;
                                this.finish_open(active, w, cx);
                            }
                        }
                        if let Some(LocalTerminal {
                            id,
                            command: Some(command),
                        }) = startup
                            && !this.store.locked
                            && this
                                .sessions
                                .tabs
                                .iter()
                                .any(|t| t["id"] == id && t["sessionType"] == "local")
                        {
                            // Never route a delayed startup command to the active tab.
                            let write = this.store.runtime.spawn(commands::app_write_terminal(
                                this.store.app.clone(),
                                id,
                                format!("{command}\r"),
                                None,
                                None,
                            ));
                            cx.spawn(async move |owner, cx| {
                                if let Err(e) = write
                                    .await
                                    .map_err(|e| e.to_string())
                                    .and_then(|result| result.map_err(|e| e.to_string()))
                                {
                                    let _ = owner.update(cx, |ws, cx| ws.show_error(e, cx));
                                }
                            })
                            .detach();
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn launch_agent(
        &mut self,
        request: AgentLaunch,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if w.window_handle() == self.main_window {
            self.open_terminal(Some(request), w, cx);
        } else {
            // The settings window can close before the PTY is ready.
            let main = self.main_window;
            let view = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = main.update(cx, |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| ws.open_terminal(Some(request), w, cx));
                });
            });
        }
    }

    pub fn local_terminal(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.open_terminal(None, w, cx);
    }

    fn open_terminal(&mut self, request: Option<AgentLaunch>, w: &Window, cx: &mut Context<Self>) {
        let app = self.store.app.clone();
        let options = request.as_ref().map(|agent| LocalTerminalLaunchOptions {
            title: Some(agent.title.clone()),
            ..Default::default()
        });
        self.submit_snapshot(
            async move {
                let (id, snapshot) = commands::open_local_terminal_with_id(app, options).await?;
                Ok((
                    snapshot,
                    Some(LocalTerminal {
                        id,
                        command: request.map(|agent| agent.command),
                    }),
                ))
            },
            Action::ReplaceHome,
            None,
            w,
            cx,
        );
    }
    pub fn open_profile(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if w.window_handle() != self.main_window {
            let main = self.main_window;
            let view = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = main.update(cx, |_, w, cx| {
                    #[cfg(any(windows, target_os = "linux"))]
                    crate::tray::restore(w, cx);
                    #[cfg(not(any(windows, target_os = "linux")))]
                    w.activate_window();
                    let _ = view.update(cx, |ws, cx| ws.open_profile(id, w, cx));
                });
            });
            return;
        }
        self.run_snapshot(
            commands::app_open_profile(self.store.app.clone(), id.clone()),
            Action::ReplaceHome,
            Some(id),
            w,
            cx,
        );
    }
    pub(crate) fn attach_background(&mut self, id: String, w: &Window, cx: &mut Context<Self>) {
        self.run_snapshot(
            commands::app_attach_background_session(self.store.app.clone(), id),
            Action::ReplaceHome,
            None,
            w,
            cx,
        );
    }

    pub fn close_session(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        self.busy_snapshot(commands::app_close_tab(self.store.app.clone(), id), w, cx);
    }
    pub fn activate_session(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        if self
            .sessions
            .server_tabs()
            .any(|t| t["id"] == id && t["isBackground"] == true)
        {
            return self.run_snapshot(
                commands::app_attach_background_session(self.store.app.clone(), id),
                Action::Attach,
                None,
                w,
                cx,
            );
        }
        self.select_snapshot(
            commands::app_activate_tab(self.store.app.clone(), id.clone()),
            id,
            w,
            cx,
        );
    }

    pub(crate) fn select_snapshot(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.store.locked {
            self.sessions.focus.focus(w, cx);
            self.run_snapshot(task, Action::Select(id), None, w, cx);
        }
    }
}

#[cfg(test)]
mod tests;
