use super::{Workspace, field};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(PartialEq, Clone)]
enum Scope {
    All,
    NoSession,
    Session(String, String),
}

#[derive(Default)]
pub(super) struct Center {
    scope: Option<Scope>,
    count: usize,
    open: bool,
    status: usize,
    direction: usize,
    pending: HashMap<String, Action>,
    #[cfg(test)]
    hold_requests: bool,
}

fn timestamp(t: &Value) -> u64 {
    t["updatedAt"]
        .as_u64()
        .or_else(|| t["createdAt"].as_u64())
        .unwrap_or_default()
}
pub(super) fn newer(current: &Value, incoming: &Value) -> bool {
    timestamp(current) > timestamp(incoming)
}

// Before the first snapshot, previous.transfers contains only events received during
// hydration. Replay those once. Later snapshots own membership, including removals.
pub(crate) fn reconcile_transfers(previous: &Value, incoming: &mut Vec<Value>) {
    let hydrating = previous["workspaceRevision"].is_null();
    if let Some(events) = previous["transfers"].as_array()
        && (hydrating || !incoming.is_empty())
    {
        let mut by_id: HashMap<_, _> = events
            .iter()
            .filter_map(|t| Some((t["id"].as_str()?, t)))
            .collect();
        for task in incoming.iter_mut() {
            if let Some(id) = task["id"].as_str()
                && let Some(current) = by_id.remove(id)
                && newer(current, task)
            {
                task.clone_from(current);
            }
        }
        if hydrating {
            // Keep event order as the tiebreaker for history retention.
            incoming.extend(
                events
                    .iter()
                    .filter(|t| by_id.contains_key(field(t, "id")))
                    .cloned(),
            );
        }
    }
    retain_history(incoming);
}

fn completed(t: &Value) -> bool {
    matches!(field(t, "status"), "done" | "failed" | "canceled")
}
fn active(t: &Value) -> bool {
    matches!(
        field(t, "status"),
        "running" | "queued" | "verifying" | "finalizing"
    )
}
fn clearable(t: &Value) -> bool {
    !active(t) && t["resumable"] != true && t["cleanupPending"] != true
}

// packages/shared TRANSFER_HISTORY_LIMIT. Preserve recoverable tasks even above the limit.
pub(super) fn retain_history(items: &mut Vec<Value>) {
    const LIMIT: usize = 200;
    if items.len() <= LIMIT {
        return;
    }
    let mut history: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, t)| completed(t) && clearable(t))
        .map(|(i, t)| (timestamp(t), i))
        .collect();
    history.sort_unstable();
    let remove: HashSet<_> = history
        .into_iter()
        .take(items.len() - LIMIT)
        .map(|(_, i)| i)
        .collect();
    let mut index = 0;
    items.retain(|_| {
        index += 1;
        !remove.contains(&(index - 1))
    });
}

fn scoped<'a>(tasks: &'a [Value], tabs: &[Value], id: &str, profile: &str) -> Vec<&'a Value> {
    if id.is_empty() || profile.is_empty() {
        return vec![];
    }
    let siblings: HashSet<_> = super::session_roots(tabs, false)
        .filter(|t| t["sessionType"] != "local" && t["profileId"] == profile)
        .map(|t| field(t, "id"))
        .collect();
    if !siblings.contains(id) {
        return vec![];
    }
    tasks
        .iter()
        .filter(|t| {
            let source = &t["copySource"];
            source["tabId"] == id
                || source["profileId"] == profile
                || t["tabId"] == id
                || (t["profileId"] == profile && !siblings.contains(field(t, "tabId")))
        })
        .collect()
}

impl Center {
    fn clearing(&self) -> bool {
        self.pending.values().any(|a| *a == Action::Clear)
    }

