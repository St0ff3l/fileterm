use crate::{Page, visual::open_workspace};
use gpui_kit::{Focusable, SharedString, px, size, test::TestWindowExt};

#[gpui_kit::test]
fn svn_rows_and_host_tree_share_the_repository_summary(cx: &mut gpui_kit::TestAppContext) {
    use serde_json::json;
    let (workspace, cx, root) = open_workspace(cx);
    let url = "https://svn.example.org:8443/docs";
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.store.profiles = vec![json!({"id":"repository","name":"Docs","type":"svn",
                "host":"svn.example.org","remotePath":url,"port":8443,"username":"demo"})];
            ws.store.preferences["maskConnectionAddresses"] = json!(false);
            ws.navigate(Page::Connections, cx);
        });
        w.render_frame(cx);
        let label = format!("Docs {url}");
        assert_eq!(w.find("row-repository").label(), Some(label.as_str()));
        w.click("manager-search", cx);
        w.input("8443/docs", cx);
        w.render_frame(cx);
        w.find("row-repository");
        workspace.update(cx, |ws, cx| {
            ws.store.preferences["maskConnectionAddresses"] = json!(true);
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("row-repository").is_none());
        workspace.update(cx, |ws, cx| {
            ws.store.preferences["maskConnectionAddresses"] = json!(false);
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            let rev = ws.sessions.snapshot["workspaceRevision"].as_u64().unwrap_or(0)+1;
            ws.sessions.apply(json!({
                "workspaceRevision":rev,
                "tabs":[{"id":"repo","profileId":"repository","sessionType":"svn","status":"connected"}],
                "sessions":{"repo":{"connected":true,"profileId":"repository"}}
            }),cx);
            ws.navigate(Page::Overview, cx);
        });
        w.render_frame(cx);
        assert!(w.find("host-repository").label().is_some_and(|label| label.contains(url)));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn group_selection_and_manager_layout_across_scales(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(797.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| ws.navigate(Page::Connections, cx));
        w.render_frame(cx);
        let group = workspace.read(cx).store.folders[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let nav = format!("nav-{group}");
        let child = workspace
            .read(cx)
            .store
            .profiles
            .iter()
            .find(|profile| profile["parentId"] == group)
            .unwrap()["id"]
            .as_str()
            .unwrap();
        let child_row = format!("row-{child}");
        let group_row = format!("row-{group}");
        assert!(w.try_find(child_row.clone()).is_none());
        for scale in [1., 1.25, 1.5] {
            w.set_scale_factor(scale);
            w.render_frame(cx);
            let card = w.find("manager-card").bounds();
            let search = w.find("manager-search").bounds();
            let header = w.find("manager-head").bounds();
            let row = w.find(group_row.clone()).bounds();
            let all = w.find("nav-").bounds();
            assert!((card.right() - search.right() - px(12.)).abs() <= px(1.));
            assert!((header.left() - card.left() - px(225.)).abs() <= px(1.));
            assert!((all.size.width - px(207.)).abs() <= px(1.));
            assert!((all.top() - card.top() - px(13.)).abs() <= px(1.));
            assert!((row.top() - header.bottom()).abs() <= px(1.));
            assert!((row.size.height - px(36.)).abs() <= px(1.));
        }
        w.click(group_row, cx);
        assert!(w.try_find(child_row.clone()).is_some());
        w.press("space", cx);
        assert!(w.try_find(child_row.clone()).is_some());
        w.press("enter", cx);
        assert!(w.try_find(child_row.clone()).is_none());
        w.click(nav.clone(), cx);
        assert_eq!(w.find(nav).selected(), Some(true));
        assert_eq!(w.find("nav-").selected(), Some(false));
        assert!(w.try_find(child_row).is_some());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn context_menu_tracks_group_and_profile_actions_and_escape(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let (folder, profile) = cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Connections, cx));
        w.render_frame(cx);
        let store = &view.read(cx).store;
        let group = store.folders[0]["id"].as_str().unwrap();
        let child = store
            .profiles
            .iter()
            .find(|p| p["parentId"] == group)
            .unwrap()["id"]
            .as_str()
            .unwrap();
        let folder = format!("row-{group}");
        let profile = format!("row-{child}");
        w.right_click(folder.clone(), cx);
        (folder, profile)
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = view.read(cx).zh;
        let menu = w.within("popup-menu");
        assert!(
            menu.try_find_by_label(crate::tr(zh, "重命名", "Rename"))
                .is_some()
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "连接", "Connect"))
                .is_none()
        );
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(folder, cx);
        w.render_frame(cx);
        w.right_click(profile.clone(), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = view.read(cx).zh;
        let menu = w.within("popup-menu");
        assert!(
            menu.try_find_by_label(crate::tr(zh, "连接", "Connect"))
                .is_some()
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "复制并编辑", "Copy and edit"))
                .is_some()
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "重命名", "Rename"))
                .is_none()
        );
        w.press("escape", cx);
    });
    // GPUI dismisses the popup and restores focus on the following tick.
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(profile).is_some());
        assert!(w.try_find("popup-menu").is_none());
    });
    cx.run_until_parked();
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn standalone_search_folder_draft_and_escape_are_isolated_from_embedded_manager(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            ws.open_manager_window(Page::Connections, w, cx);
        });
        w.render_frame(cx);
        w.click("manager-search", cx);
        w.input("main-filter", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let child = ws.read(cx).forms[0].handle.unwrap();
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                let page = Page::Connections;
                let group = ws.read(cx).store.folders[0]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                assert_eq!(w.find("manager-footer").bounds().size.height, px(32.));
                assert_eq!(w.find("manager-active-folder").label(), Some("全部连接"));
                w.click(format!("nav-{group}"), cx);
                w.render_frame(cx);
                assert_eq!(
                    w.find("manager-active-folder").label(),
                    ws.read(cx).store.folders[0]["name"].as_str()
                );
                w.click("manager-search", cx);
                w.input("child-filter", cx);
                let other = ws.read(cx).manager_at(page, child);
                assert_eq!(other.search.read(cx).value().as_ref(), "child-filter");
                assert_eq!(other.active, group);
                assert_ne!(other.search, ws.read(cx).manager.search);
                w.click("manager-actions", cx);
                assert!(ws.read(cx).manager_at(page, child).drawer);
                assert!(!ws.read(cx).manager.drawer);
                w.click("新建文件夹", cx);
                w.input("cancelled", cx);
                assert!(ws.read(cx).manager_at(page, child).editing.is_some());
                assert!(ws.read(cx).manager.editing.is_none());
                w.press("escape", cx);
                w.render_frame(cx);
                assert!(ws.read(cx).manager_at(page, child).editing.is_none());
                w.click("manager-close", cx);
            })
            .unwrap();
        let view = ws.read(cx);
        assert!(view.manager.active.is_empty());
        assert_eq!(view.manager.search.read(cx).value().as_ref(), "main-filter");
        assert!(view.store.folders.iter().all(|f| f["name"] != "cancelled"));
        assert!(!view.manager_live(Page::Connections, child));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn create_folder_and_switch_between_managers(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        workspace.update(cx, |view, cx| view.navigate(Page::Connections, cx));
        w.render_frame(cx);
        let card = w.find("manager-card").bounds();
        let search = w.find("manager-search").bounds();
        let header = w.find("manager-head").bounds();
        let all = w.find("nav-");
        let fab = w.find("manager-actions").bounds();
        assert_eq!(search.size.height, px(36.));
        assert_eq!(card.top() - search.bottom(), px(16.));
        assert_eq!(header.size.height, px(34.));
        assert_eq!(all.bounds().size.height, px(40.));
        assert_eq!(all.selected(), Some(true));
        assert_eq!(fab.size.width, px(42.));
        assert_eq!(card.right() - fab.right(), px(21.));
        assert_eq!(card.bottom() - fab.bottom(), px(21.));
        let folder = workspace.read(cx).store.folders[0]["id"].as_str().unwrap();
        assert_eq!(
            w.find(SharedString::from(format!("row-{folder}")))
                .bounds()
                .size
                .height,
            px(36.)
        );
        w.click("manager-actions", cx);
        assert_eq!(w.find("manager-actions").bounds().size.width, px(32.));
        assert_eq!(w.find("新建文件夹").bounds().size.height, px(26.));
        w.click("新建文件夹", cx);
        assert_eq!(workspace.read(cx).manager.editing.as_deref(), Some(""));
        w.input("staging", cx);
        assert_eq!(
            workspace
                .read(cx)
                .manager
                .folder_input
                .read(cx)
                .value()
                .as_ref(),
            "staging"
        );
        w.press("enter", cx);
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(workspace.read(cx).manager.editing.is_none());
        let folder = workspace
            .read(cx)
            .store
            .folders
            .iter()
            .find(|row| row["name"] == "staging")
            .unwrap();
        let id = folder["id"].as_str().unwrap().to_owned();
        w.click(SharedString::from(format!("nav-{id}")), cx);
        assert_eq!(workspace.read(cx).manager.active, id);
        w.click("manager-search", cx);
        w.input("web", cx);
        workspace.update(cx, |view, cx| {
            view.manager.set_locale(Page::Connections, w, cx, false);
            view.navigate(Page::Commands, cx);
        });
        w.render_frame(cx);
        assert!(workspace.read(cx).commands.controls.active.is_empty());
        workspace.update(cx, |view, cx| view.navigate(Page::Connections, cx));
        w.render_frame(cx);
        assert_eq!(workspace.read(cx).manager.active, id);
        assert_eq!(
            workspace.read(cx).manager.search.read(cx).value().as_ref(),
            "web"
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn standalone_managers_do_not_navigate_the_main_window(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.open_manager_window(Page::Connections, w, cx);
            ws.open_manager_window(Page::Commands, w, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| ws.open_manager_window(Page::Commands, w, cx));
        assert_eq!(workspace.read(cx).forms.len(), 2);
        for (page, action) in [
            (Page::Connections, "新建连接"),
            (Page::Commands, "新建命令"),
        ] {
            let child = workspace.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("manager-search", cx);
                    let search = workspace.read(cx).manager_at(page, child).search.clone();
                    assert!(search.focus_handle(cx).is_focused(w));
                    w.input("filter", cx);
                    w.render_frame(cx);
                    assert_eq!(search.read(cx).value().as_ref(), "filter");
                    assert!(search.focus_handle(cx).is_focused(w));
                    w.click("manager-actions", cx);
                    assert!(w.try_find(action).is_some());
                    w.click("manager-close", cx);
                })
                .unwrap();
        }
        assert!(workspace.read(cx).forms.is_empty());
        assert!(workspace.read(cx).page == Page::Overview);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn sort_follows_its_library_between_windows_without_sharing_filters(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    let page = Page::Connections;
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(page, cx);
            ws.open_manager_window(page, w, cx);
        });
        w.render_frame(cx);
        w.click("manager-search", cx);
        w.input("filter", cx);
    });
    cx.run_until_parked();
    let child = cx.update(|_, cx| view.read(cx).forms[0].handle.unwrap());
    let select = |w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, index: usize| {
        w.render_frame(cx);
        w.click("connection-sort", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        let option = w.find(("dropdown-option", index)).bounds();
        assert!(
            option.size.width > px(100.) && option.size.width < px(144.),
            "{option:?}"
        );
        w.find("dropdown-focus-inset");
        w.click(("dropdown-option", index), cx);
    };
    cx.update(|_, cx| child.update(cx, |_, w, cx| select(w, cx, 2)).unwrap());
    cx.run_until_parked();
    cx.update(|w, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.manager.sort.preference(), "name-desc");
        assert!(ws.commands.controls.sort.manual());
        assert!(
            ws.manager_at(page, child)
                .search
                .read(cx)
                .value()
                .is_empty()
        );
        assert_eq!(ws.manager.search.read(cx).value().as_ref(), "filter");
        select(w, cx, 3);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.manager_at(page, child).sort.preference(), "host-asc");
        assert_eq!(
            super::app_get_ui_state_item(ws.store.app.clone(), super::Manager::sort_key(page))
                .unwrap()
                .as_deref(),
            Some("host-asc")
        );
        child
            .update(cx, |_, w, cx| w.click("manager-close", cx))
            .unwrap();
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn manager_drawer_wraps_inside_narrow_windows(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.open_manager_window(Page::Connections, w, cx)
        })
    });
    cx.run_until_parked();
    let child = cx.update(|_, cx| view.read(cx).forms[0].handle.unwrap());
    for width in [1040., 760., 640.] {
        cx.simulate_window_resize(child, size(px(width), px(680.)));
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("manager-actions", cx);
                    w.render_frame(cx);
                })
                .unwrap()
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let table = w.find("manager-head").bounds();
                    let drawer = w.find("manager-drawer").bounds();
                    let search = w.find("manager-search").bounds();
                    assert_eq!(table.top(), px(48.));
                    assert_eq!(
                        search.right() + px(24.),
                        w.find("manager-close").bounds().left()
                    );
                    assert!(search.size.width > px(width - 220.));
                    let trigger = w.find("manager-actions").bounds();
                    assert_eq!(drawer.right(), px(width - 20.));
                    assert!(drawer.left() >= table.left() + px(19.));
                    let mut top = None;
                    for name in [
                        "导入连接",
                        "导入文件夹",
                        "导出连接",
                        "新建文件夹",
                        "新建连接",
                    ] {
                        let item = w.find(name).bounds();
                        assert!(
                            item.left() >= drawer.left() && item.right() <= trigger.left(),
                            "{width} {name} {item:?} {drawer:?}"
                        );
                        if width >= 760. {
                            assert_eq!(*top.get_or_insert(item.top()), item.top(), "{width}");
                        }
                    }
                    w.click("manager-actions", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("导出连接").is_none());
                })
                .unwrap()
        });
    }
    cx.update(|_, cx| {
        child
            .update(cx, |_, w, cx| w.click("manager-close", cx))
            .unwrap()
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}
