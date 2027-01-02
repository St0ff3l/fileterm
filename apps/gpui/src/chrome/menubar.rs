use crate::ui::unit;
use crate::{Page, Workspace, icon, tr};
use gpui_kit::{
    component::{
        Side, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        menu::{DropdownMenu, PopupMenu},
    },
    prelude::*,
    *,
};
use serde_json::json;

#[cfg(any(target_os = "macos", test))]
mod native;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    New,
    Open(Page),
    Logs,
    Reload,
    #[cfg(debug_assertions)]
    Inspect,
    UiZoom(i32),
    TerminalZoom(i32),
    Lock(&'static str),
    Minimize,
    Maximize,
    Close,
    Quit,
}

impl Command {
    fn shortcut(self, bindings: &crate::shortcuts::Bindings) -> String {
        match self {
            Self::Close => "Alt+F4".into(),
            Self::Quit => bindings.label("quit"),
            Self::TerminalZoom(step) => bindings.label(match step {
                1 => "zoomIn",
                -1 => "zoomOut",
                _ => "zoomReset",
            }),
            _ => String::new(),
        }
    }
}

impl Workspace {
    fn reload_window(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        // Stage reads before replacing live state. Keep open sessions and form drafts.
        let prefs = crate::Store::read_preferences(&self.store.app)?;
        let bindings = crate::shortcuts::Bindings::load(&self.store)?;
        self.store.reload()?;
        self.shortcuts.model = bindings;
        self.shortcuts.recording = None;
        self.replace_preferences(prefs, cx);
        self.load_fonts(cx);
        self.refresh_palette(w, cx);
        let zh = self.store.preferences["locale"] != "enUS";
        if self.zh != zh {
            self.zh = zh;
            self.manager.set_locale(Page::Connections, w, cx, zh);
            self.dashboard.set_locale(zh, w, cx);
            self.topology.set_locale(zh, w, cx);
            self.commands.controls.set_locale(Page::Commands, w, cx, zh);
            self.library.set_locale(w, cx, zh);
            self.password.update(cx, |input, cx| {
                input.set_placeholder(tr(zh, "锁屏密码", "Lock password"), w, cx)
            });
        }
        Ok(())
    }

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
                if let Err(error) = self.reload_window(w, cx) {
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
            UiZoom(step) => self.change_ui_zoom(step, w, cx),
            TerminalZoom(step) => self.terminal_zoom(step, cx),
            Lock(key) => {
                self.set_preference(json!({(key):self.store.preferences[key]!=true}), w, cx)
            }
            Minimize => w.minimize_window(),
            Maximize => w.zoom_window(),
            Close => self.request_close(false, w, cx),
            Quit => self.request_close(true, w, cx),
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
        let entry = |label: &'static str, cmd: Command| {
            let view = workspace.clone();
            let item = crate::ui::menu_item(label, cmd.shortcut(&self.shortcuts.model)).on_click(
                move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| ws.execute_menu(cmd, w, cx));
                },
            );
            match cmd {
                Lock(key) => item.checked(locked(key)),
                UiZoom(_) => item.disabled(locked("uiZoomLocked")),
                _ => item,
            }
        };
        let menu = menu
            .min_w(unit(if zh { 166. } else { 242. }))
            .check_side(Side::Right);
        match kind {
            "file" => menu
                .item(entry(tr(zh, "新建连接", "New Connection"), New))
                .item(entry(
                    tr(zh, "连接管理", "Connection Manager"),
                    Open(Page::Connections),
                ))
                .item(entry(
                    tr(zh, "命令管理", "Command Manager"),
                    Open(Page::Commands),
                ))
                .separator()
                .item(entry(tr(zh, "打开日志目录", "Open Logs Directory"), Logs))
                .separator()
                .item(entry(tr(zh, "退出", "Exit"), Quit)),
            "view" => {
                let menu = menu.item(entry(tr(zh, "重新加载", "Reload"), Reload));
                #[cfg(debug_assertions)]
                let menu = menu.item(entry(
                    tr(zh, "开发者工具", "Toggle Developer Tools"),
                    Inspect,
                ));
                menu.separator()
                    .item(entry(tr(zh, "放大界面", "Zoom Interface In"), UiZoom(1)))
                    .item(entry(tr(zh, "缩小界面", "Zoom Interface Out"), UiZoom(-1)))
                    .item(entry(
                        tr(zh, "重置界面缩放", "Reset Interface Zoom"),
                        UiZoom(0),
                    ))
                    .item(entry(
                        tr(zh, "锁定界面缩放", "Lock Interface Zoom"),
                        Lock("uiZoomLocked"),
                    ))
                    .separator()
                    .item(entry(
                        tr(zh, "终端放大", "Zoom Terminal In"),
                        TerminalZoom(1),
                    ))
                    .item(entry(
                        tr(zh, "终端缩小", "Zoom Terminal Out"),
                        TerminalZoom(-1),
                    ))
                    .item(entry(
                        tr(zh, "重置终端字号", "Reset Terminal Zoom"),
                        TerminalZoom(0),
                    ))
                    .item(entry(
                        tr(zh, "锁定终端缩放", "Lock Terminal Zoom"),
                        Lock("terminalZoomLocked"),
                    ))
            }
            _ => menu
                .item(entry(tr(zh, "最小化", "Minimize"), Minimize))
                .item(entry(
                    if maximized {
                        tr(zh, "还原", "Restore")
                    } else {
                        tr(zh, "最大化", "Maximize")
                    },
                    Maximize,
                ))
                .separator()
                .item(entry(tr(zh, "关闭窗口", "Close Window"), Close)),
        }
    }

    pub fn menubar(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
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
        let linux = cfg!(target_os = "linux");
        let control = |id: &'static str, name: &'static str, label: &'static str, area| {
            let close = area == WindowControlArea::Close;
            let native = cfg!(windows) && !close;
            let button = div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .focusable()
                .tab_stop(true)
                .when(close, |d| {
                    d.tooltip(move |w, cx| crate::ui::compact_tip(label, w, cx))
                })
                .focus_visible(move |s| {
                    if close {
                        s.shadow(vec![
                            BoxShadow::new(unit(0.), unit(0.), p.danger).spread_radius(unit(2.)),
                        ])
                    } else {
                        s.border_1().border_color(p.focus_ring)
                    }
                })
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(linux, |d| d.size(unit(20.)).rounded_full())
                .when(!linux, |d| d.w(unit(40.)).h(unit(28.)))
                .cursor_pointer()
                .when(native, |d| d.window_control_area(area))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    w.prevent_default();
                    if linux {
                        cx.stop_propagation();
                    }
                })
                .on_click(cx.listener(move |ws, event: &ClickEvent, w, cx| {
                    // Windows also dispatches the native caption action on mouse-up.
                    if native && matches!(event, ClickEvent::Mouse(_)) {
                        return;
                    }
                    cx.stop_propagation();
                    match area {
                        WindowControlArea::Min => w.minimize_window(),
                        WindowControlArea::Max => w.zoom_window(),
                        WindowControlArea::Close => ws.request_close(false, w, cx),
                        WindowControlArea::Drag => unreachable!(),
                    }
                }));
            super::HoverButton::new(button, move |d, amount| {
                let (bg, fg) = p.caption_colors(linux, close, amount);
                d.bg(bg)
                    .child(icon(name, if close { 12. } else { 10. }, fg))
            })
        };
        let maximized = w.is_maximized();
        // Keep client buttons outside the native caption hit area on Windows.
        #[cfg(windows)]
        let bar = div().flex().items_center().w_full().flex_none();
        #[cfg(not(windows))]
        let bar = gpui_kit::component::TitleBar::new()
            .window_controls(false)
            .pl_0();
        bar.h(unit(28.))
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
                    .h_full()
                    .flex_none()
                    .when(linux, |d| d.gap(unit(6.)).pl(unit(8.)).pr(unit(10.)))
                    .child(control(
                        "win-min",
                        "app-window-minimize",
                        tr(zh, "最小化", "Minimize"),
                        WindowControlArea::Min,
                    ))
                    .child(control(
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
                    ))
                    .child(control(
                        "win-close",
                        "window-app-close",
                        tr(zh, "关闭", "Close"),
                        WindowControlArea::Close,
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn exit_uses_custom_binding_but_window_close_keeps_system_key() {
        let bindings = crate::shortcuts::Bindings::default()
            .change("quit", "F8".into())
            .unwrap();
        assert_eq!(Command::Quit.shortcut(&bindings), "F8");
        assert_eq!(Command::Close.shortcut(&bindings), "Alt+F4");
    }

    #[cfg(windows)]
    #[test]
    fn padded_top_border_keeps_caption_buttons_clickable() {
        use gpui_platform_windows::caption_top_hit;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HTCAPTION, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
        };
        for scale in [1, 2] {
            let hit = |x: i32, y: i32, area| {
                caption_top_hit(x * scale, y * scale, 1000 * scale, 4 * scale, area)
            };
            assert_eq!(hit(980, 6, None), None);
            for (x, button) in [(940, HTMAXBUTTON), (900, HTMINBUTTON)] {
                assert_eq!(hit(x, 6, Some(button as isize)), Some(button as isize));
            }
            assert_eq!(hit(980, 3, None), Some(HTTOP as isize));
            assert_eq!(hit(500, 6, Some(HTCAPTION as isize)), Some(HTTOP as isize));
            assert_eq!(hit(0, 6, None), Some(HTTOPLEFT as isize));
            assert_eq!(hit(998, 6, None), None);
            assert_eq!(
                caption_top_hit(1000 * scale - 1, 6 * scale, 1000 * scale, 4 * scale, None),
                Some(HTTOPRIGHT as isize)
            );
        }
    }

    #[cfg(windows)]
    #[gpui_kit::test]
    fn close_button_requires_confirmation(app: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        // Keep the session runtime in the fixture while testing the caption in isolation.
        let (workspace, _, root) = crate::visual::open_workspace(app);
        let (_, cx) =
            app.add_window_view(|w, cx| gpui_kit::base::Root::new(workspace.clone(), w, cx));
        assert_eq!(cx.read(|cx| cx.windows().len()), 2);
        cx.update(|w, cx| {
            w.render_frame(cx);
            let mut right = w.viewport_size().width;
            for id in ["win-close", "win-max", "win-min"] {
                let bounds = w.find(id).bounds();
                assert_eq!(
                    bounds.size,
                    gpui_kit::size(gpui_kit::px(40.), gpui_kit::px(28.))
                );
                assert_eq!(bounds.right(), right);
                right = bounds.left();
            }
            w.hover("win-close", cx);
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(650));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.find("win-close").bounds().right(),
                w.viewport_size().width
            );
            w.click("win-close", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
        });
        cx.run_until_parked();
        for (scale, action) in [(1.25, "cancel"), (1.5, "ok")] {
            let pos = cx.update(|w, cx| {
                assert!(!w.has_active_dialog(cx));
                w.set_scale_factor(scale);
                w.render_frame(cx);
                let bounds = w.find("win-close").bounds();
                assert_eq!(bounds.right(), w.viewport_size().width);
                gpui_kit::point(bounds.right() - gpui_kit::px(3.), bounds.center().y)
            });
            cx.simulate_mouse_down(pos, gpui_kit::MouseButton::Left, Default::default());
            cx.simulate_mouse_up(pos, gpui_kit::MouseButton::Left, Default::default());
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                w.click(action, cx);
            });
            cx.run_until_parked();
        }
        // The caption window can disappear as soon as the checkpoint completes.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.update(|cx| cx.windows().len()) == 2 && std::time::Instant::now() < deadline {
            app.update(|cx| {
                workspace
                    .read(cx)
                    .store
                    .runtime
                    .block_on(tokio::task::yield_now())
            });
            app.run_until_parked();
        }
        app.update(|cx| assert_eq!(cx.windows().len(), 1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn reload_refreshes_imported_fonts(cx: &mut gpui_kit::TestAppContext) {
        use fileterm_lib::services::fonts;
        use gpui_kit::test::TestWindowExt;
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.run_until_parked();
        let (id, font_id) = cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| ws.navigate(crate::Page::Settings, cx));
            w.render_frame(cx);
            w.click("appearance-advanced", cx);
            w.render_frame(cx);
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/ui/fonts/text/jetbrains-mono/JetBrainsMono-400.ttf");
            let font = fonts::import_from_path(&workspace.read(cx).store.app, path).unwrap();
            let id = format!("delete-font-{}", font.id);
            assert!(w.try_find(id.clone()).is_none());
            workspace.update(cx, |ws, cx| ws.execute_menu(Command::Reload, w, cx));
            (id, font.id)
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find(id.clone()).is_some());
            assert!(fonts::delete(&workspace.read(cx).store.app, &font_id).unwrap());
            workspace.update(cx, |ws, cx| ws.execute_menu(Command::Reload, w, cx));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("import-font").is_some());
            assert!(w.try_find(id).is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn reload_reads_saved_controls_without_replacing_active_session(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&workspace, w, cx);
            workspace.update(cx, |ws,cx| {
                let active = ws.sessions.active.clone();
                let expected_zh = !ws.zh;
                let input = serde_json::json!({"locale": if expected_zh {"zhCN"} else {"enUS"}, "uiZoomLocked":true});
                fileterm_lib::commands::app_set_ui_preferences(ws.store.app.clone(), serde_json::from_value(input).unwrap()).unwrap();
                ws.shortcuts.model.change("find","F7".into()).unwrap().save(&ws.store).unwrap();
                ws.execute_menu(Command::Reload,w,cx);
                assert_eq!(ws.sessions.active,active);
                assert_eq!(ws.zh,expected_zh);
                assert_eq!(ws.store.preferences["uiZoomLocked"],true);
                assert_eq!(ws.shortcuts.model.binding("find"),"F7");
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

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
