use super::{Entry, Panel, Side, Side::*, Workspace, remote_path, tr, unavailable};
use fileterm_lib::{AppError, commands, runtime::AppHandle, sessions::local_files as local};
use gpui_kit::{Context, PathPromptOptions, Window, component::WindowExt};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone)]
pub(super) enum Change {
    New(bool, String),
    Rename(String, String),
    Delete(Entry),
    Permissions(String, Value),
    Paste(Entry, bool),
}
pub(super) fn paste_changes(pane: &super::Pane, items: Vec<Entry>, cut: bool) -> Vec<Change> {
    let mut reserved = pane
        .items
        .iter()
        .map(|e| e.name.clone())
        .collect::<std::collections::HashSet<_>>();
    items
        .into_iter()
        .filter_map(|mut e| {
            let same = pane.side.parent(&e.path) == pane.path;
            if same && cut {
                return None;
            }
            e.name = allocate_name(&e, same, &mut reserved);
            Some(Change::Paste(e, cut))
        })
        .collect()
}
pub(super) fn allocate_name(e: &Entry, same: bool, reserved: &mut HashSet<String>) -> String {
    if !same && reserved.insert(e.name.clone()) {
        return e.name.clone();
    }
    let dot = e
        .name
        .rfind('.')
        .filter(|&i| !e.folder && i > 0 && i + 1 < e.name.len())
        .unwrap_or(e.name.len());
    let (stem, ext) = e.name.split_at(dot);
    let mut name = format!("{stem} copy{ext}");
    let mut attempt = 2;
    while !reserved.insert(name.clone()) {
        name = format!("{stem} copy {attempt}{ext}");
        attempt += 1;
    }
    name
}
#[derive(Clone)]
pub(super) enum Operation {
    Open(String),
    Follow(bool),
    Access(bool),
    TreeMode(bool),
    Default(Side),
    Transfer(super::batch::Batch),
    Archive(Side, Vec<String>, String, bool),
    Read(Side, Entry),
    Change(Side, Vec<Change>),
}
pub(in crate::session) async fn set_access(
    app: AppHandle,
    id: String,
    root: bool,
) -> Result<Value, AppError> {
    commands::app_set_remote_file_access_mode(
        app,
        id,
        if root { "root" } else { "user" }.into(),
        None,
    )
    .await
}

pub(super) enum ResultData {
    Snapshot(Value),
    Queued {
        snapshot: Option<Value>,
        errors: Vec<String>,
    },
    Listing(String, Vec<Value>),
    Preview(Side, Entry, Result<String, String>),
}

fn listing(directory: String) -> Result<ResultData, AppError> {
    let data = local::app_list_local_directory(Some(directory))?;
    Ok(ResultData::Listing(
        data.path,
        data.items.into_iter().map(|row| json!(row)).collect(),
    ))
}

fn local_change(dir: &str, op: Change) -> Result<(), AppError> {
    let check_new = |target: &str| {
        if Path::new(target)
            .symlink_metadata()
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
        {
            Ok(())
        } else {
            Err(AppError::Storage(format!(
                "Target already exists or is inaccessible: {target}"
            )))
        }
    };
    match op {
        Change::New(true, name) => local::app_create_local_directory(dir.into(), name),
        Change::New(false, name) => local::app_create_local_file(dir.into(), name),
        Change::Rename(path, name) => {
            check_new(&Local.join(dir, &name))?;
            local::app_rename_local_path(path, name)
        }
        Change::Permissions(path, options) => local::app_change_local_permissions(
            path,
            serde_json::from_value(options).map_err(|e| AppError::Command(e.to_string()))?,
        ),
        Change::Delete(e) => local::app_delete_local_path(e.path),
        Change::Paste(e, cut) => {
            let target = Local.join(dir, &e.name);
            check_new(&target)?;
            if cut {
                local::app_move_local_path(e.path, target)
            } else {
                local::app_copy_local_path(e.path, target)
            }
        }
    }
}

