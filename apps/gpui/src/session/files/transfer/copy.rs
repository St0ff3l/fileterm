use super::*;
#[derive(Clone)]
pub(super) struct CopyRequest {
    pub source: String,
    pub dest: String,
    pub items: Vec<Entry>,
    pub target: String,
    pub panes: Vec<usize>,
}
impl CopyRequest {
    fn valid(&self, b: &Board, ws: &Workspace) -> bool {
        !self.items.is_empty()
            && self.items.iter().all(Entry::regular)
            && self.source != self.dest
            && !self.target.is_empty()
            && self.target != local::WINDOWS_DRIVES_PATH
            && connected(ws, &self.source)
            && connected(ws, &self.dest)
            && self.panes.iter().all(|&i| b.available(i, ws))
    }
    fn versions(&self, ws: &Workspace) -> [Value; 2] {
        [revision(ws, &self.source), revision(ws, &self.dest)]
    }
}
impl Board {
    pub(super) fn confirm(&self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let from = &self.ends[i];
        let to = &self.ends[1 - i];
        self.confirm_request(
            CopyRequest {
                source: from.id.clone(),
                dest: to.id.clone(),
                target: to.files.path.clone(),
                items: from.files.picked(),
                panes: vec![i, 1 - i],
            },
            w,
            cx,
        );
    }
    pub(super) fn confirm_request(
        &self,
        request: CopyRequest,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let zh = ws.zh;
        if !request.valid(self, ws) {
            return;
        }
        let versions = request.versions(ws);
        let replace = self.replace;
        let name = |id: &str| {
            if id == LOCAL {
                tr(zh, "本地", "Local").to_owned()
            } else {
                ws.sessions
                    .tabs
                    .iter()
                    .find(|t| t["id"] == id)
                    .map(endpoint_label)
                    .unwrap_or_else(|| id.to_owned())
            }
        };
        let warning = if replace {
            tr(
                zh,
                "将覆盖同名文件；目录合并复制，不删除目标中额外的文件。",
                "Existing files will be replaced. Folders are merged; extra destination files are kept.",
            )
        } else {
            tr(zh, "同名跳过", "Skip existing")
        };
        let details = format!(
            "{}\n{} → {}\n{}\n{}",
            request
                .items
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            name(&request.source),
            name(&request.dest),
            request.target,
            warning
        );
        let generation = self.ends.each_ref().map(|e| e.request);
        let board = cx.weak_entity();
        let cancel = cx.focus_handle();
        let initial = cancel.clone();
        w.open_alert_dialog(cx, move |d, w, cx| {
            let busy = board.upgrade().is_some_and(|b| b.read(cx).busy);
            let request = request.clone();
            let versions = versions.clone();
            let board = board.clone();
            crate::ui::confirm::action(
                d,
                cx,
                tr(zh, "确认复制文件", "Confirm file copy"),
                Some(crate::scroll::bounded(
                    "copy-details",
                    260.,
                    div().child(details.clone()),
                    *cx.global::<crate::Palette>(),
                )),
            )
            .in_window(w)
            .cancel_focus(initial.clone())
            .submitting(busy)
            .on_cancel(move |_, _, _| !busy)
            .ok_text(tr(zh, "复制", "Copy"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .when(replace, |d| d.ok_variant(ButtonVariant::Danger))
            .on_ok(move |_, w, cx| {
                let Some(dialog) = w.active_dialog(cx) else {
                    return false;
                };
                board
                    .update(cx, |b, cx| {
                        if b.busy {
                            return false;
                        }
                        if request
                            .panes
                            .iter()
                            .all(|&i| b.ends[i].request == generation[i])
                            && b.replace == replace
                            && b.owner.upgrade().is_some_and(|o| {
                                request.versions(o.read(cx)) == versions
                                    && request.valid(b, o.read(cx))
                            })
                        {
                            b.enqueue(request.clone(), w, dialog, cx);
                            false
                        } else {
                            b.error = Some(
                                tr(
                                    zh,
                                    "连接或目录已变化，请重新确认复制",
                                    "The connection or directory changed. Confirm the copy again.",
                                )
                                .into(),
                            );
                            cx.notify();
                            true
                        }
                    })
                    .unwrap_or(true)
            })
        });
        cancel.focus(w, cx);
    }
    fn enqueue(
        &mut self,
        request: CopyRequest,
        w: &mut Window,
        dialog: gpui_kit::component::dialog::DialogId,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !request.valid(self, ws) {
            return;
        }
        self.busy = true;
        self.error = None;
        self.message = None;
        w.refresh();
        #[cfg(test)]
        if self.hold_copy {
            cx.notify();
            return;
        }
        let handle = w.window_handle();
        let CopyRequest {
            source,
            dest,
            target,
            items,
            ..
        } = request;
        let replace = self.replace;
        let zh = ws.zh;
        let app = ws.store.app.clone();
        let job = ws.store.runtime.spawn(async move {
            let mut queued = 0;
            for e in items {
                let options = Some(json!({"conflictPolicy":if replace{"replace"}else{"skip"}}));
                let result = if source == LOCAL {
                    api::app_upload_file(app.clone(), dest.clone(), e.path, target.clone(), options)
                        .await
                        .map(|_| ())
                } else if dest == LOCAL {
                    api::app_download_remote_path(
                        app.clone(),
                        source.clone(),
                        e.path.clone(),
                        e.target_type(),
                        target.clone(),
                        options,
                    )
                    .await
                    .map(|_| ())
                } else {
                    api::app_copy_between_servers(
                        app.clone(),
                        source.clone(),
                        dest.clone(),
                        e.path,
                        target.clone(),
                        replace,
                    )
                    .await
                    .map(|_| ())
                };
                if let Err(e) = result {
                    return (queued, Some(e.to_string()));
                }
                queued += 1;
            }
            (queued, None)
        });
        cx.spawn(async move |b, cx| {
            let (queued, error) = job.await.unwrap_or_else(|e| (0, Some(e.to_string())));
            let _ = b.update(cx, |b, cx| b.finish_copy(queued, error, zh, cx));
            let _ = handle.update(cx, |_, w, cx| w.close_dialog_by_id(dialog, cx));
        })
        .detach();
        cx.notify();
    }
    pub(super) fn finish_copy(
        &mut self,
        queued: usize,
        error: Option<String>,
        zh: bool,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        self.error = error;
        self.message = Some(format!(
            "{}: {queued}",
            tr(zh, "已加入传输队列", "Added to transfer queue")
        ));
        cx.notify();
    }
}

impl Board {
    pub(super) fn pick(&self, i: usize, upload: bool, w: &mut Window, cx: &mut Context<Self>) {
        let e = &self.ends[i];
        let id = e.id.clone();
        let request = e.request;
        let target = e.files.path.clone();
        let mut items = e.files.picked();
        if id == LOCAL || (!upload && items.is_empty()) {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: upload,
            directories: true,
            multiple: upload,
            prompt: None,
        });
        cx.spawn_in(w, async move |view, cx| {
            let result = picker.await;
            let _ = view.update_in(cx, |b, w, cx| {
                if b.ends[i].request != request {
                    return;
                }
                let paths = match result {
                    Ok(Ok(Some(paths))) => paths,
                    Ok(Err(e)) => {
                        b.error = Some(e.to_string());
                        cx.notify();
                        return;
                    }
                    _ => return,
                };
                let plan = if upload {
                    items = paths
                        .iter()
                        .filter_map(|p| {
                            let name = p.file_name()?.to_str()?;
                            Entry::parse(
                                Local,
                                "",
                                &json!({"name":name,"path":p.to_str()?,"type":"file"}),
                            )
                        })
                        .collect();
                    CopyRequest {
                        source: LOCAL.into(),
                        dest: id,
                        target,
                        items,
                        panes: vec![i],
                    }
                } else {
                    let Some(path) = paths.first().and_then(|p| p.to_str()) else {
                        return;
                    };
                    CopyRequest {
                        source: id,
                        dest: LOCAL.into(),
                        target: path.into(),
                        items,
                        panes: vec![i],
                    }
                };
                b.confirm_request(plan, w, cx);
            });
        })
        .detach();
    }
}
