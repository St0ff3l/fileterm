use super::{
    Access, DetailAction, DetailOutput, Failure, List, Module, Sort, Tools, Window, query,
};
use gpui_kit::{App, Context};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Eq)]
struct Key(String, String, Module);
#[derive(Default)]
pub(super) struct Cache {
    lists: VecDeque<(Key, List, Instant)>,
    pub(super) module: Option<Module>,
}
impl Cache {
    fn put(&mut self, key: Key, list: List) {
        self.lists.retain(|(k, _, _)| *k != key);
        self.lists.push_back((key, list, Instant::now()));
        if self.lists.len() > 24 {
            self.lists.pop_front();
        }
    }
    fn read_list(&self, key: &Key) -> Option<(List, Instant)> {
        self.lists
            .iter()
            .find(|(k, _, _)| k == key)
            .map(|(_, list, time)| (list.clone(), *time))
    }
}

#[derive(Default)]
pub(super) struct Detail {
    pub mode: Option<DetailAction>,
    pub dialog: Option<(
        gpui_kit::AnyWindowHandle,
        gpui_kit::component::dialog::DialogId,
    )>,
    pub pending: Option<u64>,
    pub output: DetailOutput,
    pub error: Option<Failure>,
}

pub(super) const MODULES: [Module; 4] = [
    Module::Services,
    Module::Containers,
    Module::Processes,
    Module::Tmux,
];
const INTERVAL: Duration = Duration::from_secs(5);
impl Tools {
    pub(super) fn current(&self, cx: &App) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return false;
        };
        let ws = owner.read(cx);
        let session = &ws.sessions.snapshot["sessions"][&self.id];
        !ws.store.locked
            && ws.sessions.host_tools_open
            && ws.sessions.active.as_deref() == Some(&self.id)
            && session["aiSessionRevision"] == self.revision
            && session["connected"] == true
            && session["capabilities"]["shellIntegration"] == true
            && session["deviceMode"] != "network-device"
            && ws.sessions.tabs.iter().any(|t| {
                t["id"] == self.id
                    && t["sessionType"] == "ssh"
                    && (session["profileId"].is_null() || session["profileId"] == t["profileId"])
            })
    }
    pub(super) fn can_reuse(&self, cx: &App) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return false;
        };
        let ws = owner.read(cx);
        let s = &ws.sessions.snapshot["sessions"][&self.id];
        s["hasReusableSudoAuth"] == true
            || ws
                .store
                .profiles
                .iter()
                .any(|p| p["id"] == s["profileId"] && p["hasSavedSudoPassword"] == true)
    }
    fn key(&self) -> Key {
        Key(self.id.clone(), self.revision.clone(), self.module)
    }
    pub(super) fn endpoint(&self, access: Access) -> query::Endpoint {
        query::Endpoint {
            app: self.app.clone(),
            id: self.id.clone(),
            revision: self.revision.clone(),
            access,
        }
    }

    pub(super) fn restore(&mut self, cx: &mut Context<Self>) {
        let index = self.module as usize;
        if !self.current(cx) {
            return;
        }
        #[cfg(test)]
        if self.revision == "region-preview" {
            self.lists[index] = Some(query::preview_list(self.module));
            cx.notify();
            return;
        }
        if self.module == Module::Containers && self.access.elevated() {
            // The privileged list lives only on this session, never in the regular cache.
            match (self.lists[index].as_ref(), self.elevated_sample) {
                (Some(list), Some(time)) if list.error.is_none() => {
                    self.poll(INTERVAL.saturating_sub(time.elapsed()), cx)
                }
                (Some(_), Some(_)) => {}
                _ => self.refresh(cx),
            }
        } else if let Some((list, time)) = self.cache.read(cx).read_list(&self.key()) {
            let ok = list.error.is_none();
            self.lists[index] = Some(list);
            if ok {
                self.poll(INTERVAL.saturating_sub(time.elapsed()), cx);
            }
        } else {
            self.refresh(cx);
        }
        cx.notify();
    }
    pub(super) fn change(&mut self, module: Module, w: &mut Window, cx: &mut Context<Self>) {
        if self.module == module || !self.current(cx) {
            return;
        }
        self.cache
            .update(cx, |cache, _| cache.module = Some(module));
        self.module = module;
        self.reset(w, cx);
        self.restore(cx);
    }
    pub(super) fn reset(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.filter
            .update(cx, |field, cx| field.set_value("", w, cx));
        self.limit = 100;
        self.sort = Sort::Cpu;
        self.selected = None;
        self.detail = Detail::default();
        self.request += 1;
        self.loading = false;
        self.scroll.set_offset(Default::default());
    }
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.loading || !self.current(cx) {
            return;
        }
        self.loading = true;
        self.request += 1;
        let token = self.request;
        let module = self.module;
        let access = if module == Module::Containers {
            self.access.clone()
        } else {
            Access::User
        };
        cx.notify();
        if cfg!(test) {
            self.finish(
                token,
                Ok(self.lists[module as usize].clone().unwrap_or_default()),
                cx,
            );
            return;
        }
        let request = self.runtime.spawn(self.endpoint(access).query(module));
        cx.spawn(async move |this, cx| {
            let result = request.await.unwrap_or(Err(Failure::Query));
            let _ = this.update(cx, |tools, cx| tools.finish(token, result, cx));
        })
        .detach();
    }
    pub(super) fn finish(
        &mut self,
        token: u64,
        result: Result<List, Failure>,
        cx: &mut Context<Self>,
    ) {
        if token != self.request || !self.loading || !self.current(cx) {
            return;
        }
        self.loading = false;
        let index = self.module as usize;
        let success = result.is_ok();
        let list = match result {
            Ok(list) => list,
            Err(error) => {
                let mut old = self.lists[index].take().unwrap_or_default();
                old.error = Some(error);
                old.stats_error = None;
                old
            }
        };
        if self.module != Module::Containers || !self.access.elevated() {
            let key = self.key();
            self.cache
                .update(cx, |cache, _| cache.put(key, list.clone()));
        } else {
            self.elevated_sample = Some(Instant::now());
        }
        self.lists[index] = Some(list);
        self.discard_hidden_detail(cx);
        if success {
            self.poll(INTERVAL, cx);
        }
        cx.notify();
    }
    fn poll(&self, delay: Duration, cx: &mut Context<Self>) {
        if cfg!(test) || self.module != Module::Containers {
            return;
        }
        let token = self.request;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |tools, cx| {
                if tools.request == token && tools.module == Module::Containers {
                    tools.refresh(cx);
                }
            });
        })
        .detach();
    }

    // React unmounts HostToolDetail when filtering, pagination or refresh hides its row.
    // Keep the selected ID for when it returns, but drop the output and pending ticket.
    pub(super) fn discard_hidden_detail(&mut self, cx: &App) {
        if self.module != Module::Containers {
            return;
        }
        let Some(id) = self.selected.as_deref() else {
            return;
        };
        let filter = self.filter.read(cx).value().trim().to_lowercase();
        if !self.lists[self.module as usize]
            .iter()
            .flat_map(|l| &l.rows)
            .filter(|r| r.matches(&filter))
            .take(self.limit)
            .any(|r| r.id == id)
        {
            self.detail = Detail::default();
        }
    }

    pub(super) fn toggle_row(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.current(cx)
            || !self.lists[self.module as usize]
                .as_ref()
                .is_some_and(|l| l.rows.iter().any(|r| r.id == id))
        {
            return;
        }
        self.selected = (self.selected.as_deref() != Some(id)).then(|| id.to_owned());
        self.detail = Detail::default();
        cx.notify();
    }

    pub(super) fn read_detail(&mut self, id: &str, action: DetailAction, cx: &mut Context<Self>) {
        if !self.current(cx)
            || self.selected.as_deref() != Some(id)
            || self.detail.pending.is_some()
        {
            return;
        }
        match self.module {
            Module::Tmux if action == DetailAction::Attach && query::valid_tmux(id) => {}
            Module::Containers
                if action != DetailAction::Attach
                    && id.len() == 64
                    && id.bytes().all(|v| v.is_ascii_hexdigit()) => {}
            _ => return,
        }
        self.sequence += 1;
        let token = self.sequence;
        self.detail = Detail {
            mode: Some(action),
            pending: Some(token),
            ..Default::default()
        };
        cx.notify();
        #[cfg(test)]
        if self.revision == "region-preview" && action == DetailAction::Logs {
            self.finish_detail(
                token,
                Ok(DetailOutput {
                    text: query::preview_output("containerLogs"),
                    truncated: false,
                }),
                cx,
            );
            return;
        }
        if cfg!(test) {
            return;
        }
        let access = if action == DetailAction::Attach {
            Access::User
        } else {
            self.access.clone()
        };
        let task = self
            .runtime
            .spawn(self.endpoint(access).detail(id.to_owned(), action));
        cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or(Err(Failure::Query));
            let _ = this.update(cx, |t, cx| t.finish_detail(token, result, cx));
        })
        .detach();
    }
    pub(super) fn finish_detail(
        &mut self,
        token: u64,
        result: Result<DetailOutput, Failure>,
        cx: &mut Context<Self>,
    ) {
        if !self.current(cx) || self.detail.pending != Some(token) {
            return;
        }
        self.detail.pending = None;
        if let Some((handle, dialog)) = self.detail.dialog.take() {
            let success = result.is_ok();
            cx.defer(move |cx| {
                use gpui_kit::component::WindowExt;
                let _ = handle.update(cx, |_, w, cx| {
                    if success {
                        w.close_dialog_by_id(dialog, cx);
                    }
                    w.refresh();
                });
            });
        }
        match result {
            Ok(output) => self.detail.output = output,
            Err(error) => self.detail.error = Some(error),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Cache, Key, List, Module};
    #[test]
    fn only_twenty_four_recent_session_module_snapshots_are_kept() {
        let mut c = Cache::default();
        let key = |i: usize| Key(i.to_string(), "version".into(), Module::Services);
        for i in 0..24 {
            c.put(key(i), List::default());
        }
        c.put(key(0), List::default());
        c.put(key(24), List::default());
        assert_eq!(c.lists.len(), 24);
        assert!(c.read_list(&key(0)).is_some());
        assert!(c.read_list(&key(1)).is_none());
        assert!(
            c.read_list(&Key("0".into(), "new".into(), Module::Services))
                .is_none()
        );
    }
}
