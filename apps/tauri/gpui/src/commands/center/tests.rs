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
        w.click(("cmd-folder", 0usize), cx);
        assert!(w.try_find("cmd-new").is_some());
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
