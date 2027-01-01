use super::*;

pub(super) fn managers(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    let mut samples: Value = serde_json::from_str(include_str!("../manager_regions.json")).unwrap();
    for (page, name) in [
        (crate::Page::Connections, "connection-manager"),
        (crate::Page::Commands, "command-manager"),
    ] {
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_manager_window(page, w, cx);
                ws.manager.hold_delete = true;
                ws.commands.controls.hold_delete = true;
                if page == crate::Page::Connections {
                    ws.store.profiles = serde_json::from_value(samples["profiles"].take()).unwrap();
                    ws.store.folders = serde_json::from_value(samples["folders"].take()).unwrap();
                } else {
                    ws.commands.templates =
                        serde_json::from_value(samples["commandTemplates"].take()).unwrap();
                    ws.commands.folders =
                        serde_json::from_value(samples["commandFolders"].take()).unwrap();
                }
                cx.notify();
            })
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|form| form.kind == name)
                .and_then(|form| form.handle)
                .unwrap()
        });
        app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
            .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            let search = w.find("manager-search").bounds();
            assert_eq!(search.right(), px(972.));
            assert_eq!(w.find("manager-footer").bounds().size.height, px(32.));
            capture(dir, name, w, cx);
        })
        .unwrap();
        if page == crate::Page::Connections {
            super::imports::imports(app, view, child, dir);
            app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
                .unwrap();
            app.simulate_window_scale_factor_change(child, 1.25);
            app.run_until_parked();
        }
        capture_states(app, view, child, dir, page == crate::Page::Commands);
        app.update_window(child, |_, w, cx| w.click("manager-close", cx))
            .unwrap();
        app.run_until_parked();
    }
}

pub(super) fn menu_action(w: &mut Window, cx: &mut App, label: &str) {
    let origin = w.find("popup-menu").bounds().origin;
    let position = w
        .within("popup-menu")
        .find_by_label(label)
        .bounds()
        .center();
    w.click_at("popup-menu", position - origin, cx);
}

fn capture_states(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    child: gpui_kit::AnyWindowHandle,
    dir: &Path,
    commands: bool,
) {
    let (name, group, row, nav, edit, phrase) = if commands {
        (
            "command",
            "row-ops",
            "row-restart",
            "nav-ops",
            "restart-编辑",
            "remote host",
        )
    } else {
        (
            "connection",
            "row-operations",
            "row-production",
            "nav-operations",
            "production-编辑",
            "server.example 22 deploy",
        )
    };
    for state in [
        "drawer", "new", "folder", "rename", "expanded", "hover", "menu", "delete", "failure",
        "deleting", "sort", "sorted", "search", "empty",
    ] {
        if state == "hover" {
            app.update_window(child, |_, w, cx| {
                w.hover(row, cx);
                w.render_frame(cx);
            })
            .unwrap();
            app.advance_clock(Duration::from_millis(180));
        }
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "drawer" => w.click("manager-actions", cx),
                "new" => w.click("新建文件夹", cx),
                "folder" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.right_click(nav, cx);
                }
                "rename" => menu_action(w, cx, "重命名"),
                "expanded" => {
                    w.press("escape", cx);
                    w.render_frame(cx);
                    w.click(group, cx);
                    w.render_frame(cx);
                    for expanded in [false, true] {
                        for down in [true, false] {
                            crate::visual::key_phase(w, cx, "enter", down);
                            assert_eq!(w.try_find(row).is_some(), expanded, "{group} down={down}");
                        }
                    }
                }
                "hover" => w.hover(edit, cx),
                "menu" => w.right_click(row, cx),
                "delete" => menu_action(w, cx, "删除"),
                "failure" => {
                    // Exercise the stale-item guard, then restore the original for retry.
                    let replace_name = |cx: &mut App, name: Value| {
                        view.update(cx, |ws, _| {
                            let items = if commands {
                                &mut ws.commands.templates
                            } else {
                                &mut ws.store.profiles
                            };
                            std::mem::replace(&mut items[0]["name"], name)
                        })
                    };
                    let saved = replace_name(cx, Value::from("changed"));
                    w.click("ok", cx);
                    replace_name(cx, saved);
                }
                "deleting" => w.click("ok", cx),
                "sort" => w.click("connection-sort", cx),
                "sorted" => w.click(
                    ("dropdown-option", if commands { 1usize } else { 2usize }),
                    cx,
                ),
                "search" => {
                    w.click("connection-sort", cx);
                    w.render_frame(cx);
                    w.render_frame(cx);
                    w.click(("dropdown-option", 0usize), cx);
                }
                "empty" => w.click(nav, cx),
                _ => unreachable!(),
            }
            if state != "hover" {
                park_mouse(w, cx);
            }
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        if matches!(state, "search" | "empty") {
            app.update_window(child, |_, w, cx| {
                w.render_frame(cx);
                if state == "search" {
                    w.click(group, cx);
                    w.render_frame(cx);
                }
                w.click("manager-search", cx);
                w.press("cmd-a", cx);
                w.input(
                    if state == "search" {
                        phrase
                    } else {
                        "no-match"
                    },
                    cx,
                );
                park_mouse(w, cx);
            })
            .unwrap();
            app.run_until_parked();
        }
        app.advance_clock(Duration::from_millis(320));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            match state {
                "drawer" => {
                    w.find("新建文件夹");
                }
                "new" | "rename" => {
                    w.find("manager-folder-editor");
                }
                "folder" | "menu" => {
                    w.find("popup-menu");
                }
                "delete" => {
                    w.find("cancel");
                    w.find("ok");
                }
                "failure" => {
                    w.find("manager-delete-error");
                }
                "deleting" => {
                    for id in ["cancel", "ok"] {
                        assert_eq!(w.find(id).disabled(), Some(true));
                    }
                    assert!(w.try_find("manager-delete-error").is_none());
                }
                "sort" => {
                    w.find(("dropdown-option", 6usize));
                }
                "sorted" => {
                    let first = if commands { "row-disk" } else { "row-staging" };
                    assert!(w.find(first).bounds().top() < w.find(row).bounds().top());
                }
                "search" => {
                    w.find(row);
                    assert!(w.try_find(group).is_none());
                }
                "empty" => {
                    w.find("manager-empty");
                }
                _ => {
                    w.find(row);
                }
            }
            capture(dir, &format!("manage-{name}-{state}"), w, cx);
            if state == "deleting" {
                w.close_all_dialogs(cx);
            }
        })
        .unwrap();
        app.run_until_parked();
    }
}
