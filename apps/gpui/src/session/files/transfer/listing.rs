use super::*;

pub(super) struct Request {
    number: u64,
    // A refresh keeps the whole draft. Navigation only replaces an untouched draft.
    submitted: Option<String>,
}

impl Endpoint {
    fn clear_rows(&mut self) {
        self.files.clear();
        self.files.items.clear();
        self.files.rebuild();
        self.files.scroll = UniformListScrollHandle::default();
    }

    pub(super) fn detach(&mut self) {
        self.request += 1;
        self.detached = true;
        self.refresh_pending = false;
        self.files.loading = false;
        self.error = None;
        self.clear_rows();
    }

    pub(super) fn draft(&self, zh: bool, cx: &App) -> String {
        let value = self.files.path_input.read(cx).value();
        if self.id == LOCAL && value.as_str() == Pane::display(local::WINDOWS_DRIVES_PATH, zh) {
            local::WINDOWS_DRIVES_PATH.into()
        } else {
            value.to_string()
        }
    }

    pub(super) fn refresh_path(&self, zh: bool, cx: &App) -> String {
        if self.error.is_some() {
            self.draft(zh, cx)
        } else {
            self.files.path.clone()
        }
    }

    pub(super) fn begin(
        &mut self,
        path: String,
        stamp: Value,
        zh: bool,
        w: &mut Window,
        cx: &mut App,
    ) -> Request {
        let refresh = self.request != 0
            && !self.detached
            && self.error.is_none()
            && !self.files.path.is_empty()
            && self.files.path == path
            && self.revision == stamp;
        self.request += 1;
        self.revision = stamp;
        self.detached = false;
        self.refresh_pending = false;
        self.files.loading = true;
        self.error = None;
        let submitted = (!refresh).then(|| {
            self.clear_rows();
            let draft = Pane::display(&path, zh);
            self.files
                .path_input
                .update(cx, |s, cx| s.set_value(draft.clone(), w, cx));
            draft
        });
        self.requested_path = path;
        Request {
            number: self.request,
            submitted,
        }
    }

    pub(super) fn accepts(&self, request: &Request) -> bool {
        self.request == request.number && !self.detached
    }

    pub(super) fn finish(
        &mut self,
        request: Request,
        result: Result<(String, Vec<Value>), String>,
        zh: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        if !self.accepts(&request) {
            return;
        }
        self.files.loading = false;
        match result {
            Ok((path, items)) => {
                if request.submitted.as_deref()
                    == Some(self.files.path_input.read(cx).value().as_str())
                {
                    self.files
                        .path_input
                        .update(cx, |s, cx| s.set_value(Pane::display(&path, zh), w, cx));
                }
                self.files.path = path;
                self.files.update_rows(&items);
            }
            Err(e) => {
                self.refresh_pending = false;
                self.error = Some(e);
                self.clear_rows();
            }
        }
    }
}

impl Board {
    pub(super) fn refresh(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let path = self.ends[i].refresh_path(owner.read(cx).zh, cx);
        self.load(i, path, w, cx);
    }

    pub(super) fn reconcile(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if self.clipboard.as_ref().is_some_and(|c| !c.valid(ws)) {
            self.clipboard = None;
        }
        for i in 0..2 {
            let ws = owner.read(cx);
            let end = &mut self.ends[i];
            let changed = revision(ws, &end.id) != end.revision;
            let online = connected(ws, &end.id);
            if (!online || changed) && !end.detached {
                end.detach();
            }
            if !online || self.busy {
                continue;
            }
            if end.detached {
                let path = if changed && end.id != LOCAL {
                    super::super::remote_path(&ws.sessions.snapshot["sessions"][&end.id]).to_owned()
                } else {
                    end.files.path.clone()
                };
                self.load(i, path, w, cx);
            } else if end.refresh_pending && self.available(i, ws) {
                self.refresh(i, w, cx);
            }
        }
    }
}
