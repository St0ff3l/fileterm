use super::{Command, Page, Workspace, tr};
use gpui_kit::{component::input, prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Action)]
#[action(no_json)]
enum Native {
    Run(Command),
    Tab,
    Split(&'static str),
    About,
    Hide,
    HideOthers,
    ShowAll,
    Front,
}

#[derive(PartialEq, Clone, Copy)]
struct State {
    zh: bool,
    locked: bool,
    ui: bool,
    terminal: bool,
}

impl State {
    fn read(ws: &Workspace) -> Self {
        Self {
            zh: ws.zh,
            locked: ws.store.locked,
            ui: ws.store.preferences["uiZoomLocked"] == true,
            terminal: ws.store.preferences["terminalZoomLocked"] == true,
        }
    }

    fn menus(self) -> Vec<Menu> {
        use Command::*;
        use MenuItem as Item;
        use Native::*;
        let t = |cn, en| tr(self.zh, cn, en);
        let action = |cn, en, cmd| Item::action(t(cn, en), cmd);
        let run = |cn, en, cmd| action(cn, en, Run(cmd));
        let sep = Item::separator;
        let view = vec![
            action("垂直分屏", "Split Vertically", Split("row")),
            action("水平分屏", "Split Horizontally", Split("column")),
            sep(),
            run("放大界面", "Zoom Interface In", UiZoom(1)).disabled(self.ui),
            run("缩小界面", "Zoom Interface Out", UiZoom(-1)).disabled(self.ui),
            run("重置界面缩放", "Reset Interface Zoom", UiZoom(0)).disabled(self.ui),
            run("锁定界面缩放", "Lock Interface Zoom", Lock("uiZoomLocked")).checked(self.ui),
            sep(),
            run("终端放大", "Zoom Terminal In", TerminalZoom(1)),
            run("终端缩小", "Zoom Terminal Out", TerminalZoom(-1)),
            run("重置终端字号", "Reset Terminal Zoom", TerminalZoom(0)),
            run(
                "锁定终端缩放",
                "Lock Terminal Zoom",
                Lock("terminalZoomLocked"),
            )
            .checked(self.terminal),
            #[cfg(debug_assertions)]
            sep(),
            #[cfg(debug_assertions)]
            run("开发者工具", "Toggle Developer Tools", Inspect),
        ];
        vec![
            Menu::new("FileTerm").items([
                action("关于 FileTerm", "About FileTerm", About),
                sep(),
                Item::os_submenu(t("服务", "Services"), SystemMenuType::Services),
                sep(),
                action("隐藏 FileTerm", "Hide FileTerm", Hide),
                action("隐藏其他", "Hide Others", HideOthers),
                action("全部显示", "Show All", ShowAll),
                sep(),
                run("退出 FileTerm", "Quit FileTerm", Quit),
            ]),
            Menu::new(t("文件", "File")).disabled(self.locked).items([
                action("新建标签页", "New Tab", Tab),
                sep(),
                run("新建连接", "New Connection", New),
                run("连接管理器", "Connection Manager", Open(Page::Connections)),
                run("命令管理器", "Command Manager", Open(Page::Commands)),
            ]),
            Menu::new(t("编辑", "Edit")).items([
                Item::os_action(t("撤销", "Undo"), input::Undo, OsAction::Undo),
                Item::os_action(t("重做", "Redo"), input::Redo, OsAction::Redo),
                sep(),
                Item::os_action(t("剪切", "Cut"), input::Cut, OsAction::Cut),
                Item::os_action(t("复制", "Copy"), input::Copy, OsAction::Copy),
                Item::os_action(t("粘贴", "Paste"), input::Paste, OsAction::Paste),
                sep(),
                Item::os_action(
                    t("全选", "Select All"),
                    input::SelectAll,
                    OsAction::SelectAll,
                ),
            ]),
            Menu::new(t("视图", "View"))
                .disabled(self.locked)
                .items(view),
            Menu::new(t("窗口", "Window")).items([
                run("最小化", "Minimize", Minimize),
                sep(),
                run("关闭窗口", "Close Window", Close),
                sep(),
                action("全部置于顶层", "Bring All to Front", Front),
            ]),
        ]
    }
}

impl Workspace {
    pub(crate) fn install_native_menus(&mut self, cx: &mut Context<Self>) {
        // The main window already routes these through tab_shortcut, including
        // keyboard capture, IME and repeat guards. Child windows have no tab bar.
        cx.bind_keys([
            KeyBinding::new("cmd-w", Native::Run(Command::Close), Some("FileTermChild")),
            KeyBinding::new("cmd-q", Native::Run(Command::Quit), Some("FileTermChild")),
            #[cfg(debug_assertions)]
            KeyBinding::new("f12", Native::Run(Command::Inspect), Some("FileTermChild")),
        ]);
        let mut state = State::read(self);
        cx.set_menus(state.menus());
        cx.observe_self(move |ws, cx| {
            let next = State::read(ws);
            if state != next {
                state = next;
                cx.set_menus(state.menus());
            }
        })
        .detach();
        let owner = cx.weak_entity();
        let main = self.main_window;
        App::on_action(cx, move |action: &Native, cx| {
            let action = *action;
            let owner = owner.clone();
            let focused = cx.active_window().unwrap_or(main);
            let target = match action {
                Native::Run(Command::Close | Command::Minimize) => focused,
                #[cfg(debug_assertions)]
                Native::Run(Command::Inspect) => focused,
                _ => main,
            };
            // Menu actions can be dispatched while the focused window is borrowed.
            cx.defer(move |cx| {
                let _ = target.update(cx, |_, w, cx| {
                    let _ = owner.update(cx, |ws, cx| ws.native_action(action, w, cx));
                });
            });
        });
    }

