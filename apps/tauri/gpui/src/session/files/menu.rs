use super::{Entry, Operation, Panel, Side, Side::*, Workspace, actions::Change, icon, tr};
use crate::ui::unit;
use fileterm_lib::{
    commands::{self, BookmarkAction},
    sessions::local_files::WINDOWS_DRIVES_PATH,
};
use gpui_kit::{
    ClipboardItem, Context, KeyDownEvent, ScrollStrategy, Window,
    component::{
        WindowExt,
        button::{Button, ButtonCustomVariant, ButtonVariant, ButtonVariants},
        input::{Input, InputState},
        menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    },
    prelude::*,
};
use serde_json::json;

#[derive(Clone, Copy)]
enum Action {
    Open,
    Up,
    Refresh,
    New(bool),
    Rename,
    Permissions,
    Delete,
    Copy(bool),
    Paste,
    Path,
    Transfer,
    Pick,
    Default,
    All,
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

impl Panel {
    pub(super) fn menu(
        &self,
        side: Side,
        entry: Option<Entry>,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let actor = cx.weak_entity();
        let zh = self.zh;
        let is_item = entry.as_ref().is_some_and(Entry::regular);
        let writable =
            self.available(side) && !(side == Local && self.local.path == WINDOWS_DRIVES_PATH);
        let paste = self.clipboard.is_some();
        let transfer = self.available(Remote)
            && self.local.path != WINDOWS_DRIVES_PATH
            && !self.local.path.is_empty();
        let default = !self.profile.is_empty();
        move |menu, _, _| {
            let item = |action: Action, label: &'static str| {
                let actor = actor.clone();
                let entry = entry.clone();
                PopupMenuItem::new(label).on_click(move |_, w, cx| {
                    let _ = actor.update(cx, |panel, cx| {
                        if let Some(entry) = &entry {
                            if !panel[side].selected.contains(&entry.path) {
                                panel[side].clear();
                                panel[side].selected.insert(entry.path.clone());
                            }
                            panel[side].cursor = Some(entry.path.clone());
                        }
                        panel.action(side, action, w, cx);
                    });
                })
            };
            let menu = if entry.is_some() {
                menu.item(item(Action::Open, tr(zh, "打开", "Open")))
            } else {
                menu
            };
            let menu = menu
                .item(item(Action::Up, tr(zh, "上级目录", "Parent directory")))
                .item(item(Action::Refresh, tr(zh, "刷新", "Refresh")));
            let menu = if is_item {
                let menu = menu.separator().item(
                    item(
                        Action::Transfer,
                        if side == Local {
                            tr(zh, "上传到远程目录", "Upload to remote directory")
                        } else {
                            tr(zh, "下载到本地目录", "Download to local directory")
                        },
                    )
                    .disabled(!transfer),
                );
                if side == Remote {
                    menu.item(item(Action::Pick, tr(zh, "下载到…", "Download to…")))
                } else {
                    menu
                }
            } else {
                menu
            };
            let menu = menu
                .separator()
                .item(
                    item(Action::New(true), tr(zh, "新建文件夹", "New folder")).disabled(!writable),
                )
                .item(item(Action::New(false), tr(zh, "新建文件", "New file")).disabled(!writable));
            let menu = if is_item {
                menu.separator()
                    .item(item(Action::Copy(false), tr(zh, "复制", "Copy")))
                    .item(item(Action::Copy(true), tr(zh, "剪切", "Cut")).disabled(!writable))
            } else {
                menu
            };
            let mut menu = menu
                .item(item(Action::Paste, tr(zh, "粘贴", "Paste")).disabled(!paste || !writable))
                .item(item(Action::Path, tr(zh, "复制路径", "Copy path")))
                .item(item(Action::All, tr(zh, "全选", "Select all")));
            if default {
                menu = menu.item(
                    item(
                        Action::Default,
                        tr(zh, "设为默认目录", "Set as default directory"),
                    )
                    .disabled(!writable),
                );
            }
            if is_item {
                menu = menu
                    .separator()
                    .item(
                        item(Action::Permissions, tr(zh, "文件权限...", "Permissions..."))
                            .disabled(!writable),
                    )
                    .item(item(Action::Rename, tr(zh, "重命名", "Rename")).disabled(!writable))
                    .item(
                        item(Action::Delete, tr(zh, "删除", "Delete"))
                            .danger()
                            .disabled(!writable),
                    );
            }
            menu
        }
    }

