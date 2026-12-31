//! A queue acknowledgement does not mean bytes have reached the destination.
//! Keep the last accepted snapshot and report per-path failures independently.
use super::{Entry, Operation, Pane, Panel, Side, Side::*, actions::ResultData, tr};
use fileterm_lib::{commands, runtime::AppHandle, sessions::local_files::WINDOWS_DRIVES_PATH};
use gpui_kit::{Context, Window};
mod conflict;
use serde_json::{Value, json};

#[derive(Clone)]
struct File {
    path: String,
    kind: String,
    name: Option<String>,
}

#[derive(Clone)]
pub(super) struct Batch {
    from: Side,
    files: Vec<File>,
    target: String,
    skip: bool,
}

impl Batch {
    pub(super) fn from_paths(
        from: Side,
        paths: Vec<String>,
        remote: &Pane,
        target: String,
        drop_target: bool,
    ) -> Option<Self> {
        let files = paths
            .into_iter()
            .map(|path| {
                let kind = if from == Remote {
                    remote
                        .items
                        .iter()
                        .find(|row| row.regular() && row.path == path)?
                        .target_type()
                } else {
                    if path.is_empty() || path == WINDOWS_DRIVES_PATH {
                        return None;
                    }
                    "file".into()
                };
                Some(File {
                    path,
                    kind,
                    name: None,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            from,
            files,
            target,
            skip: from == Remote && !drop_target,
        })
    }
    fn clipboard(from: Side, entries: Vec<Entry>, destination: &Pane) -> Self {
        let mut reserved = destination
            .items
            .iter()
            .map(|row| row.name.clone())
            .collect();
        let files = entries
            .into_iter()
            .filter(Entry::regular)
            .map(|entry| {
                let name = super::actions::allocate_name(&entry, false, &mut reserved);
                File {
                    kind: entry.target_type(),
                    path: entry.path,
                    name: Some(name),
                }
            })
            .collect();
        Self {
            from,
            files,
            target: destination.path.clone(),
            skip: false,
        }
    }
    fn options(&self, file: &File) -> Option<Value> {
        if let Some(name) = &file.name {
            Some(json!({"targetName":name}))
        } else {
            self.skip.then(|| json!({"conflictPolicy":"skip"}))
        }
    }
    pub(super) async fn enqueue(self, app: AppHandle, id: String) -> ResultData {
        let mut snapshot = None;
        let mut errors = vec![];
        for file in &self.files {
            let options = self.options(file);
            let result = if self.from == Local {
                commands::app_upload_file(
                    app.clone(),
                    id.clone(),
                    file.path.clone(),
                    self.target.clone(),
                    options,
                )
                .await
            } else {
                commands::app_download_remote_path(
                    app.clone(),
                    id.clone(),
                    file.path.clone(),
                    file.kind.clone(),
                    self.target.clone(),
                    options,
                )
                .await
            };
            match result {
                Ok(accepted) => snapshot = Some(accepted),
                Err(error) => {
                    errors.push(format!("{} · {error}", file.path));
                    if self.from == Remote {
                        break;
                    }
                }
            }
        }
        ResultData::Queued { snapshot, errors }
    }
}

impl Panel {
    pub(super) fn confirm_transfer(
        &self,
        from: Side,
        paths: Vec<String>,
        target: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(batch) = Batch::from_paths(from, paths, &self.remote, target, false) {
            self.check_conflicts(batch, w, cx);
        }
    }
    pub(super) fn confirm_drop(
        &self,
        from: Side,
        paths: Vec<String>,
        target: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(batch) = Batch::from_paths(from, paths, &self.remote, target, true) {
            self.check_conflicts(batch, w, cx);
        }
    }
    pub(super) fn confirm_clipboard(
        &self,
        from: Side,
        entries: Vec<Entry>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dest = if from == Local {
            &self.remote
        } else {
            &self.local
        };
        self.check_conflicts(Batch::clipboard(from, entries, dest), w, cx);
    }
    fn confirm_batch(&self, batch: Batch, w: &mut Window, cx: &mut Context<Self>) {
        if !self.available(Remote)
            || !self.available(Local)
            || batch.files.is_empty()
            || batch.target.is_empty()
            || batch.target == WINDOWS_DRIVES_PATH
        {
            return;
        }
        let zh = self.zh;
        let title = if batch.from == Local {
            tr(zh, "上传", "Upload")
        } else {
            tr(zh, "下载", "Download")
        };
        let message = if batch.skip {
            tr(
                zh,
                "已存在的文件将跳过。",
                "Existing files will be skipped.",
            )
        } else if batch.files.iter().all(|f| f.name.is_some()) {
            tr(
                zh,
                "按下列目标名称复制，同名项已自动改名。",
                "Copy with the target names shown below. Duplicates have been renamed.",
            )
        } else {
            tr(
                zh,
                "目标目录中的同名文件可能被覆盖。",
                "Existing files in the target directory may be overwritten.",
            )
        };
        let paths = batch
            .files
            .iter()
            .map(|f| match &f.name {
                Some(name) => format!("{} → {name}", f.path),
                None => f.path.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        let details = format!("{message}\n→ {}\n\n{paths}", batch.target);
        let overwrite = !batch.skip && batch.files.iter().any(|f| f.name.is_none());
        self.confirm(title, details, Operation::Transfer(batch), overwrite, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui_kit::test]
    fn conflict_options_are_bound_to_the_operation_and_not_to_the_new_selection(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let panel = super::super::tests::fixture_panel(&ws, w, cx);
            panel.update(cx, |panel, cx| {
                panel.local.replace(
                    "fixture".into(),
                    &[json!({"name":"a.txt","path":"fixture/a.txt"})],
                    false,
                    w,
                    cx,
                );
                panel.remote.replace(
                    "/source".into(),
                    &[
                        json!({"name":"a.txt","type":"file"}),
                        json!({"name":"..","type":"folder"}),
                    ],
                    false,
                    w,
                    cx,
                );
                let item = panel.remote.items[0].clone();
                let policy = Batch::from_paths(
                    Remote,
                    vec![item.path.clone()],
                    &panel.remote,
                    "fixture".into(),
                    false,
                )
                .unwrap();
                assert_eq!(
                    policy.options(&policy.files[0]),
                    Some(json!({"conflictPolicy":"skip"}))
                );
                assert!(
                    Batch::from_paths(
                        Remote,
                        vec!["/".into()],
                        &panel.remote,
                        "fixture".into(),
                        false
                    )
                    .is_none()
                );
                let upload = Batch::from_paths(
                    Local,
                    vec!["example".into()],
                    &panel.remote,
                    "/data".into(),
                    true,
                )
                .unwrap();
                assert!(upload.options(&upload.files[0]).is_none());
                let batch = Batch::clipboard(Remote, vec![item.clone(), item], &panel.local);
                assert_eq!(
                    batch.options(&batch.files[0]),
                    Some(json!({"targetName":"a copy.txt"}))
                );
                assert_eq!(
                    batch.options(&batch.files[1]),
                    Some(json!({"targetName":"a copy 2.txt"}))
                );
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
