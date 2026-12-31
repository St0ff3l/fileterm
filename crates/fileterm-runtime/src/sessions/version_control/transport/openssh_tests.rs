// Included in ssh::session::tests to use its isolated loopback OpenSSH server.
#[tokio::test]
async fn real_openssh_version_control_uses_bound_worker_for_git_and_svn() {
    use crate::commands::{app_close_tab, app_open_profile};
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use crate::services::WorkspaceState;
    use crate::sessions::version_control::{execute, Kind, Request, Target};
    use serde_json::json;
    use std::{fs, process::Command};

    fn setup(dir: &Path, program: &str, args: &[&str]) {
        let out = Command::new(program)
            .args(args)
            .current_dir(dir)
            .env("HOME", dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{program}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let Ok(svn) = crate::sessions::svn::executable() else {
        eprintln!("Skipping VCS loopback test: install svn and svnadmin");
        return;
    };
    let admin = svn.with_file_name("svnadmin");
    if !admin.is_file() || Command::new("git").arg("--version").output().is_err() {
        eprintln!("Skipping VCS loopback test: install Git and svnadmin");
        return;
    }

    let fixture = start_openssh_fixture_with_config(
        "SetEnv GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 HISTFILE=/dev/null\n",
    );
    wait_for_openssh(fixture.port).await;
    let root = fixture.root.join("app");
    let app = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root));
    let public = russh::keys::load_public_key(fixture.root.join("host-key.pub")).unwrap();
    let profile = crate::services::profile_ops::create_profile(
        &app,
        json!({
            "type": "ssh", "name": "VCS fixture", "host": "127.0.0.1",
            "port": fixture.port, "username": current_test_username(),
            "authType": "privateKey", "privateKeyPath": fixture.client_key,
            "trustedHostFingerprint": super::fingerprint_sha256_base64(&public),
            "enableResourceMonitoring": false, "enableExecChannel": true,
            "remotePath": fixture.remote_dir, "reconnectMode": "none",
        }),
    )
    .unwrap();
    app_open_profile(app.clone(), profile["id"].as_str().unwrap().into())
        .await
        .unwrap();
    let state = app.state::<WorkspaceState>();
    let tab = state.active_tab_id.read().await.clone().unwrap();
    timeout(Duration::from_secs(20), async {
        loop {
            if state
                .tabs
                .read()
                .await
                .iter()
                .any(|t| t.id == tab && t.status.is_connected())
            {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("loopback SSH worker did not connect");

    let git = fixture.remote_dir.join("Git's folder");
    fs::create_dir(&git).unwrap();
    setup(&git, "git", &["init", "--quiet"]);
    setup(&git, "git", &["config", "user.name", "FileTerm fixture"]);
    setup(
        &git,
        "git",
        &["config", "user.email", "fixture@example.invalid"],
    );
    let repo = fixture.remote_dir.join("repo");
    setup(
        &fixture.remote_dir,
        admin.to_str().unwrap(),
        &["create", "repo"],
    );
    let url = url::Url::from_file_path(&repo).unwrap();
    let svn_dir = fixture.remote_dir.join("SVN's folder");
    setup(
        &fixture.remote_dir,
        svn.to_str().unwrap(),
        &[
            "checkout",
            "--non-interactive",
            url.as_str(),
            "SVN's folder",
        ],
    );
    let revision = state.sessions.read().await[&tab]
        .ssh_connection_id
        .clone()
        .unwrap();
    let target = |dir: &Path| -> Target {
        serde_json::from_value(json!({
            "tabId": tab, "expectedSessionRevision": revision, "workingCopy": dir,
        }))
        .unwrap()
    };
    let filename = "a'b $HOME & 中文.txt";
    let message = "A quote's test: $HOME & *\n\nsecond line";
    for (kind, dir) in [(Kind::Git, git.as_path()), (Kind::Svn, svn_dir.as_path())] {
        let located = execute(&app, target(dir), Kind::Detect, Request::Locate)
            .await
            .unwrap();
        assert_eq!(located["kind"], json!(kind));
        let wc = Path::new(located["workingCopy"].as_str().unwrap());
        let run = |req| execute(&app, target(wc), kind, req);
        let paths = || vec![filename.to_owned()];
        fs::write(wc.join(filename), "first line\n").unwrap();
        let changes = run(Request::Status).await.unwrap();
        assert_eq!(changes["changes"][0]["path"], filename);
        run(Request::Add { paths: paths() }).await.unwrap();
        let diff = run(Request::Diff {
            paths: paths(),
            staged: kind == Kind::Git,
        })
        .await
        .unwrap();
        assert!(diff["output"].as_str().unwrap().contains("+first line"));
        run(Request::Commit {
            paths: paths(),
            message: message.into(),
        })
        .await
        .unwrap();
        assert_eq!(run(Request::Status).await.unwrap()["changes"], json!([]));
        assert_eq!(
            run(Request::Log {
                limit: None,
                skip: None,
            })
            .await
            .unwrap()["logs"][0]["message"],
            message
        );
        fs::write(wc.join(filename), "second line\n").unwrap();
        let diff = run(Request::Diff {
            paths: paths(),
            staged: false,
        })
        .await
        .unwrap();
        assert!(diff["output"].as_str().unwrap().contains("+second line"));
        let compare = run(Request::Compare {
            path: filename.into(),
            staged: false,
        })
        .await
        .unwrap();
        assert_eq!(compare["original"], "first line\n");
        assert_eq!(compare["modified"], "second line\n");
        if kind == Kind::Git {
            let nested = wc.join("test directory");
            fs::create_dir(&nested).unwrap();
            fs::write(nested.join(filename), "  spaces retained  \n\n").unwrap();
            let untracked = run(Request::Compare {
                path: format!("test directory/{filename}"),
                staged: false,
            })
            .await
            .unwrap();
            assert_eq!(untracked["original"], "");
            assert_eq!(untracked["modified"], "  spaces retained  \n\n");
            std::os::unix::fs::symlink(&repo, wc.join("outside")).unwrap();
            assert!(run(Request::Compare {
                path: "outside".into(),
                staged: false,
            })
            .await
            .is_err());
        }
    }
    assert!(!state.sessions.read().await[&tab]
        .terminal_transcript
        .contains("A quote's test"));
    let git = git.canonicalize().unwrap();
    // CWD, prompt or split changes update AI context without replacing the worker.
    state.touch_ai_session_revision(&tab).await;
    execute(&app, target(&git), Kind::Git, Request::Status)
        .await
        .unwrap();
    // A reconnect on the same tab must invalidate the old target, even if the
    // same working copy happens to be present on our local machine.
    state
        .sessions
        .write()
        .await
        .get_mut(&tab)
        .unwrap()
        .ssh_connection_id = Some(uuid::Uuid::new_v4().to_string());
    assert!(execute(&app, target(&git), Kind::Git, Request::Status)
        .await
        .is_err());
    {
        let mut sessions = state.sessions.write().await;
        let session = sessions.get_mut(&tab).unwrap();
        session.ssh_connection_id = Some(revision.clone());
        session.connected = false;
    }
    assert!(execute(&app, target(&git), Kind::Git, Request::Status)
        .await
        .is_err());
    app_close_tab(app.clone(), tab.clone()).await.unwrap();
    assert!(execute(&app, target(&git), Kind::Git, Request::Status)
        .await
        .is_err());
}
