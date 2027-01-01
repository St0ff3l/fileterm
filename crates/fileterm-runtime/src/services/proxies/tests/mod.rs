use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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
    assert!(
        test_proxy(&app, stale)
            .await
            .unwrap_err()
            .to_string()
            .contains("代理配置已更改")
    );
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
