use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn referenced_routes_do_not_deadlock_while_counting_usage() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!("fileterm-route-usage-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let proxy_input = serde_json::json!({"name":"proxy","type":"socks5","host":"example.test","port":1080,"password":"secret"});
    let tunnel_input = serde_json::json!({"name":"tunnel","type":"http","scriptUrl":"https://example.test","token":"secret"});
    let proxy_id = save(&app, serde_json::from_value(proxy_input.clone()).unwrap()).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let tunnel_id =
        crate::services::tunnels::save(&app, serde_json::from_value(tunnel_input.clone()).unwrap())
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
    fs::write(root.join("profiles.json"), serde_json::to_vec(&serde_json::json!([{"id":"p1","name":"profile","type":"ssh","host":"example.test","port":22,"proxyProfileId":proxy_id,"tunnelProfileId":tunnel_id}])).unwrap()).unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    let worker_root = root.clone();
    std::thread::spawn(move || {
        assert_eq!(list(&app).unwrap()[0]["usageCount"], 1);
        assert_eq!(
            crate::services::tunnels::list(&app).unwrap()[0]["usageCount"],
            1
        );
        let mut next_proxy = proxy_input;
        next_proxy["id"] = serde_json::json!(proxy_id);
        save(&app, serde_json::from_value(next_proxy).unwrap()).unwrap();
        let mut next_tunnel = tunnel_input;
        next_tunnel["id"] = serde_json::json!(tunnel_id);
        crate::services::tunnels::save(&app, serde_json::from_value(next_tunnel).unwrap()).unwrap();
        assert!(delete(&app, &proxy_id).is_err());
        assert!(crate::services::tunnels::delete(&app, &tunnel_id).is_err());
        fs::remove_dir_all(worker_root).unwrap();
        send.send(()).unwrap();
    });
    recv.recv_timeout(std::time::Duration::from_secs(10))
        .expect("route operations deadlocked or failed");
}

#[test]
fn paired_proxy_reads_never_mix_concurrent_updates() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!("fileterm-proxy-pair-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let input = serde_json::json!({"name":"0","type":"socks5","host":"example.test","port":1080,"password":"0"});
    let id = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for i in 1..=25 {
                let mut input = input.clone();
                input["id"] = serde_json::json!(id);
                input["name"] = serde_json::json!(i.to_string());
                input["password"] = serde_json::json!(i.to_string());
                save(&app, serde_json::from_value(input).unwrap()).unwrap();
            }
        });
        for _ in 0..50 {
            let (profile, secret) = get_with_secret_internal(&root, &id).unwrap().unwrap();
            assert_eq!(Some(profile.name), secret);
        }
        writer.join().unwrap();
    });
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn validates_stored_proxy_profile_serialization() {
    let proxy = StoredProxyProfile {
        id: "test-id-1".to_string(),
        name: "My SOCKS5".to_string(),
        proxy_type: "socks5".to_string(),
        host: "127.0.0.1".to_string(),
        port: 1080,
        username: Some("user".to_string()),
        created_at: 1000,
        updated_at: 2000,
    };
    let json = serde_json::to_string(&proxy).unwrap();
    assert!(json.contains("\"type\":\"socks5\""));
    assert!(json.contains("\"host\":\"127.0.0.1\""));
    assert!(json.contains("\"port\":1080"));
    let decoded: StoredProxyProfile = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, proxy);
}

#[test]
fn validates_proxies_file_storage_and_secrets() {
    let directory =
        std::env::temp_dir().join(format!("fileterm-proxy-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&directory).expect("fixture directory should be created");
    let paths = ProxyPaths::for_root(&directory);

    // Initially empty
    let list = read_proxies(&paths).unwrap();
    assert!(list.is_empty());

    // Write proxy
    let proxy = StoredProxyProfile {
        id: "p1".to_string(),
        name: "Dev Proxy".to_string(),
        proxy_type: "http".to_string(),
        host: "10.0.0.1".to_string(),
        port: 8080,
        username: Some("admin".to_string()),
        created_at: 12345,
        updated_at: 12345,
    };
    write_proxies(&paths, std::slice::from_ref(&proxy)).unwrap();

    let loaded = read_proxies(&paths).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0], proxy);

    // Internal lookup
    let found = get_internal(&directory, "p1").unwrap();
    assert_eq!(found, Some(proxy));
    let not_found = get_internal(&directory, "nonexistent").unwrap();
    assert_eq!(not_found, None);

    // Write and read secrets
    let mut secrets = StoredProxySecrets::default();
    let encrypted =
        crate::services::secret_crypto::encrypt(&directory, "proxy/p1/password", "secret-pass-123")
            .unwrap();
    secrets.passwords.insert("p1".to_string(), encrypted);
    write_secrets(&paths, &secrets).unwrap();

    let secret_val = get_secret_internal(&directory, "p1").unwrap();
    assert_eq!(secret_val.as_deref(), Some("secret-pass-123"));

    fs::remove_dir_all(directory).expect("fixture directory should be removed");
}

