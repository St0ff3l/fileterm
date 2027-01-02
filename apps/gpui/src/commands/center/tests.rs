use super::*;
use crate::visual::open_workspace;
use gpui_kit::test::TestWindowExt;
use std::fs;

fn seed(ws: &mut Workspace) {
    ws.sessions.active = Some("mock".into());
    ws.sessions.snapshot = json!({
        "tabs":[{"id":"mock","sessionType":"ssh","profileId":"demo","title":"Mock"}],
        "sessions":{"mock":{"connected":true,"aiSessionRevision":"1"}}
    });
    ws.commands.templates = vec![
        json!({"name":"Sparse","id":"first","command":"[p#10] [p#2] [p#10]","order":1,"appendCarriageReturn":false}),
        json!({"name":"Other","id":"second","command":"Example","parentId":"folder","order":2}),
    ];
    ws.commands.folders = vec![json!({"name":"Only","id":"folder"})];
}

#[gpui_kit::test]
fn preview_delivery_and_stale_completion_are_bound_to_the_original_pane(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, _| seed(ws));
        let source = Target::current(ws.read(cx)).unwrap();
        let center = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source, workspace, w, cx))
        });
        center.update(cx, |s, cx| {
            assert_eq!(s.selected.as_deref(), Some("first"));
            assert_eq!(s.params.keys().copied().collect::<Vec<_>>(), vec![2, 10]);
            assert!(!s.ready(cx));
            s.params[&10].update(cx, |v, cx| v.set_value("ten", w, cx));
            assert_eq!(s.resolved(true, cx), "ten [p#2] ten");
            assert_eq!(s.prepare(ws.read(cx), cx).unwrap().payload, "ten  ten");
            s.clear_param(10, w, cx);
            assert_eq!(s.template.read(cx).value().as_ref(), "[p#10] [p#2] [p#10]");
            assert!(!s.ready(cx));
            s.change_folder("folder".into(), w, cx);
            assert!(s.params.is_empty() && s.append);
            assert_eq!(s.visible().count(), 1);
            s.change_folder("ungrouped".into(), w, cx);
            assert_eq!(s.visible().count(), 1);
            s.change_folder(TEMPORARY.into(), w, cx);
            s.temporary
                .update(cx, |v, cx| v.set_value(" demo\ncontent ", w, cx));
            let request = s.prepare(ws.read(cx), cx).unwrap();
            assert_eq!(request.payload, "demo\rcontent\r");
            let tag = request.nonce.clone();
            s.busy = Some(request);
            assert!(!s.ready(cx));
            s.finish("old", Ok(()), cx);
            assert!(s.busy.is_some());
            s.finish(&tag, Err("mock failure".into()), cx);
            assert!(s.history.items.is_empty() && s.message.as_ref().unwrap().is_err());
            let request = s.prepare(ws.read(cx), cx).unwrap();
            let tag = request.nonce.clone();
            s.busy = Some(request);
            s.finish(&tag, Ok(()), cx);
            assert_eq!(s.history.items.len(), 1);
            s.set_history(Some(0), w, cx);
            assert!(!s.history.editing);
            s.edit(w, cx);
            s.temporary
                .update(cx, |v, cx| v.set_value("replacement", w, cx));
            s.save(w, cx);
            assert_eq!(s.history.items[0].command, "replacement");
            let request = s.prepare(ws.read(cx), cx).unwrap();
            let tag = request.nonce.clone();
            s.busy = Some(request);
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["mock"]["aiSessionRevision"] = json!("2")
            });
            s.finish(&tag, Ok(()), cx);
            assert!(s.message.is_none());
            assert!(s.prepare(ws.read(cx), cx).is_none());
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn temporary_command_preserves_append_setting_in_new_form(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, _| seed(ws));
        let source = Target::current(ws.read(cx)).unwrap();
        let center = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source, workspace, w, cx))
        });
        center.update(cx, |center, cx| {
            center.change_folder(TEMPORARY.into(), w, cx);
            center
                .temporary
                .update(cx, |input, cx| input.set_value("printf 'a&b=中'", w, cx));
            center.append = false;
            center.to_library(w, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let handle = ws.read(cx).forms[0].handle.unwrap();
        handle
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                assert_eq!(w.find("command-cr").checked(), Some(false));
                w.remove_window();
            })
            .unwrap();
    });
    cx.run_until_parked();
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn command_layout_is_scoped_to_open_root_tabs_and_drops_on_lock(cx: &mut gpui_kit::TestAppContext) {
    use crate::commands::layout::{Layout, Section};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.tabs = vec![json!({"id":"a"}), json!({"id":"b"})];
            ws.sessions.active = Some("a".into());
            ws.remember_section(Section::Commands);
            assert!(ws.resize_session_panel(208.));
            assert!(!ws.resize_session_panel(f32::NAN));
            ws.sessions.active = Some("b".into());
            assert_eq!(ws.panel_layout(), Layout::default());
            ws.remember_section(Section::Tunnels);
            assert!(ws.resize_session_panel(320.));
            ws.sessions.active = Some("a".into());
            assert_eq!(
                ws.panel_layout(),
                Layout {
                    width: 208.,
                    section: Section::Commands
                }
            );
            ws.sessions.tabs.remove(0);
            ws.sessions.active = Some("b".into());
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            assert_eq!(
                ws.panel_layout(),
                Layout {
                    width: 320.,
                    section: Section::Tunnels
                }
            );
            ws.sessions.tabs.push(json!({"id":"a"}));
            ws.sessions.active = Some("a".into());
            assert_eq!(ws.panel_layout(), Layout::default());
            ws.store.locked = true;
            ws.sessions.active = Some("b".into());
            assert!(!ws.resize_session_panel(333.));
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            ws.store.locked = false;
            assert_eq!(ws.panel_layout(), Layout::default());
        })
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn checked_targets_follow_tab_order_and_reject_reconnected_sessions(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    let _center = cx.update(|w, cx| {
        ws.update(cx, |ws, _| {
            seed(ws);
            ws.sessions.snapshot["tabs"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "id":"peer","sessionType":"ssh","profileId":"foreign","title":"Second"
                }));
            ws.sessions.snapshot["sessions"]["peer"] =
                json!({"connected":true,"aiSessionRevision":"1"});
            ws.sessions
                .order
                .push(crate::tabs::Tab::Session("peer".into()));
            ws.sessions
                .order
                .push(crate::tabs::Tab::Session("mock".into()));
        });
        let source = Target::current(ws.read(cx)).unwrap();
        let center = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source, workspace, w, cx))
        });
        center.update(cx, |s, cx| {
            assert_eq!(s.targets[0].index, 2);
            assert_eq!(s.targets[0].id, "peer");
            let old = s.targets[0].clone();
            s.check_target(None, true, cx);
            assert_eq!(s.recipients().len(), 2);
            s.check_target(Some(&old), false, cx);
            assert_eq!(s.recipients().len(), 1);
            s.check_target(None, false, cx);
            assert!(s.recipients().is_empty());
            s.check_target(Some(&old), true, cx);
            s.preferences.remember_selection = true;
            s.persist_targets(cx);
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["peer"]["aiSessionRevision"] = json!("2")
            });
            s.sync_targets(Target::available(ws.read(cx), &s.source), cx);
            assert!(s.recipients().is_empty());
            s.check_target(Some(&old), true, cx);
            assert!(s.recipients().is_empty());
            let current = s.targets[0].clone();
            s.check_target(Some(&current), true, cx);
            assert_eq!(s.recipients(), [current]);
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["peer"]["connected"] = json!(false)
            });
            s.sync_targets(Target::available(ws.read(cx), &s.source), cx);
            assert!(s.recipients().is_empty());
        });
        center
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let prefs =
            commands::app_get_command_send_preferences(ws.read(cx).store.app.clone()).unwrap();
        assert!(prefs.remember_selection && prefs.selected_tab_ids.is_empty());
    });
    fileterm_lib::services::logging::flush();
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn command_folder_wheel_reaches_the_last_tab_and_returns(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px};
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&ws, w, cx);
        w.click("file-tab-commands", cx);
        ws.update(cx, |ws, cx| {
            ws.commands.folders = (0..12)
                .map(|i| json!({"id":i.to_string(), "name":format!("Folder {i}")}))
                .collect();
            cx.notify();
        });
        cx.background_executor()
            .advance_clock(std::time::Duration::from_millis(180));
        w.render_frame(cx);
        let row = w.find("command-folders").bounds();
        let first = w.find(("cmd-folder", 0usize)).bounds().left();
        let last = ("cmd-folder", 13usize);
        assert!(w.find(last).bounds().right() > row.right());
        w.scroll(
            "command-folders",
            ScrollDelta::Pixels(point(px(0.), px(-2000.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find(last).bounds().right() <= row.right() + px(1.));
        w.scroll(
            "command-folders",
            ScrollDelta::Pixels(point(px(0.), px(2000.))),
            cx,
        );
        w.render_frame(cx);
        assert_eq!(w.find(("cmd-folder", 0usize)).bounds().left(), first);
        assert_eq!(w.find(("cmd-folder", 1usize)).selected(), Some(true));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn files_command_tab_switches_to_temporary_history_without_sending(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
            snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("5");
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
            ws.sessions.focus.focus(w, cx);
            cx.notify();
        });
        w.render_frame(cx);
        w.click("file-tab-commands", cx);
        assert!(w.try_find("command-center").is_some());
        cx.background_executor()
            .advance_clock(std::time::Duration::from_millis(180));
        w.render_frame(cx);
        assert!(w.try_find("workspace-loading").is_none());
        assert!(w.try_find(("cmd-folder", 2usize)).is_none());
        assert_eq!(w.find(("cmd-folder", 1usize)).selected(), Some(true));
        w.click(("cmd-folder", 0usize), cx);
        assert!(w.try_find("cmd-new").is_some());
        assert!(w.try_find("command-preview-lines").is_some());
        w.click("cmd-targets", cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd-select-all-targets").is_none());
        w.click("cmd-choose", cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd-select-all-targets").is_some());
        w.click("cmd-select-all-targets", cx);
        w.render_frame(cx);
        w.click("cmd-remember-targets", cx);
        let stored =
            commands::app_get_command_send_preferences(ws.read(cx).store.app.clone()).unwrap();
        assert!(stored.remember_selection && stored.send_scope == "selected-ssh");
        assert!(stored.selected_tab_ids.iter().any(|v| v == "terminal-demo"));
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd-select-all-targets").is_none());
        w.click("cmd-new", cx);
        w.input("example", cx);
        w.press("shift-enter", cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd-send").is_some());
        w.press("ctrl-enter", cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd-sending").is_some());
        w.click("file-tab-files", cx);
        assert!(w.try_find("command-center").is_none());
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn split_command_targets_only_broadcast_to_visible_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, _| {
            seed(ws);
            let snapshot = &mut ws.sessions.snapshot;
            snapshot["activePaneTabIdByRoot"]["mock"] = "right".into();
            for id in ["right", "peer"] {
                let mut tab = snapshot["tabs"][0].clone();
                tab["id"] = id.into();
                if id == "right" {
                    tab["paneRootTabId"] = "mock".into();
                }
                snapshot["tabs"].as_array_mut().unwrap().push(tab);
                snapshot["sessions"][id] = json!({"connected":true,"aiSessionRevision":id});
            }
            for id in ["mock", "peer"] {
                ws.sessions.order.push(crate::tabs::Tab::Session(id.into()));
            }
        });
        let source = Target::current(ws.read(cx)).unwrap();
        assert_eq!(source.id, "right");
        assert_eq!(source.tab_id(), "mock");
        let center = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source, workspace, w, cx))
        });
        center.update(cx, |s, cx| {
            s.params[&10].update(cx, |v, cx| v.set_value("ten", w, cx));
            assert_eq!(s.targets.len(), 2);
            let ids = |s: &Center, cx: &App| {
                s.prepare(ws.read(cx), cx)
                    .unwrap()
                    .targets
                    .into_iter()
                    .map(|t| t.id)
                    .collect::<Vec<_>>()
            };
            assert_eq!(ids(s, cx), ["right"]);
            s.preferences.send_scope = "all-ssh".into();
            assert_eq!(ids(s, cx), ["mock", "peer"]);
            s.preferences.send_scope = "selected-ssh".into();
            s.preferences.selected_tab_ids = vec!["right".into(), "peer".into()];
            assert_eq!(ids(s, cx), ["peer"]);
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["activePaneTabIdByRoot"]["mock"] = "mock".into()
            });
            assert!(s.prepare(ws.read(cx), cx).is_none());
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn stale_command_center_preserves_newer_history_and_reports_conflict(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, _| seed(ws));
        let source = Target::current(ws.read(cx)).unwrap();
        let first = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source.clone(), workspace, w, cx))
        });
        let second = ws.update(cx, |workspace, cx| {
            cx.new(|cx| Center::new(ws.downgrade(), source, workspace, w, cx))
        });
        first.update(cx, |center, cx| {
            center.sent_history("first".into(), true, cx)
        });
        second.update(cx, |center, cx| {
            center.sent_history("stale".into(), true, cx);
            assert!(center.history.items.is_empty());
            assert!(center.message.as_ref().is_some_and(Result::is_err));
        });
        let stored = commands::app_get_terminal_command_history(
            ws.read(cx).store.app.clone(),
            "demo".into(),
        )
        .unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].command, "first");
    });
    fs::remove_dir_all(root).unwrap();
}
