use gpui_kit::{
    BoxShadow, ClipboardItem, Context, Div, FontWeight, Role, TestSupportExt, Window,
    component::{
        WindowExt,
        button::ButtonVariant,
        menu::{PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgba,
};

use super::tree::Node;
use crate::{Page, Workspace, icon, tr};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawerAction {
    ImportFiles,
    ImportFolder,
    Export,
    CreateFolder,
    Create,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowAction {
    Open,
    Edit,
    Copy,
    CopyText,
    Rename,
    Delete,
}

impl RowAction {
    pub(super) fn buttons(folder: bool, commands: bool) -> &'static [Self] {
        if folder {
            &[Self::Rename, Self::Delete]
        } else if commands {
            &[Self::CopyText, Self::Edit, Self::Delete]
        } else {
            &[Self::Open, Self::Edit, Self::Delete]
        }
    }

    pub(super) fn label(self, zh: bool) -> &'static str {
        match self {
            Self::Open => tr(zh, "连接", "Connect"),
            Self::Edit => tr(zh, "编辑", "Edit"),
            Self::Copy => tr(zh, "复制并编辑", "Copy and edit"),
            Self::CopyText => tr(zh, "复制命令", "Copy command"),
            Self::Rename => tr(zh, "重命名", "Rename"),
            Self::Delete => tr(zh, "删除", "Delete"),
        }
    }

    pub(super) fn icon(self, kind: &str) -> &'static str {
        match self {
            Self::Open if kind == "rdp" => "manager-app-rdp",
            Self::Open if kind == "vnc" => "manager-app-vnc",
            Self::Open => "manager-app-terminal",
            Self::CopyText => "manager-app-copy",
            Self::Delete => "manager-app-trash",
            _ => "manager-app-edit",
        }
    }
}

impl Workspace {
    pub(super) fn node_menu(
        &self,
        node: Node,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let view = cx.weak_entity();
        let id = node.id.to_owned();
        let zh = self.zh;
        let folder = node.folder();
        let commands = self.page == Page::Commands;
        move |menu, _, _| {
            let item = |action: RowAction| {
                let view = view.clone();
                let id = id.clone();
                PopupMenuItem::new(action.label(zh)).on_click(move |_, window, cx| {
                    let _ = view.update(cx, |ws, cx| ws.row_action(action, &id, window, cx));
                })
            };
            let menu = if folder {
                menu.item(item(RowAction::Rename)).separator()
            } else if commands {
                menu.item(item(RowAction::Edit))
                    .item(item(RowAction::CopyText))
                    .separator()
            } else {
                menu.item(item(RowAction::Open))
                    .separator()
                    .item(item(RowAction::Edit))
                    .item(item(RowAction::Copy))
            };
            menu.item(item(RowAction::Delete).danger())
        }
    }