#[tokio::test]
async fn target_probe_uses_http_connect_instead_of_only_opening_the_proxy_socket() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root = std::env::temp_dir().join(format!("fileterm-proxy-target-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut data = Vec::new();
        let mut chunk = [0u8; 256];
        loop {
            let count = timeout(Duration::from_secs(2), socket.read(&mut chunk))
                .await
                .unwrap()
                .unwrap();
            if count == 0 {
                break;
            }
            data.extend_from_slice(&chunk[..count]);
            if data.windows(4).any(|window| window == b"\r\n\r\n") {
                socket
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await
                    .unwrap();
                break;
            }
        }
        String::from_utf8_lossy(&data).to_string()
    });
    let input: TestProxyInput = serde_json::from_value(serde_json::json!({
        "type":"http", "host":"127.0.0.1", "port":port, "target":"example.test:443", "username":"user", "password":"pass"
    }))
    .unwrap();
    let result = test_proxy(&app, input).await.unwrap();
    let request = server.await.unwrap();
    assert!(result.success, "{:?}", result.error);
    assert!(
        request.starts_with("CONNECT example.test:443 HTTP/1.1\r\n"),
        "{request:?}"
    );
    assert!(request.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn target_parser_accepts_ipv6_and_rejects_ambiguous_or_unsafe_values() {
    assert_eq!(
        parse_probe_target(" example.test:443 ").unwrap(),
        ("example.test", 443)
    );
    assert_eq!(
        parse_probe_target("[2001:db8::1]:22").unwrap(),
        ("2001:db8::1", 22)
    );
    for input in [
        "",
        "host",
        "host:0",
        "host:65536",
        "::1:22",
        "[bad]:22",
        "host/path:22",
        "host\r\nInjected:22",
    ] {
        assert!(parse_probe_target(input).is_err(), "{input:?}");
    }
}

#[tokio::test]
async fn target_probe_authenticates_and_connects_through_socks5() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root = std::env::temp_dir().join(format!("fileterm-proxy-socks-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut greeting = [0; 4];
        socket.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [5, 2, 0, 2]);
        socket.write_all(&[5, 2]).await.unwrap();
        let mut head = [0; 2];
        socket.read_exact(&mut head).await.unwrap();
        assert_eq!(head, [1, 4]);
        let mut user = [0; 4];
        socket.read_exact(&mut user).await.unwrap();
        let mut length = [0];
        socket.read_exact(&mut length).await.unwrap();
        let mut password = vec![0; length[0] as usize];
        socket.read_exact(&mut password).await.unwrap();
        assert_eq!(&user, b"user");
        assert_eq!(&password, b"pass");
        socket.write_all(&[1, 0]).await.unwrap();
        let mut prefix = [0; 5];
        socket.read_exact(&mut prefix).await.unwrap();
        assert_eq!(&prefix[..4], &[5, 1, 0, 3]);
        let mut target = vec![0; prefix[4] as usize];
        socket.read_exact(&mut target).await.unwrap();
        let mut port = [0; 2];
        socket.read_exact(&mut port).await.unwrap();
        assert_eq!(&target, b"example.test");
        assert_eq!(u16::from_be_bytes(port), 443);
        socket
            .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0])
            .await
            .unwrap();
    });
    let input: TestProxyInput = serde_json::from_value(serde_json::json!({
        "type":"socks5", "host":"127.0.0.1", "port":port,
        "username":"user", "password":"pass", "target":"example.test:443"
    }))
    .unwrap();
    let result = test_proxy(&app, input).await.unwrap();
    assert!(result.success, "{:?}", result.error);
    server.await.unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn default_socks_probe_rejects_no_acceptable_authentication_method() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root = std::env::temp_dir().join(format!("fileterm-proxy-reject-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut greeting = [0; 3];
        socket.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [5, 1, 0]);
        socket.write_all(&[5, 0xff]).await.unwrap();
    });
    let input: TestProxyInput = serde_json::from_value(
        serde_json::json!({"type":"socks5", "host":"127.0.0.1", "port":port}),
    )
    .unwrap();
    assert!(!test_proxy(&app, input).await.unwrap().success);
    server.await.unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn saved_proxy_target_uses_stored_credentials_and_reports_refusal() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root = std::env::temp_dir().join(format!("fileterm-proxy-saved-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let paths = ProxyPaths::for_root(&root);
    write_proxies(
        &paths,
        &[StoredProxyProfile {
            id: "saved".into(),
            name: "Saved".into(),
            proxy_type: "http".into(),
            host: "127.0.0.1".into(),
            port,
            username: Some("user".into()),
            created_at: 1,
            updated_at: 1,
        }],
    )
    .unwrap();
    let mut secrets = StoredProxySecrets::default();
    secrets.passwords.insert(
        "saved".into(),
        crate::services::secret_crypto::encrypt(&root, "proxy/saved/password", "pass").unwrap(),
    );
    write_secrets(&paths, &secrets).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut data = Vec::new();
        let mut chunk = [0; 256];
        loop {
            let count = timeout(Duration::from_secs(2), socket.read(&mut chunk))
                .await
                .unwrap()
                .unwrap();
            if count == 0 {
                break;
            }
            data.extend_from_slice(&chunk[..count]);
            if data.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n")
            .await
            .unwrap();
        String::from_utf8_lossy(&data).to_string()
    });
    let input: TestProxyInput =
        serde_json::from_value(serde_json::json!({"id":"saved", "target":"example.test:443"}))
            .unwrap();
    let result = test_proxy(&app, input).await.unwrap();
    assert!(!result.success);
    assert!(result
        .error
        .as_deref()
        .is_some_and(|error| error.contains("403")));
    assert!(server
        .await
        .unwrap()
        .contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"));
    let changed: TestProxyInput = serde_json::from_value(serde_json::json!({
        "id":"saved", "type":"http", "host":"other.test", "port":port, "username":"user", "target":"example.test:443"
    })).unwrap();
    let error = test_proxy(&app, changed).await.unwrap_err().to_string();
    assert!(error.contains("代理配置已更改"));
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn saved_socks_proxy_default_probe_authenticates_without_a_target() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root = std::env::temp_dir().join(format!(
        "fileterm-proxy-saved-socks-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let paths = ProxyPaths::for_root(&root);
    write_proxies(
        &paths,
        &[StoredProxyProfile {
            id: "saved".into(),
            name: "Saved".into(),
            proxy_type: "socks5".into(),
            host: "127.0.0.1".into(),
            port,
            username: Some("user".into()),
            created_at: 1,
            updated_at: 1,
        }],
    )
    .unwrap();
    let mut secrets = StoredProxySecrets::default();
    secrets.passwords.insert(
        "saved".into(),
        crate::services::secret_crypto::encrypt(&root, "proxy/saved/password", "pass").unwrap(),
    );
    write_secrets(&paths, &secrets).unwrap();
    let server = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut greeting = [0; 4];
            socket.read_exact(&mut greeting).await.unwrap();
            assert_eq!(greeting, [5, 2, 0, 2]);
            socket.write_all(&[5, 2]).await.unwrap();
            let mut header = [0; 2];
            socket.read_exact(&mut header).await.unwrap();
            assert_eq!(header, [1, 4]);
            let mut user = [0; 4];
            socket.read_exact(&mut user).await.unwrap();
            let mut length = [0];
            socket.read_exact(&mut length).await.unwrap();
            let mut password = vec![0; length[0] as usize];
            socket.read_exact(&mut password).await.unwrap();
            assert_eq!(&user, b"user");
            assert_eq!(&password, b"pass");
            socket.write_all(&[1, 0]).await.unwrap();
        }
    });
    let stale: TestProxyInput = serde_json::from_value(serde_json::json!({
        "id":"saved", "type":"socks5", "host":"127.0.0.1", "port":port, "username":"other"
    }))
    .unwrap();
    assert!(test_proxy(&app, stale)
        .await
        .unwrap_err()
        .to_string()
        .contains("代理配置已更改"));
    for json in [
        serde_json::json!({"id":"saved"}),
        serde_json::json!({"id":"saved", "name":"Saved", "type":"socks5", "host":"127.0.0.1", "port":port, "username":"user"}),
    ] {
        let input: TestProxyInput = serde_json::from_value(json).unwrap();
        let result = test_proxy(&app, input).await.unwrap();
        assert!(result.success, "{:?}", result.error);
    }
    server.await.unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn target_probe_times_out_when_proxy_drips_partial_response() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use tokio::net::TcpListener;
    let root =
        std::env::temp_dir().join(format!("fileterm-proxy-timeout-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        loop {
            if socket.write_all(b"H").await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let input: TestProxyInput = serde_json::from_value(serde_json::json!({
        "type":"http", "host":"127.0.0.1", "port":port, "target":"example.test:443"
    }))
    .unwrap();
    let result = tokio::time::timeout(Duration::from_secs(18), test_proxy(&app, input))
        .await
        .unwrap()
        .unwrap();
    assert!(!result.success);
    assert_eq!(result.error.as_deref(), Some("代理目标连接超时"));
    server.abort();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stale_edit_cannot_overwrite_configuration_or_secret() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!("fileterm-route-race-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let initial = serde_json::json!({ "name": "initial", "type": "socks5", "host": "example.test", "port": 1080, "password": "initial-secret" });
    let created = save(&app, serde_json::from_value(initial.clone()).unwrap()).unwrap();
    let mut newer = initial.clone();
    newer["id"] = created["id"].clone();
    newer["expectedUpdatedAt"] = created["updatedAt"].clone();
    newer["name"] = serde_json::json!("newer");
    newer["password"] = serde_json::json!("new-secret");
    let saved = save(&app, serde_json::from_value(newer.clone()).unwrap()).unwrap();
    assert!(saved["updatedAt"].as_u64().unwrap() > created["updatedAt"].as_u64().unwrap());
    newer["name"] = serde_json::json!("stale");
    newer["password"] = serde_json::json!("stale-secret");
    assert!(save(&app, serde_json::from_value(newer).unwrap()).is_err());
    let id = created["id"].as_str().unwrap();
    assert_eq!(get_internal(&root, id).unwrap().unwrap().name, "newer");
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some("new-secret")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unreadable_secrets_do_not_allow_save_or_delete_to_replace_data() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root =
        std::env::temp_dir().join(format!("fileterm-route-corrupt-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let mut input = serde_json::json!({"name":"proxy","type":"socks5","host":"example.test","port":1080,"password":"secret"});
    let saved = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap();
    let id = saved["id"].as_str().unwrap();
    let paths = ProxyPaths::for_app(&app).unwrap();
    let original_profiles = fs::read(&paths.proxies_path).unwrap();
    for invalid in ["", "not json"] {
        fs::write(root.join("proxy-secrets.json"), invalid).unwrap();
        input["id"] = serde_json::json!(id);
        input["password"] = serde_json::json!("replacement");
        assert!(list(&app).is_err());
        assert!(save(&app, serde_json::from_value(input.clone()).unwrap()).is_err());
        assert!(delete(&app, id).is_err());
        assert_eq!(
            fs::read_to_string(root.join("proxy-secrets.json")).unwrap(),
            invalid
        );
        assert_eq!(fs::read(&paths.proxies_path).unwrap(), original_profiles);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn concurrent_runtimes_do_not_overwrite_a_newer_edit_or_secret() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use std::sync::Barrier;
    let root = std::env::temp_dir().join(format!(
        "fileterm-route-concurrent-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&root).unwrap();
    let open = || {
        AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ))
    };
    let first = open();
    let second = open();
    let mut input = serde_json::json!({"name":"proxy","type":"socks5","host":"example.test","port":1080,"password":"original"});
    let saved = save(&first, serde_json::from_value(input.clone()).unwrap()).unwrap();
    input["id"] = saved["id"].clone();
    input["expectedUpdatedAt"] = saved["updatedAt"].clone();
    let mut other = input.clone();
    input["name"] = serde_json::json!("first");
    input["password"] = serde_json::json!("first");
    other["name"] = serde_json::json!("second");
    other["password"] = serde_json::json!("second");
    let barrier = Barrier::new(2);
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            save(&first, serde_json::from_value(input).unwrap())
        });
        let b = scope.spawn(|| {
            barrier.wait();
            save(&second, serde_json::from_value(other).unwrap())
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_ne!(a.is_ok(), b.is_ok());
    let winner = if a.is_ok() { "first" } else { "second" };
    let id = saved["id"].as_str().unwrap();
    assert_eq!(get_internal(&root, id).unwrap().unwrap().name, winner);
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some(winner)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unreadable_public_store_does_not_replace_existing_secrets() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!(
        "fileterm-route-public-corrupt-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let input = serde_json::json!({"name":"proxy","type":"socks5","host":"example.test","port":1080,"password":"secret"});
    let saved = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap();
    let id = saved["id"].as_str().unwrap();
    let paths = ProxyPaths::for_app(&app).unwrap();
    let original_secrets = fs::read(root.join("proxy-secrets.json")).unwrap();
    for invalid in ["", "not json"] {
        fs::write(&paths.proxies_path, invalid).unwrap();
        assert!(list(&app).is_err());
        assert!(save(&app, serde_json::from_value(input.clone()).unwrap()).is_err());
        assert!(delete(&app, id).is_err());
        assert_eq!(fs::read_to_string(&paths.proxies_path).unwrap(), invalid);
        assert_eq!(
            fs::read(root.join("proxy-secrets.json")).unwrap(),
            original_secrets
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn inaccessible_store_is_not_treated_as_missing() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("fileterm-route-denied-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
    let permission_enforced = root.join("probe").try_exists().is_err();
    let paths = ProxyPaths::for_root(&root);
    let public = read_proxies(&paths);
    let secret = read_secrets(&paths);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(root).unwrap();
    if permission_enforced {
        assert!(public.is_err());
        assert!(secret.is_err());
    }
}
