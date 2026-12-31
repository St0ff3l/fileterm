mod copilot;
mod desktop;
mod dock;
mod files;
mod host_tools;
pub(crate) mod insights;
mod layout;
mod panes;
mod serial;
mod sidebar;
pub(crate) use sidebar::MonitorPage;
#[cfg(test)]
pub(crate) use sidebar::monitor_fixture;
pub(crate) use sidebar::{monitor_source, uptime};
mod terminal;
mod transfer_strip;
mod version;
mod wings;

use crate::{Page, Store, Workspace, icon, tabs::Tab, tr};
use fileterm_lib::{
    AppError, commands,
    runtime::{StreamChannel, TerminalOutputDelivery},
};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::{broadcast::error::RecvError, mpsc};

fn caption_width(value: &str, mono: bool, w: &Window) -> Pixels {
    let mut style = w.text_style();
    if mono {
        style.font_family = sidebar::MONO.into();
    }
    w.text_system()
        .shape_line(
            value.to_owned().into(),
            crate::ui::text(11.).to_pixels(w.rem_size()),
            &[style.to_run(value.len())],
            None,
        )
        .width()
        .ceil()
}

pub struct Sessions {
    pub(crate) entrance: crate::motion::SessionEntrance,
    wings: wings::Wings,
    desktop: Option<desktop::Desktop>,
    desktop_fullscreen: desktop::Fullscreen,
    desktop_settings: HashMap<String, desktop::Options>,
    open_shares: Option<(
        String,
        Vec<fileterm_lib::services::rdp_shared_folders::RdpSharedFolder>,
    )>,
    pub(crate) insights: insights::Insights,
    pub order: Vec<Tab>,
    pub(crate) home_ids: crate::tabs::state::HomeIds,
    pub home: usize,
    pub tab_scroll: ScrollHandle,
    pub(crate) versions: HashMap<String, version::Board>,
    pub(crate) version_targets: Vec<(String, String)>,
    transfer: Option<Entity<files::transfer::Board>>,
    pub transfer_queue: bool,
    pub(crate) upload_notices: crate::status::UploadNotices,
    pub transfer_source: Option<String>,
    pub tabs: Vec<Value>,
    pub(crate) failed_close: std::collections::HashMap<String, u64>,
    pub active: Option<String>,
    pub(crate) inspector: Option<sidebar::Inspector>,
    pub snapshot: Value,
    screens: HashMap<String, terminal::Terminal>,
    pub(crate) line_paste: Option<terminal::paste::Pending>,
    serial: HashMap<String, serial::Panel>,
    ime_target: Option<(String, Option<String>)>,
    font_sizes: terminal::zoom::FontSizes,
    history_limit: usize,
    docks: HashMap<String, dock::Dock>,
    local_commands: std::collections::HashSet<String>,
    panels: HashMap<String, layout::PanelSize>,
    panel_preferences: Option<serde_json::Map<String, serde_json::Value>>,
    pending_panes: HashMap<String, String>,
    pane_drag: Option<panes::Resize>,
    dragging: Option<layout::Divider>,
    pub(crate) sidebar_width: f32,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) host_tools_open: bool,
    pub(crate) copilot_open: bool,
    chat: Option<Entity<copilot::Chat>>,
    pub(crate) focus: FocusHandle,
    input: mpsc::Sender<terminal::Write>,
    pub(crate) opening: bool,
    connecting_profiles: std::collections::HashSet<String>,
}

impl Sessions {
    pub(crate) fn refresh_history_limit(&mut self, preferences: &Value) {
        let limit = terminal::history_limit(preferences);
        if limit != self.history_limit {
            self.history_limit = limit;
            for term in self.screens.values_mut() {
                term.set_history_limit(limit);
            }
        }
    }

