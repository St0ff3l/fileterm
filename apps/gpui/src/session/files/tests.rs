use super::{is_folder, item_path, parent_path, unavailable};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

pub(super) fn settle_panel(w: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    w.render_frame(cx);
    cx.background_executor()
        .advance_clock(super::loading::WORKSPACE_SWITCH);
    w.render_frame(cx);
    assert!(w.try_find("workspace-loading").is_none());
}

#[gpui_kit::test]
fn file_workspace_masks_switches_and_blocks_rows_until_ready(cx: &mut gpui_kit::TestAppContext) {
    use std::time::Duration;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let tick = |cx: &mut gpui_kit::VisualTestContext, ms| {
        cx.cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.try_find("workspace-loading").is_some()
        })
    };
    cx.update(|w, cx| crate::visual::connected_workspace(&ws, w, cx));
    assert!(tick(cx, 239));
    cx.update(|w, cx| {
        assert_eq!(
            w.find("workspace-loading").bounds(),
            w.find("file-panes").bounds()
        );
        w.click(("remote-item", 0usize), cx);
        assert_ne!(w.find(("remote-item", 0usize)).selected(), Some(true));
    });
    assert!(!tick(cx, 1));
    cx.update(|w, cx| w.click("file-tab-files", cx));
    assert!(!tick(cx, 0));
    cx.update(|w, cx| w.click("file-tab-commands", cx));
    assert!(tick(cx, 120));
    cx.update(|w, cx| w.click("file-tab-tunnels", cx));
    assert!(tick(cx, 179));
    assert!(!tick(cx, 1));
    cx.update(|w, cx| w.click("file-tab-files", cx));
    assert!(!tick(cx, 180));
    cx.update(|w, cx| {
        w.click(("tab", 0usize), cx);
        assert!(w.try_find("file-panes").is_none());
        w.click(("tab", 1usize), cx);
    });
    assert!(tick(cx, 239));
    assert!(!tick(cx, 1));
    cx.update(|_, cx| {
        ws.update(cx, |ws, cx| {
            ws.sessions
                .tabs
                .iter_mut()
                .find(|tab| tab["id"] == "terminal-demo")
                .unwrap()["status"] = json!("connecting");
            cx.notify();
        });
    });
    assert!(tick(cx, 500));
    cx.update(|_, cx| {
        ws.update(cx, |ws, cx| {
            ws.sessions
                .tabs
                .iter_mut()
                .find(|tab| tab["id"] == "terminal-demo")
                .unwrap()["status"] = json!("connected");
            ws.sessions.snapshot["sessions"]["terminal-demo"]["remoteFilesLoading"] = json!(true);
            cx.notify();
        });
    });
    assert!(tick(cx, 0));
    assert!(tick(cx, 500));
    cx.update(|w, cx| {
        assert!(w.try_find("remote-loading").is_none());
        assert!(w.try_find("local-loading").is_none());
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["remoteFilesLoading"] = json!(false);
            cx.notify();
        });
    });
    assert!(!tick(cx, 0));
    cx.update(|w, cx| {
        assert!(w.try_find("remote-loading").is_none());
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["remoteFilesLoading"] = json!(true);
            cx.notify();
        });
    });
    // The delayed startup CWD replay must not flash a second, right-only cover.
    assert!(!tick(cx, 0));
    assert!(!tick(cx, 240));
    cx.update(|w, cx| {
        assert!(w.try_find("remote-loading").is_none());
        assert!(w.try_find(("remote-item", 0usize)).is_some());
        ws.update(cx, |ws, cx| {
            let session = &mut ws.sessions.snapshot["sessions"]["terminal-demo"];
            session["remotePath"] = json!("/homes/demo");
            session["shellCwd"] = json!("/volume1/homes/demo");
            session["remoteFilesLoading"] = json!(false);
            cx.notify();
        });
        w.render_frame(cx);
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["remoteFilesLoading"] = json!(true);
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("remote-loading").is_none());
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["shellCwd"] = json!("/tmp");
            cx.notify();
        });
    });
    assert!(!tick(cx, 0));
    cx.update(|w, _| {
        assert!(w.try_find("remote-loading").is_some());
        assert!(w.try_find("local-loading").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

pub(super) fn fixture_panel(
    ws: &gpui_kit::Entity<super::Workspace>,
    w: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> gpui_kit::Entity<super::Panel> {
    use gpui_kit::prelude::*;
    ws.update(cx, |ws, cx| {
        let snapshot: serde_json::Value =
            serde_json::from_str(include_str!("../fixture.json")).unwrap();
        ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
        ws.sessions.apply(snapshot, cx);
        let id = "terminal-demo";
        ws.sessions.active = Some(id.into());
        let owner = cx.weak_entity();
        let session = &ws.sessions.snapshot["sessions"][id];
        cx.new(|cx| {
            let mut panel = super::Panel::new(owner, ws, id, session, w, cx);
            panel.sync(ws, session, w, cx);
            panel
        })
    })
}

#[gpui_kit::test]
fn combined_cover_waits_for_both_listings_but_not_an_unavailable_pane(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        fixture_panel(&ws, w, cx).update(cx, |panel, _| {
            panel.local.loading = true;
            panel.remote.loading = true;
            assert!(panel.workspace_cover(true, false));
            panel.remote.loading = false;
            assert!(panel.workspace_cover(false, false));
            panel.local.loading = false;
            assert!(!panel.workspace_cover(false, false));
            panel.remote.loading = true;
            assert!(!panel.workspace_cover(false, false));
            assert!(panel.workspace_cover(false, true));
            panel.remote_state = Some("Disconnected".into());
            assert!(!panel.workspace_cover(false, false));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn basename_filters_distinguish_globs_regex_and_literals() {
    use super::model::Filter;
    let matches =
        |mode: Filter, query: &str, name: &str| mode.matcher(query).unwrap().is_match(name);
    assert!(matches(Filter::Text, ".CONF", "server.conf.backup"));
    assert!(!matches(Filter::Text, ".conf", "nginx-conf"));
    assert!(matches(Filter::Glob, "*.t?t", "report.txt"));
    assert!(!matches(Filter::Glob, "*.txt", "report.txt.bak"));
    assert!(matches(Filter::Regex, r"^app-\d+$", "APP-42"));
    assert!(matches(Filter::Regex, "[invalid", "[invalid rule"));
}

#[gpui_kit::test]
fn file_fields_escape_restores_path_and_clears_only_the_active_filter(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&ws, w, cx);
        settle_panel(w, cx);
        let original = w.find("local-path").value().unwrap().to_owned();
        w.click("local-path", cx);
        w.input("draft", cx);
        w.render_frame(cx);
        assert_ne!(w.find("local-path").value(), Some(original.as_str()));
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(w.find("local-path").value(), Some(original.as_str()));
        for id in ["local-filter", "remote-filter"] {
            w.click(id, cx);
            w.input("demo", cx);
            w.render_frame(cx);
            assert_eq!(w.find(id).value(), Some("demo"));
        }
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(
            w.find("remote-filter")
                .value()
                .unwrap_or_default()
                .is_empty()
        );
        assert_eq!(w.find("local-filter").value(), Some("demo"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn split_panes_navigation_sort_and_selection(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(797.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            let snapshot: serde_json::Value =
                serde_json::from_str(include_str!("../fixture.json")).unwrap();
            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
        });
        settle_panel(w, cx);
        let local = w.find(("local-column", 0usize)).bounds();
        let remote = w.find(("remote-column", 0usize)).bounds();
        assert_eq!(local.size.width, px(300.));
        assert_eq!(remote.top(), local.top());
        assert_eq!(remote.left() - local.right(), px(6.));
        assert_eq!(
            w.find(("remote-item", 0usize)).bounds().size.height,
            px(24.)
        );
        assert_eq!(w.find(("local-item", 0usize)).label(), Some(".."));
        assert_eq!(w.find(("remote-item", 0usize)).label(), Some("backup"));
        assert_eq!(w.find("remote-follow").selected(), Some(true));
        w.click(("remote-item", 0usize), cx);
        assert_eq!(w.find(("remote-item", 0usize)).selected(), Some(true));
        w.click(("remote-column", 0usize), cx);
        assert_ne!(w.find(("remote-item", 0usize)).label(), Some("backup"));
        w.click("remote-filter-*?", cx);
        assert_eq!(w.find("remote-filter-*?").selected(), Some(true));
        assert_eq!(w.find("local-filter-Aa").selected(), Some(true));
        w.click("file-tab-tunnels", cx);
        assert_eq!(w.find("file-tab-tunnels").selected(), Some(true));
        w.click("file-tab-files", cx);
        assert_eq!(w.find("file-tab-files").selected(), Some(true));
        settle_panel(w, cx);
        let before = w.find(("remote-column", 0usize)).bounds().size.width;
        w.click(("remote-resize", 0usize), cx);
        w.press("right", cx);
        w.render_frame(cx);
        let after = w.find(("remote-column", 0usize)).bounds().size.width;
        assert!((f32::from(after - before) - 10.).abs() < 1.1);
        let layout =
            super::columns::Columns::load(workspace.read(cx), "id0", "remote-files", 6, cx);
        assert!((layout.values.unwrap()[0] - f32::from(after)).abs() < 1.1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn shared_split_drag_survives_switching_from_files_to_commands_and_back(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{point, px, size};
    assert_eq!(super::file_columns(300.), (140., 140., 174.));
    assert_eq!(super::file_columns(415.), (140., 235., 174.));
    assert_eq!(super::file_columns(416.), (180., 180., 230.));
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(860.)));
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            let mut snapshot: serde_json::Value =
                serde_json::from_str(include_str!("../fixture.json")).unwrap();
            snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("5");
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
            cx.notify();
        });
        settle_panel(w, cx);
        let file = w.find("file-split-resizer").bounds().center();
        w.drag(file, file + point(px(54.), px(0.)), cx);
        w.render_frame(cx);
        assert!((ws.read(cx).panel_layout().width - 354.).abs() < 1.1);
        assert!((w.find(("local-column", 0usize)).bounds().size.width - px(354.)).abs() < px(1.1));
        w.click("file-tab-commands", cx);
        settle_panel(w, cx);
        let cmd = w.find("cmd-resize").bounds().center();
        assert!((cmd.x - file.x - px(54.)).abs() < px(1.1));
        w.drag(cmd, cmd - point(px(30.), px(0.)), cx);
        w.render_frame(cx);
        assert!((ws.read(cx).panel_layout().width - 324.).abs() < 1.1);
        w.click("file-tab-files", cx);
        w.render_frame(cx);
        assert!((w.find(("local-column", 0usize)).bounds().size.width - px(324.)).abs() < px(1.1));
        w.click("file-tab-commands", cx);
        w.render_frame(cx);
        assert!((w.find("cmd-resize").bounds().center().x - cmd.x + px(30.)).abs() < px(1.1));
    });
    cx.run_until_parked();
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn archive_menu_rechecks_session_and_preserves_download_format(cx: &mut gpui_kit::TestAppContext) {
    use super::{Operation, Side::Remote};
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        fixture_panel(&ws, w, cx).update(cx, |panel, _| {
            let path = panel
                .remote
                .items
                .iter()
                .find(|e| e.regular())
                .unwrap()
                .path
                .clone();
            let download = |panel: &super::Panel, format| {
                panel.transfer_operation(Remote, vec![path.clone()], "target".into(), format)
            };
            for gzip in [false, true] {
                assert!(matches!(download(panel, Some(gzip)),
                    Some(Operation::Archive(Remote, paths, directory, compressed))
                    if compressed == gzip && paths.as_slice() == std::slice::from_ref(&path) && directory == "target"));
            }
            panel.root = true;
            assert!(download(panel, Some(false)).is_none());
            assert!(matches!(
                download(panel, None),
                Some(Operation::Transfer(_))
            ));
            panel.root = false;
            panel.shell_integration = false;
            assert!(download(panel, Some(true)).is_none());
            panel.shell_integration = true;
            panel.ssh = false;
            assert!(download(panel, Some(false)).is_none());
            panel.ssh = true;
            panel.remote.loading = true;
            assert!(download(panel, Some(true)).is_none());
            assert!(download(panel, None).is_none());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn file_context_menu_disables_single_item_edits_for_a_batch(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1500.), gpui_kit::px(920.)));
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.sessions.apply(
                serde_json::from_str(include_str!("../fixture.json")).unwrap(),
                cx,
            );
            ws.sessions.active = Some("terminal-demo".into());
        });
        settle_panel(w, cx);
        w.click(("remote-item", 0usize), cx);
        w.press("ctrl-a", cx);
        w.render_frame(cx);
        assert_eq!(w.find(("remote-item", 1usize)).selected(), Some(true));
        w.right_click(("remote-item", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = ws.read(cx).zh;
        let menu = w.within("popup-menu");
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "打开", "Open")).disabled(),
            None
        );
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "重命名", "Rename"))
                .disabled(),
            Some(true)
        );
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "文件权限...", "Permissions..."))
                .disabled(),
            Some(true)
        );
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "删除", "Delete"))
                .disabled(),
            None
        );
        use gpui_kit::test::{TestEventExt, TestQueryExt};
        for title in [
            crate::tr(zh, "下载", "Download"),
            crate::tr(zh, "压缩下载", "Compressed Download"),
        ] {
            let target = w
                .find_all_by_role(gpui_kit::Role::MenuItem)
                .into_iter()
                .find(|e| e.label().is_some_and(|s| s.starts_with(title)))
                .unwrap()
                .bounds()
                .center();
            w.pointer_move(target, None, cx);
            w.render_frame(cx);
        }
        for label in [
            crate::tr(zh, "选择位置…", "Choose Destination…"),
            crate::tr(zh, "当前本地目录", "Current Local Folder"),
            crate::tr(zh, "系统下载目录", "Downloads Folder"),
        ] {
            w.find_by_label(label);
        }
        w.press("escape", cx);
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn keyboard_cut_is_not_a_cross_pane_move_and_escape_clears_the_clipboard(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{KeyDownEvent, Keystroke, component::WindowExt};
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let panel = fixture_panel(&ws, w, cx);
        panel.update(cx, |panel, cx| {
            let press = |key: &'static str| KeyDownEvent {
                keystroke: Keystroke::parse(key).unwrap(),
                is_held: false,
                prefer_character_input: false,
            };
            panel.local.replace("fixture".into(), &[], false, w, cx);
            panel.focus.focus(w, cx);
            panel.keys(&press("ctrl-a"), w, cx);
            let count = panel.remote.picked().len();
            assert!(count > 1);
            panel.keys(&press("ctrl-alt-x"), w, cx);
            assert!(panel.clipboard.is_none());
            panel.keys(&press("ctrl-x"), w, cx);
            assert!(matches!(panel.clipboard, Some((super::Remote, true, _))));
            panel.active = super::Local;
            panel.keys(&press("ctrl-v"), w, cx);
            assert!(matches!(panel.feedback, Some(Err(_))));
            assert!(panel.clipboard.is_some() && !panel.busy && !w.has_active_dialog(cx));
            panel.keys(&press("escape"), w, cx);
            assert!(panel.clipboard.is_none() && panel.feedback.is_none());
            panel.active = super::Remote;
            panel.busy = true;
            panel.keys(&press("delete"), w, cx);
            assert!(!w.has_active_dialog(cx));
            panel.busy = false;
            panel
                .remote
                .path_input
                .update(cx, |input, cx| input.focus(w, cx));
            panel.keys(&press("ctrl-c"), w, cx);
            assert!(panel.clipboard.is_none());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn file_scope_changes_on_disconnect_reconnect_and_reused_path(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let panel = fixture_panel(&ws, w, cx);
        let before = panel.update(cx, |p, _| {
            p.remote.select(0, Default::default());
            p.clipboard = Some((super::Remote, true, p.remote.picked()));
            p.file_scope()
        });
        for (connected, revision, mode) in
            [(false, 1, "user"), (true, 2, "user"), (true, 2, "root")]
        {
            ws.update(cx, |ws, cx| {
                let session = &mut ws.sessions.snapshot["sessions"]["terminal-demo"];
                session["connected"] = connected.into();
                session["aiSessionRevision"] = revision.into();
                session["fileAccessMode"] = mode.into();
                let session = session.clone();
                panel.update(cx, |p, cx| {
                    let old = p.file_scope();
                    p.sync(ws, &session, w, cx);
                    assert!(p.file_scope() != before && p.file_scope() != old);
                    assert!(p.clipboard.is_none() && p.remote.selected.is_empty());
                    if !connected {
                        assert!(p.remote.items.is_empty());
                    }
                });
            });
        }
        panel.update(cx, |p, cx| {
            let scope = p.file_scope();
            let path = p.remote.path.clone();
            p.remote.replace(
                path,
                &[json!({"name":"different.txt","type":"file"})],
                false,
                w,
                cx,
            );
            assert!(p.file_scope() != scope);
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn sorting_preserves_parent_numeric_order_and_removes_hidden_cursor(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let panel = fixture_panel(&ws, w, cx);
        panel.update(cx, |p, cx| {
            let f = &mut p.remote;
            f.replace(
                "/srv".into(),
                &[
                    json!({"name":"log10.txt","type":"file","size":"1 MB"}),
                    json!({"name":"log2.txt","type":"file","size":"1 MB"}),
                    json!({"name":"images","type":"folder"}),
                    json!({"name":"..","type":"folder"}),
                ],
                false,
                w,
                cx,
            );
            assert_eq!(f.visible, vec![3, 2, 1, 0]);
            f.sort = Some((1, true));
            f.rebuild();
            assert_eq!(f.visible, vec![3, 2, 1, 0]);
            f.sort = Some((2, true));
            f.rebuild();
            assert_eq!(f.visible, vec![3, 1, 0, 2]);
            f.select(1, Default::default());
            f.select(
                3,
                gpui_kit::Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!(f.picked().len(), 3);
            f.query = "log10".into();
            f.rebuild();
            assert_eq!(f.visible, vec![3, 0]);
            assert!(f.cursor.is_none() && f.anchor.is_none());
            assert_eq!(f.picked().len(), 1);
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn paths_use_remote_separators_and_folder_contract() {
    let folder = json!({"type":"folder","name":"folder name","size":"--"});
    assert!(is_folder(&folder));
    assert_eq!(item_path(&folder, "/").as_deref(), Some("/folder name"));
    assert_eq!(parent_path("/"), "/");
    assert_eq!(parent_path("/srv/docs/"), "/srv");
    assert_eq!(parent_path(r"/a\b/c"), r"/a\b");
    assert_eq!(parent_path("."), "..");
    assert!(unavailable(&json!({"connected":false}), true).is_some());
    assert_eq!(
        unavailable(
            &json!({"connected":true,"sftpUnavailableReason":"offline"}),
            true
        ),
        Some("offline")
    );
}

#[gpui_kit::test]
fn remote_listing_and_unavailable_state(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.sessions.active = Some("offline".into());
            ws.sessions.tabs =
                vec![json!({"id":"offline","sessionType":"sftp","status":"connected"})];
            ws.sessions.snapshot = json!({"sessions":{"offline":{
                "connected":true,"remotePath":"/","remoteFiles":[
                    {"name":"docs","type":"folder","path":"/docs"},
                    {"name":"demo.txt","type":"file","path":"/demo.txt","size":"2 KB"}
                ]
            }}});
            cx.notify();
        });
        settle_panel(w, cx);
        w.click(("remote-item", 0usize), cx);
        assert!(w.try_find(("remote-item", 1usize)).is_some());
        workspace.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["offline"]["connected"] = false.into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("remote-state").is_some());
        assert!(w.try_find(("remote-item", 0usize)).is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

impl super::Workspace {
    pub(crate) fn preview_file_dialog(
        ws: &gpui_kit::Entity<Self>,
        name: &str,
        w: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> impl Sized + use<> {
        use super::{Entry, Operation, Remote, actions::Change};
        let panel = fixture_panel(ws, w, cx);
        panel.update(cx,|p,cx|{
            p.ssh=true;
            let (dir, file) = match name {
                "file-permissions" => ("/srv/app/bin", "deploy.sh"),
                "rename-file" => ("/srv/config", "production.yaml"),
                _ => ("/home/demo", "demo.txt"),
            };
            p.remote.path=dir.into();
            let item=Entry::parse(Remote,dir,&json!({"type":"file","name":file,"permission":"754","ownerGroup":"deploy:ops"})).unwrap();
            match name{
                "file-conflict"=>{
                    p.local.replace("fixture".into(),&[json!({"name":"production.yaml","path":"fixture/production.yaml"})],false,w,cx);
                    p.remote.replace("/source".into(),&[json!({"name":"production.yaml","type":"file"})],false,w,cx);
                    p.confirm_clipboard(Remote,vec![p.remote.items[0].clone()],w,cx);
                }
                "file-permissions"=>p.permissions(Remote,item,w,cx),
                "new-file"|"rename-file"=>p.edit_name(Remote,(name=="rename-file").then_some(item),false,w,cx),
                "delete-confirm"=>p.confirm("删除文件","确定要删除 demo.txt 吗？".into(),Operation::Change(Remote,vec![Change::Delete(item)]),true,w,cx),
                "bookmarks"|"bookmarks-saved"=>{
                    p.remote.path=if name=="bookmarks-saved"{"/srv/config"}else{"/srv/projects"}.into();
                    p.remote.bookmarks=["config","backups"].map(|dir|json!({"name":dir,"type":"folder","path":format!("/srv/{dir}"),"id":dir,"scope":p.scope(Remote)})).to_vec();
                    p.show_bookmarks(Remote,w,cx);
                }
                _=>p.preview_access(name,w,cx)
            }
        });
        panel
    }
}
