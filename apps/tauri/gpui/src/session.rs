mod copilot;
mod desktop;
mod dock;
mod files;
mod host_tools;
pub(crate) mod insights;
mod layout;
mod panes;
mod sidebar;
pub(crate) use sidebar::MonitorPage;
#[cfg(test)]
pub(crate) use sidebar::monitor_fixture;
pub(crate) use sidebar::{monitor_source, uptime};
mod terminal;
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

pub struct Sessions {
    wings: wings::Wings,
    desktop: Option<desktop::Desktop>,
    desktop_settings: HashMap<String, desktop::Options>,
    open_shares: Option<(
        String,
        Vec<fileterm_lib::services::rdp_shared_folders::RdpSharedFolder>,
    )>,
    pub(crate) insights: insights::Insights,
    pub order: Vec<Tab>,
    pub home: usize,
    pub tab_scroll: ScrollHandle,
    transfer: Option<Entity<files::transfer::Board>>,
    pub transfer_queue: bool,
    pub transfer_source: Option<String>,
    pub tabs: Vec<Value>,
    pub active: Option<String>,
    pub(crate) inspector: Option<sidebar::Inspector>,
    pub snapshot: Value,
    screens: HashMap<String, terminal::Terminal>,
    history_limit: usize,
    docks: HashMap<String, dock::Dock>,
    panels: HashMap<String, layout::PanelSize>,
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
    opening: bool,
}

impl Sessions {
    pub(crate) fn refresh_history_limit(&mut self, preferences: &Value) {
        self.history_limit = terminal::history_limit(preferences);
    }

    pub fn new(store: &Store, window: &Window, cx: &mut Context<Workspace>) -> Self {
        let app = store.app.clone();
        let mut events = app.web_runtime().unwrap().subscribe_events();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let event = match events.recv().await {
                    Ok(e) => e,
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => {
                        let _ = this.update_in(cx, |this, w, cx| {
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
                    let owner = view
                        .read_with(cx, |ws, _| ws.editor_window)
                        .unwrap_or(cx.window_handle());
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
                    .update_in(cx, |this, _, cx| {
                        let data = event.payload;
                        match event.event.as_str() {
                            "workspace:snapshot" => this.sessions.apply(data, cx),
                            "workspace:sessionMetrics" => this.apply_session_metrics(data, cx),
                            "transfer:update" => {
                                this.refresh_transfer_destination(&data, cx);
                                this.update_transfer(data, cx);
                            }
                            "tunnels:changed"
                                if this.page == crate::Page::Proxies && !this.store.locked =>
                            {
                                this.load_library(cx)
                            }
                            "terminal:state" => {
                                if let Some(id) = data["tabId"].as_str() {
                                    let item = &mut this.sessions.snapshot["sessions"][id];
                                    item["summary"] = data["summary"].clone();
                                    item["connected"] = data["connected"].clone();
                                    if let Some(status) = data["status"].as_str()
                                        && let Some(tab) =
                                            this.sessions.tabs.iter_mut().find(|t| t["id"] == id)
                                    {
                                        tab["status"] = status.into();
                                    }
                                    cx.notify();
                                }
                            }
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
                        let screen = this
                            .sessions
                            .screens
                            .entry(msg.tab_id.clone())
                            .or_insert_with(|| terminal::parser(this.sessions.history_limit));
                        if msg.skipped_bytes_before != 0 {
                            screen.process(b"\r\n[...]\r\n");
                        }
                        screen.process(msg.chunk.as_bytes());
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
            wings: wings::Wings::new(store),
            desktop: None,
            desktop_settings: HashMap::new(),
            open_shares: None,
            insights: insights::Insights::new(&store.app),
            order: vec![Tab::Home(Page::Overview)],
            home: 0,
            tab_scroll: ScrollHandle::new(),
            transfer: None,
            transfer_queue: false,
            transfer_source: None,
            tabs: vec![],
            active: None,
            inspector: None,
            snapshot: Value::Null,
            screens: HashMap::new(),
            history_limit: terminal::history_limit(&store.preferences),
            sidebar_width: 220.,
            docks: HashMap::new(),
            panels: HashMap::new(),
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
        }
    }

    pub(crate) fn apply(&mut self, mut snapshot: Value, cx: &mut Context<Workspace>) {
        if snapshot["workspaceRevision"].as_u64() <= self.snapshot["workspaceRevision"].as_u64() {
            return;
        }
        self.tabs = snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["isBackground"] != true && t["paneRootTabId"].is_null())
            .cloned()
            .collect();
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
        self.docks
            .retain(|id, _| !snapshot["sessions"][id].is_null());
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
        self.snapshot = snapshot;
        cx.notify();
    }
}

impl Workspace {
    pub(crate) fn snapshot_task(
        &mut self,
        task: impl Future<Output = Result<Value, AppError>> + Send + 'static,
        open: bool,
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
        let job = self.store.runtime.spawn(task);
        cx.spawn_in(window, async move |this, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |this, w, cx| {
                if open {
                    this.sessions.opening = false;
                }
                match result {
                    Err(e) => this.show_error(e, cx),
                    Ok(snapshot) => {
                        let active = snapshot["activeTabId"].as_str().map(str::to_owned);
                        this.sessions.apply(snapshot, cx);
                        if open && !this.store.locked {
                            if let Err(e) = this.store.reload() {
                                this.show_error(e, cx);
                            }
                            this.sessions.active = active
                                .filter(|id| this.sessions.tabs.iter().any(|t| t["id"] == *id));
                            if let Some(id) = this.sessions.active.clone() {
                                this.remember_host(&id);
                            }
                            this.sessions.inspector = None;
                            this.reveal_tab(this.sessions.selected());
                            if this.interactions.is_empty() && this.editor.is_none() {
                                this.sessions.focus.focus(w, cx);
                            }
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
        self.sessions.inspector = None;
        self.remember_host(&id);
        self.sessions.active = Some(id.clone());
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
