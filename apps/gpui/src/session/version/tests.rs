use super::{Source, delay};
use crate::{Page, tabs::Tab};
use serde_json::json;
#[test]
fn refresh_respects_transport_backoff_and_cap() {
    for (remote, git, ms) in [
        (true, true, 5000),
        (true, false, 8000),
        (false, true, 3000),
        (false, false, 4000),
    ] {
        assert_eq!(delay(remote, git, 2, 0).as_millis(), ms);
        assert_eq!(delay(remote, git, 2, 1).as_millis(), ms * 2);
        assert_eq!(delay(remote, git, 6000, 2).as_millis(), 30000);
    }
}

#[gpui_kit::test]
fn repository_edits_cannot_act_on_previous_root_or_invalid_revision(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::VersionControl(0), cx);
            ws.init_version(0, String::new(), w, cx);
            let key = "vc:0";
            let b = ws.sessions.versions.get_mut(key).unwrap();
            b.root = "/old".into();
            b.kind = "git".into();
            b.status = json!({"changes":[{"path":"a.rs","unstaged":true},{"path":"b.txt","unstaged":true}]});
            b.message.update(cx, |s, cx| s.set_value("line 1\nline 2", w, cx));
            assert_eq!(b.message.read(cx).value().as_ref(), "line 1\nline 2");
            b.path.update(cx, |s, cx| s.set_value("/new", w, cx));
            assert!(b.editing(cx));
            ws.version_action(key, "revert", "Revert", w, cx);
            let b = ws.sessions.versions.get_mut(key).unwrap();
            assert!(!b.confirming && !b.busy);
            b.path.update(cx, |s, cx| s.set_value("/old", w, cx));
            b.filter.update(cx, |s, cx| s.set_value("RS", w, cx));
            ws.version_action(key, "select", "Select", w, cx);
            let b = ws.sessions.versions.get_mut(key).unwrap();
            assert_eq!(b.selected, ["a.rs"]);
            for (raw, want) in [("", Ok(None)), (" 12 ", Ok(Some(12))), ("bad", Err(())), ("-1", Err(()))] {
                b.revision.update(cx, |s, cx| s.set_value(raw, w, cx));
                assert_eq!(b.revision_number(false, cx), want);
            }
            b.clear_copy();
        });
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn version_control_tabs_preserve_home_and_reject_reconnected_ssh(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::VersionControl(0), cx);
            ws.init_version(0, String::new(), w, cx);
            let b = ws.sessions.versions.get_mut("vc:0").unwrap();
            b.kind = "git".into();
            b.staged = true;
            b.selected = vec!["a".into(), "b".into()];
            let first = b.accept_status(json!({"changes":[{"path":"a","staged":true},{"path":"b","unstaged":true}]}));
            assert_eq!(b.selected, ["a"]);
            assert_eq!(b.staged_paths(), ["a"]);
            b.preview = first.unwrap();
            assert_eq!(b.preview, json!({"action":"compare","path":"a","staged":true}));
            assert!(b.accept_status(b.status.clone()).is_some());
            b.history = true;
            let next = b.accept_status(json!({"changes":[]}));
            assert_eq!(next.unwrap()["action"], "log");
            b.history = false;
            b.accept_status(json!({"changes":[{"path":"a","unstaged":true}]}));
            assert!(b.preview.is_null());
            ws.sessions.tabs.push(json!({"id":"ssh-a","sessionType":"ssh","status":"connected"}));
            ws.sessions.snapshot["sessions"]["ssh-a"] = json!({"connected":true,"sshConnectionId":"1","aiSessionRevision":"unchanged","capabilities":{"shellIntegration":true}});
            let src = Source::Remote("ssh-a".into(), "1".into());
            assert!(src.available(ws));
            ws.sessions.snapshot["sessions"]["ssh-a"]["sshConnectionId"] = "2".into();
            assert!(!src.available(ws));
            ws.navigate(Page::Connections, cx);
            assert!(ws.sessions.order.contains(&Tab::Home(Page::VersionControl(0))));
            assert!(ws.sessions.order.contains(&Tab::Home(Page::Connections)));
            ws.navigate(Page::VersionControl(0), cx);
        })
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(dir).unwrap();
}

mod integration {
    use super::Source;
    use serde_json::json;

    #[test]
    fn local_git_uses_the_shared_repository_transport() {
        let (store, root) = crate::visual::fixture();
        let repo = root.join("working copy");
        assert!(
            std::process::Command::new("git")
                .args(["init", "-q"])
                .arg(&repo)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(repo.join("sample file.txt"), "fixture\n").unwrap();
        store.runtime.block_on(async {
            let locate = Source::Local
                .call(
                    &store.app,
                    repo.to_str().unwrap(),
                    "detect",
                    json!({"action":"locate"}),
                )
                .await
                .unwrap();
            assert_eq!(locate["kind"], "git");
            let path = locate["workingCopy"].as_str().unwrap();
            let call = |request| Source::Local.call(&store.app, path, "git", request);
            let status = call(json!({"action":"status"})).await.unwrap();
            assert_eq!(status["changes"][0]["path"], "sample file.txt");
            call(json!({"action":"add","paths":["sample file.txt"]}))
                .await
                .unwrap();
            let diff = call(json!({"action":"compare","path":"sample file.txt","staged":true}))
                .await
                .unwrap();
            assert_eq!(diff["modified"], "fixture\n");
        });
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }
}
