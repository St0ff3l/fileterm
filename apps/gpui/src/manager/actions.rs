use crate::ui::unit;
use gpui_kit::{
    AnyWindowHandle, App, BoxShadow, ClipboardItem, Context, Div, RenderOnce, Role, Stateful,
    TestSupportExt, Transformation, Window,
    base::transition,
    component::{WindowExt, button::ButtonVariant, menu::PopupMenu},
    div, percentage,
    prelude::*,
    rgba,
};

use super::tree::Node;
use crate::{Page, Palette, Workspace, icon, motion, tr};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawerAction {
    ImportFiles,
    ImportFolder,
    Export,
    CreateFolder,
    Create,
}

// Mirrors isDesktopOnlySession. A repository opens directly like a remote
// desktop, but its action and icon identify the repository, not a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DesktopProtocol {
    Rdp,
    Vnc,
    Svn,
}

impl DesktopProtocol {
    pub(super) fn from_kind(kind: &str) -> Option<Self> {
        match kind {
            "rdp" => Some(Self::Rdp),
            "vnc" => Some(Self::Vnc),
            "svn" => Some(Self::Svn),
            _ => None,
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Self::Rdp => "app-rdp",
            Self::Vnc => "app-vnc",
            Self::Svn => "app-svn",
        }
    }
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
            Self::Open if kind == "svn" => "manager-app-svn",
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
        page: Page,
        node: Node,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let view = cx.weak_entity();
        let id = node.id.to_owned();
        let zh = self.zh;
        let folder = node.folder();
        let commands = page == Page::Commands;
        move |menu, _, _| {
            let item = |action: RowAction| {
                let view = view.clone();
                let id = id.clone();
                crate::ui::menu_action(action.label(zh), false).on_click(move |_, window, cx| {
                    let _ = view.update(cx, |ws, cx| ws.row_action(page, action, &id, window, cx));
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
        page: Page,
        action: RowAction,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let commands = page == Page::Commands;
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
            RowAction::Rename => self.edit_folder(page, id, window, cx),
            RowAction::Delete => {
                let (items, folders) = self.library(page);
                let Some(node) = folders.iter().chain(items).find(|n| n["id"] == id) else {
                    return;
                };
                let expected = node.clone();
                let handle = window.window_handle();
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
                window.open_alert_dialog(cx, move |dialog, _, cx| {
                    let view = view.clone();
                    let id = id.clone();
                    let expected = expected.clone();
                    crate::ui::confirm::action(
                        dialog,
                        cx,
                        action.label(zh),
                        Some(description.clone()),
                    )
                    .ok_text(action.label(zh))
                    .ok_variant(ButtonVariant::Danger)
                    .cancel_text(tr(zh, "取消", "Cancel"))
                    .on_ok(move |_, _, cx| {
                        let _ = view.update(cx, |ws, cx| {
                            if ws.store.locked || !ws.manager_live(page, handle) {
                                return;
                            }
                            let (items, folders) = ws.library(page);
                            if !items.iter().chain(folders).any(|item| item == &expected) {
                                ws.show_error(
                                    tr(
                                        zh,
                                        "项目已更改，请重新核对。",
                                        "The item changed. Review it before deleting.",
                                    )
                                    .into(),
                                    cx,
                                );
                                return;
                            }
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
                                ws.manager_at_mut(page, handle).expanded.remove(&id);
                            }
                            cx.notify();
                        });
                        true
                    })
                });
            }
        }
    }

    fn edit_folder(&mut self, page: Page, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let node = self.library(page).1.iter().find(|n| n["id"] == id);
        let name = node
            .and_then(|n| n["name"].as_str())
            .unwrap_or_default()
            .to_owned();
        let parent = node
            .and_then(|n| n["parentId"].as_str())
            .unwrap_or_default()
            .to_owned();
        let manager = self.manager_at_mut(page, window.window_handle());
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

    pub(crate) fn manager_drawer(
        &self,
        page: Page,
        table_width: f32,
        viewport_width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        self.drawer_at(page, self.main_window, table_width, viewport_width, cx)
    }

    pub(super) fn drawer_at(
        &self,
        page: Page,
        handle: AnyWindowHandle,
        table_width: f32,
        viewport_width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        use DrawerAction::*;
        let zh = self.zh;
        let p = self.palette;
        let library = matches!(page, Page::Keys | Page::Proxies);
        let open = if library {
            self.library.drawer
        } else {
            self.manager_at(page, handle).drawer
        };
        let max_width = (table_width - 40.).max(120.);
        let commands = page == Page::Commands;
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
                if page == Page::Proxies {
                    "manager-app-connections"
                } else {
                    "manager-app-folder"
                },
                if page == Page::Proxies {
                    tr(zh, "新建隧道", "New tunnel")
                } else {
                    tr(zh, "新建文件夹", "New Folder")
                },
            ),
            (
                Create,
                "manager-app-plus",
                if page == Page::Keys {
                    tr(zh, "新建密钥", "New key")
                } else if page == Page::Proxies {
                    tr(zh, "新建代理", "New proxy")
                } else if commands {
                    tr(zh, "新建命令", "New Command")
                } else {
                    tr(zh, "新建连接", "New Connection")
                },
            ),
        ];
        let options = buttons.into_iter().filter_map(|(action, glyph, label)| {
            let exchanging = matches!(action, ImportFiles | ImportFolder | Export);
            if (commands || library) && exchanging {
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
                    .h(unit(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(unit(4.))
                    .px(unit((viewport_width * 0.05 - 32.).clamp(6., 10.)))
                    .text_color(fg)
                    .rounded(unit(13.))
                    .border_1()
                    .border_color(if action == Create { p.accent } else { p.border })
                    .bg(bg)
                    .whitespace_nowrap()
                    .child(icon(glyph, 13., fg))
                    .child(crate::ui::button::Size::Small.label(label).strong())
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
                                    BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                        .spread_radius(unit(2.)),
                                ])
                            })
                            .on_click(cx.listener(move |ws, _, window, cx| {
                                if library {
                                    ws.library.drawer = false;
                                    ws.add_library_item(action == CreateFolder, window, cx);
                                    cx.notify();
                                    return;
                                }
                                ws.manager_at_mut(page, handle).drawer = false;
                                match action {
                                    ImportFiles => ws.import_connections(false, window, cx),
                                    ImportFolder => ws.import_connections(true, window, cx),
                                    Export => ws.export_connections(window, cx),
                                    CreateFolder => ws.edit_folder(page, "", window, cx),
                                    Create if commands => ws.edit_command(None, window, cx),
                                    Create => ws.edit_profile(None, false, window, cx),
                                }
                                cx.notify();
                            }))
                    })
                    .test_support(),
            )
        });
        let trigger = div()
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
                    BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(3.)),
                ])
            })
            .on_click(cx.listener(move |ws, _, _, cx| {
                if library {
                    ws.library.drawer = !open;
                } else {
                    ws.manager_at_mut(page, handle).drawer = !open;
                }
                cx.notify();
            }));
        let options = open.then(|| {
            div()
                .flex()
                .min_w_0()
                .max_w(unit(710.))
                .py(unit(7.))
                .flex_wrap()
                .justify_end()
                .gap(unit(8.))
                .children(options)
        });
        Drawer {
            p,
            trigger,
            options,
            max_width,
        }
    }
}

