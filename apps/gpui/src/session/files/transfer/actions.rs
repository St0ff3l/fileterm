use super::super::{
    Operation,
    actions::{Change, ResultData, paste_changes},
    menu::valid_name,
};
use super::*;
use gpui_kit::component::menu::PopupMenu;

#[derive(Clone)]
pub(super) struct Clipboard {
    source: String,
    revision: Value,
    items: Vec<Entry>,
    cut: bool,
}
impl Clipboard {
    pub(super) fn valid(&self, ws: &Workspace) -> bool {
        connected(ws, &self.source) && revision(ws, &self.source) == self.revision
    }
    pub(super) fn cuts(&self, end: &Endpoint, path: &str) -> bool {
        self.cut
            && self.source == end.id
            && self.revision == end.revision
            && self.items.iter().any(|e| e.path == path)
    }
}
#[derive(Clone, Copy)]
enum Action {
    Open,
    Enter,
    Move(bool),
    Clear,
    CopyAcross,
    Bookmark,
    Pick(bool),
    Copy(bool),
    Paste,
    Path,
    New(bool),
    Rename,
    Delete,
    Refresh,
    All,
    Permissions,
}

impl Board {
    pub(super) fn menu(
        &self,
        i: usize,
        item: Option<&Entry>,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let view = cx.weak_entity();
        let end = &self.ends[i];
        let request = end.request;
        let path = item.map(|e| e.path.clone());
        let regular = item.is_some_and(Entry::regular);
        let owner = self.owner.upgrade();
        let zh = owner.as_ref().is_some_and(|o| o.read(cx).zh);
        let ready = owner
            .as_ref()
            .is_some_and(|o| self.available(i, o.read(cx)));
        let across = owner.as_ref().is_some_and(|o| self.ready(o.read(cx)));
        let paste = self.clipboard.as_ref().is_some_and(|c| {
            (c.source == end.id || !c.cut) && owner.as_ref().is_some_and(|o| c.valid(o.read(cx)))
        });
        let can_refresh = !self.busy
            && !end.files.loading
            && owner
                .as_ref()
                .is_some_and(|o| connected(o.read(cx), &end.id));
        let remote = end.id != LOCAL;
        let fast = remote
            && owner.as_ref().is_some_and(|o| {
                o.read(cx).sessions.tabs.iter().any(|tab| {
                    tab["id"] == end.id
                        && matches!(tab["sessionType"].as_str(), Some("ssh" | "sftp"))
                })
            });
        let preview = remote && item.is_some_and(|e| !e.folder);
        move |menu, w, cx| {
            let menu = menu
                .min_w(crate::ui::unit(168.))
                .max_h(w.viewport_size().height - crate::ui::unit(16.));
            let Some(board) = view.upgrade() else {
                return menu;
            };
            let selection = std::rc::Rc::new(board.read(cx).ends[i].files.picked());
            let multi = selection.len() > 1;
            let single = ready && regular && !multi;
            let entry = |action, label: &'static str, enabled: bool| {
                let view = view.clone();
                let path = path.clone();
                let selection = selection.clone();
                crate::ui::menu_action(label, enabled && matches!(action, Action::Delete))
                    .disabled(!enabled)
                    .on_click(move |_, w, cx| {
                        let _ = view.update(cx, |b, cx| {
                            if b.ends[i].request != request
                                || b.ends[i].files.picked() != *selection
                            {
                                return;
                            }
                            let f = &mut b.ends[i].files;
                            if let Some(path) = &path {
                                if !f.selected.contains(path) {
                                    f.clear();
                                    f.selected.insert(path.clone());
                                }
                                f.cursor = Some(path.clone());
                            }
                            b.active = Some(i);
                            b.action(i, action, w, cx);
                            cx.notify();
                        });
                    })
            };
            let mut m = menu.item(entry(
                Action::Refresh,
                tr(zh, "刷新", "Refresh"),
                can_refresh,
            ));
            if regular {
                m = m.item(entry(
                    Action::CopyAcross,
                    if i == 0 {
                        tr(zh, "复制到右侧 →", "Copy to right →")
                    } else {
                        tr(zh, "← 复制到左侧", "← Copy to left")
                    },
                    across,
                ));
            }
            m = m.separator();
            if regular {
                m = m.item(entry(
                    Action::Bookmark,
                    tr(zh, "添加到收藏", "Add to bookmarks"),
                    ready,
                ));
            }
            m = m
                .item(entry(
                    Action::Open,
                    if preview {
                        tr(zh, "预览 / 编辑远程文件", "Preview / Edit Remote File")
                    } else {
                        tr(zh, "打开", "Open")
                    },
                    single,
                ))
                .item(entry(
                    Action::Copy(false),
                    tr(zh, "复制", "Copy"),
                    ready && regular,
                ))
                .item(entry(
                    Action::Copy(true),
                    tr(zh, "剪切", "Cut"),
                    ready && regular,
                ))
                .item(entry(
                    Action::Paste,
                    tr(zh, "粘贴", "Paste"),
                    ready && paste,
                ))
                .item(entry(Action::All, tr(zh, "全选", "Select all"), ready))
                .separator()
                .item(entry(Action::Path, tr(zh, "复制路径", "Copy Path"), single));
            if remote {
                m = m
                    .item(entry(
                        Action::Pick(false),
                        tr(zh, "下载...", "Download..."),
                        ready && regular,
                    ))
                    .item(entry(
                        Action::Pick(true),
                        tr(zh, "上传...", "Upload..."),
                        ready,
                    ));
            } else if regular {
                m = m.item(entry(
                    Action::CopyAcross,
                    tr(zh, "上传...", "Upload..."),
                    across,
                ));
            }
            m = m
                .separator()
                .item(entry(
                    Action::New(true),
                    tr(zh, "新建文件夹", "New Folder"),
                    ready && !multi,
                ))
                .item(entry(
                    Action::New(false),
                    tr(zh, "新建文件", "New File"),
                    ready && !multi,
                ));
            if regular {
                m = m
                    .separator()
                    .item(entry(Action::Rename, tr(zh, "重命名", "Rename"), single))
                    .item(entry(Action::Delete, tr(zh, "删除", "Delete"), ready));
                if fast {
                    // TransferPaneContextMenu routes both delete actions through requestDelete.
                    m = m.item(entry(
                        Action::Delete,
                        tr(zh, "快速删除 (rm命令)", "Quick Delete (rm)"),
                        ready,
                    ));
                }
                m = m.separator().item(entry(
                    Action::Permissions,
                    tr(zh, "文件权限...", "Permissions..."),
                    single,
                ));
            }
            m
        }
    }
    pub(super) fn keys(
        &mut self,
        i: usize,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if !self.ends[i].focus.is_focused(w)
            || event.prefer_character_input
            || key.modifiers.alt
            || w.has_active_dialog(cx)
        {
            return;
        }
        let action = match (
            key.modifiers.control || key.modifiers.platform,
            key.key.as_str(),
        ) {
            (true, "a") => Action::All,
            (true, "c") => Action::Copy(false),
            (true, "x") => Action::Copy(true),
            (true, "v") => Action::Paste,
            (false, "enter") => Action::Enter,
            (false, "up") => Action::Move(false),
            (false, "down") => Action::Move(true),
            (false, "escape") => Action::Clear,
            (false, "delete") => Action::Delete,
            (false, "f2") => Action::Rename,
            (false, "f5") => Action::Refresh,
            _ => return,
        };
        w.prevent_default();
        cx.stop_propagation();
        self.action(i, action, w, cx);
        cx.notify();
    }
    fn action(&mut self, i: usize, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let zh = ws.zh;
        let end = &self.ends[i];
        let files = &end.files;
        if matches!(action, Action::Refresh) {
            self.refresh(i, w, cx);
            return;
        }
        if !self.browsable(i, ws) {
            return;
        }
        let first = || {
            files
                .visible_entries()
                .position(|e| files.selected.contains(&e.path))
        };
        match action {
            Action::Clear => {
                self.ends[i].files.clear();
                return;
            }
            Action::Move(down) => {
                if !files.visible.is_empty() {
                    let index = first().map_or(0, |at| {
                        if down {
                            (at + 1).min(files.visible.len() - 1)
                        } else {
                            at.saturating_sub(1)
                        }
                    });
                    let f = &mut self.ends[i].files;
                    f.select(index, Default::default());
                    f.scroll.scroll_to_item_strict(index, ScrollStrategy::Top);
                }
                return;
            }
            Action::Enter => {
                if let Some(row) = first()
                    .and_then(|at| files.visible_entries().nth(at))
                    .filter(|row| row.folder)
                {
                    self.load(i, row.path.clone(), w, cx);
                }
                return;
            }
            Action::Open if files.path == local::WINDOWS_DRIVES_PATH => {
                let path = files
                    .visible_entries()
                    .find(|e| e.folder && Some(&e.path) == files.cursor.as_ref())
                    .map(|e| e.path.clone());
                if let Some(path) = path {
                    self.load(i, path, w, cx);
                }
                return;
            }
            _ => {}
        }
        if !self.available(i, ws) {
            return;
        }
        let picked = files.picked();
        let current = files
            .visible_entries()
            .find(|e| files.selected.contains(&e.path) && Some(&e.path) == files.cursor.as_ref())
            .cloned();
        let side = files.side;
        match action {
            Action::Open => {
                if let Some(e) = current {
                    self.open(i, e, w, cx)
                }
            }
            Action::Path => cx.write_to_clipboard(ClipboardItem::new_string(
                current.map_or_else(|| files.path.clone(), |e| e.path),
            )),
            Action::All => {
                self.ends[i].files.selected = files
                    .visible_entries()
                    .filter(|e| e.regular())
                    .map(|e| e.path.clone())
                    .collect()
            }
            Action::Pick(upload) => self.pick(i, upload, w, cx),
            Action::Bookmark => {
                if let Some(e) = current.filter(Entry::regular) {
                    let scope = if side == Local {
                        LOCAL.into()
                    } else {
                        let Some(profile) = ws.sessions.snapshot["sessions"][&end.id]["profileId"]
                            .as_str()
                            .filter(|p| !p.is_empty())
                        else {
                            return;
                        };
                        format!("remote:{profile}")
                    };
                    let payload = json!({"id":"","name":e.name,"path":e.path,"type":e.target_type(),"scope":scope});
                    self.error = serde_json::from_value(payload)
                        .map_err(|e| e.to_string())
                        .and_then(|item| {
                            api::app_update_path_bookmark(
                                ws.store.app.clone(),
                                scope,
                                api::BookmarkAction::Add,
                                item,
                            )
                            .map_err(|e| e.to_string())
                        })
                        .err();
                    if self.error.is_none() {
                        self.message = Some(tr(zh, "已收藏", "Bookmarked").into())
                    }
                }
            }
            Action::CopyAcross => self.confirm(i, w, cx),
            Action::Copy(cut) if !picked.is_empty() => {
                self.clipboard = Some(Clipboard {
                    source: end.id.clone(),
                    revision: end.revision.clone(),
                    items: picked,
                    cut,
                })
            }
            Action::Paste => {
                if let Some(c) = self.clipboard.clone() {
                    if !c.valid(ws) {
                        return;
                    }
                    if c.source == end.id {
                        let ops = paste_changes(files, c.items, c.cut);
                        if !ops.is_empty() {
                            self.run(i, Operation::Change(side, ops), w, cx);
                        }
                    } else if !c.cut {
                        self.confirm_request(
                            super::copy::CopyRequest {
                                source: c.source,
                                dest: end.id.clone(),
                                items: c.items,
                                target: files.path.clone(),
                                panes: vec![i],
                            },
                            w,
                            cx,
                        );
                    }
                }
            }
            Action::New(folder) => self.name(i, None, folder, zh, w, cx),
            Action::Rename if picked.len() == 1 => {
                if let Some(e) = current.filter(Entry::regular) {
                    self.name(i, Some(e), false, zh, w, cx)
                }
            }
            Action::Permissions if picked.len() == 1 => {
                if let Some(e) = current.filter(Entry::regular) {
                    self.permissions(i, e, w, cx)
                }
            }
            Action::Delete if !picked.is_empty() => {
                let view = cx.weak_entity();
                let request = end.request;
                let title = tr(zh, "删除", "Delete");
                let description = format!(
                    "{}\n{}",
                    tr(
                        zh,
                        "以下项目将永久删除，无法撤销。",
                        "These items will be permanently deleted."
                    ),
                    picked
                        .iter()
                        .map(|e| e.path.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                w.open_alert_dialog(cx, move |dialog, _, cx| {
                    let view = view.clone();
                    let picked = picked.clone();
                    crate::ui::confirm::action(
                        dialog,
                        cx,
                        title,
                        Some(crate::scroll::bounded(
                            "delete-list",
                            260.,
                            div().child(description.clone()),
                            *cx.global::<crate::Palette>(),
                        )),
                    )
                    .ok_variant(ButtonVariant::Danger)
                    .ok_text(title)
                    .cancel_text(tr(zh, "取消", "Cancel"))
                    .on_ok(move |_, w, cx| {
                        let _ = view.update(cx, |b, cx| {
                            if request == b.ends[i].request && b.ends[i].files.picked() == picked {
                                b.run(
                                    i,
                                    Operation::Change(
                                        side,
                                        picked.iter().cloned().map(Change::Delete).collect(),
                                    ),
                                    w,
                                    cx,
                                );
                            }
                        });
                        true
                    })
                });
            }
            _ => {}
        }
    }
    pub(super) fn open(&mut self, i: usize, e: Entry, w: &mut Window, cx: &mut Context<Self>) {
        if e.folder {
            self.load(i, e.path, w, cx)
        } else {
            self.run(i, Operation::Read(self.ends[i].files.side, e), w, cx);
        }
    }
    fn name(
        &self,
        i: usize,
        entry: Option<Entry>,
        folder: bool,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = if entry.is_some() {
            tr(zh, "重命名", "Rename")
        } else if folder {
            tr(zh, "新建文件夹", "New Folder")
        } else {
            tr(zh, "新建文件", "New File")
        };
        let view = cx.weak_entity();
        let request = self.ends[i].request;
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(entry.as_ref().map(|e| e.name.clone()).unwrap_or_default())
        });
        w.open_alert_dialog(cx, move |d, w, cx| {
            let view = view.clone();
            let entry = entry.clone();
            let input = input.clone();
            crate::ui::confirm::form(d, w, cx, title, None, 440., false)
                .child(
                    crate::ui::form_input(&input, *cx.global::<crate::Palette>(), w, cx)
                        .aria_label(title),
                )
                .ok_text(tr(zh, "确定", "OK"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let name = input.read(cx).value().to_string();
                    if !valid_name(&name) {
                        return false;
                    }
                    view.update(cx, |b, cx| {
                        let end = &b.ends[i];
                        if request != end.request || entry.as_ref().is_some_and(|e| e.name == name)
                        {
                            return true;
                        }
                        if end.files.items.iter().any(|e| e.name == name) {
                            b.error = Some(
                                tr(zh, "同名项目已存在", "An item with that name exists").into(),
                            );
                            cx.notify();
                            return false;
                        }
                        let change = match &entry {
                            Some(e) => Change::Rename(e.path.clone(), name),
                            None => Change::New(folder, name),
                        };
                        b.run(i, Operation::Change(end.files.side, vec![change]), w, cx)
                    })
                    .unwrap_or(true)
                })
        });
    }
    pub(in crate::session::files) fn run(
        &mut self,
        i: usize,
        op: Operation,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return false;
        };
        let ws = owner.read(cx);
        if !self.available(i, ws) {
            return false;
        }
        if let Some(reason) = op.editor_block(ws.zh) {
            self.error = Some(reason);
            self.message = None;
            cx.notify();
            return false;
        }
        let end = &self.ends[i];
        let id = end.id.clone();
        let request = end.request;
        let path = end.files.path.clone();
        let moving = matches!(&op,Operation::Change(_,ops) if matches!(ops.first(),Some(Change::Paste(_,true))));
        if cfg!(test) {
            return false;
        }
        let job = ws.store.runtime.spawn(op.execute(
            ws.store.app.clone(),
            id.clone(),
            String::new(),
            path.clone(),
            path,
        ));
        self.busy = true;
        self.error = None;
        self.message = None;
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |b, w, cx| {
                b.busy = false;
                if b.ends[i].request != request || !b.available(i, owner.read(cx)) {
                    cx.notify();
                    return;
                }
                match result {
                    Err(e) => b.error = Some(e),
                    Ok(ResultData::Preview(side, item, text)) => {
                        if b.available(i, owner.read(cx)) {
                            owner.update(cx, |ws, cx| {
                                ws.open_file_editor(
                                    (side == Remote).then_some(id),
                                    item.path,
                                    text,
                                    w,
                                    cx,
                                )
                            });
                        }
                    }
                    Ok(result) => {
                        if moving {
                            b.clipboard = None;
                        }
                        match result {
                            ResultData::Snapshot(snapshot) => {
                                owner.update(cx, |ws, cx| ws.sessions.apply(snapshot, cx))
                            }
                            ResultData::Listing(path, items) => {
                                let zh = owner.read(cx).zh;
                                b.ends[i].files.replace(path, &items, zh, w, cx);
                            }
                            _ => unreachable!(),
                        }
                        for j in 0..2 {
                            if b.ends[j].id == id && (j != i || id != LOCAL) {
                                b.load(j, b.ends[j].files.path.clone(), w, cx)
                            }
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        true
    }
}
