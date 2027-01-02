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
fn delayed_repository_lookup_keeps_a_newer_path_draft(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let repo = dir.join("lookup-fixture");
    assert!(
        std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&repo)
            .status()
            .unwrap()
            .success()
    );
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::VersionControl(0), cx);
            ws.init_version(0, String::new(), w, cx);
            let board = ws.sessions.versions.get_mut("vc:0").unwrap();
            board.path.update(cx, |input, cx| {
                input.set_value(repo.to_string_lossy().to_string(), w, cx)
            });
            ws.run_version("vc:0", json!({"action":"locate"}), false, w, cx);
            let board = ws.sessions.versions.get_mut("vc:0").unwrap();
            assert!(board.busy);
            board
                .path
                .update(cx, |input, cx| input.set_value("/new-draft", w, cx));
        });
    });
    crate::visual::run_until(&view, cx, std::time::Duration::from_secs(10), |_, cx| {
        !view.read(cx).sessions.versions["vc:0"].busy
    });
    cx.update(|_, cx| {
        let board = &view.read(cx).sessions.versions["vc:0"];
        assert_eq!(board.path.read(cx).value(), "/new-draft");
        assert!(board.root.is_empty());
        assert!(board.error.is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn late_folder_picker_keeps_a_newer_path_draft(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::VersionControl(0), cx);
            ws.init_version(0, String::new(), w, cx);
            ws.pick_copy("vc:0".into(), w, cx);
            let board = ws.sessions.versions.get_mut("vc:0").unwrap();
            board
                .path
                .update(cx, |input, cx| input.set_value("/new-draft", w, cx));
        });
    });
    cx.simulate_path_prompt_response(|_| Some(vec![dir.join("old-choice")]));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let board = &view.read(cx).sessions.versions["vc:0"];
        assert_eq!(board.path.read(cx).value(), "/new-draft");
        assert!(board.root.is_empty());
        assert!(!board.busy);
    });
    std::fs::remove_dir_all(dir).unwrap();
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
            let first = b.accept_status(json!({"changes":[{"path":"a","staged":true},{"path":"b","unstaged":true}]}), false);
            assert_eq!(b.selected, ["a"]);
            assert_eq!(b.staged_paths(), ["a"]);
            b.preview = first.unwrap();
            assert_eq!(b.preview, json!({"action":"compare","path":"a","staged":true}));
            assert!(b.accept_status(b.status.clone(), false).is_some());
            b.history = true;
            let next = b.accept_status(json!({"changes":[]}), false);
            assert_eq!(next.unwrap()["action"], "log");
            b.history = false;
            b.accept_status(json!({"changes":[{"path":"a","unstaged":true}]}), false);
            assert!(b.preview.is_null());
            ws.sessions.tabs.push(json!({"id":"ssh-a","sessionType":"ssh","status":"connected"}));
            ws.sessions.snapshot["sessions"]["ssh-a"] = json!({"connected":true,"sshConnectionId":"1","aiSessionRevision":"unchanged","capabilities":{"shellIntegration":true}});
            let src = Source::Remote { id:"ssh-a".into(), revision:"1".into(), host:"demo".into() };
            assert!(src.available(ws));
            let b = ws.sessions.versions.get_mut("vc:0").unwrap();
            b.source = src.clone();
            b.preview = json!({"action":"compare","path":"a","staged":false});
            assert!(b.accept_status(b.status.clone(), false).is_none());
            assert_eq!(b.accept_status(b.status.clone(), true), Some(b.preview.clone()));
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

