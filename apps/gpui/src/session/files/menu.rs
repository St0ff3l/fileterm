use super::{Entry, Operation, Panel, Side, Side::*, actions::Change, tr};
use fileterm_lib::{commands::BookmarkAction, sessions::local_files::WINDOWS_DRIVES_PATH};
use gpui_kit::{
    ClipboardItem, Context, KeyDownEvent, ScrollStrategy, Window,
    component::{
        WindowExt,
        button::ButtonVariant,
        input::InputState,
        menu::{PopupMenu, PopupMenuItem},
    },
    prelude::*,
};
use serde_json::json;

#[derive(Clone, Copy)]
enum Action {
    Open,
    Bookmark,
    QuickDelete,
    Upload(Option<bool>),
    Up,
    Refresh,
    New(bool),
    Rename,
    Permissions,
    Delete,
    Copy(bool),
    Paste,
    Path,
    Download(Option<bool>),
    Downloads(Option<bool>),
    Version,
    Pick(Option<bool>),
    All,
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

// PopupMenuItem::Submenu accepts only a single string. Align the format column
// with the menu's text_sm metrics instead of counting Chinese or Latin characters.
fn download_labels(zh: bool, w: &Window) -> (gpui_kit::Pixels, [String; 3]) {
    let style = w.text_style();
    let width = |s: &str| {
        w.text_system()
            .shape_line(
                s.to_owned().into(),
                w.rem_size() * 0.875,
                &[style.to_run(s.len())],
                None,
            )
            .width()
    };
    let archive = tr(zh, "打包下载", "Archive Download");
    let compressed = tr(zh, "压缩下载", "Compressed Download");
    let right = width(archive).max(width(compressed)) + crate::ui::unit(18.) + width("TAR + GZIP");
    let space = width(" ").max(gpui_kit::px(1.));
    let label = |name: &str, suffix: &str| {
        let count = ((right - width(name) - width(suffix)) / space).round() as usize;
        format!("{name}{}{suffix}", " ".repeat(count.max(1)))
    };
    (
        right + w.rem_size() * 3.5,
        [
            tr(zh, "普通下载", "Standard Download").into(),
            label(archive, "TAR"),
            label(compressed, "TAR + GZIP"),
        ],
    )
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
        let scope = self.file_scope();
        let fast = side == Remote && self.can_quick_delete && self.available(Remote);
        let can_upload = self.available(Remote);
        let allowed = self.available(side);
        let paste = self
            .clipboard
            .as_ref()
            .is_some_and(|(from, _, _)| *from == Local || self.available(Remote));
        let transfer = self.available(Remote)
            && !self.tree_mode
            && self.available(Local)
            && self.local.path != WINDOWS_DRIVES_PATH
            && !self.local.path.is_empty();
        let default = !self.profile.is_empty();
        let network_share = self.local_network_share();
        let archives = self.can_archive() && (side == Remote || (is_item && !network_share));
        move |menu, w, cx| {
            let menu = menu
                .min_w(crate::ui::unit(168.))
                .max_h(w.viewport_size().height - crate::ui::unit(16.));
            // Snapshot once when the menu opens, after right-click selection.
            // A late menu event must never act on a different batch.
            let Some(panel) = actor.upgrade() else {
                return menu;
            };
            let selection = std::rc::Rc::new(panel.read(cx)[side].picked());
            let multi = selection.len() > 1;
            let selected_entry = entry.clone();
            let actor = actor.clone();
            let item = move |action: Action, label: &'static str| {
                let actor = actor.clone();
                let entry = selected_entry.clone();
                let selection = selection.clone();
                if let Action::Upload(Some(gzip)) = action {
                    crate::ui::menu_item(label, if gzip { "TAR + GZIP" } else { "TAR" }.into())
                } else {
                    crate::ui::menu_action(
                        label,
                        writable && matches!(action, Action::Delete | Action::QuickDelete),
                    )
                }
                .disabled(!allowed)
                .on_click(move |_, w, cx| {
                    let _ = actor.update(cx, |panel, cx| {
                        if panel.file_scope() != scope
                            || !panel.available(side)
                            || panel[side].picked() != *selection
                        {
                            return;
                        }
                        if let Some(entry) = &entry {
                            if !panel[side].items.contains(entry) {
                                return;
                            }
                            if !panel[side].selected.contains(&entry.path) {
                                panel[side].clear();
                                panel[side].selected.insert(entry.path.clone());
                            }
                            panel[side].cursor = Some(entry.path.clone());
                        }
                        panel.active = side;
                        panel.action(side, action, w, cx);
                    });
                })
            };
            let mut menu = menu
                .item(item(Action::Refresh, tr(zh, "刷新", "Refresh")))
                .separator()
                .item(
                    item(Action::Bookmark, tr(zh, "添加到收藏", "Add to bookmarks"))
                        .disabled(!is_item || !allowed || (side == Remote && !default)),
                )
                .item(
                    item(
                        Action::Open,
                        if side == Remote && entry.as_ref().is_some_and(|e| !e.folder) {
                            tr(zh, "预览 / 编辑远程文件", "Preview / Edit Remote File")
                        } else {
                            tr(zh, "打开", "Open")
                        },
                    )
                    // Open follows the right-click target, even inside a selection.
                    .disabled(!allowed || entry.is_none()),
                )
                .item(
                    item(Action::Copy(false), tr(zh, "复制", "Copy"))
                        .disabled(!allowed || !is_item),
                )
                .item(
                    item(Action::Copy(true), tr(zh, "剪切", "Cut")).disabled(!writable || !is_item),
                )
                .item(item(Action::Paste, tr(zh, "粘贴", "Paste")).disabled(!paste || !writable))
                .separator()
                .item(
                    item(Action::Path, tr(zh, "复制路径", "Copy Path"))
                        .disabled(!allowed || multi || entry.is_none()),
                );
            let download = tr(zh, "下载", "Download");
            let upload = tr(zh, "上传", "Upload");
            if side == Remote {
                let locations = |menu: PopupMenu, gzip: Option<bool>| {
                    menu.min_w(crate::ui::unit(144.))
                        .item(item(
                            Action::Pick(gzip),
                            tr(zh, "选择位置…", "Choose Destination…"),
                        ))
                        .item(
                            item(
                                Action::Download(gzip),
                                tr(zh, "当前本地目录", "Current Local Folder"),
                            )
                            .disabled(!transfer),
                        )
                        .item(item(
                            Action::Downloads(gzip),
                            tr(zh, "系统下载目录", "Downloads Folder"),
                        ))
                };
                let choices = PopupMenu::build(w, cx, |sub, w, cx| {
                    if !archives {
                        return locations(sub, None);
                    }
                    let (width, labels) = download_labels(zh, w);
                    let mut sub = sub.min_w(width);
                    for (format, title) in [None, Some(false), Some(true)].into_iter().zip(labels) {
                        let options = PopupMenu::build(w, cx, |menu, _, _| locations(menu, format));
                        sub = sub.item(PopupMenuItem::submenu(title, options));
                        if format.is_none() {
                            sub = sub.separator();
                        }
                    }
                    sub
                });
                menu = menu
                    .item(PopupMenuItem::submenu(download, choices).disabled(!allowed || !is_item));
            } else {
                menu = menu.item(
                    item(
                        Action::Version,
                        tr(zh, "版本控制 · Git / SVN", "Version control · Git / SVN"),
                    )
                    .disabled(multi || !writable || network_share),
                );
            }
            if archives {
                let choices = PopupMenu::build(w, cx, |sub, _, _| {
                    let archive = tr(zh, "打包上传", "Upload as Archive");
                    let title = if side == Remote {
                        tr(zh, "选择文件上传…", "Choose Files to Upload…")
                    } else {
                        upload
                    };
                    sub.min_w(crate::ui::unit(if zh { 160. } else { 218. }))
                        .item(item(Action::Upload(None), title))
                        .separator()
                        .item(item(Action::Upload(Some(false)), archive))
                        .item(item(Action::Upload(Some(true)), archive))
                });
                menu = menu.item(PopupMenuItem::submenu(upload, choices).disabled(!allowed));
            } else {
                menu = menu.item(
                    item(Action::Upload(None), tr(zh, "上传...", "Upload...")).disabled(
                        !can_upload || multi || (side == Local && (!transfer || !is_item)),
                    ),
                );
            }
            menu = menu
                .separator()
                .item(
                    item(Action::New(true), tr(zh, "新建文件夹", "New Folder"))
                        .disabled(!writable || multi),
                )
                .item(
                    item(Action::New(false), tr(zh, "新建文件", "New File"))
                        .disabled(!writable || multi),
                )
                .separator()
                .item(
                    item(Action::Rename, tr(zh, "重命名", "Rename"))
                        .disabled(!writable || multi || !is_item),
                )
                .item(
                    item(Action::Delete, tr(zh, "删除", "Delete")).disabled(!writable || !is_item),
                );
            if fast {
                menu = menu.item(
                    item(
                        Action::QuickDelete,
                        tr(zh, "快速删除 (rm命令)", "Quick Delete (rm)"),
                    )
                    .disabled(!writable || !is_item),
                );
            }
            menu.separator().item(
                item(Action::Permissions, tr(zh, "文件权限...", "Permissions..."))
                    .disabled(!writable || multi || !is_item),
            )
        }
    }

    pub(super) fn keys(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(w) || w.has_active_dialog(cx) || self.view != super::View::Files {
            return;
        }
        let side = self.active;
        let mods = event.keystroke.modifiers;
        let ctrl = mods.control || mods.platform;
        if event.prefer_character_input || (mods.alt && (ctrl || event.keystroke.key != "up")) {
            return;
        }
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
                self.clipboard = None;
                self.feedback = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "up" | "down" | "home" | "end" => {
                if !self.available(side) || self[side].visible.is_empty() {
                    return;
                }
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
            Action::Upload(format) if self.available(Remote) => {
                if side == Remote {
                    self.pick_transfer(Local, format, w, cx);
                } else if !picked.is_empty() && (format.is_none() || !self.local_network_share()) {
                    self.transfer_with_format(
                        Local,
                        paths(),
                        self.remote.path.clone(),
                        format,
                        w,
                        cx,
                    );
                }
            }
            Action::Bookmark => {
                if let Some(e) = picked
                    .iter()
                    .find(|e| Some(&e.path) == pane.cursor.as_ref())
                {
                    let item = json!({"id":"","name":e.name,"path":e.path,"type":e.target_type(),"scope":self.scope(side)});
                    self.update_bookmark(side, item, BookmarkAction::Add, cx);
                }
            }
            Action::QuickDelete
                if side == Remote && self.can_quick_delete && writable && !picked.is_empty() =>
            {
                self.run(
                    Operation::Change(side, picked.into_iter().map(Change::Delete).collect()),
                    w,
                    cx,
                );
            }
            Action::Permissions if writable && picked.len() == 1 => {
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
            Action::Copy(cut) if writable && !picked.is_empty() => {
                let count = picked.len();
                self.feedback = Some(Ok(match (zh, cut) {
                    (true, true) => format!("已剪切 {count} 个文件，按 Esc 取消"),
                    (true, false) => {
                        format!("已复制 {count} 个文件，可在其他目录粘贴，按 Esc 取消")
                    }
                    (false, true) => format!("{count} file(s) cut. Press Esc to cancel"),
                    (false, false) => format!(
                        "{count} file(s) copied. Paste them in another directory or press Esc to cancel"
                    ),
                }));
                self.clipboard = Some((side, cut, picked))
            }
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
                    if side != source && cut {
                        self.feedback=Some(Err(tr(zh,"暂不支持本地与远端之间剪切，请使用复制，确认传输完成后再删除源文件","Cut between local and remote panes is unavailable. Copy instead, then delete the source after the transfer finishes.").into()));
                    } else if side != source {
                        self.confirm_clipboard(source, entries, w, cx);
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
            Action::Download(format) if side == Remote && !self.tree_mode && !picked.is_empty() => {
                self.transfer_with_format(Remote, paths(), self.local.path.clone(), format, w, cx);
            }
            Action::Version if side == Local && writable && !self.local_network_share() => {
                let dir = picked
                    .first()
                    .filter(|e| e.folder)
                    .map(|e| e.path.clone())
                    .unwrap_or(path);
                let _ = self
                    .owner
                    .update(cx, |ws, cx| ws.open_version(None, dir, w, cx));
            }
            Action::Downloads(archive) if side == Remote && !picked.is_empty() => {
                if let Some(dir) =
                    dirs::download_dir().and_then(|p| p.into_os_string().into_string().ok())
                {
                    self.transfer_with_format(Remote, paths(), dir, archive, w, cx);
                } else {
                    self.feedback = Some(Err(tr(
                        zh,
                        "系统下载路径不可用",
                        "System Downloads folder unavailable",
                    )
                    .into()));
                }
            }
            Action::Pick(format) if side == Remote => self.pick_transfer(Remote, format, w, cx),
            _ => {}
        }
        cx.notify()
    }

    fn local_network_share(&self) -> bool {
        self.local.path.starts_with(r"\\") || self.local.path.starts_with("smb://")
    }

    fn can_archive(&self) -> bool {
        self.ssh && !self.root && self.available(Remote) && self.shell_integration
    }
    pub(super) fn transfer_operation(
        &self,
        from: Side,
        paths: Vec<String>,
        target: String,
        archive: Option<bool>,
    ) -> Option<Operation> {
        if !self.available(Remote)
            || paths.is_empty()
            || target.is_empty()
            || target == WINDOWS_DRIVES_PATH
        {
            return None;
        }
        if let Some(gzip) = archive {
            // The archive queue rejects existing targets, including concurrent creates.
            return self
                .can_archive()
                .then_some(Operation::Archive(from, paths, target, gzip));
        }
        super::batch::Batch::from_paths(from, paths, &self.remote, target, false)
            .map(Operation::Transfer)
    }

    pub(super) fn transfer_with_format(
        &mut self,
        from: Side,
        paths: Vec<String>,
        target: String,
        archive: Option<bool>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if from == Local && archive.is_none() {
            return self.confirm_transfer(from, paths, target, w, cx);
        }
        if let Some(action) = self.transfer_operation(from, paths, target, archive) {
            self.run(action, w, cx);
        }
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
        let scope = self.file_scope();
        let selected = if let Operation::Change(side, ops) = &op
            && matches!(ops.first(), Some(Change::Delete(_)))
        {
            Some((*side, self[*side].picked()))
        } else {
            None
        };
        w.open_alert_dialog(cx, move |dlg, _, cx| {
            let actor = actor.clone();
            let op = op.clone();
            let selected = selected.clone();
            crate::ui::confirm::action(
                dlg,
                cx,
                title,
                Some(crate::scroll::bounded(
                    "file-operation-list",
                    260.,
                    gpui_kit::div().child(details.clone()),
                    *cx.global::<crate::Palette>(),
                )),
            )
            .ok_text(title)
            .when(danger, |d| d.ok_variant(ButtonVariant::Danger))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .on_ok(move |_, w, cx| {
                let _ = actor.update(cx, |panel, cx| {
                    if panel.file_scope() == scope
                        && selected
                            .as_ref()
                            .is_none_or(|(side, entries)| panel[*side].picked() == *entries)
                    {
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
    pub(super) fn edit_name(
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
            tr(zh, "新建文件夹", "New Folder")
        } else {
            tr(zh, "新建文件", "New File")
        };
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(row.as_ref().map_or("", |e| e.name.as_str()).to_owned())
                .placeholder(title)
        });
        let actor = cx.weak_entity();
        let scope = self.file_scope();
        let focus = input.clone();
        w.open_alert_dialog(cx, move |dlg, w, cx| {
            let input = input.clone();
            let actor = actor.clone();
            let row = row.clone();
            let label = if folder {
                tr(zh, "文件夹名", "Folder name")
            } else {
                tr(zh, "文件名", "File name")
            };
            crate::ui::confirm::form(dlg, w, cx, title, None, 440., false)
                .child(
                    gpui_kit::div()
                        .flex()
                        .flex_col()
                        .py(crate::ui::unit(2.))
                        .gap(crate::ui::unit(8.))
                        .text_size(crate::ui::text(13.))
                        .child(label)
                        .child(
                            crate::ui::form_input(&input, *cx.global::<crate::Palette>(), w, cx)
                                .aria_label(label),
                        ),
                )
                .ok_text(if row.is_some() {
                    title
                } else {
                    tr(zh, "新建", "Create")
                })
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let name = input.read(cx).value().to_string();
                    if !valid_name(&name) {
                        return false;
                    }
                    actor
                        .update(cx, |panel, cx| {
                            if panel.file_scope() != scope
                                || row.as_ref().is_some_and(|r| !panel[side].items.contains(r))
                            {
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
        focus.update(cx, |state, cx| state.focus(w, cx));
    }
}