#[derive(IntoElement)]
struct Drawer {
    p: Palette,
    trigger: Stateful<Div>,
    options: Option<Div>,
    max_width: f32,
}

impl RenderOnce for Drawer {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let open = self.options.is_some();
        let amount = transition(
            "manager-drawer",
            if open { 1f32 } else { 0. },
            motion::movement(),
            w,
            cx,
        );
        let glyph = icon(
            "manager-app-plus",
            16.,
            p.on_accent.blend(p.faint.opacity(amount)),
        )
        .with_transformation(Transformation::rotate(percentage(amount / 8.)));
        div()
            .absolute()
            .occlude()
            .right(unit(20.))
            .bottom(unit(20.))
            .flex()
            .items_center()
            .rounded(unit(21.))
            .shadow(vec![
                BoxShadow::new(unit(0.), unit(18.), rgba(0x0f172a24).into()).blur_radius(unit(42.)),
            ])
            .when_some(self.options, |wrapper, options| {
                wrapper
                    .bg(p.card.opacity(amount))
                    .max_w(unit(self.max_width))
                    .border_1()
                    .border_color(p.border.opacity(amount))
                    .pr(unit(5.))
                    .pl(unit(12.))
                    .gap(unit(8.))
                    .child(
                        options
                            .relative()
                            .left(unit((1. - amount) * 12.))
                            .opacity(amount),
                    )
            })
            .child(
                self.trigger
                    .size(unit(if open { 32. } else { 42. }))
                    .bg(p.accent.opacity(1. - amount))
                    .child(glyph)
                    .test_support(),
            )
    }
}
