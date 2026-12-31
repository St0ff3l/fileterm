#[tokio::test]
async fn standalone_tunnel_autostarts_without_a_shell_and_releases_its_port_on_stop() {
    use crate::commands::{
        app_list_tunnel_profiles, app_save_tunnel_profile, app_set_standalone_tunnel_running,
    };
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use serde_json::{json, Value};

    async fn wait_for_status(app: &AppHandle, id: &str, expected: &str) -> Value {
        let mut last_status = Value::Null;
        timeout(Duration::from_secs(5), async {
            loop {
                last_status = app_list_tunnel_profiles(app.clone())
                    .await
                    .unwrap()
                    .into_iter()
                    .find(|tunnel| tunnel["id"] == id)
                    .unwrap()["standaloneStatus"]
                    .clone();
                if last_status["status"] == expected {
                    break;
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("Expected {expected}, got {last_status}"));
        last_status
    }

    // OpenSSH allows forwarding but refuses shell, exec and subsystem channels.
    let fixture = start_openssh_fixture_with_config("MaxSessions 0\n");
    wait_for_openssh(fixture.port).await;
    let root = fixture.root.join("app");
    let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let app = AppHandle::from_web(runtime.clone());
    let public_host_key = russh::keys::load_public_key(fixture.root.join("host-key.pub")).unwrap();
    let fingerprint = super::fingerprint_sha256_base64(&public_host_key);
    let profile = crate::services::profile_ops::create_profile(
        &app,
        json!({
            "type": "ssh",
            "name": "Forwarding only",
            "host": "127.0.0.1",
            "port": fixture.port,
            "username": current_test_username(),
            "authType": "privateKey",
            "privateKeyPath": fixture.client_key,
            "trustedHostFingerprint": fingerprint,
        }),
    )
    .unwrap();
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let reserved = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bind_address = reserved.local_addr().unwrap();
    let input = json!({
        "name": "Forwarding only",
        "type": "ssh",
        "standalone": {"connectionId": profile["id"], "autoStart": true},
        "forwards": [{
            "id": "test-forward",
            "kind": "local",
            "bindHost": "127.0.0.1",
            "bindPort": bind_address.port(),
            "targetHost": "127.0.0.1",
            "targetPort": target.local_addr().unwrap().port(),
            "autoStart": false
        }]
    });
    let saved =
        app_save_tunnel_profile(app.clone(), serde_json::from_value(input.clone()).unwrap())
            .await
            .unwrap();
    let id = saved["id"].as_str().unwrap();
    let mut manual = input;
    manual["standalone"]["autoStart"] = json!(false);
    let manual = app_save_tunnel_profile(app.clone(), serde_json::from_value(manual).unwrap())
        .await
        .unwrap();
    let manual_id = manual["id"].as_str().unwrap();

    crate::services::tunnels::standalone::start_configured(&app);
    let failure = wait_for_status(&app, id, "error").await;
    assert!(
        failure["error"]
            .as_str()
            .unwrap()
            .contains("Tunnel listen failed"),
        "{failure}"
    );
    wait_for_status(&app, manual_id, "stopped").await;
    drop(reserved);

    assert_eq!(
        app_set_standalone_tunnel_running(app.clone(), id.into(), true)
            .await
            .unwrap()["status"],
        "starting"
    );
    wait_for_status(&app, id, "running").await;
    assert!(app
        .state::<crate::services::WorkspaceState>()
        .tabs
        .read()
        .await
        .is_empty());

    timeout(Duration::from_secs(3), async {
        let mut client = tokio::net::TcpStream::connect(bind_address).await.unwrap();
        let (mut remote, _) = target.accept().await.unwrap();
        remote.write_all(b"tunnel").await.unwrap();
        let mut data = [0; 6];
        client.read_exact(&mut data).await.unwrap();
        assert_eq!(&data, b"tunnel");

        app_set_standalone_tunnel_running(app.clone(), id.into(), false)
            .await
            .unwrap();
        wait_for_status(&app, id, "stopped").await;
        assert_eq!(client.read(&mut data).await.unwrap(), 0);
        TcpListener::bind(bind_address).await.unwrap();
    })
    .await
    .unwrap();

    // A new startup can forward the same address after cleanup.
    crate::services::tunnels::standalone::start_configured(&app);
    wait_for_status(&app, id, "running").await;
    app_set_standalone_tunnel_running(app.clone(), id.into(), false)
        .await
        .unwrap();
    wait_for_status(&app, id, "stopped").await;
    // Background startup must preserve host verification without a renderer.
    crate::commands::app_clear_trusted_host_fingerprint(
        app.clone(),
        profile["id"].as_str().unwrap().into(),
    )
    .await
    .unwrap();
    let mut events = runtime.subscribe_events();
    crate::services::tunnels::standalone::start_configured(&app);
    let failure = wait_for_status(&app, id, "error").await;
    assert!(
        failure["error"]
            .as_str()
            .unwrap()
            .contains("host-verification"),
        "{failure}"
    );
    while let Ok(event) = events.try_recv() {
        assert_ne!(event.event, "ssh:interaction");
    }
}
