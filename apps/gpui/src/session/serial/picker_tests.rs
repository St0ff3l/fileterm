use super::{Action, Value};
use gpui_kit::test::TestWindowExt;

#[gpui_kit::test]
fn picker_rejects_interrupted_context_and_duplicate_requests(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let id = "terminal-demo";
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../fixture.json")).unwrap();
            snapshot["tabs"][0]["sessionType"] = "serial".into();
            snapshot["tabs"][0]["status"] = "connected".into();
            snapshot["sessions"][id]["connected"] = true.into();
            snapshot["sessions"][id]["aiSessionRevision"] = "one".into();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some(id.into());
            ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
            ws.serial_action(id, Action::Toggle, w, cx);
        });
        w.render_frame(cx);
    });
    for interruption in ["close", "mode", "hide", "lock", "disconnect"] {
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.serial_action(id, Action::Folder, w, cx);
                match interruption {
                    "close" => {
                        ws.serial_action(id, Action::Toggle, w, cx);
                        ws.serial_action(id, Action::Toggle, w, cx);
                    }
                    "mode" => {
                        ws.serial_action(id, Action::Mode("xmodem"), w, cx);
                        ws.serial_action(id, Action::Mode("ymodem"), w, cx);
                    }
                    "hide" => {
                        ws.sessions.select_local(crate::Page::Overview);
                        ws.sessions.active = Some(id.into());
                    }
                    "lock" => {
                        ws.store.has_lock_password = true;
                        ws.lock(w, cx);
                        assert!(ws.store.locked);
                        ws.store.locked = false;
                    }
                    "disconnect" => {
                        let mut snapshot = ws.sessions.snapshot.clone();
                        snapshot["sessions"][id]["connected"] = false.into();
                        snapshot["tabs"][0]["status"] = "disconnected".into();
                        snapshot["workspaceRevision"] =
                            (snapshot["workspaceRevision"].as_u64().unwrap() + 1).into();
                        ws.sessions.apply(snapshot, cx);
                    }
                    _ => unreachable!(),
                }
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| match interruption {
                "hide" => ws.sessions.active = Some(id.into()),
                "lock" => ws.store.locked = false,
                "disconnect" => {
                    let mut snapshot = ws.sessions.snapshot.clone();
                    snapshot["sessions"][id]["connected"] = true.into();
                    snapshot["tabs"][0]["status"] = "connected".into();
                    snapshot["workspaceRevision"] =
                        (snapshot["workspaceRevision"].as_u64().unwrap() + 1).into();
                    ws.sessions.apply(snapshot, cx);
                }
                _ => {}
            });
            w.render_frame(cx);
        });
        cx.simulate_path_prompt_response(|_| Some(vec![root.clone()]));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(
                view.read(cx).sessions.serial[id].folder.is_empty(),
                "{interruption}"
            )
        });
    }
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.serial_action(id, Action::Folder, w, cx);
            ws.serial_action(id, Action::Folder, w, cx);
        });
    });
    cx.simulate_path_prompt_response(|_| Some(vec![root.clone()]));
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_paths(), "duplicate picker");
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).sessions.serial[id].folder,
            root.to_str().unwrap()
        )
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.serial.get_mut(id).unwrap().folder.clear();
            ws.serial_action(id, Action::Folder, w, cx);
            ws.serial_action(id, Action::Toggle, w, cx);
            ws.serial_action(id, Action::Toggle, w, cx);
            ws.serial_action(id, Action::Folder, w, cx);
        });
    });
    cx.simulate_path_prompt_response(|_| Some(vec![root.join("old")]));
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).sessions.serial[id].folder.is_empty()));
    cx.simulate_path_prompt_response(|_| Some(vec![root.join("new")]));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).sessions.serial[id].folder,
            root.join("new").to_str().unwrap()
        )
    });
    std::fs::remove_dir_all(root).unwrap();
}
