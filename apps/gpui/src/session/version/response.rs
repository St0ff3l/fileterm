use super::*;

impl Board {
    pub(super) fn begin_file(&mut self, path: &str) {
        self.file = path.into();
        self.preview = Value::Null;
        self.logs.clear();
        self.more = false;
    }

    // A double click may arrive during either half of the cat → log sequence.
    pub(super) fn finish_document(&mut self, req: &Value, follow: bool) -> Option<Value> {
        if follow || !matches!(req["action"].as_str(), Some("cat" | "log")) {
            return None;
        }
        let (path, open) = self.pending_document.take()?;
        (open && self.file == path && self.preview["external"] == true && req["path"] == path)
            .then(|| json!({"action":"open","path":path,"revision":req["revision"]}))
    }

    pub(super) fn leave_history(&mut self) {
        self.history = false;
        self.log_scroll.set_offset(Default::default());
        self.more = false;
        self.logs.clear();
        self.expanded.clear();
    }

    fn apply_logs(&mut self, req: &Value, data: &Value, zh: bool) {
        let entries = list(&data["logs"]);
        if self.repo {
            if entries.is_empty() && !self.logs.is_empty() {
                self.notice = tr(zh, "暂无提交记录", "No revision history").into();
            }
            self.logs.extend_from_slice(entries);
            self.more = entries.len() == 100
                && self
                    .logs
                    .last()
                    .and_then(|r| r["revision"].as_u64())
                    .is_some_and(|r| r > 1);
            return;
        }
        self.history = true;
        if req["skip"].as_u64().unwrap_or_default() == 0 {
            self.logs.clear()
        }
        // New commits can shift the page boundary while an older page loads.
        let id = |row: &Value| graph::key(row).to_owned();
        let mut seen = self
            .logs
            .iter()
            .map(id)
            .collect::<std::collections::HashSet<_>>();
        let before = self.logs.len();
        self.logs
            .extend(entries.iter().filter(|r| seen.insert(id(r))).cloned());
        self.more = data["hasMore"] == true && self.logs.len() > before;
    }

    fn reset_working_copy(
        &mut self,
        root: &str,
        kind: &str,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        if root != self.root || kind != self.kind {
            self.clear_copy();
            self.message.update(cx, |i, cx| i.set_value("", w, cx));
            self.log_filter.update(cx, |i, cx| i.set_value("", w, cx));
            self.filter.update(cx, |i, cx| i.set_value("", w, cx));
            self.tree = false;
            self.width = 304.;
            self.split = true;
            self.wrap = true;
        }
        self.root = root.into();
        self.kind = kind.into();
        self.path
            .update(cx, |i, cx| i.set_value(root.to_owned(), w, cx));
    }

    pub(super) fn clear_copy(&mut self) {
        self.root.clear();
        self.leave_history();
        self.staged = false;
        self.collapsed.clear();
        self.branch = "all".into();
        self.remotes = true;
        self.selected.clear();
        self.status = Value::Null;
        self.preview = Value::Null;
        self.comparison = Default::default();
    }

    pub(super) fn apply(
        &mut self,
        response: Response,
        req: &Value,
        store: &crate::Store,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<Value> {
        let data = match response {
            Response::Comparison(lines) => {
                if self.preview["path"] != req["path"] || *self.comparison != lines {
                    self.review_scroll.reset(lines.len(self.split));
                    self.comparison = std::rc::Rc::new(lines);
                }
                self.preview = req.clone();
                return None;
            }
            Response::Data(data) => data,
        };
        let action = string(&req["action"]);
        match action {
            "locate" => {
                self.reset_working_copy(string(&data["workingCopy"]), string(&data["kind"]), w, cx);
                self.remember(&store.app);
                return Some(json!({"action":"status"}));
            }
            "status" => return self.accept_status(data, req["activated"] == true),
            "cat" if req["previewOnly"] == true => {
                self.preview = data;
            }
            "list" | "cat" => {
                self.logs.clear();
                self.more = false;
                if action == "list" {
                    self.entries = list(&data["entries"]).to_vec();
                    self.entries.sort_by(|a, b| {
                        (a["kind"] != "dir", string(&a["name"]))
                            .cmp(&(b["kind"] != "dir", string(&b["name"])))
                    });
                    let revision = req["revision"]
                        .as_u64()
                        .map(|r| r.to_string())
                        .unwrap_or_default();
                    self.revision
                        .update(cx, |s, cx| s.set_value(revision, w, cx));
                    let path = string(&req["path"]);
                    self.directory = path.into();
                    self.begin_file("");
                    if !string(&req["reopen"]).is_empty() {
                        return Some(
                            json!({"action":"log","path":path,"revision":req["revision"],"reopen":req["reopen"]}),
                        );
                    }
                } else {
                    self.file = string(&req["path"]).into();
                    self.preview = data;
                }
                return Some(json!({"action":"log","path":req["path"],"revision":req["revision"]}));
            }
            "log" => {
                if !self.repo && !self.history {
                    self.branch = "all".into();
                    self.remotes = true;
                    self.log_filter.update(cx, |i, cx| i.set_value("", w, cx));
                }
                self.apply_logs(req, &data, zh);
                if self.repo && !string(&req["reopen"]).is_empty() {
                    return Some(
                        json!({"action":"cat","path":req["reopen"],"revision":req["revision"]}),
                    );
                }
            }
            "open" => {
                self.notice = tr(
                    zh,
                    "已打开只读副本。如需保留更改，请另存为。",
                    "Opened a read-only copy. Use Save As to keep changes.",
                )
                .into();
            }
            "diff" => {
                self.preview = req.clone();
                self.preview["output"] = data["output"].clone();
            }
            "export" | "checkout" => {
                let destination = string(&req["destination"]);
                self.notice = match string(&data["output"]).trim() {
                    "" => destination.to_owned(),
                    output => output.to_owned(),
                };
                self.transfer = None;
                if let Some(id) = self.transfer_dialog.take() {
                    w.defer(cx, move |w, cx| w.close_dialog_by_id(id, cx));
                }
                if action == "checkout" {
                    self.switch_svn_view(false);
                    self.reset_working_copy(destination, "svn", w, cx);
                    self.leave_history();
                    self.preview = Value::Null;
                    return Some(json!({"action":"status"}));
                }
            }
            _ => {
                self.notice = match string(&data["output"]).trim() {
                    "" => tr(zh, "操作完成", "Operation completed").to_owned(),
                    output => output.to_owned(),
                };
                self.selected.clear();
                self.staged = false;
                self.leave_history();
                self.preview = Value::Null;
                if action == "commit"
                    && self.message.read(cx).value().as_ref() == string(&req["message"])
                {
                    self.message.update(cx, |i, cx| i.set_value("", w, cx));
                }
                return Some(json!({"action":"status"}));
            }
        }
        None
    }
}