async fn remote_change(
    app: AppHandle,
    id: String,
    dir: &str,
    op: Change,
) -> Result<Value, AppError> {
    match op {
        Change::New(true, name) => {
            commands::app_create_remote_directory(app, id, dir.into(), name).await
        }
        Change::New(false, name) => {
            commands::app_create_remote_file(app, id, dir.into(), name).await
        }
        Change::Rename(path, name) => commands::app_rename_remote_path(app, id, path, name).await,
        Change::Permissions(path, options) => {
            commands::app_change_remote_permissions(
                app,
                id,
                path,
                serde_json::from_value(options).map_err(|e| AppError::Command(e.to_string()))?,
            )
            .await
        }
        Change::Delete(e) => {
            commands::app_delete_remote_path(app, id, e.path.clone(), e.target_type(), e.symlink)
                .await
        }
        Change::Paste(e, cut) => {
            let target = Remote.join(dir, &e.name);
            if cut {
                commands::app_move_remote_path(app, id, e.path, target).await
            } else {
                commands::app_copy_remote_path(app, id, e.path.clone(), target, e.target_type())
                    .await
            }
        }
    }
}
impl Operation {
    pub(super) fn editor_block(&self, zh: bool) -> Option<String> {
        match self {
            Self::Read(Remote, entry) => entry.editor_block(zh),
            _ => None,
        }
    }
    pub(super) async fn execute(
        self,
        app: AppHandle,
        id: String,
        profile: String,
        dir: String,
        local_dir: String,
    ) -> Result<ResultData, AppError> {
        let snapshot = match self {
            Self::Open(path) => commands::app_open_remote_path(app, id, path).await?,
            Self::Follow(enabled) => commands::app_set_follow_shell_cwd(app, id, enabled).await?,
            Self::Access(root) => set_access(app, id, root).await?,
            Self::TreeMode(enabled) => {
                commands::app_set_profile_file_pane_mode(
                    app,
                    profile,
                    if enabled { "remote-tree" } else { "local" }.into(),
                )
                .await?
            }
            Self::Default(side) => {
                commands::app_set_profile_default_directory(
                    app,
                    profile,
                    side.name().into(),
                    if side == Local { local_dir } else { dir },
                )
                .await?
            }
            Self::Read(side, e) => {
                let path = e.path.clone();
                let text = if side == Local {
                    tokio::task::spawn_blocking(move || {
                        local::app_read_local_file(path, Some("utf-8-preserve-bom".into()))
                    })
                    .await
                    .map_err(|err| AppError::Storage(err.to_string()))?
                } else {
                    commands::app_read_remote_file(app, id, path, Some("utf-8-preserve-bom".into()))
                        .await
                };
                return Ok(ResultData::Preview(
                    side,
                    e,
                    text.map_err(|e| e.to_string()),
                ));
            }
            Self::Change(Local, ops) => {
                return tokio::task::spawn_blocking(move || {
                    for change in ops {
                        local_change(&local_dir, change)?;
                    }
                    listing(local_dir)
                })
                .await
                .map_err(|err| AppError::Storage(err.to_string()))?;
            }
            Self::Change(Remote, ops) => {
                let mut snapshot = None;
                for change in ops {
                    snapshot = Some(remote_change(app.clone(), id.clone(), &dir, change).await?);
                }
                snapshot.ok_or_else(|| AppError::Storage("No file selected".into()))?
            }
            Self::Archive(from, paths, target, gzip) => {
                let first = paths
                    .first()
                    .ok_or_else(|| AppError::Command("No selection".into()))?
                    .clone();
                fileterm_lib::services::transfers::archive::queue(
                    &app,
                    id,
                    from == Local,
                    first,
                    target,
                    json!({"paths":paths,"gzip":gzip}),
                )
                .await?;
                commands::get_workspace_snapshot(app).await?
            }
            Self::Transfer(batch) => return Ok(batch.enqueue(app, id).await),
        };
        Ok(ResultData::Snapshot(snapshot))
    }
}

