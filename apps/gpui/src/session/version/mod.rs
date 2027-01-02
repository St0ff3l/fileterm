mod actions;
mod graph;
mod recent;
mod response;
mod review;
mod target;
mod view;
use crate::{
    Page, Workspace, tr,
    ui::{text, unit},
};
use fileterm_lib::{
    commands,
    runtime::AppHandle,
    sessions::{svn, version_control as vcs},
    storage::new_id,
};
use gpui_kit::{
    component::{
        WindowExt,
        button::ButtonVariant,
        dialog::DialogId,
        input::{InputEvent, InputState, TextareaState},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

use target::Source;

fn delay(remote: bool, git: bool, ms: u64, failures: u32) -> Duration {
    let base = match (remote, git) {
        (true, true) => 5000,
        (true, false) => 8000,
        (false, true) => 3000,
        _ => 4000,
    };
    Duration::from_millis((base.max(ms.saturating_mul(4)).min(30000) << failures.min(3)).min(30000))
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) struct Board {
    source: Source,
    from_home: bool,
    token: String,
    path: Entity<InputState>,
    message: Entity<TextareaState>,
    filter: Entity<InputState>,
    log_filter: Entity<InputState>,
    branch: String,
    remotes: bool,
    expanded: std::collections::HashMap<String, std::rc::Rc<std::cell::Cell<f32>>>,
    width: f32,
    resizing: Option<(Pixels, f32)>,
    recent_open: bool,
    switch_view: bool,
    transfer: Option<&'static str>,
    transfer_dialog: Option<DialogId>,
    pending_read: Option<(Value, bool)>,
    busy_since: Instant,
    revision: Entity<InputState>,
    destination: Entity<InputState>,
    root: String,
    kind: String,
    status: Value,
    selected: Vec<String>,
    staged: bool,
    tree: bool,
    collapsed: std::collections::HashSet<(bool, String)>,
    logs: Vec<Value>,
    log_scroll: ScrollHandle,
    more: bool,
    entries: Vec<Value>,
    directory: String,
    file: String,
    pending_document: Option<(String, bool)>,
    repo: bool,
    repository_view: Option<(Value, Vec<Value>, bool)>,
    preview: Value,
    comparison: std::rc::Rc<review::Comparison>,
    review_scroll: ListState,
    split: bool,
    wrap: bool,
    history: bool,
    recent: Vec<Value>,
    busy: bool,
    refreshing: bool,
    confirming: bool,
    error: Option<String>,
    notice: String,
    failures: u32,
    last_sync: Option<Instant>,
    next: Instant,
    timer: bool,
}
impl Board {
    fn new(
        source: Source,
        zh: bool,
        path: String,
        app: &AppHandle,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let repo = matches!(source, Source::Repository(_));

        let recent = if source == Source::Local {
            recent::load(app)
        } else {
            vec![]
        };
        let path = cx.new(|cx| InputState::new(w, cx).default_value(path));

        let filter = cx
            .new(|cx| InputState::new(w, cx).placeholder(tr(zh, "筛选文件...", "Filter files...")));
        let log_filter = cx.new(|cx| {
            InputState::new(w, cx).placeholder(tr(zh, "筛选提交...", "Filter commits..."))
        });
        cx.subscribe(&log_filter, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let message = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(1)
                .soft_wrap(true)
                .placeholder(tr(
                    zh,
                    "填写提交说明 (Ctrl/⌘+Enter)",
                    "Enter a commit message (Ctrl/⌘+Enter)",
                ))
        });
        cx.subscribe_in(&path, w, |ws, field, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) && !field.read(cx).is_composing() {
                if let Some(key) = ws
                    .sessions
                    .versions
                    .iter()
                    .find_map(|(key, b)| (b.path == *field && !b.repo).then(|| key.clone()))
                {
                    ws.run_version(&key, json!({"action":"locate"}), false, w, cx);
                }
            } else if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&filter, |ws, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(b) = ws
                    .sessions
                    .versions
                    .values_mut()
                    .find(|b| b.filter == field)
            {
                b.staged = false;
                b.selected.clear();
            }
            cx.notify()
        })
        .detach();
        let destination = cx.new(|cx| {
            InputState::new(w, cx).placeholder(tr(zh, "本机目标路径", "Local destination"))
        });
        cx.subscribe(&destination, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        cx.subscribe(&message, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        Self {
            source,
            from_home: false,
            token: new_id("vc"),
            path,
            filter,
            log_filter,
            branch: "all".into(),
            remotes: true,
            expanded: Default::default(),
            width: 304.,
            resizing: None,
            recent_open: false,
            switch_view: false,
            transfer: None,
            busy_since: Instant::now(),
            message,
            revision: cx.new(|cx| InputState::new(w, cx)),
            destination,
            transfer_dialog: None,
            pending_read: None,
            root: String::new(),
            kind: if repo { "svn" } else { "detect" }.into(),
            status: Value::Null,
            selected: vec![],
            staged: false,
            tree: false,
            collapsed: Default::default(),
            logs: vec![],
            log_scroll: ScrollHandle::new(),
            more: false,
            entries: vec![],
            directory: String::new(),
            file: String::new(),
            pending_document: None,
            repo,
            repository_view: None,
            preview: Value::Null,
            comparison: Default::default(),
            review_scroll: ListState::new(0, ListAlignment::Top, unit(80.)),
            split: true,
            wrap: true,
            history: false,
            recent,
            busy: false,
            refreshing: false,
            confirming: false,
            error: None,
            notice: String::new(),
            failures: 0,
            last_sync: None,
            next: Instant::now(),
            timer: false,
        }
    }
    fn foreground_busy(&self) -> bool {
        self.confirming || (self.busy && !self.refreshing)
    }

    fn editing(&self, cx: &App) -> bool {
        !self.repo
            && !self.root.is_empty()
            && self.path.read(cx).value().as_ref() != self.root.as_str()
    }
    fn revision_number(
        &mut self,
        zh: bool,
        cx: &mut Context<Workspace>,
    ) -> Result<Option<u64>, ()> {
        let raw = self.revision.read(cx).value();
        let text = raw.trim();
        if text.is_empty() {
            return Ok(None);
        }
        text.parse::<u64>().map(Some).map_err(|_| {
            self.error = Some(tr(zh, "请输入版本号", "Enter a revision number").into());
            cx.notify();
        })
    }
    fn staged_paths(&self) -> Vec<&str> {
        list(&self.status["changes"])
            .iter()
            .filter(|r| r["staged"] == true)
            .map(|r| string(&r["path"]))
            .collect()
    }
    fn accept_status(&mut self, status: Value, activated: bool) -> Option<Value> {
        let first = self.status.is_null();
        let changed = self.status != status;
        let reload_history = self.history
            && !first
            && (self.status["branch"] != status["branch"]
                || self.status["upstream"] != status["upstream"]
                || (!self.staged_paths().is_empty()
                    && !list(&status["changes"]).iter().any(|r| r["staged"] == true)));
        if changed {
            self.selected.retain(|path| {
                list(&status["changes"]).iter().any(|r| {
                    r["path"] == *path
                        && (self.kind != "git"
                            || r[if self.staged { "staged" } else { "unstaged" }] == true)
                })
            });
            if self.selected.is_empty() {
                self.staged = false;
            }
            self.status = status;
        }
        if self.history {
            return reload_history
                .then(|| json!({"action":"log","skip":0,"limit":self.logs.len().max(200)}));
        }
        let rows = list(&self.status["changes"]);
        if first
            && let Some(item) = rows.iter().find(|r| {
                r["path"] != "." && r["status"] != "unversioned" && r["conflicted"] != true
            })
        {
            let mut request = json!({"action":"compare","path":item["path"]});
            if !matches!(self.source, Source::Repository(_)) {
                request["staged"] = (item["staged"] == true).into();
            }
            return Some(request);
        }
        if self.preview["action"] == "compare" {
            let side = if self.preview["staged"] == true {
                "staged"
            } else {
                "unstaged"
            };
            if rows.iter().any(|r| {
                r["path"] == self.preview["path"] && (self.kind != "git" || r[side] == true)
            }) {
                return (activated || changed || !matches!(self.source, Source::Remote { .. }))
                    .then(|| self.preview.clone());
            }
        }
        if changed {
            self.preview = Value::Null;
        }
        None
    }
}
impl Workspace {
    pub(super) fn svn_page(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.sessions.versions.contains_key(id) {
            let profile = self
                .sessions
                .tabs
                .iter()
                .find(|t| t["id"] == id)
                .map(|t| &t["profileId"]);
            let dir = self
                .store
                .profiles
                .iter()
                .find(|p| Some(&p["id"]) == profile)
                .map(|p| string(&p["localPath"]))
                .unwrap_or_default()
                .to_owned();
            self.sessions.versions.insert(
                id.to_owned(),
                Board::new(
                    Source::Repository(id.into()),
                    self.zh,
                    dir,
                    &self.store.app,
                    w,
                    cx,
                ),
            );
            self.run_version(id, json!({"action":"list","path":""}), false, w, cx)
        }
        self.resume_version(id, w, cx);
        self.render_version(id, w, cx)
    }
    fn resume_version(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.vc_visible(key)
            && let Some((req, auto)) = self
                .sessions
                .versions
                .get_mut(key)
                .and_then(|b| b.pending_read.take())
        {
            self.run_version(key, req, auto, w, cx)
        }
    }

    pub(crate) fn sync_version_activation(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.sessions.versions.is_empty() || !w.is_window_active() || self.store.locked {
            self.sessions.active_version = None;
            return;
        }
        if self
            .sessions
            .active_version
            .as_deref()
            .is_some_and(|id| self.vc_visible(id))
        {
            return;
        }
        self.sessions.active_version = None;
        let key = if let Some(id) = &self.sessions.active {
            if !self.sessions.versions.contains_key(id) {
                return;
            }
            id.clone()
        } else if let Page::VersionControl(i) = self.page {
            format!("vc:{i}")
        } else {
            return;
        };
        let Some(board) = self.sessions.versions.get(&key) else {
            return;
        };
        self.sessions.active_version = Some(key.clone());
        if !board.repo
            && !board.status.is_null()
            && board.pending_read.is_none()
            && board.transfer.is_none()
            && !w.has_active_dialog(cx)
            && board
                .last_sync
                .is_none_or(|time| time.elapsed() >= Duration::from_millis(600))
        {
            self.run_version(
                &key,
                json!({"action":"status","activated":true}),
                true,
                w,
                cx,
            );
        }
    }

    fn vc_visible(&self, key: &str) -> bool {
        if self.store.locked {
            return false;
        }
        if let Some(id) = self.sessions.active.as_deref() {
            id == key
        } else {
            matches!(self.page,Page::VersionControl(i) if key==format!("vc:{i}"))
        }
    }
    fn run_version(
        &mut self,
        key: &str,
        req: Value,
        auto: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.vc_visible(key)
            || !self.sessions.versions.get(key).is_some_and(|b| {
                b.source.available(self) && !b.foreground_busy() && !(auto && b.busy)
            })
        {
            return;
        }
        let b = self.sessions.versions.get_mut(key).unwrap();
        let locate = req["action"] == "locate";
        if b.transfer.is_some() && b.transfer != req["action"].as_str() {
            return;
        }
        if !locate && b.editing(cx) {
            return;
        }
        let requested_path = locate.then(|| b.path.read(cx).value().to_string());
        let dir = if let Some(path) = &requested_path {
            path.trim().to_owned()
        } else {
            b.root.clone()
        };
        if locate && dir.is_empty() {
            return;
        }
        let source = b.source.clone();
        let kind = if locate {
            "detect".to_owned()
        } else {
            b.kind.clone()
        };
        let app = self.store.app.clone();
        let token = new_id("request");
        // A foreground operation supersedes a read-only poll. Its old response
        // must never replace the user's newer selection, preview or repository.
        b.token = token.clone();
        b.pending_read = None;
        if req["action"] == "cat" && req["previewOnly"] != true {
            b.begin_file(string(&req["path"]));
            b.pending_document = Some((string(&req["path"]).to_owned(), false));
        } else if req["action"] != "log" {
            b.pending_document = None;
        }
        if !auto && matches!(req["action"].as_str(), Some("compare" | "diff")) {
            b.leave_history();
            if req["action"] == "diff" {
                b.preview = Value::Null;
            }
        }
        b.busy = true;
        b.busy_since = Instant::now();
        b.refreshing = auto && !b.status.is_null();
        if !auto {
            if req["action"] != "status" {
                b.notice.clear();
            }
            b.error = None;
        }
        // Revision and preview continuations belong to this tab, never the SVN API.
        let mut request = req.clone();
        if let Some(fields) = request.as_object_mut() {
            fields.remove("reopen");
            fields.remove("previewOnly");
            fields.remove("previewFirst");
            fields.remove("activated");
        }
        let key = key.to_owned();
        let start = Instant::now();
        let task = self.store.runtime.spawn(async move {
            if locate && matches!(source, Source::Repository(_)) {
                return Ok(json!({"workingCopy":dir,"kind":"svn"}));
            }
            source.call(&app, &dir, &kind, request).await
        });
        cx.spawn_in(w, async move |ws, cx| {
            let result = task.await.map_err(|e| e.to_string()).and_then(|r| r);
            let result = match result {
                Ok(data) if data["original"].is_string() => {
                    let path = string(&req["path"]).to_owned();
                    let lines = cx
                        .background_executor()
                        .spawn(async move { review::Comparison::build(&data, &path) })
                        .await;
                    Ok(Response::Comparison(lines))
                }
                other => other.map(Response::Data),
            };
            let _ = ws.update_in(cx, |ws, w, cx| {
                let visible = ws.vc_visible(&key);
                let available = ws
                    .sessions
                    .versions
                    .get(&key)
                    .is_some_and(|b| b.source.available(ws));
                let Some(board) = ws
                    .sessions
                    .versions
                    .get_mut(&key)
                    .filter(|b| b.token == token)
                else {
                    return;
                };
                board.busy = false;
                if requested_path
                    .as_ref()
                    .is_some_and(|path| board.path.read(cx).value().as_ref() != path)
                {
                    board.refreshing = false;
                    cx.notify();
                    return;
                }
                if !visible {
                    board.pending_document = None;
                }
                let polling = std::mem::take(&mut board.refreshing);
                if !available {
                    cx.notify();
                    return;
                }
                let recent_changed = locate && result.is_ok() && board.source == Source::Local;
                let follow = match result {
                    Ok(result) => {
                        if !auto || board.failures > 0 {
                            board.error = None;
                        }
                        if !auto && req["action"] == "status" && !board.status.is_null() {
                            board.selected.clear();
                            board.staged = false;
                            board.leave_history();
                            board.preview = Value::Null;
                            // Explicit refresh previews the first change, unlike a post-write reload.
                            if req["previewFirst"] == true {
                                board.status = Value::Null;
                            }
                        }
                        board.failures = 0;
                        board.apply(result, &req, &ws.store, ws.zh, w, cx)
                    }
                    Err(e) => {
                        board.failures = board.failures.saturating_add(1);
                        let reason = e.trim_start_matches("command error: ");
                        if !auto && req["action"] == "status" && !board.notice.is_empty() {
                            let outcome = &board.notice;
                            board.error = Some(if ws.zh {
                                format!("{outcome}。工作副本状态刷新失败，请刷新后核对。{reason}")
                            } else {
                                format!("{outcome}. Status refresh failed. Refresh and check the working copy. {reason}")
                            });
                        } else if !(polling || auto && locate && not_a_repository(reason)) {
                            board.error = Some(reason.to_owned());
                        }
                        if !auto && req["action"] == "compare" {
                            board.preview = Value::Null;
                        }
                        None
                    }
                };
                if polling {
                    board.last_sync = Some(Instant::now());
                }
                board.next = Instant::now()
                    + delay(
                        matches!(board.source, Source::Remote { .. }),
                        board.kind == "git",
                        start.elapsed().as_millis() as u64,
                        board.failures,
                    );
                cx.notify();
                if visible && let Some(open) = board.finish_document(&req, follow.is_some()) {
                    ws.run_version(&key, open, false, w, cx);
                } else if let Some(next) = follow {
                    if visible {
                        ws.run_version(&key, next, auto, w, cx);
                    } else {
                        // Resume only the chained read when a hidden tab becomes active.
                        board.pending_read = Some((next, auto));
                    }
                }
                if recent_changed {
                    ws.sync_recent_repos(&key);
                }
            });
        })
        .detach();
        cx.notify();
    }
}

enum Response {
    Data(Value),
    Comparison(review::Comparison),
}

fn not_a_repository(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    [
        "no git repository or svn working copy",
        "not a git repository",
        "is not a working copy",
    ]
    .iter()
    .any(|s| message.contains(s))
}

#[cfg(test)]
mod tests;
