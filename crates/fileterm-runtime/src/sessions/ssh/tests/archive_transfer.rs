fn transfer_fixture_app(fixture: &OpenSshFixture) -> crate::runtime::AppHandle {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = fixture.root.join("app");
    AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root))
}

fn transfer_fixture_profile(fixture: &OpenSshFixture, app: &crate::runtime::AppHandle) -> String {
    use serde_json::json;
    let public = russh::keys::load_public_key(fixture.root.join("host-key.pub")).unwrap();
    let profile = crate::services::profile_ops::create_profile(
        app,
        json!({
            "type": "ssh", "name": "Archive fixture", "host": "127.0.0.1",
            "port": fixture.port, "username": current_test_username(),
            "authType": "privateKey", "privateKeyPath": fixture.client_key,
            "trustedHostFingerprint": super::fingerprint_sha256_base64(&public),
            "enableResourceMonitoring": false, "enableExecChannel": true,
            "remotePath": fixture.remote_dir, "reconnectMode": "none",
        }),
    )
    .unwrap();
    profile["id"].as_str().unwrap().into()
}

async fn connect_transfer_fixture(app: &crate::runtime::AppHandle, id: &str) -> String {
    use crate::services::WorkspaceState;
    crate::commands::app_open_profile(app.clone(), id.into())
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
                && state
                    .sessions
                    .read()
                    .await
                    .get(&tab)
                    .is_some_and(|s| s.remote_capabilities.is_some() && !s.remote_files_loading)
            {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("loopback SSH worker did not connect");

    tab
}

#[tokio::test]
async fn real_openssh_archive_transfer() {
    use crate::commands::app_close_tab;
    use crate::runtime::AppHandle;
    use crate::services::transfers;
    use serde_json::json;
    use std::{fs, path::Path};
    async fn send(
        app: &AppHandle,
        tab: &str,
        upload: bool,
        from: &Path,
        to: &Path,
        gzip: bool,
    ) -> String {
        let paths = [from.join("dir ' $HOME 中文"), from.join("-file")];
        transfers::archive::queue(
            app,
            tab.into(),
            upload,
            paths[0].to_str().unwrap().into(),
            to.to_str().unwrap().into(),
            json!({"paths":paths,"gzip":gzip}),
        )
        .await
        .unwrap();
        timeout(Duration::from_secs(20), async {
            loop {
                let task = transfers::list(app).await.unwrap().pop().unwrap();
                if task.terminal() {
                    assert!(!task.resumable);
                    return format!("{} {:?}", task.status, task.message);
                }
                sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .unwrap()
    }
    let fixture = start_openssh_fixture_with_config("SetEnv HISTFILE=/dev/null\n");
    wait_for_openssh(fixture.port).await;
    let app = transfer_fixture_app(&fixture);
    let profile = transfer_fixture_profile(&fixture, &app);
    let tab = connect_transfer_fixture(&app, &profile).await;

    for gzip in [false, true] {
        let src = fixture.root.join(format!("source{gzip}"));
        let remote = fixture.remote_dir.join(format!("target '{gzip}"));
        let dst = fixture.root.join(format!("out{gzip}"));
        let name = "dir ' $HOME 中文";
        fs::create_dir_all(src.join(name).join("empty")).unwrap();
        fs::create_dir_all(&remote).unwrap();
        fs::write(src.join("-file"), b"\x00hello\xff").unwrap();
        let data: Vec<_> = (0..1_500_000).map(|i| (i % 251) as u8).collect();
        fs::write(src.join(name).join("test"), &data).unwrap();
        for i in 0..50 {
            fs::write(src.join(name).join(i.to_string()), [i as u8; 4096]).unwrap();
        }
        assert_eq!(
            send(&app, &tab, true, &src, &remote, gzip).await,
            "done None"
        );
        assert_eq!(
            send(&app, &tab, false, &remote, &dst, gzip).await,
            "done None"
        );
        assert_eq!(fs::read(dst.join(name).join("test")).unwrap(), data);
        assert_eq!(fs::read(dst.join("-file")).unwrap(), b"\x00hello\xff");
        assert!(dst.join(name).join("empty").is_dir());
        for i in 0..50 {
            assert_eq!(
                fs::read(dst.join(name).join(i.to_string())).unwrap(),
                [i as u8; 4096]
            );
        }
        fs::write(remote.join("-file"), "keep").unwrap();
        assert!(send(&app, &tab, true, &src, &remote, gzip)
            .await
            .starts_with("failed"));
        assert_eq!(fs::read(remote.join("-file")).unwrap(), b"keep");
        assert!(send(&app, &tab, false, &remote, &dst, gzip)
            .await
            .starts_with("failed"));
        assert_eq!(fs::read(dst.join("-file")).unwrap(), b"\x00hello\xff");
    }

    for upload in [true, false] {
        let local = fixture.root.join("stop");
        fs::create_dir_all(&local).unwrap();
        let (source, target) = if upload {
            (&local, &fixture.remote_dir)
        } else {
            (&fixture.remote_dir, &local)
        };
        let name = format!("cancel-{upload}");
        let path = source.join(&name);
        // A sparse file can fit in a handful of tar records on Linux and
        // finish before the test observes staging. Force real data in flight.
        let mut source_file = fs::File::create(&path).unwrap();
        let mut payload = std::io::Read::take(std::io::repeat(0x5a), 64 * 1024 * 1024);
        std::io::copy(&mut payload, &mut source_file).unwrap();
        drop(source_file);
        transfers::archive::queue(
            &app,
            tab.clone(),
            upload,
            path.to_str().unwrap().into(),
            target.to_str().unwrap().into(),
            json!({"paths":[path],"gzip":false}),
        )
        .await
        .unwrap();
        let id = transfers::list(&app).await.unwrap().pop().unwrap().id;
        let staged = || {
            fs::read_dir(target).unwrap().any(|p| {
                p.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".fileterm-")
            })
        };
        timeout(Duration::from_secs(5), async {
            while !staged() {
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        transfers::discard(&app, id, false).await.unwrap();
        timeout(Duration::from_secs(5), async {
            while staged() {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert!(!target.join(name).exists());
        assert_eq!(
            transfers::list(&app).await.unwrap().pop().unwrap().status,
            "canceled"
        );
    }
    app_close_tab(app.clone(), tab).await.unwrap();
}

#[tokio::test]
#[ignore = "requires loopback sshd and an in-flight download"]
async fn real_openssh_quit_and_resume() {
    use crate::services::transfers;
    use std::fs;
    let fixture = start_openssh_fixture_with_config("SetEnv HISTFILE=/dev/null\n");
    wait_for_openssh(fixture.port).await;
    let remote = fixture.remote_dir.join("restart.bin");
    let local = fixture.root.join("out");
    fs::create_dir_all(&local).unwrap();
    let data: Vec<_> = (0..32 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
    fs::write(&remote, &data).unwrap();
    let app = transfer_fixture_app(&fixture);
    let profile = transfer_fixture_profile(&fixture, &app);
    let tab = connect_transfer_fixture(&app, &profile).await;
    let id = transfers::create_download(
        &app,
        tab,
        remote.to_string_lossy().into_owned(),
        local.to_string_lossy().into_owned(),
        None,
        None,
    )
    .await
    .unwrap();
    let partial = std::path::PathBuf::from(
        transfers::list(&app)
            .await
            .unwrap()
            .pop()
            .unwrap()
            .partial_path
            .unwrap(),
    );
    timeout(Duration::from_secs(20), async {
        while !fs::metadata(&partial).is_ok_and(|m| m.len() > 0) {
            sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap();
    let checkpoint = transfers::shutdown_checkpoint(&app).await.unwrap();
    let bytes = fs::metadata(&partial).unwrap().len();
    assert!(bytes > 0 && bytes < data.len() as u64);
    crate::commands::shutdown_session_workers(&app).await;
    drop(app);
    drop(checkpoint);

    let app = transfer_fixture_app(&fixture);
    let task = transfers::list(&app).await.unwrap().pop().unwrap();
    assert_eq!(task.id, id);
    assert_eq!(task.status, "paused");
    let tab = connect_transfer_fixture(&app, &profile).await;
    transfers::resume(&app, id).await.unwrap();
    timeout(Duration::from_secs(60), async {
        loop {
            let task = transfers::list(&app).await.unwrap().pop().unwrap();
            if task.terminal() {
                assert_eq!(task.status, "done", "{:?}", task.message);
                break;
            }
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    let output = fs::read(local.join("restart.bin")).unwrap();
    assert_eq!(output.len(), data.len());
    assert!(output == data);
    assert!(!partial.exists());
    crate::commands::app_close_tab(app.clone(), tab)
        .await
        .unwrap();
}