    fn observe(&mut self, scope: Option<Scope>, count: usize) {
        // Both local tools have a null activeTabId in TransferCenter. They
        // share the popover and filters, but never the underlying task set.
        let local = |scope: &Option<Scope>| matches!(scope, Some(Scope::All | Scope::NoSession));
        if scope != self.scope && !(local(&self.scope) && local(&scope)) {
            self.open = false;
        } else if count > self.count && scope.is_some() {
            self.open = true;
        }
        self.scope = scope;
        if !self.open {
            self.status = 0;
            self.direction = 0;
        }
        self.count = count;
    }
    fn visible<'a>(&self, mut tasks: Vec<&'a Value>) -> Vec<&'a Value> {
        tasks.retain(|t| {
            (self.status == 0 || completed(t) == (self.status == 2))
                && (self.direction == 0
                    || t["direction"] == ["", "download", "upload", "copy"][self.direction])
        });
        tasks.sort_by_key(|t| std::cmp::Reverse(timestamp(t)));
        tasks.truncate(24);
        tasks
    }
}
impl Workspace {
    fn scoped_transfers(&self, scope: &Scope) -> Vec<&Value> {
        let tasks = self.sessions.snapshot["transfers"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        match scope {
            Scope::Session(id, profile) => scoped(tasks, &self.sessions.tabs, id, profile),
            Scope::NoSession => vec![],
            Scope::All => tasks.iter().collect(),
        }
    }
    pub(crate) fn transfer_count(&self) -> usize {
        self.library.transfers.count
    }
    fn transfer_scope(&self) -> Option<Scope> {
        if self.store.locked || self.sessions.is_local() || self.sessions.desktop_expanded() {
            return None;
        }
        match &self.sessions.active {
            Some(id) => {
                let tab = self.sessions.tabs.iter().find(|t| t["id"] == *id)?;
                Some(Scope::Session(id.clone(), field(tab, "profileId").into()))
            }
            None if matches!(self.page, Page::VersionControl(_)) => Some(Scope::NoSession),
            None if self.page == Page::Transfers => Some(Scope::All),
            None => None,
        }
    }
}

mod view;
use super::{actions::Action, rows::transfer_actions};
use crate::{Page, tr};
use fileterm_lib::commands;
use gpui_kit::{
    Context, Window,
    component::{WindowExt, button::ButtonVariant},
};
pub(crate) use view::bytes as transfer_bytes;

impl Workspace {
    pub(crate) fn sync_transfer_center(&mut self) {
        let scope = self.transfer_scope();
        let count = scope
            .as_ref()
            .map(|s| {
                self.scoped_transfers(s)
                    .into_iter()
                    .filter(|t| active(t))
                    .count()
            })
            .unwrap_or(0);
        self.library.transfers.observe(scope, count);
    }
    pub(crate) fn toggle_transfer_center(&mut self, cx: &mut Context<Self>) {
        self.library.transfers.open = !self.library.transfers.open;
        cx.notify();
    }
    fn transfer_by_id(&self, id: &str) -> Option<&Value> {
        if self.store.locked || id.is_empty() {
            return None;
        }
        self.scoped_transfers(&self.transfer_scope()?)
            .into_iter()
            .find(|t| t["id"] == id)
    }
    pub(super) fn transfer_action(
        &mut self,
        action: Action,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.transfer_by_id(id) else {
            return;
        };
        if self.library.transfers.pending.contains_key(id)
            || !transfer_actions(task).contains(&action)
        {
            return;
        }
        // The popover stops non-resumable transfers and discards ordinary
        // checkpoints immediately. Keep the queue's separate confirmation.
        let popover = self.library.transfers.open;
        if matches!(action, Action::Pause | Action::Resume)
            || (popover && action == Action::Discard)
        {
            self.run_transfer(action, vec![id.to_owned()], cx);
            return;
        }
        let zh = self.zh;
        let confirm = action.info(zh).0;
        let title = if action == Action::ForceDiscard {
            tr(zh, "丢弃传输断点", "Discard transfer checkpoint")
        } else {
            confirm
        };
        let note = match action {
            Action::ForceDiscard => tr(
                zh,
                "上次断点清理失败。强制丢弃会停止跟踪该任务，未能清理的本地或远端临时文件需手动检查。旧任务缺少下载根目录时不会自动删除本地文件。",
                "Checkpoint cleanup failed. Force discard stops tracking this task. Check for remaining local or remote temporary files manually. Local files are left untouched when an older task has no verified download root.",
            ),
            Action::Clear => tr(zh, "清除此传输记录？", "Clear this transfer record?"),
            _ => tr(
                zh,
                "将丢弃未完成的数据，此操作无法撤销。",
                "Incomplete data will be discarded. This cannot be undone.",
            ),
        };
        let description = if popover {
            note.to_owned()
        } else {
            format!("{}\n{}", field(task, "name"), note)
        };
        let owner = cx.weak_entity();
        let id = id.to_owned();
        let scope = self.transfer_scope();
        w.open_alert_dialog(cx, move |d, w, cx| {
            let owner = owner.clone();
            let scope = scope.clone();
            let id = id.clone();
            crate::ui::confirm::action(d, cx, title, Some(description.clone()))
                .in_window(w)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_text(confirm)
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.transfer_scope() == scope && (!popover || ws.library.transfers.open) {
                            ws.run_transfer(action, vec![id.clone()], cx);
                        }
                    });
                    true
                })
        });
    }
    fn run_transfer(&mut self, action: Action, ids: Vec<String>, cx: &mut Context<Self>) {
        let Some(id) = ids.first().cloned() else {
            return;
        };
        if action == Action::Clear && self.library.transfers.clearing() {
            return;
        }
        if ids.iter().any(|id| {
            self.library.transfers.pending.contains_key(id)
                || !self.transfer_by_id(id).is_some_and(|task| {
                    if action == Action::Clear {
                        clearable(task)
                    } else {
                        transfer_actions(task).contains(&action)
                    }
                })
        }) {
            return;
        }
        let app = self.store.app.clone();
        let tasks = ids.clone();
        self.library
            .transfers
            .pending
            .extend(ids.iter().map(|id| (id.clone(), action)));
        cx.notify();
        #[cfg(test)]
        if self.library.transfers.hold_requests {
            return;
        }
        let job = self.store.runtime.spawn(async move {
            match action {
                Action::Pause => commands::app_pause_transfer(app, id).await,
                Action::Resume => commands::app_resume_transfer(app, id).await,
                Action::Discard | Action::ForceDiscard => {
                    commands::app_discard_transfer(
                        app,
                        id,
                        (action == Action::ForceDiscard).then_some(true),
                    )
                    .await
                }
                Action::Clear => commands::app_clear_transfers(app, tasks).await,
                _ => unreachable!(),
            }
        });
        cx.spawn(async move |owner, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = owner.update(cx, |ws, cx| ws.finish_transfer_action(ids, result, cx));
        })
        .detach();
    }

    fn finish_transfer_action(
        &mut self,
        ids: Vec<String>,
        result: Result<Value, String>,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            self.library.transfers.pending.remove(&id);
        }
        if !self.store.locked {
            match result {
                Ok(snapshot) => self.sessions.apply(snapshot, cx),
                Err(e) => self.show_error(e, cx),
            }
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn preview_transfer_tasks(&mut self, tasks: Value, cx: &mut Context<Self>) {
        self.library.transfers = Center {
            hold_requests: true,
            ..Default::default()
        };
        self.sessions.snapshot["transfers"] = tasks;
        cx.notify();
    }
}

