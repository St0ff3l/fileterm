use super::{is_folder, item_path, parent_path, unavailable};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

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
        w.render_frame(cx);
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
        w.render_frame(cx);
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
