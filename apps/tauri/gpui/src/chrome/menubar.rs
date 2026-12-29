use crate::ui::unit;
use crate::{Page, Workspace, icon, tr};
use gpui_kit::{
    component::{
        Side, Sizable, TitleBar,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        menu::{DropdownMenu, PopupMenu},
    },
    prelude::*,
    *,
};
use serde_json::json;

#[derive(Clone, Copy)]
enum Command {
    New,
    Open(Page),
    Logs,
    Reload,
    #[cfg(debug_assertions)]
    Inspect,
    Split(&'static str),
    UiZoom(i32),
    TerminalZoom(i32),
    Lock(&'static str),
    Minimize,
    Maximize,
    Close,
}

impl Workspace {
    fn execute_menu(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<Self>) {
        use Command::*;
        if self.store.locked {
            return;
        }
        match cmd {
            New => self.edit_profile(None, false, w, cx),
            Open(page) => self.open_manager_window(page, w, cx),
            Logs => {
                let result = fileterm_lib::storage::workspace_file(&self.store.app, "logs")
                    .map_err(|e| e.to_string())
                    .and_then(|dir| {
                        std::fs::create_dir_all(&dir)
                            .map(|_| dir)
                            .map_err(|e| e.to_string())
                    });
                match result {
                    Ok(dir) => cx.open_with_system(&dir),
                    Err(error) => self.show_error(error, cx),
                }
            }
            Reload => {
                if let Err(error) = self.store.reload() {
                    return self.show_error(error, cx);
                }
                if matches!(self.page, Page::Connections | Page::Commands) {
                    self.load_manager(self.page, cx)
                } else {
                    self.load_library(cx)
                }
                cx.notify()
            }
            #[cfg(debug_assertions)]
            Inspect => w.toggle_inspector(cx),
            Split(direction) => self.split_terminal(direction, w, cx),
            UiZoom(step) => self.change_ui_zoom(step, w, cx),
            TerminalZoom(step) => self.terminal_zoom(step, cx),
            Lock(key) => {
                self.set_preference(json!({(key):self.store.preferences[key]!=true}), w, cx)
            }
            Minimize => w.minimize_window(),
            Maximize => w.zoom_window(),
            Close => {
                if self.allow_main_close(cx) {
                    w.remove_window()
                }
            }
        }
    }
    fn window_menu(
        &self,
        menu: PopupMenu,
        kind: &'static str,
        maximized: bool,
        workspace: WeakEntity<Self>,
    ) -> PopupMenu {
        use Command::*;
        let zh = self.zh;
        let locked = |key: &str| self.store.preferences[key] == true;
        let entry = |label: &'static str, shortcut: &'static str, cmd: Command| {
            let view = workspace.clone();
            let item = crate::ui::menu_item(
                label,
                match cmd {
                    Split("row") => self.shortcuts.model.label("splitVertical"),
                    Split(_) => self.shortcuts.model.label("splitHorizontal"),
                    TerminalZoom(step) => self.shortcuts.model.label(match step {
                        1 => "zoomIn",
                        -1 => "zoomOut",
                        _ => "zoomReset",
                    }),
                    Close => self.shortcuts.model.label("quit"),
                    _ => shortcut.into(),
                },
            )
            .on_click(move |_, w, cx| {
                let _ = view.update(cx, |ws, cx| ws.execute_menu(cmd, w, cx));
            });
            match cmd {
                Lock(key) => item.checked(locked(key)),
                UiZoom(_) => item.disabled(locked("uiZoomLocked")),
                TerminalZoom(_) => item.disabled(locked("terminalZoomLocked")),
                _ => item,
            }
        };
        let menu = menu
            .min_w(unit(if zh { 166. } else { 242. }))
            .check_side(Side::Right);
        match kind {
            "file" => menu
                .item(entry(tr(zh, "新建连接", "New Connection"), "", New))
                .item(entry(
                    tr(zh, "连接管理", "Connection Manager"),
                    "",
                    Open(Page::Connections),
                ))
                .item(entry(
                    tr(zh, "命令管理", "Command Manager"),
                    "",
                    Open(Page::Commands),
                ))
                .separator()
                .item(entry(
                    tr(zh, "打开日志目录", "Open Logs Directory"),
                    "",
                    Logs,
                ))
                .separator()
                .item(entry(tr(zh, "退出", "Exit"), "Alt+F4", Close)),
            "view" => {
                let menu = menu
                    .item(entry(
                        tr(zh, "垂直分屏", "Split Vertically"),
                        "",
                        Split("row"),
                    ))
                    .item(entry(
                        tr(zh, "水平分屏", "Split Horizontally"),
                        "",
                        Split("column"),
                    ))
                    .separator()
                    .item(entry(tr(zh, "重新加载", "Reload"), "", Reload));
                #[cfg(debug_assertions)]
                let menu = menu.item(entry(
                    tr(zh, "开发者工具", "Toggle Developer Tools"),
                    "",
                    Inspect,
                ));
                menu.separator()
                    .item(entry(
                        tr(zh, "放大界面", "Zoom Interface In"),
                        "",
                        UiZoom(1),
                    ))
                    .item(entry(
                        tr(zh, "缩小界面", "Zoom Interface Out"),
                        "",
                        UiZoom(-1),
                    ))
                    .item(entry(
                        tr(zh, "重置界面缩放", "Reset Interface Zoom"),
                        "",
                        UiZoom(0),
                    ))
                    .item(entry(
                        tr(zh, "锁定界面缩放", "Lock Interface Zoom"),
                        "",
                        Lock("uiZoomLocked"),
                    ))
                    .separator()
                    .item(entry(
                        tr(zh, "终端放大", "Zoom Terminal In"),
                        "Ctrl+Shift++",
                        TerminalZoom(1),
                    ))
                    .item(entry(
                        tr(zh, "终端缩小", "Zoom Terminal Out"),
                        "Ctrl+Shift+-",
                        TerminalZoom(-1),
                    ))
                    .item(entry(
                        tr(zh, "重置终端字号", "Reset Terminal Zoom"),
                        "Ctrl+0",
                        TerminalZoom(0),
                    ))
                    .item(entry(
                        tr(zh, "锁定终端缩放", "Lock Terminal Zoom"),
                        "",
                        Lock("terminalZoomLocked"),
                    ))
            }
            _ => menu
                .item(entry(tr(zh, "最小化", "Minimize"), "", Minimize))
                .item(entry(
                    if maximized {
                        tr(zh, "还原", "Restore")
                    } else {
                        tr(zh, "最大化", "Maximize")
                    },
                    "",
                    Maximize,
                ))
                .separator()
                .item(entry(tr(zh, "关闭窗口", "Close Window"), "Alt+F4", Close)),
        }
    }

    pub fn menubar(&self, w: &Window, cx: &Context<Self>) -> TitleBar {
        let p = self.palette;
        let zh = self.zh;
        let menu = |id: &'static str, label: &'static str| {
            let view = cx.weak_entity();
            Button::new(id)
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(p.text)
                        .hover(p.hover)
                        .active(p.hover),
                )
                .small()
                .h(unit(28.))
                .rounded_none()
                .font_weight(FontWeight::NORMAL)
                .accessibility_label(label)
                .pl(unit(if id == "file" { 14. } else { 7. }))
                .pr(unit(7.))
                .border_0()
                .child(
                    div()
                        .text_size(crate::ui::text(12.))
                        .line_height(crate::ui::text(14.))
                        .child(label),
                )
                .dropdown_menu(move |menu, w, cx| {
                    let Some(ws) = view.upgrade() else {
                        return menu;
                    };
                    ws.read(cx)
                        .window_menu(menu, id, w.is_maximized(), view.clone())
                })
        };
        let file = menu("file", tr(zh, "文件", "File"));
        let options = menu("view", tr(zh, "视图", "View"));
        let window = menu("window", tr(zh, "窗口", "Window"));
        let control = |id: &'static str, name: &'static str, label: &'static str, area| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .window_control_area(area)
                .flex()
                .items_center()
                .justify_center()
                .w(unit(40.))
                .h(unit(28.))
                .cursor_pointer()
                .hover(move |s| s.bg(if id == "win-close" { p.danger } else { p.hover }))
                .child(icon(name, 10., p.text))
        };
        let maximized = w.is_maximized();
        TitleBar::new()
            .window_controls(false)
            .h(unit(28.))
            .bg(p.titlebar)
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border_default)
            .child(div().flex().items_center().when(!self.store.locked, |d| {
                d.child(file).child(options).child(window)
            }))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        control(
                            "win-min",
                            "app-window-minimize",
                            tr(zh, "最小化", "Minimize"),
                            WindowControlArea::Min,
                        )
                        .on_click(|_, w, _| w.minimize_window()),
                    )
                    .child(
                        control(
                            "win-max",
                            if maximized {
                                "app-window-restore"
                            } else {
                                "app-window-maximize"
                            },
                            if maximized {
                                tr(zh, "还原", "Restore")
                            } else {
                                tr(zh, "最大化", "Maximize")
                            },
                            WindowControlArea::Max,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                    .child(
                        control(
                            "win-close",
                            "app-close",
                            tr(zh, "关闭", "Close"),
                            WindowControlArea::Close,
                        )
                        .on_click(cx.listener(|ws, _, w, cx| {
                            if ws.allow_main_close(cx) {
                                w.remove_window()
                            }
                        })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[gpui_kit::test]
    fn interface_zoom_actions_respect_lock(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                ws.execute_menu(Command::UiZoom(0), w, cx);
                ws.execute_menu(Command::Lock("uiZoomLocked"), w, cx);
                assert_eq!(ws.store.preferences["uiZoomLocked"], true);
                ws.execute_menu(Command::UiZoom(1), w, cx);
                assert_eq!(ws.store.preferences["uiZoomPercent"], 100);
                ws.execute_menu(Command::Lock("uiZoomLocked"), w, cx);
                ws.execute_menu(Command::UiZoom(1), w, cx);
                assert_eq!(ws.store.preferences["uiZoomPercent"], 110);
                ws.execute_menu(Command::UiZoom(0), w, cx);
                assert_eq!(ws.store.preferences["uiZoomPercent"], 100);
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