    fn native_action(&mut self, action: Native, w: &mut Window, cx: &mut Context<Self>) {
        use Native::*;
        match action {
            Hide => cx.hide(),
            HideOthers => cx.hide_other_apps(),
            ShowAll => cx.unhide_other_apps(),
            Front => {
                cx.activate(true);
                for handle in cx.windows() {
                    if handle != self.main_window {
                        let _ = handle.update(cx, |_, other, _| other.activate_window());
                    }
                }
                w.activate_window();
            }
            About => {
                #[cfg(all(target_os = "macos", not(test)))]
                {
                    let variant = self.store.preferences["appIcon"]
                        .as_str()
                        .unwrap_or("glass-light");
                    match fileterm_lib::show_dock_about(variant) {
                        Ok(()) => return,
                        Err(error) => eprintln!("FileTerm About: {error}"),
                    }
                }
                drop(w.prompt(
                    PromptLevel::Info,
                    "FileTerm",
                    Some(&format!("v{} · © 2026 FileTerm Team", self.store.version())),
                    &[tr(self.zh, "确定", "OK")],
                    cx,
                ));
            }
            Run(Command::Minimize) => w.minimize_window(),
            Run(Command::Quit) => self.request_close(true, w, cx),
            Run(Command::Close) if w.window_handle() == self.main_window => {
                self.close_active_item(w, cx)
            }
            _ if self.store.locked => self.return_to_unlock(cx),
            Run(Command::Close) if self.editor_window == Some(w.window_handle()) => {
                self.close_editor(w, cx)
            }
            Run(Command::Close) => self.close_form(w, cx),
            Run(cmd) => self.execute_menu(cmd, w, cx),
            Tab => {
                w.activate_window();
                self.new_home(cx);
            }
            Split(direction) => self.split_terminal(direction, w, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, Native, State};
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn native_close_hides_tools_before_session(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                ws.install_native_menus(cx);
                ws.toggle_host_tools(w, cx);
                assert!(ws.sessions.host_tools_open);
            });
        });
        cx.dispatch_action(Native::Run(Command::Close));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(!ws.sessions.host_tools_open);
            assert!(ws.sessions.active.is_some());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[gpui_kit::test]
    fn child_shortcut_closes_only_the_focused_manager(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.install_native_menus(cx);
                ws.open_manager_window(crate::Page::Connections, w, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let context = gpui_kit::KeyContext::parse("FileTermChild").unwrap();
            for (key, cmd) in [("cmd-w", Command::Close), ("cmd-q", Command::Quit)] {
                let input = [gpui_kit::Keystroke::parse(key).unwrap()];
                let (bindings, _) = cx
                    .key_bindings()
                    .borrow()
                    .bindings_for_input(&input, std::slice::from_ref(&context));
                assert_eq!(
                    bindings[0].action().as_any().downcast_ref::<Native>(),
                    Some(&Native::Run(cmd))
                );
            }
            let child = view.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.activate_window();
                    assert_eq!(cx.active_window(), Some(child));
                })
                .unwrap();
        });
        cx.dispatch_action(Native::Run(Command::Close));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).forms.is_empty());
            assert_eq!(cx.windows(), vec![view.read(cx).main_window]);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn native_close_targets_focused_child(cx: &mut gpui_kit::TestAppContext) {
        let (view, _, root) = crate::visual::open_workspace(cx);
        let (_, child) = cx.add_window_view(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.install_native_menus(cx);
                ws.editor_window = Some(w.window_handle());
            });
            gpui_kit::base::Root::new(view.clone(), w, cx)
        });
        child.update(|w, cx| {
            w.activate_window();
            w.render_frame(cx);
        });
        child.run_until_parked();
        child.dispatch_action(Native::Run(Command::Close));
        child.run_until_parked();
        cx.update(|cx| {
            let ws = view.read(cx);
            assert!(ws.editor_window.is_none());
            assert_eq!(cx.windows(), vec![ws.main_window]);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn native_menu_tracks_locale_locks_and_tab_dispatch(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let count = cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.install_native_menus(cx);
                let menus = State {
                    zh: true,
                    locked: true,
                    ui: true,
                    terminal: false,
                }
                .menus();
                assert_eq!(menus[3].name.as_ref(), "视图");
                assert!(menus[1].disabled && menus[3].disabled);
                assert!(menus[3].items[3].is_disabled());
                assert!(menus[3].items[6].is_checked());
                assert!(!menus[3].items[11].is_checked());
                ws.sessions.order.len()
            })
        });
        cx.dispatch_action(Native::Tab);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).sessions.order.len(), count + 1);
        });
        cx.dispatch_action(Native::Run(Command::Close));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).sessions.order.len(), count);
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.store.locked = true;
                cx.notify();
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let menus = cx.get_menus().unwrap();
            assert_eq!(menus[1].name.as_ref(), "File");
            assert!(menus[1].disabled);
        });
        cx.dispatch_action(Native::Tab);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), count));
        std::fs::remove_dir_all(root).unwrap();
    }
}