    pub(super) fn row_action(
        &mut self,
        action: RowAction,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let commands = self.page == Page::Commands;
        if self.store.locked {
            return;
        }
        match action {
            RowAction::CopyText => {
                if let Some(text) = self
                    .commands
                    .templates
                    .iter()
                    .find(|row| row["id"] == id)
                    .and_then(|row| row["command"].as_str())
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
                }
            }
            RowAction::Edit if commands => self.edit_command(Some(id), window, cx),
            RowAction::Open => self.open_profile(id.to_owned(), window, cx),
            RowAction::Edit | RowAction::Copy => {
                self.edit_profile(Some(id.to_owned()), action == RowAction::Copy, window, cx)
            }
            RowAction::Rename => self.edit_folder(id, window, cx),
            RowAction::Delete => {
                let (items, folders) = self.library(self.page);
                let Some(node) = folders.iter().chain(items).find(|n| n["id"] == id) else {
                    return;
                };
                let folder = node["type"] == "folder" || node["type"] == "command-folder";
                let zh = self.zh;
                let name = node["name"].as_str().unwrap_or_default();
                let description = match (zh, folder) {
                    (true, true) if commands => {
                        format!("确定删除文件夹“{name}”吗？其中的命令和子文件夹将移至上一级。")
                    }
                    (false, true) if commands => {
                        format!("Delete “{name}”? Commands and subfolders will move up one level.")
                    }
                    (true, false) if commands => format!("确定删除命令“{name}”吗？"),
                    (false, false) if commands => format!("Delete command “{name}”?"),
                    (true, true) => {
                        format!("确定删除文件夹“{name}”吗？其中的连接和子文件夹将移至上一级。")
                    }
                    (false, true) => format!(
                        "Delete “{name}”? Connections and subfolders will move up one level."
                    ),
                    (true, false) => format!("确定删除连接“{name}”吗？"),
                    (false, false) => format!("Delete connection “{name}”?"),
                };
                let id = id.to_owned();
                let view = cx.weak_entity();
                window.open_alert_dialog(cx, move |dialog, _, _| {
                    let view = view.clone();
                    let id = id.clone();
                    dialog
                        .confirm()
                        .title(action.label(zh))
                        .description(description.clone())
                        .ok_text(action.label(zh))
                        .ok_variant(ButtonVariant::Danger)
                        .cancel_text(tr(zh, "取消", "Cancel"))
                        .on_ok(move |_, _, cx| {
                            let _ = view.update(cx, |ws, cx| {
                                let result = if commands {
                                    ws.commands.delete(&ws.store, &id, folder)
                                } else if folder {
                                    ws.store.delete_folder(&id)
                                } else {
                                    ws.store.delete_profile(&id)
                                };
                                if let Err(error) = result {
                                    ws.show_error(error, cx);
                                } else {
                                    ws.manager_mut(ws.page).expanded.remove(&id);
                                }
                                cx.notify();
                            });
                            true
                        })
                });
            }
        }
    }

    fn edit_folder(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let node = self.library(self.page).1.iter().find(|n| n["id"] == id);
        let name = node
            .and_then(|n| n["name"].as_str())
            .unwrap_or_default()
            .to_owned();
        let parent = node
            .and_then(|n| n["parentId"].as_str())
            .unwrap_or_default()
            .to_owned();
        let manager = self.manager_mut(self.page);
        manager.enter_folder(parent);
        manager
            .search
            .update(cx, |input, cx| input.set_value("", window, cx));
        manager.editing = Some(id.to_owned());
        manager.folder_input.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        cx.notify();
    }

    pub(super) fn manager_drawer(
        &self,
        table_width: f32,
        viewport_width: f32,
        cx: &Context<Self>,
    ) -> Div {
        use DrawerAction::*;
        let zh = self.zh;
        let p = self.palette;
        let open = self.manager_state().drawer;
        let max_width = (table_width - 40.).max(120.);
        let commands = self.page == Page::Commands;
        let buttons = [
            (
                ImportFiles,
                "material-upload_file",
                tr(zh, "导入连接", "Import Connections"),
            ),
            (
                ImportFolder,
                "material-folder_open",
                tr(zh, "导入文件夹", "Import Folder"),
            ),
            (
                Export,
                "material-download",
                tr(zh, "导出连接", "Export Connections"),
            ),
            (
                CreateFolder,
                "manager-app-folder",
                tr(zh, "新建文件夹", "New Folder"),
            ),
            (
                Create,
                "manager-app-plus",
                if commands {
                    tr(zh, "新建命令", "New Command")
                } else {
                    tr(zh, "新建连接", "New Connection")
                },
            ),
        ];
        let options = buttons.into_iter().filter_map(|(action, glyph, label)| {
            let exchanging = matches!(action, ImportFiles | ImportFolder | Export);
            if commands && exchanging {
                return None;
            }
            let (bg, fg) = if action == Create {
                (p.accent, p.on_accent)
            } else {
                (p.chip, p.text)
            };
            let disabled = self.manager.exchanging && exchanging;
            Some(
                div()
                    .id(label)
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(label)
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .px(px((viewport_width * 0.05 - 32.).clamp(6., 10.)))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .rounded(px(13.))
                    .border_1()
                    .border_color(if action == Create { p.accent } else { p.border })
                    .bg(bg)
                    .whitespace_nowrap()
                    .child(icon(glyph, 13., fg))
                    .child(label)
                    .when(disabled, |b| b.opacity(0.5))
                    .when(!disabled, |b| {
                        b.cursor_pointer()
                            .hover(|s| {
                                if action == Create {
                                    s.bg(p.accent_hover).border_color(p.accent_hover)
                                } else {
                                    s.bg(p.hover).border_color(p.border_default)
                                }
                            })
                            .focus_visible(|s| {
                                s.shadow(vec![
                                    BoxShadow::new(px(0.), px(0.), p.focus_ring)
                                        .spread_radius(px(2.)),
                                ])
                            })
                            .on_click(cx.listener(move |ws, _, window, cx| {
                                ws.manager_mut(ws.page).drawer = false;
                                match action {
                                    ImportFiles => ws.import_connections(false, window, cx),
                                    ImportFolder => ws.import_connections(true, window, cx),
                                    Export => ws.export_connections(window, cx),
                                    CreateFolder => ws.edit_folder("", window, cx),
                                    Create if commands => ws.edit_command(None, window, cx),
                                    Create => ws.edit_profile(None, false, window, cx),
                                }
                                cx.notify();
                            }))
                    })
                    .test_support(),
            )
        });
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(20.))
            .flex()
            .items_center()
            .rounded(px(21.))
            .shadow(vec![
                BoxShadow::new(px(0.), px(18.), rgba(0x0f172a24).into()).blur_radius(px(42.)),
            ])
            .when(open, |wrapper| {
                wrapper
                    .bg(p.card)
                    .max_w(px(max_width))
                    .border_1()
                    .border_color(p.border)
                    .pr(px(5.))
                    .pl(px(12.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .max_w(px(710.))
                            .py(px(7.))
                            .flex_wrap()
                            .justify_end()
                            .gap(px(8.))
                            .children(options),
                    )
            })
            .child(
                div()
                    .id("manager-actions")
                    .role(Role::Button)
                    .aria_expanded(open)
                    .tab_index(0)
                    .aria_label(if open {
                        tr(zh, "收起操作", "Collapse actions")
                    } else {
                        tr(zh, "展开操作", "Expand actions")
                    })
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|s| s.bg(if open { p.hover } else { p.accent_hover }))
                    .focus_visible(|s| {
                        s.shadow(vec![
                            BoxShadow::new(px(0.), px(0.), p.focus_ring).spread_radius(px(3.)),
                        ])
                    })
                    .when(open, |b| {
                        b.size(px(32.)).child(
                            icon("manager-app-close", 16., p.faint).hover(|s| s.text_color(p.text)),
                        )
                    })
                    .when(!open, |b| {
                        b.size(px(42.)).bg(p.accent).child(icon(
                            "manager-app-plus",
                            16.,
                            p.on_accent,
                        ))
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.manager_mut(ws.page).drawer = !open;
                        cx.notify();
                    }))
                    .test_support(),
            )
    }
}
