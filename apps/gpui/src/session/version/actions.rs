use super::*;
impl Workspace {
    pub(super) fn version_action(
        &mut self,
        key: &str,
        action: &'static str,
        label: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.vc_visible(key) {
            return;
        }
        let Some(b) = self
            .sessions
            .versions
            .get_mut(key)
            .filter(|b| !b.busy && !b.confirming)
        else {
            return;
        };
        if action != "locate" && action != "repo" && b.editing(cx) {
            return;
        }
        let git = b.kind == "git";
        let mut request = json!({"action":action});
        match action {
            "repo" | "copy" => {
                b.repo = action == "repo";
                b.preview = Value::Null;
                b.logs.clear();
                b.history = false;
                request = if b.repo {
                    json!({"action":"list","path":b.directory})
                } else {
                    json!({"action":"locate"})
                };
                cx.notify();
            }
            "history" | "more" => {
                b.history = true;
                request = json!({"action":"log","limit":200,"skip":if action=="more"{b.logs.len()}else{0}});
            }
            "list" | "up" | "checkout" | "export" => {
                let Ok(revision) = b.revision_number(self.zh, cx) else {
                    return;
                };
                if let Some(rev) = revision {
                    request["revision"] = rev.into();
                }
                request["path"] = json!(match action {
                    "up" => {
                        request["action"] = "list".into();
                        b.directory.rsplit_once('/').map_or("", |x| x.0)
                    }
                    "export" if !b.file.is_empty() => &b.file,
                    _ => &b.directory,
                });
                if matches!(action, "export" | "checkout") {
                    request["destination"] = json!(b.destination.read(cx).value().trim());
                }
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
                b.history = false;
            }
            "compare" => {
                request["path"] = json!(b.selected.first());
                if !matches!(b.source, Source::Repository(_)) {
                    request["staged"] = b.staged.into();
                }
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
                    request["message"] = json!(message.trim());
                }
                if action == "diff" && !matches!(b.source, Source::Repository(_)) {
                    request["staged"] = b.staged.into();
                }
            }
            _ => {}
        }
        if !matches!(
            action,
            "commit" | "push" | "update" | "revert" | "delete" | "checkout" | "export"
        ) {
            return self.run_version(key, request, false, w, cx);
        }
        let mut details = vec![b.root.clone()];
        if let Source::Remote(id, _) = &b.source {
            if let Some(t) = self.sessions.tabs.iter().find(|t| t["id"] == *id) {
                details.insert(0, string(&t["title"]).into());
            }
        }
        for name in ["path", "destination", "message", "branch", "upstream"] {
            if let Some(s) = request[name].as_str() {
                details.push(s.into())
            }
        }
        details.extend(list(&request["paths"]).iter().map(|p| string(p).to_owned()));
        if let Some(rev) = request["revision"].as_u64() {
            details.push(format!("r{rev}"));
        }
        let details = details.join("\n");
        b.confirming = true;
        let token = b.token.clone();
        let key = key.to_string();
        let owner = cx.weak_entity();
        let zh = self.zh;
        w.open_alert_dialog(cx, move |dlg, _, cx| {
            let cancel = owner.clone();
            let id = key.clone();
            let ticket = token.clone();
            let owner = owner.clone();
            let key = key.clone();
            let token = token.clone();
            let request = request.clone();
            crate::ui::confirm::action(
                dlg,
                cx,
                label,
                Some(crate::scroll::bounded(
                    "vc-confirm",
                    260.,
                    div().child(details.clone()),
                    *cx.global::<crate::Palette>(),
                )),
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
                let _ = owner.update(cx, |ws, cx| {
                    if let Some(b) = ws
                        .sessions
                        .versions
                        .get_mut(&key)
                        .filter(|b| b.token == token && b.confirming)
                    {
                        b.confirming = false;
                        ws.run_version(&key, request.clone(), false, w, cx);
                        cx.notify()
                    }
                });
                true
            })
        });
    }
    pub(super) fn pick_copy(&mut self, key: String, w: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.sessions.versions.get(&key) else {
            return;
        };
        let token = b.token.clone();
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
                    if let Some(b) = ws
                        .sessions
                        .versions
                        .get_mut(&key)
                        .filter(|b| b.token == token)
                    {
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