    pub fn new(store: &Store, window: &Window, cx: &mut Context<Workspace>) -> Self {
        let app = store.app.clone();
        let mut events = app.standalone_runtime().unwrap().subscribe_events();
        let registration = fileterm_lib::storage::new_id("gpui-prompt");
        let ready = store
            .runtime
            .spawn(commands::app_set_sudo_password_renderer_ready(
                app.clone(),
                "main".into(),
                registration.clone(),
                true,
            ));
        cx.on_release(move |ws, _| {
            let app = ws.store.app.clone();
            ws.store.runtime.spawn(async move {
                let _ = ready.await;
                let _ = commands::app_set_sudo_password_renderer_ready(
                    app,
                    "main".into(),
                    registration,
                    false,
                )
                .await;
            });
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let event = match events.recv().await {
                    Ok(e) => e,
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => {
                        let _ = this.update_in(cx, |this, w, cx| {
                            this.ui_preferences_changed(None, w, cx);
                            this.refresh_update_status(cx);
                            this.snapshot_task(
                                commands::app_get_snapshot(this.store.app.clone()),
                                false,
                                w,
                                cx,
                            )
                        });
                        continue;
                    }
                };
                if matches!(
                    event.event.as_str(),
                    "ssh:interaction" | "ssh:interaction-flow-ended"
                ) {
                    // Inputs and their Enter handlers must belong to the window showing the prompt.
                    let Some(view) = this.upgrade() else { break };
                    let owner = view.read_with(cx, |ws, _| ws.interaction_owner(&event.payload));
                    let _ = owner.update(cx, |_, w, cx| {
                        view.update(cx, |ws, cx| {
                            if event.event == "ssh:interaction" {
                                ws.request_interaction(event.payload, w, cx);
                            } else if let Some(flow) = event.payload.as_str() {
                                ws.end_interaction_flow(flow, w, cx);
                            }
                        })
                    });
                    continue;
                }
                if this
                    .update_in(cx, |this, w, cx| {
                        let data = event.payload;
                        match event.event.as_str() {
                            "sudo:password-request" => this.queue_prompt(data, w, cx),
                            "sudo:password-request-cancelled" => this.end_prompt(
                                data["requestId"].as_str().unwrap_or_default(),
                                w,
                                cx,
                            ),
                            "app:security-settings-changed" => {
                                this.security_settings_changed(&data, cx);
                            }
                            "app:ui-preferences-changed" => {
                                this.ui_preferences_changed(Some(&data), w, cx);
                            }
                            "ssh-route:activity" | "ssh-route:policy-changed" => {
                                this.editor_route_event(&event.event, &data, cx);
                            }
                            "serial:ports-changed" => this.serial_ports_changed(&data, cx),
                            "action:approval-request" if data["source"] == "ai-copilot" => {
                                this.copilot_approval(&data, cx);
                            }
                            "action:approval-request" => this.queue_approval(data, w, cx),
                            "app:update-status" => {
                                this.update_status_changed(data.clone(), cx);
                                this.update_status = data;
                                cx.notify();
                            }
                            "workspace:snapshot" => this.sessions.apply(data, cx),
                            "workspace:sessionMetrics" => this.apply_session_metrics(data, cx),
                            "transfer:update" => this.update_transfer(data, cx),
                            "workspace:remote-files" => {
                                if update_remote_files(&mut this.sessions.snapshot, data) {
                                    cx.notify();
                                }
                            }
                            "proxies:changed" | "tunnels:changed"
                                if this.page == crate::Page::Proxies && !this.store.locked =>
                            {
                                this.load_library(cx)
                            }
                            "serial:transfer-progress" => this.serial_progress(data, cx),
                            "terminal:state" => this.terminal_state(&data, cx),
                            _ => (),
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let (out, mut rx) = mpsc::unbounded_channel::<TerminalOutputDelivery>();
        let channel = StreamChannel::from_new_callback(move |chunk| {
            out.send(chunk).map_err(|_| "GPUI closed".to_string())
        });
        let channel_id = {
            // Registration starts the backend's terminal delivery task.
            let _guard = store.runtime.enter();
            commands::app_subscribe_terminal_data(app.clone(), "main".into(), channel)
        };
        cx.spawn(async move |this, cx| {
            while let Some(msg) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        if let Some(paste) = &mut this.sessions.line_paste {
                            paste.observe(&msg.tab_id, &msg.chunk, msg.skipped_bytes_before != 0);
                        }
                        let screen = this
                            .sessions
                            .screens
                            .entry(msg.tab_id.clone())
                            .or_insert_with(|| terminal::parser(this.sessions.history_limit));
                        if msg.skipped_bytes_before != 0 {
                            screen.process(b"\r\n[...]\r\n");
                        }
                        this.terminal_output(&msg.tab_id, msg.chunk.as_bytes(), cx);
                        commands::app_ack_terminal_data(
                            this.store.app.clone(),
                            "main".into(),
                            channel_id,
                            msg.delivery_id,
                        );
                        if this.sessions.visible_pane(&msg.tab_id) && !this.store.locked {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        // Keep keypress order across async writes, including fast repeats and paste.
        let (input, mut rx) = mpsc::channel::<terminal::Write>(256);
        let (errors, mut failures) = mpsc::unbounded_channel();
        store.runtime.spawn(async move {
            while let Some(input) = rx.recv().await {
                if let Err(e) = input.send(app.clone()).await {
                    let _ = errors.send(e.to_string());
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(error) = failures.recv().await {
                if this
                    .update(cx, |this, cx| this.show_error(error, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            entrance: Default::default(),
            wings: wings::Wings::new(),
            desktop: None,
            desktop_fullscreen: Default::default(),
            desktop_settings: HashMap::new(),
            open_shares: None,
            insights: insights::Insights::new(&store.app),
            order: vec![Tab::Home(Page::Overview)],
            home_ids: Default::default(),
            home: 0,
            tab_scroll: ScrollHandle::new(),
            versions: HashMap::new(),
            version_targets: vec![],
            transfer: None,
            transfer_queue: false,
            upload_notices: Default::default(),
            transfer_source: None,
            tabs: vec![],
            failed_close: Default::default(),
            active: None,
            inspector: None,
            snapshot: Value::Null,
            screens: HashMap::new(),
            ime_target: None,
            line_paste: None,
            serial: Default::default(),
            font_sizes: terminal::zoom::FontSizes::load(store),
            history_limit: terminal::history_limit(&store.preferences),
            sidebar_width: 220.,
            docks: HashMap::new(),
            local_commands: Default::default(),
            panels: HashMap::new(),
            panel_preferences: None,
            pending_panes: HashMap::new(),
            pane_drag: None,
            dragging: None,
            sidebar_collapsed: false,
            host_tools_open: false,
            copilot_open: false,
            chat: None,
            focus: cx.focus_handle(),
            input,
            opening: false,
            connecting_profiles: Default::default(),
        }
    }

    // Dashboard connections participate in monitoring without entering the tab strip.
    // Background sessions owned by CLI/MCP and split children stay separate.
    pub(crate) fn server_tabs(&self) -> impl Iterator<Item = &Value> {
        self.tabs.iter().chain(
            self.snapshot["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| {
                    t["isBackground"] == true
                        && t["source"].is_null()
                        && t["paneRootTabId"].is_null()
                }),
        )
    }

    pub(crate) fn apply(&mut self, mut snapshot: Value, cx: &mut Context<Workspace>) {
        if snapshot["workspaceRevision"].as_u64() <= self.snapshot["workspaceRevision"].as_u64() {
            return;
        }
        self.merge_monitoring_snapshot(&mut snapshot);
        self.tabs = snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["isBackground"] != true && t["paneRootTabId"].is_null())
            .cloned()
            .collect();
        self.versions.retain(|key, _| {
            key.starts_with("vc:")
                || self.tabs.iter().any(|tab| {
                    tab["id"] == key.as_str()
                        && tab["sessionType"] == "svn"
                        && tab["status"] == "connected"
                })
        });
        self.sync_tabs();
        self.desktop_settings
            .retain(|id, _| self.tabs.iter().any(|t| t["id"] == *id));
        if self
            .active
            .as_ref()
            .is_some_and(|id| !self.tabs.iter().any(|t| t["id"] == *id))
        {
            self.active = None;
            self.inspector = None;
        }
        self.docks.retain(|id, dock| {
            if snapshot["sessions"][id].is_null() {
                return false;
            }
            dock.retain_targets(&self.tabs, &snapshot);
            true
        });
        self.local_commands
            .retain(|id| !snapshot["sessions"][id].is_null());
        self.panels
            .retain(|id, _| !snapshot["sessions"][id].is_null());
        self.screens
            .retain(|id, _| !snapshot["sessions"][id].is_null());
        for tab in snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["isBackground"] != true)
        {
            let Some(id) = tab["id"].as_str() else {
                continue;
            };
            self.screens.entry(id.to_string()).or_insert_with(|| {
                let mut parser = terminal::parser(self.history_limit);
                if let Some(transcript) = snapshot["sessions"][id]["terminalTranscript"].as_str() {
                    parser.process(transcript.as_bytes());
                }
                parser
            });
        }
        snapshot["profiles"].take();
        snapshot["folders"].take();
        self.insights.observe(&self.snapshot, &snapshot, cx);
        self.serial.retain(|id, panel| {
            let session = &snapshot["sessions"][id];
            if session["connected"] != true {
                panel.stop_quick();
            }
            !session.is_null() && panel.revision == session["aiSessionRevision"]
        });
        if let Some(tasks) = snapshot["transfers"].as_array_mut() {
            crate::library::reconcile_transfers(&self.snapshot["transfers"], tasks);
        }
        self.upload_notices.retain(
            snapshot["transfers"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default(),
        );
        self.snapshot = snapshot;
        self.stop_stale_paste();
        cx.notify();
    }
}

impl Workspace {
    pub(crate) fn interaction_owner(
        &self,
        payload: &serde_json::Value,
    ) -> gpui_kit::AnyWindowHandle {
        // A queue shares focus restoration and window-bound input subscriptions.
        if let Some(current) = self.interactions.front() {
            return current.owner;
        }
        if payload["tabId"]
            .as_str()
            .is_some_and(|id| id.starts_with("connection-test-"))
            && let Some(child) = self.editor_window
        {
            return child;
        }
        self.main_window
    }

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
        self.run_snapshot(task, open, None, window, cx);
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
        if self.store.locked || !self.sessions.connecting_profiles.insert(id.clone()) {
            return;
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
            false,
            Some(id),
            w,
            cx,
        );
    }

    fn run_snapshot(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        open: bool,
        connecting: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if open {
            if self.sessions.opening || self.store.locked {
                return;
            }
            self.sessions.opening = true;
            cx.notify();
        }
        let origin = if open && !self.server_mode() {
            self.sessions.open_origin()
        } else {
            None
        };
        let job = self.store.runtime.spawn(task);
        cx.spawn_in(window, async move |this, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |this, w, cx| {
                if let Some(profile) = connecting {
                    this.sessions.connecting_profiles.remove(&profile);
                }
                if open {
                    this.sessions.opening = false;
                }
                match result {
                    Err(e) => this.show_error(e, cx),
                    Ok(snapshot) => {
                        let active = snapshot["activeTabId"].as_str().map(str::to_owned);
                        this.sessions.apply(snapshot, cx);
                        if open {
                            if !this.store.locked
                                && let (Some(origin), Some(id)) = (origin, active.as_deref())
                            {
                                this.replace_open_home(origin, id);
                            }
                            this.finish_open(active, w, cx);
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
    pub fn local_terminal(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.snapshot_task(
            commands::app_open_local_terminal(self.store.app.clone(), None),
            true,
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
        self.snapshot_task(
            commands::app_open_profile(self.store.app.clone(), id),
            true,
            w,
            cx,
        );
    }
    pub fn close_session(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        self.snapshot_task(
            commands::app_close_tab(self.store.app.clone(), id),
            false,
            w,
            cx,
        );
    }
    pub fn activate_session(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .sessions
            .server_tabs()
            .any(|t| t["id"] == id && t["isBackground"] == true)
        {
            return self.snapshot_task(
                commands::app_attach_background_session(self.store.app.clone(), id),
                true,
                w,
                cx,
            );
        }
        self.sessions.inspector = None;
        self.remember_host(&id);
        self.sessions.active = Some(id.clone());
        self.sessions.stop_stale_paste();
        self.sessions.focus.focus(w, cx);
        self.snapshot_task(
            commands::app_activate_tab(self.store.app.clone(), id),
            false,
            w,
            cx,
        );
        cx.notify();
    }
}

fn update_remote_files(snapshot: &mut Value, mut event: Value) -> bool {
    let Some(id) = event["tabId"].as_str() else {
        return false;
    };
    let Some(session) = snapshot["sessions"].get_mut(id) else {
        return false;
    };
    if !event["path"].is_string()
        || session["remotePath"] != event["path"]
        || !event["files"].is_array()
    {
        return false;
    }
    session["remoteFiles"] = event["files"].take();
    session["remoteFilesLoading"] = false.into();
    true
}

#[cfg(test)]
mod upload_tests {
    use super::update_remote_files;
    #[test]
    fn directory_upload_only_refreshes_the_current_path() {
        use serde_json::json;
        let mut snapshot =
            json!({"sessions":{"a":{"remotePath":"/new","remoteFilesLoading":true}}});
        let event = |path| json!({"tabId":"a","path":path,"files":[{"name":"uploaded"}]});
        assert!(!update_remote_files(&mut snapshot, event("/old")));
        assert_eq!(snapshot["sessions"]["a"]["remoteFilesLoading"], true);
        assert!(update_remote_files(&mut snapshot, event("/new")));
        assert_eq!(snapshot["sessions"]["a"]["remoteFilesLoading"], false);
        assert_eq!(
            snapshot["sessions"]["a"]["remoteFiles"][0]["name"],
            "uploaded"
        );
    }
}
