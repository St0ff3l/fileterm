use super::{Tree, model::name};
use gpui_kit::{
    ExternalPaths, FileDropEvent, InputEvent, TestAppContext, component::WindowExt,
    test::TestWindowExt,
};
use serde_json::{Value, json};

fn folder(path: &str) -> Value {
    json!({"type":"folder","path":path,"name":name(path)})
}

fn paths(tree: &Tree) -> Vec<String> {
    tree.visible().into_iter().map(|r| r.path).collect()
}

#[test]
fn ancestor_failure_keeps_current_path_visible_and_retry_is_scoped() {
    let mut tree = Tree::default();
    tree.update("//home//demo/", &[]);
    assert_eq!(paths(&tree), ["/", "/home", "/home/demo"]);
    let root = tree.next().unwrap();
    assert_eq!(root.path, "/");
    assert!(tree.next().is_none());
    assert!(tree.finish(root, Err("denied".into())));
    let parent = tree.next().unwrap();
    assert_eq!(parent.path, "/home");
    assert!(tree.finish(
        parent,
        Ok(vec![
            folder("/home/z"),
            folder("/home/z"),
            folder("/home/a"),
            json!({"name":"..","path":"/","type":"folder"}),
            json!({"name":"regular","path":"/home/regular","type":"file"})
        ])
    ));
    assert_eq!(
        paths(&tree),
        ["/", "/home", "/home/a", "/home/demo", "/home/z"]
    );
    assert!(tree.next().is_none());
    tree.toggle("/");
    tree.toggle("/");
    let old = tree.next().unwrap();
    assert!(tree.errors.is_empty());
    tree.refresh();
    let new = tree.next().unwrap();
    assert_ne!(old, new);
    assert!(!tree.finish(old, Ok(vec![folder("/late")])));
    assert!(tree.finish(new, Ok(vec![folder("/other"), folder("/home")])));
    assert_eq!(paths(&tree), ["/", "/home", "/home/demo", "/other"]);
    let home = tree.next().unwrap();
    tree.update("/home", &[]);
    assert!(!tree.finish(home, Ok(vec![folder("/home/stale")])));
    assert_eq!(paths(&tree), ["/", "/home", "/other"]);
    tree.reset();
    tree.update("relative/folder/", &[]);
    assert_eq!(paths(&tree), ["relative/folder"]);
}

#[test]
fn tree_focus_follows_visible_rows_and_open_does_not_mutate_selection() {
    let mut tree = Tree::default();
    tree.update("/a/deep", &[]);
    assert_eq!(tree.key("enter").as_deref(), Some("/a/deep"));
    tree.key("left");
    tree.key("left");
    assert_eq!(tree.focused, "/a");
    tree.key("up");
    assert_eq!(tree.focused, "/");
    tree.key("right");
    assert_eq!(tree.focused, "/a");
    tree.key("left");
    assert_eq!(paths(&tree), ["/", "/a"]);
    tree.key("right");
    tree.key("end");
    tree.key("down");
    assert_eq!(tree.key("space").as_deref(), Some("/a/deep"));
    tree.key("home");
    tree.key("up");
    assert_eq!(tree.key("enter").as_deref(), Some("/"));
    assert_eq!(tree.current, "/a/deep");
    tree.locate();
    assert_eq!(tree.focused, tree.current);
    let read = tree.next().unwrap();
    tree.reset();
    tree.update("/a/deep", &[]);
    let next = tree.next().unwrap();
    assert!(!tree.finish(read, Err("old".into())));
    assert!(tree.finish(next, Ok(vec![folder("/a")])));
    let read = tree.next().unwrap();
    assert!(tree.finish(
        read,
        Ok(vec![json!({"name":"cycle","path":"/","type":"folder"})])
    ));
    assert_eq!(paths(&tree), ["/", "/a", "/a/deep"]);
}

#[gpui_kit::test]
fn tree_keys_locate_and_external_drop_are_isolated_from_the_file_table(cx: &mut TestAppContext) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1580.), gpui_kit::px(1060.)));
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../fixture.json")).unwrap();
            snapshot["profiles"][0]["filePaneMode"] = json!("remote-tree");
            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
            cx.notify();
        });
        super::super::tests::settle_panel(w, cx);
        let item = |i: usize| ("tree-item", i);
        assert_eq!(w.find(item(2)).selected(), Some(true));
        assert_eq!(w.find(item(3)).label(), Some("backup"));
        w.click("locate-current-directory", cx);
        w.press("left", cx);
        assert!(w.try_find(item(3)).is_none());
        w.press("left", cx);
        w.press("left", cx);
        assert!(w.try_find(item(2)).is_none());
        w.press("home", cx);
        w.press("left", cx);
        assert!(w.try_find(item(1)).is_none());
        w.click("locate-current-directory", cx);
        w.render_frame(cx);
        assert_eq!(w.find(item(3)).label(), Some("backup"));
        w.press("right", cx);
        w.press("right", cx);
        w.press("left", cx);
        assert_eq!(w.find(item(2)).selected(), Some(true));
        assert_eq!(w.find(("remote-item", 0usize)).selected(), Some(false));
        for target in [item(3), ("remote-item", 0usize)] {
            if target.0 == "remote-item" {
                w.hover(target, cx)
            } else {
                assert!(w.last_input_was_keyboard())
            }
            let position = w.find(target).bounds().center();
            let mut paths = ExternalPaths(Default::default());
            paths.0.push(root.join("fixture-file.txt"));
            for event in [
                FileDropEvent::Entered { position, paths },
                FileDropEvent::Pending { position },
                FileDropEvent::Submit { position },
                FileDropEvent::Ended,
            ] {
                w.dispatch_event(event.to_platform_input(), cx);
                w.render_frame(cx);
            }
            w.render_frame(cx);
            assert!(
                w.has_active_dialog(cx),
                "drop on {target:?} at {position:?} did not open confirmation"
            );
            w.click("cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
        }
    });
    cx.run_until_parked();
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}
