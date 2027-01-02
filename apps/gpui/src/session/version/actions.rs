use super::*;

impl Board {
    // The repository stays mounted in Tauri while the working copy uses its own history.
    pub(super) fn switch_svn_view(&mut self, repo: bool) {
        if self.repo == repo {
            return;
        }
        self.cancel_poll();
        self.pending_document = None;
        if self.repo {
            self.repository_view = Some((
                self.preview.take(),
                std::mem::take(&mut self.logs),
                self.more,
            ));
        }
        self.leave_history();
        self.preview = Value::Null;
        self.repo = repo;
        if repo && let Some((preview, logs, more)) = self.repository_view.take() {
            self.preview = preview;
            self.logs = logs;
            self.more = more;
        }
    }

    fn cancel_poll(&mut self) {
        if self.refreshing {
            self.token = new_id("vc");
            self.busy = false;
            self.refreshing = false;
        }
    }

    fn next_log_page(&self) -> Option<Value> {
        if !self.more {
            return None;
        }
        if self.repo {
            let revision = self.logs.last()?["revision"].as_u64()?.checked_sub(1)?;
            let target = if self.file.is_empty() {
                &self.directory
            } else {
                &self.file
            };
            return (revision > 0)
                .then(|| json!({"action":"log","path":target,"revision":revision}));
        }
        self.history
            .then(|| json!({"action":"log","limit":200,"skip":self.logs.len()}))
    }

    fn staged_patch(&self) -> bool {
        let changes = list(&self.status["changes"]);
        self.staged
            || (self.selected.is_empty()
                && changes.iter().any(|r| r["staged"] == true)
                && !changes.iter().any(|r| r["unstaged"] == true))
    }
}

