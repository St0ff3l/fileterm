use crate::ui::PanelButton as _;
mod actions;
mod copy;
mod listing;
mod refresh;
#[cfg(test)]
mod regression;
mod view;
use super::{Entry, Pane, Side::*, Workspace, icon, tr};
use fileterm_lib::{commands as api, sessions::local_files as local};
use gpui_kit::{
    component::{
        WindowExt,
        button::{ButtonVariant, ButtonVariants},
        input::{InputEvent, InputState},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};

const LOCAL: &str = "local";
pub(super) struct Endpoint {
    focus: FocusHandle,
    pub(super) id: String,
    pub(super) files: Pane,
    explicit_sort: bool,
    pub(super) request: u64,
    detached: bool,
    refresh_pending: bool,
    requested_path: String,
    pub(super) error: Option<String>,
    pub(super) revision: Value,
}

pub(in crate::session) struct Board {
    pub(super) owner: WeakEntity<Workspace>,
    pub(super) ends: [Endpoint; 2],
    active: Option<usize>,
    clipboard: Option<actions::Clipboard>,
    replace: bool,
    pub(super) busy: bool,
    #[cfg(test)]
    hold_copy: bool,
    message: Option<String>,
    pub(super) error: Option<String>,
}

fn supported(tab: &Value) -> bool {
    matches!(tab["sessionType"].as_str(), Some("ssh" | "sftp" | "ftp"))
}
fn endpoint_label(tab: &Value) -> String {
    let title = tab["title"]
        .as_str()
        .or_else(|| tab["id"].as_str())
        .unwrap_or_default();
    let protocol = if tab["sessionType"] == "ftp" {
        "FTP"
    } else {
        "SFTP"
    };
    format!("{title} · {protocol}")
}
fn connected(ws: &Workspace, id: &str) -> bool {
    let session = &ws.sessions.snapshot["sessions"][id];
    !ws.store.locked
        && (id == LOCAL
            || (ws
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == id && supported(t))
                && session["connected"] == true
                && session["fileAccessMode"] != "root"))
}
fn revision(ws: &Workspace, id: &str) -> Value {
    if id == LOCAL {
        return Value::Null;
    }
    let s = &ws.sessions.snapshot["sessions"][id];
    json!([s["profileId"], s["aiSessionRevision"]])
}

impl Workspace {
    pub(crate) fn clear_transfer_board(&mut self) {
        self.sessions.transfer = None;
        self.sessions.transfer_queue = false;
    }
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn preview_transfer_copy(&self, cx: &mut App) {
        self.sessions.transfer.as_ref().unwrap().update(cx, |b,cx| {
            b.hold_copy = true;
            assert!(b.ready(self));
            b.ends[0].files.update_rows(&[
                json!({"name":"..","type":"folder","path":"/home","size":"-"}),
                json!({"name":"production.yaml","type":"file","path":"/home/demo/production.yaml","size":"128 B"}),
            ]);
            cx.notify();
        });
    }

    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn preview_copy_reply(&self, failed: bool, cx: &mut App) {
        self.sessions
            .transfer
            .as_ref()
            .unwrap()
            .update(cx, |b, cx| {
                assert!(b.hold_copy && b.busy && b.replace);
                let error = failed.then(|| "目标目录不可写".into());
                b.finish_copy(usize::from(!failed), error, self.zh, cx);
            });
    }

    #[cfg(all(test, windows))]
    pub(crate) fn set_transfer_busy_fixture(&self, busy: bool, cx: &mut App) {
        self.sessions
            .transfer
            .as_ref()
            .unwrap()
            .update(cx, |board, cx| {
                board.busy = busy;
                cx.notify();
            });
    }