    pub(super) fn keys(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(w) {
            return;
        }
        let side = self.active;
        let mods = event.keystroke.modifiers;
        let ctrl = mods.control || mods.platform;
        let action = match event.keystroke.key.as_str() {
            "a" if ctrl => Action::All,
            "c" if ctrl && mods.shift => Action::Path,
            "c" if ctrl => Action::Copy(false),
            "x" if ctrl => Action::Copy(true),
            "v" if ctrl => Action::Paste,
            "up" if mods.alt => Action::Up,
            "backspace" => Action::Up,
            "f2" => Action::Rename,
            "f5" => Action::Refresh,
            "delete" => Action::Delete,
            "enter" => Action::Open,
            "n" if ctrl && mods.shift => Action::New(true),
            "escape" => {
                self[side].clear();
                self.feedback = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "up" | "down" | "home" | "end" => {
                let pane = &mut self[side];
                let pos = pane
                    .visible_entries()
                    .position(|e| Some(&e.path) == pane.cursor.as_ref());
                let max = pane.visible.len().saturating_sub(1);
                let index = match event.keystroke.key.as_str() {
                    "home" => 0,
                    "end" => max,
                    "up" => pos.unwrap_or(1).saturating_sub(1),
                    _ => pos.map_or(0, |i| (i + 1).min(max)),
                };
                pane.select(index, mods);
                pane.scroll.scroll_to_item(index, ScrollStrategy::Center);
                cx.stop_propagation();
                cx.notify();
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        w.prevent_default();
        self.action(side, action, w, cx);
    }

    fn action(&mut self, side: Side, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let pane = &self[side];
        let path = pane.path.clone();
        let picked = pane.picked();
        let paths = || picked.iter().map(|e| e.path.clone()).collect::<Vec<_>>();
        if !self.available(side) {
            return;
        }
        let writable = !(side == Local && (path == WINDOWS_DRIVES_PATH || path.is_empty()));
        match action {
            Action::Permissions if writable => {
                if let Some(item) = picked
                    .iter()
                    .find(|e| e.regular() && Some(&e.path) == pane.cursor.as_ref())
                {
                    self.permissions(side, item.clone(), w, cx);
                }
            }
            Action::All => {
                self[side].selected = pane
                    .visible_entries()
                    .filter(|e| e.regular())
                    .map(|e| e.path.clone())
                    .collect()
            }
            Action::Open => {
                if let Some(target) = pane.cursor.clone() {
                    self.open_item(side, &target, w, cx)
                }
            }
            Action::Up => self.open_path(side, side.parent(&path), w, cx),
            Action::Refresh => self.open_path(side, path, w, cx),
            Action::Path => {
                cx.write_to_clipboard(ClipboardItem::new_string(if picked.is_empty() {
                    path
                } else {
                    paths().join("\n")
                }))
            }
            Action::Copy(cut) if !picked.is_empty() => self.clipboard = Some((side, cut, picked)),
            Action::Default if writable => self.run(Operation::Default(side), w, cx),
            Action::New(folder) if writable => self.edit_name(side, None, folder, w, cx),
            Action::Rename if writable && picked.len() == 1 => {
                self.edit_name(side, picked.first().cloned(), false, w, cx)
            }
            Action::Delete if writable && !picked.is_empty() => {
                let description = format!(
                    "{}\n{}",
                    tr(
                        zh,
                        "以下项目将永久删除，无法撤销。",
                        "These items will be permanently deleted."
                    ),
                    paths().join("\n")
                );
                self.confirm(
                    tr(zh, "删除", "Delete"),
                    description,
                    Operation::Change(side, picked.into_iter().map(Change::Delete).collect()),
                    true,
                    w,
                    cx,
                )
            }
            Action::Paste if writable => {
                if let Some((source, cut, entries)) = self.clipboard.clone() {
                    if side != source {
                        self.confirm_transfer(
                            source,
                            entries.into_iter().map(|e| e.path).collect(),
                            path,
                            w,
                            cx,
                        );
                    } else {
                        let rows = super::actions::paste_changes(pane, entries, cut);
                        if rows.is_empty() {
                            return;
                        }
                        self.confirm(
                            if cut {
                                tr(zh, "移动", "Move")
                            } else {
                                tr(zh, "复制", "Copy")
                            },
                            path,
                            Operation::Change(side, rows),
                            false,
                            w,
                            cx,
                        );
                    }
                }
            }
            Action::Transfer => {
                let target = if side == Local {
                    &self.remote.path
                } else {
                    &self.local.path
                };
                self.confirm_transfer(side, paths(), target.clone(), w, cx);
            }
            Action::Pick => self.pick(side, w, cx),
            _ => {}
        }
        cx.notify()
    }

    pub(super) fn confirm(
        &self,
        title: &'static str,
        details: String,
        op: Operation,
        danger: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let actor = cx.weak_entity();
        let zh = self.zh;
        let remote = self.remote.path.clone();
        let local = self.local.path.clone();
        w.open_alert_dialog(cx, move |dlg, _, cx| {
            let actor = actor.clone();
            let op = op.clone();
            let remote = remote.clone();
            let local = local.clone();
            crate::ui::confirm::action(dlg, cx, title, Some(details.clone()))
                .ok_text(title)
                .when(danger, |d| d.ok_variant(ButtonVariant::Danger))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let _ = actor.update(cx, |panel, cx| {
                        if panel.remote.path == remote && panel.local.path == local {
                            panel.run(op.clone(), w, cx);
                        } else {
                            panel.feedback = Some(Err(tr(
                                zh,
                                "目录已改变，请重新选择",
                                "The directory changed. Select the files again.",
                            )
                            .into()));
                            cx.notify();
                        }
                    });
                    true
                })
        });
    }
    fn edit_name(
        &self,
        side: Side,
        row: Option<Entry>,
        folder: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let title = if row.is_some() {
            tr(zh, "重命名", "Rename")
        } else if folder {
            tr(zh, "新建文件夹", "New folder")
        } else {
            tr(zh, "新建文件", "New file")
        };
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(row.as_ref().map_or("", |e| e.name.as_str()).to_owned())
                .placeholder(title)
        });
        let actor = cx.weak_entity();
        let path = self[side].path.clone();
        w.open_alert_dialog(cx, move |dlg, _, _| {
            let input = input.clone();
            let actor = actor.clone();
            let row = row.clone();
            let path = path.clone();
            dlg.confirm()
                .title(title)
                .child(Input::new(&input).aria_label(title))
                .ok_text(tr(zh, "确定", "OK"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let name = input.read(cx).value().to_string();
                    if !valid_name(&name) {
                        return false;
                    }
                    actor
                        .update(cx, |panel, cx| {
                            if panel[side].path != path {
                                return true;
                            }
                            if row.as_ref().is_some_and(|e| e.name == name) {
                                return true;
                            }
                            if panel[side].items.iter().any(|e| e.name == name) {
                                panel.feedback = Some(Err(tr(
                                    zh,
                                    "同名项目已存在",
                                    "An item with that name exists",
                                )
                                .into()));
                                cx.notify();
                                return false;
                            }
                            let change = match &row {
                                Some(e) => Change::Rename(e.path.clone(), name),
                                None => Change::New(folder, name),
                            };
                            panel.run(Operation::Change(side, vec![change]), w, cx);
                            true
                        })
                        .unwrap_or(true)
                })
        });
    }

    fn scope(&self, side: Side) -> String {
        if side == Local {
            "local".into()
        } else {
            format!("remote:{}", self.profile)
        }
    }
    pub(super) fn load_bookmarks(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        if cfg!(test) || ws.store.locked {
            return;
        }
        let app = ws.store.app.clone();
        let remote = self.scope(Remote);
        let job = ws.store.runtime.spawn_blocking(move || {
            ["local".to_string(), remote].map(|scope| {
                commands::app_get_path_bookmarks(app.clone(), scope)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|e| json!(e))
                    .collect::<Vec<_>>()
            })
        });
        cx.spawn(async move |panel, cx| {
            if let Ok([local, remote]) = job.await {
                let _ = panel.update(cx, |panel, cx| {
                    panel.local.bookmarks = local;
                    panel.remote.bookmarks = remote;
                    cx.notify();
                });
            }
        })
        .detach();
    }
    pub(super) fn bookmark_button(
        &self,
        side: Side,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let actor = cx.weak_entity();
        let path = self[side].path.clone();
        let entries = self[side].bookmarks.clone();
        let scope = self.scope(side);
        let current = entries.iter().find(|e| e["path"] == path).cloned();
        let added = current.is_some();
        Button::new(format!("{}-bookmark",side.name()))
            .custom(ButtonCustomVariant::new(cx).foreground(p.faint).hover(p.hover))
            .w(unit(20.)).h(unit(20.)).p_0().rounded(unit(4.))
            .child(icon("app-star",13.,if added{p.warning}else{p.faint}))
            .accessibility_label(tr(zh,"路径收藏","Bookmarks"))
            .dropdown_menu(move|menu,_,_|{
                let actor2=actor.clone();let path=path.clone();let scope=scope.clone();let current=current.clone();
                let title=if added{tr(zh,"移除当前路径收藏","Remove bookmark")}else{tr(zh,"收藏当前路径","Bookmark this path")};
                let mut menu=menu.item(PopupMenuItem::new(title).disabled(path.is_empty()).on_click(move|_,_,cx|{
                    let _=actor2.update(cx,|panel,cx|{
                        let Some(owner)=panel.owner.upgrade()else{return};
                        if !panel.current(owner.read(cx)){return}
                        let app=owner.read(cx).store.app.clone();
                        let item=current.clone().unwrap_or_else(||json!({"id":"","name":path,"path":path,"type":"folder","scope":scope}));
                        let Ok(bookmark)=serde_json::from_value(item) else{return};
                        let action=if added{BookmarkAction::Remove}else{BookmarkAction::Add};
                        match commands::app_update_path_bookmark(app,scope.clone(),action,bookmark){
                            Ok(rows)=>panel[side].bookmarks=rows.into_iter().map(|e|json!(e)).collect(),
                            Err(e)=>panel.feedback=Some(Err(e.to_string()))
                        }cx.notify()
                    });
                }));
                for b in &entries{
                    let actor=actor.clone();let path=b["path"].as_str().unwrap_or_default().to_string();
                    menu=menu.item(PopupMenuItem::new(path.clone()).on_click(move|_,w,cx|{
                        let _=actor.update(cx,|panel,cx|panel.open_path(side,path.clone(),w,cx));
                    }));
                }menu
            })
    }
}
