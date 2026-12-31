use super::{Board, LOCAL, Value, Workspace, json, local};
use crate::Page;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{App, Entity, TestAppContext, Window, px, size};

fn open(ws: &Entity<Workspace>, w: &mut Window, cx: &mut App) -> Entity<Board> {
    ws.update(cx, |ws, cx| {
        ws.sessions.apply(
            serde_json::from_str(include_str!("../../fixture.json")).unwrap(),
            cx,
        );
        ws.sessions.active = None;
        // Keep the synthetic snapshot. navigate() would also fetch the unrelated
        // library queue on Tokio and race the GPUI test scheduler.
        ws.sessions.select_local(crate::Page::Transfers);
        ws.page = crate::Page::Transfers;
        cx.notify();
    });
    w.render_frame(cx);
    assert!(w.try_find("sidebar-material-dashboard").is_none());
    ws.read(cx).sessions.transfer.clone().unwrap()
}

#[gpui_kit::test]
fn transfer_from_sidebar_returns_in_place_after_visiting_queue(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    let board = cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("sidebar-app-transfer", cx);
        w.render_frame(cx);
        let state = ws.read(cx);
        assert!(state.tool_from_home(Page::Transfers));
        assert_eq!(state.sessions.order.len(), 1);
        assert!(w.try_find("nav").is_none());
        state.sessions.transfer.clone().unwrap()
    });
    cx.run_until_parked();
    for width in [1280., 760.] {
        cx.simulate_resize(size(px(width), px(820.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let back = w.find("tool-back-home").bounds();
            let divider = w.find("transfer-divider").bounds();
            let title = w.find("transfer-title").bounds();
            let policy = w.find("copy-policy").bounds();
            assert_eq!(back.left(), px(24.));
            assert_eq!(back.size.height, px(28.));
            assert_eq!(divider.size, size(px(1.), px(18.)));
            assert_eq!(divider.left() - back.right(), px(8.));
            assert_eq!(title.left() - divider.right(), px(8.));
            assert_eq!(policy.top(), back.top());
            assert_eq!(
                w.find(("transfer-side", 0usize)).bounds().top() - back.bottom(),
                px(8.)
            );
        });
    }
    cx.update(|w, cx| {
        let b = board.read(cx);
        assert!(b.active.is_none());
        assert!(
            b.ends
                .iter()
                .all(|e| e.id == LOCAL && e.files.path == "fixture")
        );
        for e in &b.ends {
            let parent = &e.files.items[0];
            assert_eq!(parent.name, "..");
            assert_eq!(parent.size, "-");
            assert!(!parent.regular());
        }
        w.click("transfer-queue", cx);
        w.render_frame(cx);
        w.click("back-to-transfer", cx);
        w.render_frame(cx);
        assert!(ws.read(cx).sessions.transfer.as_ref() == Some(&board));
        w.click("tool-back-home", cx);
        w.render_frame(cx);
        let state = ws.read(cx);
        assert!(state.page == Page::Overview);
        assert_eq!(state.sessions.order.len(), 1);
        assert!(!state.tool_from_home(Page::Transfers));
        assert!(state.sessions.transfer.is_none());
        assert!(w.try_find("transfer-title").is_none());
        assert!(w.try_find("nav").is_some());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_source_uses_opening_path_until_manually_reselected(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    let board = cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.sessions.apply(
                serde_json::from_str(include_str!("../../fixture.json")).unwrap(),
                cx,
            );
            ws.sessions.active = Some("terminal-demo".into());
            ws.open_tool_tab(Page::Transfers, cx);
            ws.sessions.snapshot["sessions"]["terminal-demo"]["remotePath"] = json!("/new");
        });
        w.render_frame(cx);
        assert!(w.try_find("tool-back-home").is_none());
        assert!(w.try_find("transfer-divider").is_none());
        assert_eq!(w.find("transfer-title").bounds().left(), px(24.));
        ws.read(cx).sessions.transfer.clone().unwrap()
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            let left = &mut b.ends[0];
            assert_eq!(left.id, "terminal-demo");
            assert_eq!(left.request, 1);
            assert_eq!(left.files.path, "/home/demo");
            assert_eq!(left.draft(false, cx), left.files.path);
            assert!(b.active.is_none());
            left.files.query = "old host".into();
            left.files.filter = super::super::model::Filter::Glob;
            b.choose(0, LOCAL.to_owned(), w, cx);
            assert!(b.ends[0].files.query.is_empty());
            assert_eq!(b.ends[0].files.filter, super::super::model::Filter::Text);
            b.choose(0, "terminal-demo".into(), w, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let b = board.read(cx);
        assert_eq!(b.ends[0].files.path, "/new");
        assert_eq!(b.ends[1].id, LOCAL);
        assert_eq!(b.active, Some(0));
        // Opening the singleton from home adds a return action without
        // replaying the saved opening path or replacing the current board.
        ws.update(cx, |ws, cx| ws.switch_tab(0, w, cx));
        w.render_frame(cx);
        w.click("sidebar-app-transfer", cx);
        w.render_frame(cx);
        assert!(ws.read(cx).sessions.transfer.as_ref() == Some(&board));
        assert_eq!(board.read(cx).ends[0].files.path, "/new");
        w.click("tool-back-home", cx);
        w.render_frame(cx);
        let s = &ws.read(cx).sessions;
        assert!(
            s.transfer.is_none()
                && s.transfer_source.is_none()
                && s.transfer_initial_path.is_none()
        );
        assert!(s.tabs.iter().any(|t| t["id"] == "terminal-demo"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_saved_local_directory_applies_only_to_the_left_side(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_tool_tab(Page::Transfers, cx);
            ws.sessions.transfer_initial_path = Some("fixture/subfolder".into());
        });
        w.render_frame(cx);
        ws.read(cx).sessions.transfer.clone().unwrap()
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let b = board.read(cx);
        assert!(b.ends.iter().all(|e| e.id == LOCAL));
        assert_eq!(b.ends[0].files.path, "fixture/subfolder");
        assert_eq!(b.ends[0].draft(false, cx), "fixture/subfolder");
        assert_eq!(b.ends[1].files.path, "fixture");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_restored_unavailable_source_never_lists_local_files(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    for (source, online, mode) in [
        ("gone", true, "normal"),
        ("terminal-demo", false, "normal"),
        ("terminal-demo", true, "root"),
        ("terminal-demo", true, "normal"),
    ] {
        let available = source == "terminal-demo" && online && mode != "root";
        let board = cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                ws.clear_transfer_board();
                let s = &mut ws.sessions;
                s.apply(
                    serde_json::from_str(include_str!("../../fixture.json")).unwrap(),
                    cx,
                );
                s.active = None;
                s.select_local(Page::Transfers);
                ws.page = Page::Transfers;
                s.transfer_source = Some(source.into());
                s.transfer_initial_path = (!available).then(|| "/saved".to_owned());
                s.snapshot["sessions"]["terminal-demo"]["connected"] = json!(online);
                s.snapshot["sessions"]["terminal-demo"]["fileAccessMode"] = json!(mode);
                cx.notify();
            });
            w.render_frame(cx);
            ws.read(cx).sessions.transfer.clone().unwrap()
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let b = board.read(cx);
            let end = &b.ends[0];
            assert_eq!(end.id, source);
            assert_eq!(
                end.files.path,
                if available { "/home/demo" } else { "/saved" }
            );
            assert_eq!(end.draft(false, cx), end.files.path);
            assert_eq!(end.detached, !available);
            assert_eq!(w.try_find(("transfer-error", 0usize)).is_some(), !available);
            assert_eq!(b.ready(ws.read(cx)), available);
            if !available {
                assert!(end.requested_path.is_empty() && end.files.items.is_empty());
            }
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_controls_keep_policy_and_direction_across_keyboard_and_path_edits(
    cx: &mut TestAppContext,
) {
    use gpui_kit::test::TestQueryExt;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = ws.read(cx).zh;
        assert_eq!(
            w.find_by_label(super::tr(zh, "同名文件处理", "Existing files"))
                .value(),
            Some(super::tr(zh, "同名跳过", "Skip existing"))
        );
        w.click("left-source", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        w.click(("dropdown-option", 1usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let b = board.read(cx);
        assert_eq!(b.active, Some(0));
        assert_eq!(b.ends[0].id, "terminal-demo");
        assert_eq!(b.ends[0].files.path, "/home/demo");
        w.click("copy-policy", cx);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("end enter");
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let b = board.read(cx);
        assert!(b.replace);
        assert_eq!(b.active, Some(0));
        w.hover("transfer-left-path", cx);
        w.render_frame(cx);
        w.click("transfer-left-path", cx);
        board.read(cx).ends[0]
            .files
            .path_input
            .clone()
            .update(cx, |input, cx| {
                input.set_value("/typed", w, cx);
            });
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let b = board.read(cx);
        assert!(b.replace);
        assert_eq!(b.active, Some(0));
        assert_eq!(b.ends[0].files.path, "/typed");
        assert_eq!(b.ends[1].files.path, "fixture");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_refresh_keeps_direction_and_background_clears_both_sides(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            for end in &mut b.ends {
                end.files.replace(
                    local::WINDOWS_DRIVES_PATH.into(),
                    &[json!({"name":"demo","path":"file"})],
                    false,
                    w,
                    cx,
                );
            }
            cx.notify();
        });
        w.render_frame(cx);
        w.click(("transfer-right", 0usize), cx);
        w.render_frame(cx);
        w.click(("transfer-left", 0usize), cx);
        w.render_frame(cx);
        let b = board.read(cx);
        assert_eq!(b.active, Some(0));
        assert!(b.ends.iter().all(|e| e.files.selected.contains("file")));
        let before = b.ends[1].request;
        w.click(("refresh-side", 1usize), cx);
        w.render_frame(cx);
        let b = board.read(cx);
        assert_eq!(b.ends[1].request, before + 1);
        assert_eq!(b.active, Some(0));
        assert!(b.ends.iter().all(|e| e.files.selected.contains("file")));
        w.click("transfer-title", cx);
        let b = board.read(cx);
        assert!(b.active.is_none());
        assert!(b.ends.iter().all(|e| e.files.selected.is_empty()));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_toolbar_and_columns_stay_aligned_when_wrapped(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    for (width, scale) in [(1280., 1.), (1280., 1.25), (760., 1.25)] {
        cx.simulate_scale_factor_change(scale);
        cx.simulate_resize(size(px(width), px(700.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let left = w.find("left-source").bounds();
            let right = w.find("right-source").bounds();
            assert_eq!(left.size.height, px(28.));
            assert_eq!(left.origin.y, right.origin.y);
            assert!(left.right() < right.left());
            let policy = w.find("copy-policy").bounds();
            assert_eq!(policy.size.height, px(28.));
            assert!(policy.size.width >= px(128.));
            let title = w.find("transfer-title").bounds();
            assert_eq!(title.bottom() < policy.top(), width <= 850.);
            let copy = w.find("transfer-copy").bounds();
            assert_eq!(copy.size.height, px(28.));
            for active in [Some(0), Some(1), None] {
                board.update(cx, |b, cx| {
                    b.active = active;
                    cx.notify();
                });
                w.render_frame(cx);
                assert_eq!(w.find("copy-policy").bounds(), policy);
                assert_eq!(w.find("transfer-copy").bounds(), copy);
            }
            for busy in [true, false] {
                board.update(cx, |b, cx| {
                    b.busy = busy;
                    cx.notify();
                });
                w.render_frame(cx);
                assert_eq!(w.find("transfer-copy").disabled(), Some(true));
                assert_eq!(w.find("transfer-copy").bounds(), copy);
            }
            assert!(w.find("transfer-queue").bounds().top() > left.bottom());
            let old = board.read(cx).ends[0].files.sort;
            w.click(("transfer-heading", 0usize), cx);
            w.render_frame(cx);
            assert_ne!(board.read(cx).ends[0].files.sort, old);
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn failed_refresh_uses_draft_and_success_keeps_typing(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            let end = &mut b.ends[0];
            let a = end.begin("a".into(), Value::Null, false, w, cx);
            end.finish(
                a,
                Ok(("a".into(), vec![json!({"name":"one","path":"a/one"})])),
                false,
                w,
                cx,
            );
            end.files.selected.insert("a/one".into());
            let failing = end.begin("a".into(), Value::Null, false, w, cx);
            end.finish(failing, Err("denied".into()), false, w, cx);
            assert!(end.files.items.is_empty() && end.files.selected.is_empty());
            assert_eq!(end.error.as_deref(), Some("denied"));
            end.files
                .path_input
                .update(cx, |s, cx| s.set_value("b", w, cx));
            assert_eq!(end.refresh_path(false, cx), "b");
            let retry = end.begin("b".into(), Value::Null, false, w, cx);
            end.files
                .path_input
                .update(cx, |s, cx| s.set_value("typing", w, cx));
            end.finish(retry, Ok(("canonical-b".into(), vec![])), false, w, cx);
            assert_eq!(end.files.path_input.read(cx).value().as_str(), "typing");
            assert_eq!(end.refresh_path(false, cx), "canonical-b");
            assert!(end.error.is_none());
            let before = end.request;
            b.choose(0, LOCAL.into(), w, cx);
            assert_eq!(b.ends[0].request, before);
            b.ends[0].error = Some("denied".into());
            b.ends[0].focus.focus(w, cx);
        });
        w.render_frame(cx);
        w.press("f5", cx);
        assert_eq!(board.read(cx).ends[0].requested_path, "typing");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_context_menu_keeps_multi_selection_and_confirms_ssh_fast_delete(
    cx: &mut TestAppContext,
) {
    use gpui_kit::component::WindowExt;
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1500.), gpui_kit::px(920.)));
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            b.choose(0, "terminal-demo".into(), w, cx);
            let end = &mut b.ends[0];
            let r = end.begin("/data".into(), end.revision.clone(), false, w, cx);
            end.finish(
                r,
                Ok((
                    "/data".into(),
                    vec![
                        json!({"name":"a","type":"file","path":"/data/a"}),
                        json!({"name":"b","type":"file","path":"/data/b"}),
                    ],
                )),
                false,
                w,
                cx,
            );
            end.focus.focus(w, cx);
            cx.notify();
        });
        w.render_frame(cx);
        w.press("ctrl-a", cx);
        w.render_frame(cx);
        assert_eq!(board.read(cx).ends[0].files.picked().len(), 2);
        w.right_click(("transfer-left", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = ws.read(cx).zh;
        let menu = w.within("popup-menu");
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "重命名", "Rename"))
                .disabled(),
            Some(true)
        );
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "新建文件", "New File"))
                .disabled(),
            Some(true)
        );
        assert_eq!(
            menu.find_by_label(crate::tr(zh, "复制", "Copy")).disabled(),
            None
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "快速删除 (rm命令)", "Quick Delete (rm)"))
                .is_some()
        );
        assert_eq!(board.read(cx).ends[0].files.picked().len(), 2);
        w.press("end", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.close_all_dialogs(cx);
        assert!(!board.read(cx).busy);
        assert_eq!(board.read(cx).ends[0].files.picked().len(), 2);
        w.render_frame(cx);
        w.right_click(("transfer-left", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("popup-menu").is_some());
        board.update(cx, |b, _| b.ends[0].files.select(1, Default::default()));
        w.press("end", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        let files = &board.read(cx).ends[0].files;
        assert_eq!(files.picked().len(), 1);
        assert_eq!(files.picked()[0].name, "b");
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn destination_bursts_coalesce_and_do_not_lose_the_last_write(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        let done = json!({"direction":"download","status":"done","destinationPath":"target/last"});
        let mut pending = done.clone();
        pending["status"] = json!("running");
        let notify = |event: &Value, cx: &mut App| {
            ws.update(cx, |ws, cx| ws.refresh_transfer_destination(event, cx))
        };
        let (earlier, current) = board.update(cx, |b, cx| {
            let end = &mut b.ends[0];
            (
                end.begin("old".into(), Value::Null, false, w, cx),
                end.begin("target".into(), Value::Null, false, w, cx),
            )
        });
        notify(&pending, cx);
        assert!(!board.read(cx).ends[0].refresh_pending);
        notify(&done, cx);
        notify(&done, cx);
        board.update(cx, |b, cx| {
            assert!(!b.ends[1].refresh_pending);
            let end = &mut b.ends[0];
            end.finish(earlier, Err("stale".into()), false, w, cx);
            assert!(end.refresh_pending && end.files.loading && end.error.is_none());
            end.finish(current, Ok(("target".into(), vec![])), false, w, cx);
            b.busy = true;
        });
        w.render_frame(cx);
        assert!(board.read(cx).ends[0].refresh_pending);
        let final_request = board.update(cx, |b, cx| {
            b.busy = false;
            let end = &mut b.ends[0];
            let request = end.begin(end.refresh_path(false, cx), Value::Null, false, w, cx);
            assert!(!end.refresh_pending);
            request
        });
        notify(&done, cx);
        let before = board.update(cx, |b, cx| {
            let end = &mut b.ends[0];
            end.finish(final_request, Ok(("target".into(), vec![])), false, w, cx);
            assert!(end.refresh_pending);
            cx.notify();
            end.request
        });
        w.render_frame(cx);
        let end = &board.read(cx).ends[0];
        assert_eq!(end.request, before + 1);
        assert!(!end.refresh_pending);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn endpoint_switch_disconnect_revision_and_lock_invalidate_old_rows(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            let end = &mut b.ends[0];
            let old = end.begin("first".into(), Value::Null, false, w, cx);
            b.choose(0, "terminal-demo".into(), w, cx);
            let end = &mut b.ends[0];
            end.finish(
                old,
                Ok(("first".into(), vec![json!({"name":"stale"})])),
                false,
                w,
                cx,
            );
            assert!(end.files.loading && end.files.items.is_empty());
            let r = end.begin("/data".into(), end.revision.clone(), false, w, cx);
            end.finish(
                r,
                Ok(("/data".into(), vec![json!({"name":"row","type":"file"})])),
                false,
                w,
                cx,
            );
            end.files.select(0, Default::default());
            assert!(b.available(0, ws.read(cx)));
        });
        ws.update(cx, |ws, _| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = json!(false)
        });
        board.update(cx, |b, cx| {
            b.reconcile(w, cx);
            let end = &b.ends[0];
            assert!(end.detached && !end.files.loading && end.files.picked().is_empty());
            assert!(!b.available(0, ws.read(cx)));
        });
        ws.update(cx, |ws, _| {
            let tab = &mut ws.sessions.snapshot["sessions"]["terminal-demo"];
            tab["connected"] = json!(true);
            tab["aiSessionRevision"] = json!(420);
        });
        board.update(cx, |b, cx| {
            b.reconcile(w, cx);
            assert!(!b.ends[0].detached && b.ends[0].files.loading);
            assert_eq!(b.ends[0].revision[1], 420);
        });
        ws.update(cx, |ws, _| ws.store.locked = true);
        board.update(cx, |b, cx| {
            b.reconcile(w, cx);
            assert!(b.ends.iter().all(|e| e.detached));
            assert!(!b.ready(ws.read(cx)));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn transfer_arrows_escape_and_filter_are_scoped_to_one_list(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    let board = cx.update(|w, cx| open(&ws, w, cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        board.update(cx, |b, cx| {
            let e = &mut b.ends[0];
            e.request += 1;
            e.files.loading = false;
            e.files.replace(
                local::WINDOWS_DRIVES_PATH.into(),
                &[
                    json!({"name":"b.log","path":"b"}),
                    json!({"name":"a.txt","path":"a"}),
                ],
                false,
                w,
                cx,
            );
            e.focus.focus(w, cx);
            cx.notify();
        });
        w.render_frame(cx);
        for (key, path) in [("up", "a"), ("down", "b"), ("down", "b"), ("up", "a")] {
            w.press(key, cx);
            assert_eq!(board.read(cx).ends[0].files.cursor.as_deref(), Some(path));
        }
        w.press("escape", cx);
        assert!(board.read(cx).ends[0].files.selected.is_empty());
        w.click("transfer-left-filter-*?", cx);
        let filter = board.read(cx).ends[0].files.filter_input.clone();
        filter.update(cx, |input, cx| {
            input.set_value("*.log", w, cx);
            cx.emit(super::InputEvent::Change);
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let b = board.read(cx);
        assert_eq!(
            b.ends[0]
                .files
                .visible_entries()
                .map(|e| &e.name)
                .collect::<Vec<_>>(),
            ["b.log"]
        );
        assert!(b.ends[1].files.query.is_empty());
        b.ends[0].focus.clone().focus(w, cx);
        w.press("down", cx);
        w.press("enter", cx);
        assert!(!board.read(cx).busy);
        assert_eq!(board.read(cx).ends[0].files.picked()[0].path, "b");
        w.render_frame(cx);
        w.click("transfer-left-filter", cx);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(board.read(cx).ends[0].files.visible.len(), 2);
    });
    std::fs::remove_dir_all(root).unwrap();
}