    pub(crate) fn transfer_page(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        if self.sessions.transfer_queue {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    p.action_button("back-to-transfer")
                        .ghost()
                        .self_start()
                        .panel_label(tr(zh, "返回文件传输", "Back to file transfer"))
                        .on_click(cx.listener(|ws, _, _, cx| {
                            ws.sessions.transfer_queue = false;
                            cx.notify()
                        })),
                )
                .child(self.library_page(w, cx));
        }
        if self.sessions.transfer.is_none() {
            let owner = cx.weak_entity();
            self.sessions.transfer = Some(cx.new(|cx| Board::new(owner, self, w, cx)));
        }
        div().size_full().children(self.sessions.transfer.clone())
    }
}
impl Board {
    fn new(
        owner: WeakEntity<Workspace>,
        ws: &Workspace,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zh = ws.zh;
        // Resolve the source before issuing any directory request. A missing
        // or disconnected remote must never start a local listing.
        let source = ws.sessions.transfer_source.as_deref().unwrap_or(LOCAL);
        let initial = ws
            .sessions
            .transfer_initial_path
            .as_deref()
            .unwrap_or_else(|| {
                if source == LOCAL {
                    ""
                } else {
                    super::remote_path(&ws.sessions.snapshot["sessions"][source])
                }
            });
        let ends = std::array::from_fn(|i| {
            let (id, path) = if i == 0 {
                (source, initial)
            } else {
                (LOCAL, "")
            };
            let side = if id == LOCAL { Local } else { Remote };
            let input = cx.new(|cx| InputState::new(w, cx).default_value(Pane::display(path, zh)));
            cx.subscribe_in(
                &input,
                w,
                move |board, _, event: &InputEvent, w, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        let Some(owner) = board.owner.upgrade() else {
                            return;
                        };
                        let path = board.ends[i].draft(owner.read(cx).zh, cx);
                        board.load(i, path, w, cx);
                    }
                    InputEvent::Focus => {
                        board.active = Some(i);
                        cx.notify();
                    }
                    _ => {}
                },
            )
            .detach();
            let filter = cx.new(|cx| {
                InputState::new(w, cx).placeholder(super::model::Filter::Text.placeholder(zh))
            });
            cx.subscribe(&filter, move |board, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let files = &mut board.ends[i].files;
                    files.query = field.read(cx).value().to_string();
                    files.rebuild();
                    files
                        .scroll
                        .0
                        .borrow()
                        .base_handle
                        .set_offset(Default::default());
                    cx.notify();
                } else if matches!(event, InputEvent::Focus) {
                    board.active = Some(i);
                    cx.notify();
                }
            })
            .detach();
            let mut files = Pane::from_inputs(side, path.to_owned(), input, filter);
            files.sort = Some((0, false));
            Endpoint {
                focus: cx.focus_handle(),
                id: id.to_owned(),
                files,
                explicit_sort: false,
                detached: false,
                request: 0,
                refresh_pending: false,
                requested_path: String::new(),
                error: None,
                revision: revision(ws, id),
            }
        });
        let board = cx.weak_entity();
        w.defer(cx, move |w, cx| {
            let _ = board.update(cx, |b, cx| {
                for i in 0..2 {
                    if b.ends[i].request == 0 {
                        b.load(i, b.ends[i].files.path.clone(), w, cx);
                    }
                }
            });
        });
        Self {
            owner,
            ends,
            active: None,
            clipboard: None,
            replace: false,
            busy: false,
            #[cfg(test)]
            hold_copy: false,
            message: None,
            error: None,
        }
    }
    fn choose(&mut self, i: usize, id: String, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !connected(ws, &id) || self.busy || self.ends[i].id == id {
            return;
        }
        let path = if id == LOCAL {
            String::new()
        } else {
            super::remote_path(&ws.sessions.snapshot["sessions"][&id]).to_owned()
        };
        let end = &mut self.ends[i];
        end.files.side = if id == LOCAL { Local } else { Remote };
        end.detach();
        end.files.path.clone_from(&path);
        // TransferPane is keyed by endpoint in the renderer. A new connection
        // starts with its own default filter and sort, unlike a refresh.
        end.files.filter = super::model::Filter::Text;
        end.files.query.clear();
        end.files.sort = Some((0, false));
        end.explicit_sort = false;
        let placeholder = end.files.filter.placeholder(ws.zh);
        end.files.filter_input.update(cx, |s, cx| {
            s.set_placeholder(placeholder, w, cx);
            s.set_value("", w, cx);
        });
        end.id = id;
        self.active = Some(i);
        self.error = None;
        self.message = None;
        self.load(i, path, w, cx)
    }
    fn load(&mut self, i: usize, path: String, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let end = &mut self.ends[i];
        if self.busy || !connected(ws, &end.id) {
            return;
        }
        let path = if end.id != LOCAL && path.trim().is_empty() {
            "/".to_string()
        } else {
            path
        };
        let id = end.id.clone();
        let zh = ws.zh;
        #[cfg(not(test))]
        let runtime = ws.store.runtime.handle().clone();
        #[cfg(not(test))]
        let app = ws.store.app.clone();
        let request = end.begin(path.clone(), revision(ws, &id), zh, w, cx);
        let listing = async move {
            let side = if id == LOCAL { Local } else { Remote };
            let (path, mut rows) = if id == LOCAL {
                #[cfg(test)]
                {
                    (
                        if path.is_empty() {
                            "fixture".into()
                        } else {
                            path
                        },
                        vec![],
                    )
                }
                #[cfg(not(test))]
                tokio::task::spawn_blocking(move || {
                    let data = local::app_list_local_directory((!path.is_empty()).then_some(path))
                        .map_err(|e| e.to_string())?;
                    Ok::<_, String>((
                        data.path,
                        data.items
                            .into_iter()
                            .map(|row| json!(row))
                            .collect::<Vec<_>>(),
                    ))
                })
                .await
                .map_err(|e| e.to_string())??
            } else {
                #[cfg(test)]
                let rows: Vec<Value> = vec![];
                #[cfg(not(test))]
                let rows = api::app_browse_transfer_directory(app, id, path.clone())
                    .await
                    .map_err(|e| e.to_string())?;
                (path, rows)
            };
            // Match withParentRow on both sides, even when the protocol
            // already included a synthetic entry in its listing.
            rows.retain(|row| row["name"] != "..");
            if path != "/" && path != local::WINDOWS_DRIVES_PATH && !path.is_empty() {
                rows.insert(
                    0,
                    json!({"path":side.parent(&path),"name":"..","type":"folder","size":"-"}),
                );
            }
            Ok::<_, String>((path, rows))
        };
        #[cfg(not(test))]
        let job = runtime.spawn(listing);
        // Poll fixtures on the GPUI scheduler. Waking it from a Tokio worker
        // makes concurrent test windows depend on thread scheduling.
        #[cfg(test)]
        let job = async move { Ok::<_, String>(listing.await) };
        cx.spawn_in(w, async move |board, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = board.update_in(cx, |board, w, cx| {
                let end = &mut board.ends[i];
                if !end.accepts(&request) {
                    return;
                }
                let ws = owner.read(cx);
                if !connected(ws, &end.id) || revision(ws, &end.id) != end.revision {
                    end.detach();
                } else {
                    end.finish(request, result, ws.zh, w, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn has_directory(&self, i: usize, ws: &Workspace) -> bool {
        let e = &self.ends[i];
        !self.busy
            && !e.detached
            && connected(ws, &e.id)
            && revision(ws, &e.id) == e.revision
            && e.error.is_none()
            && !e.files.path.is_empty()
    }
    fn browsable(&self, i: usize, ws: &Workspace) -> bool {
        self.has_directory(i, ws) && !self.ends[i].files.loading
    }
    fn available(&self, i: usize, ws: &Workspace) -> bool {
        self.browsable(i, ws) && self.ends[i].files.path != local::WINDOWS_DRIVES_PATH
    }
    fn ready(&self, ws: &Workspace) -> bool {
        self.ends[0].id != self.ends[1].id && self.available(0, ws) && self.available(1, ws)
    }
}

#[cfg(test)]
mod tests {
    #[gpui_kit::test]
    fn transfer_tab_is_unique_and_keeps_its_first_host(cx: &mut gpui_kit::TestAppContext) {
        use crate::{Page, tabs::Tab};
        use gpui_kit::test::TestWindowExt;
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![serde_json::json!({"id":"a"}), serde_json::json!({"id":"b"})];
                s.sync_tabs();
                s.active = Some("a".into());
                ws.navigate(Page::Transfers, cx);
                assert_eq!(ws.sessions.visible_tabs(true), vec![1, 2]);
                assert_eq!(ws.sessions.selected(), 2);
            });
            w.render_frame(cx);
            ws.update(cx, |ws, cx| {
                let board = ws.sessions.transfer.clone().unwrap();
                ws.navigate(Page::Commands, cx);
                assert!(ws.sessions.order[0] == Tab::Home(Page::Commands));
                ws.sessions.active = Some("b".into());
                assert_eq!(ws.sessions.visible_tabs(true), vec![3]);
                ws.navigate(Page::Transfers, cx);
                assert_eq!(ws.sessions.order.len(), 4);
                assert_eq!(ws.sessions.transfer_source.as_deref(), Some("a"));
                assert!(ws.sessions.transfer.as_ref() == Some(&board));
                ws.sessions.tabs.remove(0);
                ws.sessions.sync_tabs();
                assert_eq!(ws.sessions.visible_tabs(true), vec![1]);
                ws.switch_tab(0, w, cx);
                ws.close_tab(1, w, cx);
                assert!(ws.sessions.transfer.is_none() && ws.sessions.transfer_source.is_none());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn transfer_checks_endpoints_and_cancels_copy(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        use serde_json::json;
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                let snapshot = serde_json::from_str(include_str!("../fixture.json")).unwrap();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = None;
                ws.sessions.select_local(crate::Page::Transfers);
                ws.page = crate::Page::Transfers;
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("transfer-queue").is_some());
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let board = ws.read(cx).sessions.transfer.clone().unwrap();
            board.update(cx, |b, cx| {
                assert!(!b.ready(ws.read(cx)));
                let end = &mut b.ends[0];
                end.id = "terminal-demo".into();
                end.revision = super::revision(ws.read(cx), &end.id);
                end.files.side = super::Remote;
                end.files.replace(
                    "/test".into(),
                    &[json!({"name":"demo","type":"file"})],
                    false,
                    w,
                    cx,
                );
                b.ends[1].files.replace("fixture".into(), &[], false, w, cx);
                for e in &mut b.ends {
                    e.files.loading = false;
                    e.request += 1;
                }
                assert!(b.ready(ws.read(cx)));
                let pane = &b.ends[0].files;
                let item = pane
                    .items
                    .iter()
                    .find(|e| e.name == "demo")
                    .unwrap()
                    .clone();
                use super::super::actions::{Change, paste_changes};
                assert!(paste_changes(pane, vec![item.clone()], true).is_empty());
                let changes = paste_changes(pane, vec![item.clone(), item], false);
                assert!(matches!(&changes[0],Change::Paste(e,false) if e.name=="demo copy"));
                assert!(matches!(&changes[1],Change::Paste(e,false) if e.name=="demo copy 2"));
                cx.notify();
            });
            w.render_frame(cx);
            w.click(("transfer-left", 0usize), cx);
            w.render_frame(cx);
            w.press("f2", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
            w.render_frame(cx);
            w.press("delete", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
            w.render_frame(cx);
            w.click("transfer-copy", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!board.read(cx).busy);
            w.click("transfer-copy", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            board.update(cx, |b, _| b.ends[0].request += 1);
            w.render_frame(cx);
        });
        // The dialog host waits for its deferred focus assignment before accepting OK.
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let board = ws.read(cx).sessions.transfer.clone().unwrap();
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!board.read(cx).busy);
            assert!(board.read(cx).error.is_some());
            board.update(cx, |b, _| b.hold_copy = true);
            w.click("transfer-copy", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let board = ws.read(cx).sessions.transfer.clone().unwrap();
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
            assert!(board.read(cx).busy);
            assert!(board.read(cx).error.is_none());
            assert_eq!(w.find("ok").disabled(), Some(true));
            assert_eq!(w.find("cancel").disabled(), Some(true));
            w.press("escape", cx);
            w.press("enter", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(board.read(cx).busy);
            w.close_dialog(cx);
            board.update(cx, |b, cx| {
                b.finish_copy(1, Some("failed".into()), false, cx)
            });
            w.render_frame(cx);
            assert_eq!(board.read(cx).error.as_deref(), Some("failed"));
            assert_eq!(
                board.read(cx).message.as_deref(),
                Some("Added to transfer queue: 1")
            );
            assert!(board.read(cx).ready(ws.read(cx)));
            w.click("transfer-copy", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let board = ws.read(cx).sessions.transfer.clone().unwrap();
            assert!(w.has_active_dialog(cx));
            w.render_frame(cx);
            w.click("ok", cx);
            assert!(board.read(cx).busy);
            assert!(board.read(cx).error.is_none() && board.read(cx).message.is_none());
            board.update(cx, |b, cx| b.finish_copy(1, None, false, cx));
            w.close_dialog(cx);
            w.render_frame(cx);
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["fileAccessMode"] = json!("root")
            });
            assert!(!board.read(cx).ready(ws.read(cx)));
            w.click("transfer-queue", cx);
            w.render_frame(cx);
            w.click("back-to-transfer", cx);
            w.render_frame(cx);
            assert!(w.try_find("transfer-copy").is_some());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