impl Workspace {
    pub(super) fn version_action(
        &mut self,
        key: &str,
        action: &'static str,
        label: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.vc_visible(key)
            || self.sessions.versions.get(key).is_some_and(|board| {
                matches!(board.source, Source::Remote { .. }) && !board.source.available(self)
            })
        {
            return;
        }
        let Some(b) = self
            .sessions
            .versions
            .get_mut(key)
            .filter(|b| !b.foreground_busy() && b.transfer.is_none())
        else {
            return;
        };
        if action == "comparison" {
            b.cancel_poll();
            b.leave_history();
            cx.notify();
            return;
        }
        if action != "locate" && action != "repo" && b.editing(cx) {
            return;
        }
        let git = b.kind == "git";
        let mut request = json!({"action":action});
        match action {
            "repo" | "copy" => {
                b.switch_svn_view(action == "repo");
                b.error = None;
                b.notice.clear();
                request = if b.repo {
                    cx.notify();
                    if !matches!(b.revision_number(self.zh, cx), Ok(None)) {
                        return;
                    }
                    json!({"action":"list","path":b.directory})
                } else {
                    // Re-entering SVN's working-copy tab runs the initial preview again.
                    b.status = Value::Null;
                    b.selected.clear();
                    b.staged = false;
                    json!({"action":"locate"})
                };
                cx.notify();
            }
            "history" => {
                request = json!({"action":"log","limit":200,"skip":0});
            }
            "more" => {
                let Some(next) = b.next_log_page() else {
                    return;
                };
                request = next;
            }
            "list" | "up" => {
                let Ok(revision) = b.revision_number(self.zh, cx) else {
                    return;
                };
                if let Some(rev) = revision {
                    request["revision"] = rev.into();
                }
                if action == "list" {
                    request["reopen"] = json!(b.file);
                }
                request["path"] = json!(match action {
                    "up" => {
                        request["action"] = "list".into();
                        b.directory.rsplit_once('/').map_or("", |x| x.0)
                    }
                    _ => &b.directory,
                });
            }
            "select" => {
                let filter = b.filter.read(cx).value().to_lowercase();
                b.selected = list(&b.status["changes"])
                    .iter()
                    .filter(|r| string(&r["path"]).to_lowercase().contains(&filter))
                    .filter(|r| !git || r[if b.staged { "staged" } else { "unstaged" }] == true)
                    .map(|r| string(&r["path"]).into())
                    .collect();
                cx.notify();
                return;
            }
            "push" => {
                request["branch"] = b.status["branch"].clone();
                request["upstream"] = b.status["upstream"].clone();
            }
            "status" => {
                b.notice.clear();
                request["previewFirst"] = true.into();
            }
            "commit" | "add" | "delete" | "revert" | "unstage" | "diff" => {
                request["paths"] = if action == "commit" && git {
                    json!(b.staged_paths())
                } else {
                    json!(b.selected)
                };
                if action == "commit" {
                    let message = b.message.read(cx).value();
                    if message.trim().is_empty() {
                        return;
                    }
                    request["message"] = json!(message.to_string());
                }
                if action == "diff" && !matches!(b.source, Source::Repository(_)) {
                    request["staged"] = b.staged_patch().into();
                }
            }
            "update" | "locate" => {}
            _ => return,
        }
        if !matches!(action, "commit" | "push" | "revert" | "delete") {
            return self.run_version(key, request, false, w, cx);
        }
        let zh = self.zh;
        let host = b.source.host_label(
            self.store.preferences["maskConnectionAddresses"] == true,
            zh,
        );
        let location = format!("{host} · {}", b.root);
        let branch = git.then(|| {
            let branch = string(&b.status["branch"]);
            if action == "push" {
                format!("{branch} → {}", string(&b.status["upstream"]))
            } else {
                branch.to_owned()
            }
        });
        let hint = match action {
            "commit" if git => tr(
                zh,
                "仅提交下列文件已暂存的内容，未暂存的修改会保留。",
                "Only staged changes in these files will be committed. Unstaged changes will be kept.",
            ),
            "commit" => tr(
                zh,
                "将以下更改提交到仓库",
                "Commit these changes to the repository",
            ),
            "revert" if git => tr(
                zh,
                "所选文件会恢复到暂存区版本，未暂存的修改将丢失。",
                "Restore these files from the index. Unstaged changes will be lost.",
            ),
            "revert" => tr(
                zh,
                "所选项目的未提交修改将丢失，无法撤销。",
                "Discard uncommitted changes to the selected items. This cannot be undone.",
            ),
            "push" => tr(
                zh,
                "将当前分支的提交推送到其上游分支。",
                "Push commits on the current branch to its upstream branch.",
            ),
            _ => tr(
                zh,
                "提交后才会从仓库删除。保留本地文件。",
                "A commit will delete the file from the repository. Keep the local file.",
            ),
        };
        let relative_path = tr(
            zh,
            "相对工作副本的文件路径",
            "File path relative to the working copy",
        );
        let deleted_path = (action == "delete" && !git && b.selected.is_empty())
            .then(|| cx.new(|cx| InputState::new(w, cx).placeholder(relative_path)));
        if let Some(input) = &deleted_path {
            cx.subscribe(input, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
        }
        let focus = deleted_path.clone();
        let paths = list(&request["paths"])
            .iter()
            .map(string)
            .collect::<Vec<_>>()
            .join("\n");
        b.cancel_poll();
        b.confirming = true;
        let token = b.token.clone();
        let key = key.to_string();
        let owner = cx.weak_entity();
        w.open_alert_dialog(cx, move |dlg, w, cx| {
            let cancel = owner.clone();
            let id = key.clone();
            let ticket = token.clone();
            let owner = owner.clone();
            let key = key.clone();
            let token = token.clone();
            let request = request.clone();
            let field = deleted_path.clone();
            let p = *cx.global::<crate::Palette>();
            let max_height = crate::ui::design(w.viewport_size().height) * 0.20;
            let strong = |id, s: String| {
                crate::scroll::bounded(
                    id,
                    max_height,
                    div().font_weight(FontWeight::BOLD).child(s),
                    p,
                )
            };
            let details = div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(unit(12.))
                .child(strong("vc-confirm-target", location.clone()))
                .children(branch.clone().map(|s| strong("vc-confirm-branch", s)))
                .child(hint)
                .when_some(field.as_ref(), |d, input| {
                    d.child(crate::ui::form_input(input, p, w, cx).aria_label(relative_path))
                })
                .when(!paths.is_empty(), |d| {
                    d.child(crate::scroll::bounded(
                        "vc-confirm-files",
                        crate::ui::design(w.viewport_size().height) * 0.30,
                        div().child(paths.clone()),
                        p,
                    ))
                })
                .children(
                    request["message"]
                        .as_str()
                        .map(|s| strong("vc-confirm-message", s.to_owned())),
                );
            crate::ui::confirm::action(dlg, cx, label, Some(details))
                .in_window(w)
                .ok_disabled(
                    field
                        .as_ref()
                        .is_some_and(|s| s.read(cx).value().trim().is_empty()),
                )
                .ok_text(label)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .when(matches!(action, "delete" | "revert"), |d| {
                    d.ok_variant(ButtonVariant::Danger)
                })
                .on_cancel(move |_, _, cx| {
                    let _ = cancel.update(cx, |ws, cx| {
                        if let Some(b) = ws
                            .sessions
                            .versions
                            .get_mut(&id)
                            .filter(|b| b.token == ticket)
                        {
                            b.confirming = false;
                            cx.notify()
                        }
                    });
                    true
                })
                .on_ok(move |_, w, cx| {
                    let mut request = request.clone();
                    if let Some(input) = &field {
                        let path = input.read(cx).value();
                        if path.trim().is_empty() || input.read(cx).is_composing() {
                            return false;
                        }
                        request["paths"] = json!([path.to_string()]);
                    }
                    let _ = owner.update(cx, |ws, cx| {
                        if let Some(b) = ws
                            .sessions
                            .versions
                            .get_mut(&key)
                            .filter(|b| b.token == token && b.confirming)
                        {
                            b.confirming = false;
                            ws.run_version(&key, request, false, w, cx);
                            cx.notify()
                        }
                    });
                    true
                })
        });
        if let Some(input) = focus {
            input.update(cx, |s, cx| s.focus(w, cx));
        }
    }
    pub(super) fn pick_copy(&mut self, key: String, w: &mut Window, cx: &mut Context<Self>) {
        if !self.vc_visible(&key) {
            return;
        }
        let Some(b) = self
            .sessions
            .versions
            .get(&key)
            .filter(|b| !matches!(b.source, Source::Remote { .. }) && !b.foreground_busy())
        else {
            return;
        };
        let token = b.token.clone();
        let requested_path = b.path.read(cx).value().to_string();
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(w, async move |ws, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            if let Some(path) = paths.first().and_then(|p| p.to_str()) {
                let _ = ws.update_in(cx, |ws, w, cx| {
                    if !ws.vc_visible(&key) {
                        return;
                    }
                    if let Some(b) = ws.sessions.versions.get_mut(&key).filter(|b| {
                        b.token == token && b.path.read(cx).value().as_ref() == requested_path
                    }) {
                        b.path
                            .update(cx, |s, cx| s.set_value(path.to_owned(), w, cx));
                        ws.run_version(&key, json!({"action":"locate"}), false, w, cx);
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Board, Response, Source, Value, not_a_repository, string};
    use gpui_kit::TestAppContext;
    use serde_json::json;

    #[test]
    fn confirm_target_respects_address_mask_and_empty_start_hides_only_detection_errors() {
        let source = Source::Remote {
            id: "demo".into(),
            revision: "rev".into(),
            host: "example.invalid".into(),
        };
        assert_eq!(source.host_label(true, true), "SSH");
        assert_eq!(source.host_label(false, true), "SSH · example.invalid");
        assert_eq!(Source::Local.host_label(false, true), "本机");
        assert!(not_a_repository("fatal: not a git repository"));
        assert!(not_a_repository("SVN: '.' is not a working copy"));
        assert!(!not_a_repository("Working copy is too old"));
    }

    #[gpui_kit::test]
    fn working_copy_patch_and_history_keep_the_review_side(cx: &mut TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut b = Board::new(Source::Local, true, String::new(), &ws.store.app, w, cx);
                b.kind = "git".into();
                b.status = json!({"changes":[{"path":"a","staged":true}]});
                assert!(b.staged_patch());
                b.status["changes"][0]["unstaged"] = true.into();
                assert!(!b.staged_patch());
                b.staged = true;
                assert!(b.staged_patch());
                b.preview = json!({"action":"compare","path":"a","staged":true});
                b.apply(
                    Response::Data(json!({"logs":[{"hash":"a"}],"hasMore":true})),
                    &json!({"action":"log","skip":0}),
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                b.branch = "current".into();
                b.remotes = false;
                b.log_filter
                    .update(cx, |i, cx| i.set_value("missing", w, cx));
                let next = b.next_log_page().unwrap();
                assert_eq!(next, json!({"action":"log","skip":1,"limit":200}));
                b.apply(
                    Response::Data(json!({"logs":[{"hash":"a"},{"hash":"b"}],"hasMore":true})),
                    &next,
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                assert_eq!(b.logs.len(), 2);
                b.apply(
                    Response::Data(json!({"logs":[],"hasMore":true})),
                    &next,
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                assert!(b.next_log_page().is_none());
                assert_eq!(b.branch, "current");
                assert!(!b.remotes);
                assert_eq!(b.log_filter.read(cx).value(), "missing");
                b.leave_history();
                assert!(!b.history && b.logs.is_empty());
                b.apply(
                    Response::Data(json!({"logs":[{"hash":"c"}]})),
                    &json!({"action":"log","skip":0}),
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                assert_eq!(b.branch, "all");
                assert!(b.remotes);
                assert!(b.log_filter.read(cx).value().is_empty());
                b.leave_history();
                assert_eq!(b.preview["path"], "a");
                b.busy = true;
                assert!(b.foreground_busy());
                b.refreshing = true;
                assert!(!b.foreground_busy());
                let pending = b.token.clone();
                b.cancel_poll();
                assert!(!b.busy && !b.refreshing && b.token != pending);
                let text = "Subject\n\n  indented body\n";
                b.message.update(cx, |s, cx| s.set_value(text, w, cx));
                for submitted in [text.trim(), text] {
                    b.apply(
                        Response::Data(json!({"output":"ok"})),
                        &json!({"action":"commit","message":submitted}),
                        &ws.store,
                        true,
                        w,
                        cx,
                    );
                    // A draft changed during the commit must survive the response.
                    assert_eq!(b.message.read(cx).value().is_empty(), submitted == text);
                }
            });
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn svn_double_click_opens_only_the_selected_document_once(cx: &mut TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut b = Board::new(
                    Source::Repository("demo".into()),
                    true,
                    String::new(),
                    &ws.store.app,
                    w,
                    cx,
                );
                let cat = json!({"action":"cat","path":"资料/报告.xlsx","revision":42});
                b.pending_document = Some(("资料/报告.xlsx".into(), true));
                let log = b
                    .apply(
                        Response::Data(json!({"external":true})),
                        &cat,
                        &ws.store,
                        true,
                        w,
                        cx,
                    )
                    .unwrap();
                assert!(b.finish_document(&cat, true).is_none());
                assert_eq!(log["action"], "log");
                let open = b.finish_document(&log, false).unwrap();
                assert_eq!(
                    open,
                    json!({"action":"open","path":"资料/报告.xlsx","revision":42})
                );
                assert!(b.finish_document(&log, false).is_none());
                assert!(
                    b.apply(Response::Data(json!({})), &open, &ws.store, true, w, cx)
                        .is_none()
                );
                assert!(b.notice.contains("只读"));
                b.pending_document = Some((b.file.clone(), false));
                assert!(b.finish_document(&log, false).is_none());
                b.pending_document = Some(("其他.xlsx".into(), true));
                assert!(b.finish_document(&log, false).is_none());
            });
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn svn_revision_and_checkout_follow_the_current_selection(cx: &mut TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut b = Board::new(
                    Source::Repository("demo".into()),
                    true,
                    String::new(),
                    &ws.store.app,
                    w,
                    cx,
                );
                b.file = "README.md".into();
                let follow = b.apply(
                    Response::Data(json!({"entries":[]})),
                    &json!({"action":"list","path":"","revision":204,"reopen":"README.md"}),
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                let directory_log = follow.unwrap();
                assert_eq!(directory_log["action"], "log");
                assert!(b.file.is_empty() && b.preview.is_null() && b.logs.is_empty());
                let cat = b
                    .apply(
                        Response::Data(json!({"logs":[{"revision":203}]})),
                        &directory_log,
                        &ws.store,
                        true,
                        w,
                        cx,
                    )
                    .unwrap();
                assert_eq!(
                    cat,
                    json!({"action":"cat","path":"README.md","revision":204})
                );
                b.begin_file(string(&cat["path"]));
                assert!(b.logs.is_empty() && b.preview.is_null());
                let file_log = b
                    .apply(
                        Response::Data(json!({"content":"new"})),
                        &cat,
                        &ws.store,
                        true,
                        w,
                        cx,
                    )
                    .unwrap();
                assert_eq!(
                    file_log,
                    json!({"action":"log","path":"README.md","revision":204})
                );
                b.preview = Value::Null;
                assert!(
                    b.apply(
                        Response::Data(json!({"content":"new"})),
                        &json!({"action":"cat","path":"README.md","previewOnly":true}),
                        &ws.store,
                        true,
                        w,
                        cx
                    )
                    .is_none()
                );
                assert_eq!(b.revision_number(true, cx), Ok(Some(204)));
                let logs: Vec<_> = (105..=204).rev().map(|r| json!({"revision":r})).collect();
                b.apply(
                    Response::Data(json!({"logs":logs})),
                    &json!({"action":"log"}),
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                let next = b.next_log_page().unwrap();
                assert_eq!(
                    next,
                    json!({"action":"log","path":"README.md","revision":104})
                );
                b.apply(
                    Response::Data(json!({"logs":[{"revision":104}]})),
                    &next,
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                assert_eq!(b.logs.len(), 101);
                assert!(b.next_log_page().is_none());
                b.transfer = Some("checkout");
                let follow = b.apply(
                    Response::Data(json!({"output":""})),
                    &json!({"action":"checkout","destination":"/work/docs"}),
                    &ws.store,
                    true,
                    w,
                    cx,
                );
                assert_eq!(follow, Some(json!({"action":"status"})));
                assert!(!b.repo && b.transfer.is_none() && !b.editing(cx));
                assert_eq!(b.root, "/work/docs");
                assert_eq!(b.notice, "/work/docs");
                assert!(b.logs.is_empty());
                b.refreshing = true;
                b.busy = true;
                let poll = b.token.clone();
                b.logs.push(json!({"revision":999}));
                b.switch_svn_view(true);
                assert_ne!(b.token, poll);
                assert!(!b.busy && !b.refreshing);
                assert_eq!(b.logs.len(), 101);
                assert_eq!(b.preview["content"], "new");
                assert_eq!(b.file, "README.md");
                assert_eq!(b.revision_number(true, cx), Ok(Some(204)));
            });
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