impl Panel {
    pub(super) fn current(&self, ws: &Workspace) -> bool {
        let session = &ws.sessions.snapshot["sessions"][&self.id];
        !ws.store.locked
            && ws.sessions.active.as_ref() == Some(&self.id)
            && session["aiSessionRevision"] == self.session_revision
            && session["profileId"].as_str().unwrap_or_default() == self.profile
            && (session["fileAccessMode"] == "root") == self.root
    }
    pub(super) fn load_local(
        &mut self,
        path: String,
        runtime: tokio::runtime::Handle,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_local_directory(path, runtime, true, w, cx);
    }
    pub(super) fn load_local_directory(
        &mut self,
        path: String,
        runtime: tokio::runtime::Handle,
        allow_prompt: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cfg!(test) || self.local.loading {
            return;
        }
        let listing_at_start = self.local.listing;
        self.local.loading = true;
        let requested = path.clone();
        let job = runtime.spawn_blocking(move || listing(path));
        cx.spawn_in(w, async move |panel, cx| {
            let outcome = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = panel.update_in(cx, |panel, w, cx| {
                panel.local.loading = false;
                if panel.local.listing != listing_at_start
                    || panel
                        .owner
                        .upgrade()
                        .is_none_or(|ws| ws.read(cx).store.locked)
                {
                    cx.notify();
                    return;
                }
                match outcome {
                    Ok(ResultData::Listing(path, items)) => {
                        panel.local.replace(path, &items, panel.zh, w, cx)
                    }
                    Err(e) if allow_prompt && e.contains("SMB_CREDENTIALS_REQUIRED") => {
                        panel.request_share(requested, w, cx);
                    }
                    Err(e) => {
                        panel.feedback = Some(Err(e));
                        panel.reset_input(Local, w, cx);
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn open_path(
        &mut self,
        side: Side,
        target: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.available(side) || target.is_empty() {
            return;
        }
        if side == Remote {
            self.run(Operation::Open(target), w, cx);
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) {
            return;
        }
        let target = if target != local::WINDOWS_DRIVES_PATH
            && !target.to_ascii_lowercase().starts_with("smb://")
            && Path::new(&target).is_relative()
            && self.local.path != local::WINDOWS_DRIVES_PATH
        {
            Local.join(&self.local.path, &target)
        } else {
            target
        };
        self.feedback = None;
        self.load_local(target, ws.store.runtime.handle().clone(), w, cx);
        cx.notify();
    }
    pub(super) fn run(&mut self, action: Operation, w: &mut Window, cx: &mut Context<Self>) {
        self.run_with_destination(action, None, w, cx)
    }

    fn run_with_destination(
        &mut self,
        action: Operation,
        selected: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let bookmark_dialog = if matches!(action, Operation::Default(_)) {
            w.active_dialog(cx)
        } else {
            None
        };
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) {
            return;
        }
        let session = &ws.sessions.snapshot["sessions"][&self.id];
        let local_only = matches!(
            action,
            Operation::Change(Local, _)
                | Operation::Read(Local, _)
                | Operation::Default(Local)
                | Operation::TreeMode(_)
        );
        if !local_only
            && (unavailable(session, ws.zh).is_some()
                || session["remoteFilesLoading"] == true
                || remote_path(session) != self.remote.path)
        {
            return;
        }
        if let Some(reason) = action.editor_block(ws.zh) {
            self.feedback = Some(Err(reason));
            cx.notify();
            return;
        }
        if cfg!(test)
            && matches!(
                action,
                Operation::Change(..)
                    | Operation::Transfer(..)
                    | Operation::Archive(..)
                    | Operation::Read(..)
            )
        {
            return;
        }
        let connection = self.connection;
        let preview = matches!(action, Operation::Read(..));
        let refresh_tree = self.tree_mode
            && (matches!(&action,Operation::Open(target) if target==&self.remote.path)
                || matches!(&action, Operation::Change(Remote, _)));
        let scope = self.file_scope();
        let refresh = matches!(action, Operation::TreeMode(_) | Operation::Default(_));
        let mode = if let Operation::TreeMode(next) = &action {
            Some(*next)
        } else {
            None
        };
        let pasted = matches!(&action,Operation::Change(_,ops) if matches!(ops.first(),Some(Change::Paste(_,true))));
        self.opening_remote = matches!(action, Operation::Open(_));
        let job = ws.store.runtime.spawn(action.execute(
            ws.store.app.clone(),
            self.id.clone(),
            self.profile.clone(),
            self.remote.path.clone(),
            self.local.path.clone(),
        ));
        self.busy = true;
        if bookmark_dialog.is_some() {
            self.bookmark_busy = true;
        }
        self.feedback = None;
        cx.spawn_in(w, async move |panel, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = panel.update_in(cx, |panel, w, cx| {
                panel.busy = false;
                if bookmark_dialog.is_some() {
                    panel.bookmark_busy = false;
                }
                panel.opening_remote = false;
                if owner.read(cx).store.locked
                    || connection != panel.connection
                    || (preview && scope != panel.file_scope())
                {
                    cx.notify();
                    return;
                }
                if result.is_ok()
                    && panel.current(owner.read(cx))
                    && let Some(dialog) = bookmark_dialog
                {
                    w.close_dialog_by_id(dialog, cx);
                }
                if refresh_tree && result.is_ok() {
                    panel.tree.refresh();
                }
                if pasted && result.is_ok() {
                    panel.clipboard = None;
                }
                if let Some(path) = selected
                    && scope == panel.file_scope()
                    && (matches!(&result, Ok(ResultData::Snapshot(_)))
                        || matches!(&result, Ok(ResultData::Queued { errors, .. }) if errors.is_empty()))
                {
                    panel.open_path(Local, path, w, cx);
                }
                match result {
                    Ok(ResultData::Snapshot(snapshot)) => {
                        if let Some(next) = mode {
                            panel.tree_mode = next;
                        }
                        let _ = panel.owner.update(cx, |ws, cx| {
                            ws.sessions.apply(snapshot, cx);
                            if refresh && let Err(e) = ws.store.reload() {
                                ws.show_error(e, cx);
                            }
                        });
                    }
                    Ok(ResultData::Queued { snapshot, errors }) => {
                        if let Some(snapshot) = snapshot {
                            let _ = panel
                                .owner
                                .update(cx, |ws, cx| ws.sessions.apply(snapshot, cx));
                        }
                        panel.feedback = Some(if errors.is_empty() {
                            Ok(tr(panel.zh, "已加入传输队列", "Added to transfers").into())
                        } else {
                            Err(errors.join("\n"))
                        });
                    }
                    Ok(ResultData::Listing(path, items)) => {
                        panel.local.replace(path, &items, panel.zh, w, cx)
                    }
                    Ok(ResultData::Preview(side, row, text)) => {
                        if owner.read(cx).store.locked || !panel.current(owner.read(cx)) {
                            return;
                        }
                        let tab = (side == Remote).then(|| panel.id.clone());
                        owner.update(cx, |ws, cx| ws.open_file_editor(tab, row.path, text, w, cx));
                    }
                    Err(e) => {
                        panel.feedback = Some(Err(e));
                        panel.reset_input(Remote, w, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn pick(&mut self, from: Side, w: &mut Window, cx: &mut Context<Self>) {
        self.pick_transfer(from, None, w, cx)
    }
    pub(super) fn pick_transfer(
        &mut self,
        from: Side,
        archive: Option<bool>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.available(Remote) {
            return;
        }
        let uploading = from == Local;
        let selected: Vec<_> = self.remote.picked().into_iter().map(|e| e.path).collect();
        if !uploading && selected.is_empty() {
            return;
        }
        let scope = self.file_scope();
        let current = self.remote.path.clone();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: uploading,
            directories: true,
            multiple: uploading,
            prompt: None,
        });
        cx.spawn_in(w, async move |panel, cx| {
            let choice = picker.await;
            let _ = panel.update_in(cx, |panel, w, cx| {
                if panel.file_scope() != scope
                    || panel.remote.path != current
                    || !panel.available(Remote)
                    || panel
                        .owner
                        .upgrade()
                        .is_none_or(|ws| !panel.current(ws.read(cx)))
                {
                    return;
                }
                match choice {
                    Ok(Ok(Some(paths))) => {
                        let paths: Vec<_> = paths
                            .into_iter()
                            .filter_map(|path| path.into_os_string().into_string().ok())
                            .collect();
                        if uploading {
                            panel.transfer_with_format(Local, paths, current, archive, w, cx);
                        } else if let Some(path) = paths.into_iter().next()
                            && let Some(download) =
                                panel.transfer_operation(Remote, selected, path.clone(), archive)
                        {
                            panel.run_with_destination(download, Some(path), w, cx);
                        }
                    }
                    Ok(Err(e)) => {
                        panel.feedback = Some(Err(e.to_string()));
                        cx.notify();
                    }
                    _ => {}
                }
            });
        })
        .detach();
    }
}
