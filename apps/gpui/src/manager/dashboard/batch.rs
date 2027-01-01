//! A batch is a review of a particular template and a fixed set of SSH sessions.
//! Never silently retarget a run when the server selection or a session changes.
use crate::ui::PanelButton as _;
#[cfg(all(test, target_os = "macos"))]
mod previews;
mod targets;
#[cfg(test)]
mod tests;
mod view;

use super::{Row, Workspace};
use crate::{
    Page,
    commands::{belongs, parameters},
    tr,
    ui::unit,
};
use gpui_kit::{
    component::{
        Disableable, WindowExt,
        button::ButtonVariants,
        input::{InputEvent, InputState, TextareaState},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
pub(super) use targets::Selection;
use targets::{Host, LIMIT, eligible};

enum Mode {
    Prepare(&'static str, Option<(String, String)>),
    Run(Vec<Host>),
    History,
}

struct Dialog {
    owner: WeakEntity<Workspace>,
    mode: Mode,
    folder: String,
    folder_scroll: ScrollHandle,
    preview_code: Entity<TextareaState>,
    templates: Vec<Value>,
    folders: Vec<Value>,
    selected: String,
    params: BTreeMap<usize, Entity<InputState>>,
    edited: BTreeSet<usize>,
    history: Vec<Value>,
    run: Option<Value>,
    expanded: BTreeSet<usize>,
    pending: Option<u64>,
    serial: u64,
    error: Option<String>,
}

impl Workspace {
    pub(super) fn has_batch_targets(&self) -> bool {
        !self.dashboard.batch.available.is_empty()
    }
    pub(super) fn batch_check(&self, row: &Row, cx: &Context<Self>) -> Div {
        let s = &self.dashboard.batch;
        let mut cell = div().w(unit(18.)).flex_none();
        if s.available.contains_key(row.id) {
            let checked = s.checked.contains(row.id);
            let id = row.id.to_owned();
            cell = cell.child(
                crate::ui::selection::SelectionControl::new(SharedString::from(format!(
                    "dashboard-check-{id}"
                )))
                .checked(checked)
                .square(format!(
                    "{} {}",
                    tr(self.zh, "选择", "Select"),
                    row.columns[0]
                ))
                .disabled(!checked && s.visible_count() >= LIMIT)
                .on_change(cx.listener(move |ws, checked: &bool, _, cx| {
                    ws.dashboard.batch.toggle(&id, *checked);
                    cx.stop_propagation();
                    cx.notify();
                })),
            );
        }
        cell
    }
    pub(super) fn batch_tools(
        &self,
        rows: &[Row],
        selected: Option<&Row>,
        cx: &Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let s = &self.dashboard.batch;
        let hosts = s.hosts(rows);
        let label = tr(zh, "批量执行命令", "Run batch");
        let label = if hosts.is_empty() {
            label.to_owned()
        } else {
            format!("{label} ({})", hosts.len())
        };
        let visible = !s.available.is_empty();
        let connect = selected
            .into_iter()
            .chain(rows.iter())
            .find(|r| {
                r.status == 3
                    && r.node.text("type") == "ssh"
                    && r.node.text("deviceMode") != "network-device"
            })
            .map(|r| (r.id.to_owned(), r.columns[0].clone()));
        let hint = if visible {
            tr(zh, "最多选择 16 台 SSH 主机", "Select up to 16 SSH hosts")
        } else {
            tr(
                zh,
                "连接支持命令执行的 SSH 主机后，即可勾选。",
                "Connect an SSH host with shell integration first",
            )
        };
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .flex_none()
            .gap(unit(8.))
            .child(
                p.action_button("dashboard-batch-run")
                    .panel_label(label)
                    .disabled(hosts.len() > LIMIT)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        let mode = if !hosts.is_empty() {
                            Mode::Run(hosts.clone())
                        } else if visible {
                            Mode::Prepare(tr(zh, "请先选择主机", "Select hosts first"), None)
                        } else {
                            Mode::Prepare(hint, connect.clone())
                        };
                        ws.open_batch(mode, w, cx);
                    })),
            )
            .child(
                p.action_button("dashboard-batch-history")
                    .panel_label(tr(zh, "批量运行记录", "Batch history"))
                    .on_click(cx.listener(|ws, _, w, cx| {
                        ws.open_batch(Mode::History, w, cx);
                    })),
            )
            .child(
                div()
                    .text_size(crate::ui::text(12.))
                    .text_color(p.muted)
                    .child(hint),
            )
    }

    fn batch_live(&self, w: &Window) -> bool {
        self.page == Page::Overview
            && self.server_mode()
            && !self.store.locked
            && self.main_window == w.window_handle()
            && self.active_prompt(self.main_window).is_none()
    }

    fn open_batch(
        &mut self,
        mut mode: Mode,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Dialog>> {
        if !self.batch_live(w) {
            return None;
        }
        let zh = self.zh;
        let history = matches!(mode, Mode::History);
        if !history {
            if !cfg!(test)
                && let Err(e) = self.commands.load(&self.store)
            {
                self.show_error(e, cx);
                return None;
            }
            if self.commands.templates.is_empty() {
                mode = Mode::Prepare(
                    tr(
                        zh,
                        "请先在命令管理器中创建命令模板。",
                        "Create a command template in the command manager first.",
                    ),
                    None,
                );
            }
        }
        let owner = cx.weak_entity();
        let panel = cx.new(|cx| Dialog::new(owner, self, mode, w, cx));
        if history {
            panel.update(cx, |d, cx| d.load_history(self, cx));
        }
        let content = panel.clone();
        w.open_dialog(cx, move |d, w, cx| {
            let state = content.read(cx);
            let busy = state.running();
            let size = match state.mode {
                Mode::Prepare(..) => 420.,
                Mode::History if state.history.is_empty() => 420.,
                Mode::Run(_) if state.run.is_none() => 720.,
                _ => 640.,
            };
            crate::ui::confirm::panel_dialog(d, *cx.global::<crate::Palette>(), w, size)
                .title(crate::ui::confirm::closable_heading(
                    *cx.global::<crate::Palette>(),
                    state.title(zh),
                    None,
                    busy,
                ))
                .overlay_closable(!busy)
                .keyboard(!busy)
                .child(content.clone())
        });
        cx.notify();
        Some(panel)
    }
}

impl Dialog {
    fn new(
        owner: WeakEntity<Workspace>,
        ws: &Workspace,
        mode: Mode,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut templates = Vec::new();
        let mut folders = Vec::new();
        if matches!(mode, Mode::Run(_)) {
            templates = ws.commands.templates.clone();
            templates.sort_by(parameters::compare);
            folders = ws.commands.folders.clone();
            folders.sort_by(parameters::compare);
        }
        let preview_code = cx.new(|cx| TextareaState::new(w, cx).rows(14).soft_wrap(true));
        let mut d = Self {
            owner,
            mode,
            folder_scroll: ScrollHandle::new(),
            preview_code,
            templates,
            folders,
            selected: String::new(),
            folder: "all".into(),
            params: Default::default(),
            edited: Default::default(),
            history: vec![],
            run: None,
            expanded: Default::default(),
            pending: None,
            serial: 0,
            error: None,
        };
        d.choose(None, w, cx);
        d
    }
    fn running(&self) -> bool {
        self.pending.is_some() && matches!(self.mode, Mode::Run(_))
    }
    fn visible(&self) -> impl Iterator<Item = &Value> {
        self.templates.iter().filter(|t| belongs(t, &self.folder))
    }
    fn template(&self) -> Option<&Value> {
        self.visible().find(|t| t["id"] == self.selected)
    }
    fn choose(&mut self, id: Option<&str>, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || self.run.is_some() || id.is_some_and(|id| id == self.selected)
        {
            return;
        }
        let row = self.visible().find(|t| id.is_none_or(|id| t["id"] == id));
        let key = row
            .and_then(|t| t["id"].as_str())
            .unwrap_or_default()
            .to_string();
        let params =
            parameters::indices(row.and_then(|t| t["command"].as_str()).unwrap_or_default());
        self.selected = key;
        self.params.clear();
        self.edited.clear();
        self.error = None;
        for number in params
            .into_iter()
            .filter(|n| *n > 0 && (*n as u64) <= 9_007_199_254_740_991)
        {
            let field = cx.new(|cx| InputState::new(w, cx).placeholder(format!("[p#{number}]")));
            cx.subscribe_in(&field, w, move |d, input, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::Change)
                    && d.pending.is_none()
                    && d.params.get(&number) == Some(input)
                {
                    d.edited.insert(number);
                    d.update_preview(w, cx);
                    cx.notify();
                }
            })
            .detach();
            self.params.insert(number, field);
        }
        self.update_preview(w, cx);
        cx.notify();
    }

    fn choose_folder(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || self.run.is_some() || self.folder == id {
            return;
        }
        self.folder = id.to_owned();
        self.choose(None, w, cx);
    }

    fn update_preview(&self, w: &mut Window, cx: &mut Context<Self>) {
        let preview = self.preview(cx);
        self.preview_code
            .update(cx, |input, cx| input.set_value(preview, w, cx));
    }

    fn args(&self, cx: &App) -> BTreeMap<usize, String> {
        self.params
            .iter()
            .filter(|(n, _)| self.edited.contains(n))
            .map(|(n, v)| (*n, v.read(cx).value().to_string()))
            .collect()
    }
    fn preview(&self, cx: &App) -> String {
        let command = self
            .template()
            .and_then(|template| template["command"].as_str())
            .unwrap_or_default();
        parameters::render(command, &self.args(cx), false)
    }
    fn begin(&mut self) -> u64 {
        self.serial += 1;
        self.pending = Some(self.serial);
        self.error = None;
        self.serial
    }

    fn load_history(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        let token = self.begin();
        if cfg!(test) {
            return;
        }
        let app = ws.store.app.clone();
        let task = ws
            .store
            .runtime
            .spawn_blocking(move || fileterm_lib::commands::app_list_command_batches(app));
        cx.spawn(async move |this, cx| {
            let data = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
                .map(Value::Array);
            let _ = this.update(cx, |d, cx| d.finish(token, data, cx));
        })
        .detach();
    }

    fn start(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Mode::Run(hosts) = &self.mode else { return };
        if self.run.is_some() || self.pending.is_some() || hosts.is_empty() || hosts.len() > LIMIT {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !ws.batch_live(w) {
            return;
        }
        let zh = ws.zh;
        let Some(template) = self.template() else {
            return;
        };
        let Some(raw) = template["command"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
        else {
            return;
        };
        let live = eligible(ws.sessions.server_tabs(), &ws.sessions.snapshot["sessions"]);
        if !ws.commands.templates.contains(template)
            || hosts.iter().any(|h| {
                live.get(&h.target.profile) != Some(&h.target)
                    || !ws.dashboard.batch.checked.contains(&h.target.profile)
                    || !ws.store.profiles.iter().any(|p| {
                        p["id"] == h.target.profile
                            && p["type"] == "ssh"
                            && p["deviceMode"] != "network-device"
                    })
            })
        {
            self.error = Some(
                tr(
                    zh,
                    "会话或模板已变化，请重新选择并核对。",
                    "A session or template changed. Review the selection again.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let id = self.selected.clone();
        let raw = raw.to_owned();
        let args = self.args(cx);
        if parameters::render(&raw, &args, false).trim().is_empty() {
            return;
        }
        let targets = match serde_json::from_value::<Vec<fileterm_lib::commands::CommandBatchTarget>>(
            json!(hosts.iter().map(|h| h.target.request()).collect::<Vec<_>>()),
        ) {
            Ok(t) => t,
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let app = ws.store.app.clone();
        let runtime = ws.store.runtime.handle().clone();
        let token = self.begin();
        cx.notify();
        w.refresh();
        if cfg!(test) {
            return;
        }
        let task = runtime.spawn(fileterm_lib::commands::app_run_command_batch(
            app,
            "main".into(),
            id,
            raw,
            args,
            targets,
        ));
        cx.spawn_in(w, async move |this, cx| {
            let data = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
                .and_then(|run| serde_json::to_value(run).map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |d, w, cx| {
                d.finish(token, data, cx);
                w.refresh();
            });
        })
        .detach();
    }

    fn finish(&mut self, token: u64, result: Result<Value, String>, cx: &mut Context<Self>) {
        if self.pending != Some(token) {
            return;
        }
        self.pending = None;
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if ws.store.locked || ws.page != Page::Overview {
            self.params.clear();
            self.templates.clear();
            return;
        }
        match result {
            Ok(Value::Array(mut history)) if matches!(self.mode, Mode::History) => {
                if history
                    .iter()
                    .any(|v| !v["id"].is_string() || !v["results"].is_array())
                {
                    self.error =
                        Some(tr(ws.zh, "无法读取批量命令历史。", "Invalid batch history.").into());
                    cx.notify();
                    return;
                }
                for entry in &mut history {
                    if let Some(rows) = entry.get_mut("results").and_then(Value::as_array_mut) {
                        for row in rows.iter_mut().filter_map(Value::as_object_mut) {
                            row.remove("output");
                            row.remove("error");
                        }
                    }
                }
                self.run = history.first().cloned();
                self.history = history;
            }
            Ok(run) if run["results"].is_array() && matches!(self.mode, Mode::Run(_)) => {
                self.run = Some(run);
                self.params.clear();
                self.templates.clear();
            }
            Ok(_) => {
                self.error =
                    Some(tr(ws.zh, "无法读取批量命令结果。", "Invalid batch result.").into())
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }
}