#[cfg(target_os = "macos")]
impl crate::Workspace {
    pub(crate) fn preview_version(
        &mut self,
        data: &serde_json::Value,
        w: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> gpui_kit::Div {
        use super::{Board, list, review::Comparison, string};
        let key = format!("preview-{:?}", w.window_handle().window_id());
        if data["cli"].is_string() && self.sessions.tabs.iter().any(|tab| tab["id"] == key) {
            return self.svn_disconnected(&key, cx);
        }
        if !self.sessions.versions.contains_key(&key) {
            let mut scene;
            let data = if let Some(base) = data["base"].as_str() {
                let fixtures: serde_json::Value =
                    serde_json::from_str(include_str!("../../visual/version_regions.json"))
                        .unwrap();
                scene = fixtures[base].clone();
                scene
                    .as_object_mut()
                    .unwrap()
                    .extend(data.as_object().unwrap().clone());
                &scene
            } else {
                data
            };
            let kind = string(&data["kind"]);
            let path = string(&data["path"]);
            let profile = &data["profile"];
            if !profile.is_null() {
                self.store.profiles.retain(|r| r["id"] != "version-preview");
                self.store.profiles.push(json!({"type":"svn","id":"version-preview","name":profile["name"],"remotePath":profile["remotePath"]}));
            }
            if data["cli"].is_string() {
                self.sessions.tabs.push(json!({"id":key,"sessionType":"svn","status":"error","profileId":"version-preview"}));
                self.sessions.snapshot["sessions"][&key] = json!({"summary":data["summary"]});
                return self.svn_disconnected(&key, cx);
            }
            let source = if kind == "repository" {
                self.sessions.tabs.push(json!({"id":key,"sessionType":"svn","status":"connected","profileId":"version-preview"}));
                Source::Repository(key.clone())
            } else if let Some(id) = data["ssh"]["id"].as_str() {
                let ssh = &data["ssh"];
                let revision = string(&ssh["revision"]);
                self.sessions.tabs.push(
                    json!({"id":id,"sessionType":"ssh","status":"connected","title":ssh["title"]}),
                );
                self.sessions.snapshot["sessions"][id] = json!({
                    "connected":true,"sshConnectionId":revision,"capabilities":{"shellIntegration":true}
                });
                Source::Remote {
                    id: id.to_owned(),
                    revision: revision.to_owned(),
                    host: string(&ssh["title"]).into(),
                }
            } else {
                Source::Local
            };
            assert!(source.available(self));
            let mut b = Board::new(source, self.zh, path.into(), &self.store.app, w, cx);
            b.timer = true;
            b.from_home = b.source == Source::Local && data["fromHome"] != false;
            b.kind = if b.repo { "svn" } else { kind }.into();
            b.root = path.into();
            b.recent = list(&data["recent"]).to_vec();
            if b.source == Source::Local && !b.root.is_empty() && b.recent.is_empty() {
                b.recent.push(json!({"kind":kind,"path":path}));
            }
            b.status = data["status"].clone();
            b.logs = list(&data["logs"]).to_vec();
            b.history = data["history"] == true;
            b.split = data["split"] != false;
            if let diff = &data["diff"]
                && diff.is_object()
            {
                b.comparison = std::rc::Rc::new(Comparison::build(diff, string(&diff["path"])));
                b.review_scroll.reset(b.comparison.len(b.split));
                b.preview = json!({"action":"compare","path":diff["path"],"staged":diff["staged"]});
            }
            b.entries = list(&data["entries"]).to_vec();
            b.directory = string(&data["directory"]).into();
            b.file = string(&data["file"]).into();
            if data["output"].is_string() {
                b.preview = json!({"output":data["output"]})
            }
            self.sessions.versions.insert(key.clone(), b);
            match data["transfer"].as_str() {
                Some("checkout") => self.open_svn_transfer(&key, "checkout", w, cx),
                Some("export") => self.open_svn_transfer(&key, "export", w, cx),
                None => {}
                Some(mode) => panic!("unknown SVN transfer preview {mode}"),
            }
        }
        self.render_version(&key, w, cx)
    }
}

#[cfg(unix)]
#[gpui_kit::test]
#[ignore = "requires svn and svnadmin on PATH"]
fn local_svn_refresh_reopens_first_diff(cx: &mut gpui_kit::TestAppContext) {
    check_working_copy_refresh(cx, "svn");
}

#[gpui_kit::test]
fn local_git_refresh_reopens_staged_diff(cx: &mut gpui_kit::TestAppContext) {
    check_working_copy_refresh(cx, "git");
}

fn check_working_copy_refresh(cx: &mut gpui_kit::TestAppContext, kind: &str) {
    use gpui_kit::test::TestWindowExt;
    use std::{fs, process::Command, time::Duration};

    cx.executor().allow_parking();
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let root = dir.canonicalize().unwrap();
    let git = kind == "git";
    let run = |tool: &str, args: &[&str]| {
        let result = Command::new(tool)
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    if git {
        run("git", &["init", "-q", "working copy"]);
        run(
            "git",
            &[
                "-C",
                "working copy",
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "commit",
                "--allow-empty",
                "-m",
                "fixture",
            ],
        );
    } else {
        let url = format!("file://{}/repo", root.display());
        run("svnadmin", &["create", "repo"]);
        fs::create_dir(root.join("seed")).unwrap();
        fs::write(root.join("seed/file.txt"), "initial\n").unwrap();
        run("svn", &["import", "seed", &url, "-m", "fixture"]);
        run("svn", &["checkout", &url, "working copy"]);
    }
    let wc = root.join("working copy");
    let file = wc.join("file.txt");
    let edit = |text| {
        fs::write(&file, text).unwrap();
        if git {
            run("git", &["-C", "working copy", "add", "file.txt"]);
        }
    };
    edit("first change\n");
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::VersionControl(0), cx);
            ws.init_version(0, wc.to_str().unwrap().into(), w, cx);
        });
    });
    for expected in [1, 2] {
        crate::visual::run_until(&view, cx, Duration::from_secs(10), |_, cx| {
            !view.read(cx).sessions.versions["vc:0"].busy
        });
        cx.update(|w, cx| {
            w.render_frame(cx);
            let board = &view.read(cx).sessions.versions["vc:0"];
            assert!(board.error.is_none(), "{:?}", board.error);
            assert_eq!(board.kind, kind);
            assert_eq!(board.preview["staged"], git);
            assert_eq!(board.preview["path"], "file.txt");
            assert_eq!(board.comparison.removed, usize::from(!git));
            assert_eq!(board.comparison.added, expected);
            if expected == 1 {
                edit("second change\nextra line\n");
                w.click("vc-refresh", cx);
                assert!(view.read(cx).sessions.versions["vc:0"].busy);
            }
        });
    }
    for reopen in [false, true] {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("history", cx);
        });
        crate::visual::run_until(&view, cx, Duration::from_secs(10), |_, cx| {
            !view.read(cx).sessions.versions["vc:0"].busy
        });
        cx.update(|w, cx| {
            w.render_frame(cx);
            let b = &view.read(cx).sessions.versions["vc:0"];
            assert!(b.history && !b.logs.is_empty(), "{:?}", b.error);
            assert!(b.log_filter.read(cx).value().is_empty());
            assert!(b.remotes);
            if !reopen {
                let filter = b.log_filter.clone();
                if git {
                    w.click("vc-remotes", cx);
                }
                filter.update(cx, |i, cx| i.set_value("missing", w, cx));
                w.render_frame(cx);
                w.click("comparison", cx);
                assert!(!view.read(cx).sessions.versions["vc:0"].history);
            }
        });
    }
    cx.update(|w, cx| {
        w.click("comparison", cx);
        w.activate_window();
    });
    crate::visual::run_until(&view, cx, Duration::from_secs(10), |_, cx| {
        !view.read(cx).sessions.versions["vc:0"].busy
    });
    edit("third change\nextra line\nnew\n");
    for elapsed in [0, 1] {
        cx.deactivate_window();
        cx.run_until_parked();
        let previous = cx.update(|w, cx| {
            let token = view.update(cx, |ws, cx| {
                ws.sync_version_activation(w, cx);
                assert!(ws.sessions.active_version.is_none());
                let b = ws.sessions.versions.get_mut("vc:0").unwrap();
                b.next = std::time::Instant::now() + Duration::from_secs(60);
                b.last_sync = Some(std::time::Instant::now() - Duration::from_secs(elapsed));
                b.token.clone()
            });
            w.activate_window();
            token
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                view.read(cx).sessions.active_version.as_deref(),
                Some("vc:0")
            );
            assert_eq!(
                view.read(cx).sessions.versions["vc:0"].token != previous,
                elapsed == 1
            );
        });
    }
    crate::visual::run_until(&view, cx, Duration::from_secs(10), |_, cx| {
        !view.read(cx).sessions.versions["vc:0"].busy
    });
    cx.update(|_, cx| assert_eq!(view.read(cx).sessions.versions["vc:0"].comparison.added, 3));
    fs::remove_dir_all(dir).unwrap();
}