#[cfg(test)]
mod events;
#[cfg(test)]
mod interaction;
#[cfg(test)]
mod tests {
    use super::{Center, retain_history, scoped};
    use serde_json::json;
    #[gpui_kit::test]
    fn popover_does_not_switch_tabs(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
            view.update(cx,|ws,cx|{
                let snapshot=serde_json::from_str(include_str!("../session/fixture.json")).unwrap();
                ws.sessions.apply(snapshot,cx);
                ws.sessions.active=Some("terminal-demo".into());
            });
            w.render_frame(cx);
            for (id,visible) in [("other",false),("terminal-demo",true)] {
                view.update(cx,|ws,cx|ws.update_transfer(json!({"id":id,"tabId":id,"name":"demo","direction":"upload","status":"running","progress":39}),cx));
                w.render_frame(cx);
                assert_eq!(w.try_find("transfer-center").is_some(),visible);
            }
            assert_eq!(view.read(cx).transfer_count(),1);
            w.click("tasks-completed",cx);
            assert_eq!(view.read(cx).library.transfers.status,2);
            w.click("close-transfer-center",cx);
            assert!(w.try_find("transfer-center").is_none());
            w.click("session-transfers",cx);
            assert!(w.try_find("transfer-center").is_some());
            assert_eq!(view.read(cx).sessions.active.as_deref(),Some("terminal-demo"));
            view.update(cx,|ws,cx|ws.navigate(crate::Page::Transfers,cx));
            w.render_frame(cx);
            assert_eq!(view.read(cx).transfer_count(),2);
            assert!(w.try_find("transfer-center").is_none());
            w.click("session-transfers",cx);
            assert!(w.try_find("transfer-center").is_some());
            view.update(cx,|ws,cx|ws.open_version(None,String::new(),w,cx));
            w.render_frame(cx);
            assert_eq!(view.read(cx).transfer_count(),0);
            assert!(view.read(cx).transfer_by_id("terminal-demo").is_none());
            assert!(w.try_find("transfer-empty").is_some());
            w.click("close-transfer-center",cx);
            w.click("transfer-queue",cx);
            assert!(!view.read(cx).sessions.transfer_queue);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn session_includes_orphans_and_copy_sources_but_not_live_siblings() {
        let tabs = [
            json!({"id":"a","profileId":"p"}),
            json!({"id":"b","profileId":"p"}),
        ];
        let tasks = [
            json!({"tabId":"a"}),
            json!({"tabId":"b","profileId":"p"}),
            json!({"tabId":"gone","profileId":"p"}),
            json!({"profileId":"p"}),
            json!({"profileId":"other","copySource":{"tabId":"a"}}),
            json!({"copySource":{"profileId":"p"}}),
        ];
        assert_eq!(
            scoped(&tasks, &tabs, "a", "p"),
            vec![&tasks[0], &tasks[2], &tasks[3], &tasks[4], &tasks[5]]
        );
        assert!(scoped(&tasks, &tabs, "missing", "p").is_empty());
    }
    #[test]
    fn snapshot_keeps_newer_progress_without_restoring_removed_tasks() {
        let previous = json!({"workspaceRevision":1,"transfers":[
            {"id":"removed","updatedAt":14},
            {"id":"active","updatedAt":12,"progress":80,"status":"running"},
            {"id":"paused","updatedAt":7,"status":"paused"}
        ]});
        let mut incoming = vec![
            json!({"id":"paused","updatedAt":8,"status":"running"}),
            json!({"id":"new","createdAt":13}),
            json!({"id":"active","updatedAt":10,"progress":30}),
        ];
        super::reconcile_transfers(&previous, &mut incoming);
        assert_eq!(incoming.len(), 3);
        assert_eq!(incoming[0]["status"], "running");
        assert_eq!(incoming[1]["id"], "new");
        assert_eq!(incoming[2], previous["transfers"][1]);
        incoming[2] = json!({"id":"active","updatedAt":12,"status":"done"});
        super::reconcile_transfers(&previous, &mut incoming);
        assert_eq!(incoming[2]["status"], "done");
    }

    #[test]
    fn journal_protects_checkpoints_and_pending_cleanup() {
        let mut items: Vec<_> = (0..201)
            .map(|i| json!({"id":i,"status":"done","createdAt":i}))
            .collect();
        items[0] = json!({"status":"failed","resumable":true});
        items[1] = json!({"status":"canceled","cleanupPending":true});
        items.push(json!({"status":"paused"}));
        retain_history(&mut items);
        assert_eq!(items.len(), 200);
        assert_eq!(items[2]["id"], 4);
        assert_eq!(items.last().unwrap()["status"], "paused");
    }
    #[test]
    fn local_tools_keep_the_filter_until_the_center_unmounts() {
        use super::Scope;
        let mut c = Center::default();
        c.observe(Some(Scope::NoSession), 0);
        c.observe(Some(Scope::All), 2);
        assert!(c.open);
        c.direction = 3;
        c.observe(Some(Scope::NoSession), 0);
        assert!(c.open);
        assert_eq!(c.direction, 3);
        c.observe(None, 0);
        assert!(!c.open);
        assert_eq!(c.direction, 0);
    }

    #[test]
    fn filters_before_limit_and_closes_on_switch() {
        let mut c = Center::default();
        c.observe(Some(super::Scope::Session("a".into(), "p".into())), 3);
        assert!(!c.open);
        c.observe(Some(super::Scope::Session("a".into(), "p".into())), 4);
        assert!(c.open);
        c.status = 1;
        c.direction = 2;
        let tasks:Vec<_>=(0..60).map(|i|json!({"status":if i%2==0{"paused"}else{"failed"},"direction":"upload","updatedAt":i})).collect();
        let visible = c.visible(tasks.iter().collect());
        assert_eq!(visible.len(), 24);
        assert_eq!(visible[0]["updatedAt"], 58);
        c.observe(Some(super::Scope::Session("a".into(), "other".into())), 5);
        assert!(!c.open);
        assert_eq!(c.direction, 0);
        c.open = true;
        c.observe(Some(super::Scope::Session("b".into(), "other".into())), 6);
        assert!(!c.open);
        assert_eq!(c.status, 0);
    }
}
