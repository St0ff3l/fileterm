use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::header::{COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite;
use tower::ServiceExt;

use crate::runtime::{AppHandle, StandaloneRuntime};
use crate::web::{build_router, WebServerState, WEB_SESSION_COOKIE};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn test_state(temp: &TempDirGuard) -> WebServerState {
    let data_dir = temp.path().join("data");
    let config_dir = temp.path().join("config");
    let home_dir = temp.path().join("home");
    let dist_dir = temp.path().join("dist");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::create_dir_all(&home_dir).unwrap();
    std::fs::create_dir_all(&dist_dir).unwrap();
    std::fs::write(
        dist_dir.join("index.html"),
        "<!doctype html><html><body>ok</body></html>",
    )
    .unwrap();

    let runtime = StandaloneRuntime::new(data_dir, config_dir, home_dir);
    let app = AppHandle::from_web(Arc::clone(&runtime));
    WebServerState::new(app, runtime, dist_dir, "test-secret-token".to_string())
}

#[tokio::test]
async fn healthz_and_bootstrap_and_origin_guards() {
    let temp = TempDirGuard::new("fileterm-web-test-http");
    let app = build_router(test_state(&temp));

    let health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);
    let health_bytes = axum::body::to_bytes(health_resp.into_body(), 1024 * 64)
        .await
        .unwrap();
    let health_json: Value = serde_json::from_slice(&health_bytes).unwrap();
    assert_eq!(health_json["ok"], true);
    assert_eq!(health_json["runtime"], "web");

    let boot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/bootstrap")
                .header(HOST, "127.0.0.1:18420")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(boot_resp.status(), StatusCode::OK);
    let set_cookie = boot_resp
        .headers()
        .get(SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(set_cookie.contains(&format!("{WEB_SESSION_COOKIE}=test-secret-token")));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    let boot_bytes = axum::body::to_bytes(boot_resp.into_body(), 1024 * 64)
        .await
        .unwrap();
    let boot_json: Value = serde_json::from_slice(&boot_bytes).unwrap();
    assert_eq!(boot_json["isDesktop"], false);
    assert_eq!(boot_json["platform"], "web");
    assert_eq!(boot_json["runtimeName"], "Web");

    // Cross-origin POST /api/rpc must be rejected with 403 Forbidden.
    let cross_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rpc")
                .header(HOST, "127.0.0.1:18420")
                .header(ORIGIN, "https://evil.example.com")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "command": "app_get_snapshot", "args": {} }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_origin.status(), StatusCode::FORBIDDEN);

    // Same-origin POST /api/rpc succeeds.
    let rpc_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rpc")
                .header(HOST, "127.0.0.1:18420")
                .header(ORIGIN, "http://127.0.0.1:18420")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "command": "app_get_snapshot", "args": {} }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rpc_resp.status(), StatusCode::OK);
    let rpc_bytes = axum::body::to_bytes(rpc_resp.into_body(), 1024 * 256)
        .await
        .unwrap();
    let rpc_json: Value = serde_json::from_slice(&rpc_bytes).unwrap();
    assert!(rpc_json["data"]["tabs"].is_array());
}

#[tokio::test]
async fn websocket_enforces_cookie_streams_terminal_and_cleans_up_per_client() {
    let temp = TempDirGuard::new("fileterm-web-test-ws");
    let state = test_state(&temp);
    let router = build_router(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    // Missing session cookie -> 401.
    let no_cookie_req = http_ws_request(&format!("ws://{addr}/api/ws?clientId=c1"), None);
    let err = tokio_tungstenite::connect_async(no_cookie_req)
        .await
        .unwrap_err();
    match err {
        tungstenite::Error::Http(resp) => assert_eq!(resp.status(), StatusCode::UNAUTHORIZED),
        other => panic!("unexpected ws error: {other:?}"),
    }

    // Valid cookie -> connects two clients independently.
    let req1 = http_ws_request(
        &format!("ws://{addr}/api/ws?clientId=client-1&windowLabel=main"),
        Some(&format!("{WEB_SESSION_COOKIE}=test-secret-token")),
    );
    let req2 = http_ws_request(
        &format!("ws://{addr}/api/ws?clientId=client-2&windowLabel=main"),
        Some(&format!("{WEB_SESSION_COOKIE}=test-secret-token")),
    );
    let (mut ws1, _) = tokio_tungstenite::connect_async(req1).await.unwrap();
    let (mut ws2, _) = tokio_tungstenite::connect_async(req2).await.unwrap();

    ws1.send(tungstenite::Message::Text(
        json!({ "type": "subscribe_terminal" }).to_string().into(),
    ))
    .await
    .unwrap();
    ws2.send(tungstenite::Message::Text(
        json!({ "type": "subscribe_terminal" }).to_string().into(),
    ))
    .await
    .unwrap();

    let sub1 = next_ws_json(&mut ws1).await;
    assert_eq!(sub1["event"], "web:terminal-subscribed");
    let chan1 = sub1["payload"]["channelId"].as_u64().unwrap() as u32;

    let sub2 = next_ws_json(&mut ws2).await;
    assert_eq!(sub2["event"], "web:terminal-subscribed");
    let chan2 = sub2["payload"]["channelId"].as_u64().unwrap() as u32;
    assert_ne!(chan1, chan2);
    assert_eq!(state.runtime.workspace.terminal_channel_ids().len(), 2);

    // Emit an event and verify broadcast + terminal output delivery.
    state
        .app
        .emit("workspace:test-ping", json!({ "ok": true }))
        .unwrap();
    state
        .runtime
        .workspace
        .publish_terminal_output("tab-1", "hello web");

    let mut saw_event = false;
    let mut saw_terminal = false;
    for _ in 0..4 {
        let msg = next_ws_json(&mut ws1).await;
        if msg["type"] == "event" && msg["event"] == "workspace:test-ping" {
            saw_event = true;
        }
        if msg["type"] == "terminal_data" && msg["payload"]["chunk"] == "hello web" {
            saw_terminal = true;
            let delivery_id = msg["payload"]["deliveryId"].as_u64().unwrap();
            ws1.send(tungstenite::Message::Text(
                json!({ "type": "ack_terminal", "channelId": chan1, "deliveryId": delivery_id })
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        }
        if saw_event && saw_terminal {
            break;
        }
    }
    assert!(saw_event);
    assert!(saw_terminal);

    // Closing client 1 cleans up only client 1's terminal subscription.
    drop(ws1);
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while state.runtime.workspace.terminal_channel_ids().len() != 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(state
        .runtime
        .workspace
        .terminal_channel_ids()
        .contains(&chan2));

    drop(ws2);
    server.abort();
}

#[tokio::test]
async fn stage_upload_export_connections_and_logs_work() {
    let temp = TempDirGuard::new("fileterm-web-test-files");
    let state = test_state(&temp);
    let app = build_router(state.clone());

    let boundary = "----FileTermTestBoundary";
    let multipart_body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"hello.txt\"\r\nContent-Type: text/plain\r\n\r\nhello-upload\r\n--{boundary}--\r\n"
    );
    let upload_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/web/stage-upload")
                .header(HOST, "127.0.0.1:18420")
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(multipart_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_resp.status(), StatusCode::OK);
    let upload_bytes = axum::body::to_bytes(upload_resp.into_body(), 64 * 1024)
        .await
        .unwrap();
    let upload_json: Value = serde_json::from_slice(&upload_bytes).unwrap();
    let staged_path = PathBuf::from(upload_json["paths"][0].as_str().unwrap());
    assert_eq!(
        std::fs::read_to_string(&staged_path).unwrap(),
        "hello-upload"
    );

    let export_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/web/export-connections?format=fileterm")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(export_resp.status(), StatusCode::OK);

    let log_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/web/logs/app.log")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(log_resp.status(), StatusCode::OK);
}

fn http_ws_request(url: &str, cookie: Option<&str>) -> tungstenite::handshake::client::Request {
    use tungstenite::client::IntoClientRequest;
    let mut req = url.into_client_request().unwrap();
    if let Some(cookie) = cookie {
        req.headers_mut().insert(COOKIE, cookie.parse().unwrap());
    }
    req
}

async fn next_ws_json<S>(ws: &mut S) -> Value
where
    S: StreamExt<Item = Result<tungstenite::Message, tungstenite::Error>> + Unpin,
{
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while let Some(Ok(msg)) = ws.next().await {
            if let tungstenite::Message::Text(text) = msg {
                return serde_json::from_str::<Value>(&text).unwrap();
            }
        }
        panic!("websocket closed before receiving JSON frame");
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn staged_download_streams_chunks_and_cleans_up_on_disconnect() {
    let temp = TempDirGuard::new("fileterm-web-stream-test");
    let state = test_state(&temp);
    let file = temp.path().join("large.bin");
    std::fs::File::create(&file)
        .unwrap()
        .set_len(4 * 1024 * 1024)
        .unwrap();
    let token = state
        .runtime
        .register_download(
            file.clone(),
            None,
            "large.bin".into(),
            "application/octet-stream".into(),
        )
        .await;
    let response = build_router(state)
        .oneshot(
            Request::builder()
                .uri(format!("/api/web/downloads/{token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(file.exists());
    let mut stream = response.into_body().into_data_stream();
    let first_chunk = stream.next().await.unwrap().unwrap();
    assert_eq!(first_chunk.len(), 64 * 1024);
    drop(stream);

    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while file.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn docker_login_requires_setup_and_revokes_previous_session_after_rotation() {
    let temp = TempDirGuard::new("fileterm-managed-login");
    let account_file = temp.path().join(".web-account.json");
    let state = test_state(&temp)
        .with_docker_login(Some(account_file.clone()))
        .unwrap();
    let app = build_router(state);
    let post = |path: &str, cookie: &str, payload: Value| {
        Request::builder()
            .method("POST")
            .uri(path)
            .header(COOKIE, cookie)
            .header("content-type", "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap()
    };
    let login = |name: &str, password: &str| {
        post(
            "/api/web/login",
            "",
            json!({"username": name, "password": password}),
        )
    };
    let cookie = |response: &axum::response::Response| {
        response.headers()[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned()
    };
    let default = app.clone().oneshot(login("admin", "admin")).await.unwrap();
    assert_eq!(default.status(), StatusCode::NO_CONTENT);
    let initial_cookie = cookie(&default);
    let rpc = |cookie: &str| {
        post(
            "/api/rpc",
            cookie,
            json!({"command": "app_get_snapshot", "args": {}}),
        )
    };
    assert_eq!(
        app.clone()
            .oneshot(rpc(&initial_cookie))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let too_short = app
        .clone()
        .oneshot(post(
            "/api/web/credentials",
            &initial_cookie,
            json!({"username": "operator", "password": "7chars!", "currentPassword": ""}),
        ))
        .await
        .unwrap();
    assert_eq!(too_short.status(), StatusCode::BAD_REQUEST);

    let password = "pass1234";
    let update = |cookie: &str, current: &str| {
        post(
            "/api/web/credentials",
            cookie,
            json!({"username": "operator", "password": password, "currentPassword": current}),
        )
    };
    let changed = app
        .clone()
        .oneshot(update(&initial_cookie, ""))
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    let current_cookie = cookie(&changed);
    assert_eq!(
        app.clone()
            .oneshot(rpc(&initial_cookie))
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.clone()
            .oneshot(rpc(&current_cookie))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.clone()
            .oneshot(update(&current_cookie, "wrong"))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let rotated = app
        .clone()
        .oneshot(update(&current_cookie, password))
        .await
        .unwrap();
    assert_eq!(rotated.status(), StatusCode::NO_CONTENT);
    let rotated_cookie = cookie(&rotated);

    // Changing only the username while leaving the new password empty preserves the existing password.
    let rename_only = app
        .clone()
        .oneshot(post(
            "/api/web/credentials",
            &rotated_cookie,
            json!({"username": "operator2", "password": "", "currentPassword": password}),
        ))
        .await
        .unwrap();
    assert_eq!(rename_only.status(), StatusCode::NO_CONTENT);
    let renamed_cookie = cookie(&rename_only);

    // A non-empty new password shorter than 8 characters is still rejected.
    assert_eq!(
        app.oneshot(post(
            "/api/web/credentials",
            &renamed_cookie,
            json!({"username": "operator2", "password": "short", "currentPassword": password}),
        ))
        .await
        .unwrap()
        .status(),
        StatusCode::BAD_REQUEST
    );

    let restarted = build_router(
        test_state(&temp)
            .with_docker_login(Some(account_file.clone()))
            .unwrap(),
    );
    assert_eq!(
        restarted
            .clone()
            .oneshot(login("admin", "admin"))
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        restarted
            .oneshot(login("operator2", password))
            .await
            .unwrap()
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(!std::fs::read_to_string(account_file)
        .unwrap()
        .contains(password));
}

#[tokio::test]
async fn browser_download_observes_authoritative_transfer_states() {
    let fixture = TempDirGuard::new("fileterm-web-transfer-state");
    let state = test_state(&fixture);
    let task = |status, target_type| {
        serde_json::from_value(json!({
            "id": "download", "name": "report", "direction": "download", "progress": 100,
            "status": status, "targetType": target_type, "destinationPath": "/staged/report"
        }))
        .unwrap()
    };
    for target_type in ["file", "folder"] {
        for status in ["done", "paused", "failed", "canceled", "running"] {
            *state.runtime.workspace.transfers.write().await = vec![task(status, target_type)];
            let actual =
                super::files::inspect_transfer_status(&state.runtime.workspace, "download").await;
            match status {
                "done" => assert_eq!(actual.unwrap().unwrap().0, PathBuf::from("/staged/report")),
                "running" => assert!(actual.is_none()),
                _ => assert!(actual.unwrap().is_err()),
            }
        }
    }
    assert!(
        super::files::inspect_transfer_status(&state.runtime.workspace, "missing")
            .await
            .unwrap()
            .is_err()
    );
}

#[tokio::test]
async fn stale_websocket_disconnect_keeps_replacement_client() {
    let fixture = TempDirGuard::new("fileterm-web-reconnect");
    let state = test_state(&fixture);
    let (old_tx, _old_rx) = tokio::sync::mpsc::channel(1);
    let (new_tx, mut new_rx) = tokio::sync::mpsc::channel(1);
    let (old, replaced) = state
        .runtime
        .register_client("same".into(), "main".into(), old_tx);
    let (new, _) = state
        .runtime
        .register_client("same".into(), "main".into(), new_tx);
    assert!(replaced.is_cancelled());
    state.runtime.unregister_client("same", old, None);
    state
        .runtime
        .send_direct("same", crate::runtime::WebServerMessage::Pong)
        .unwrap();
    assert!(matches!(
        new_rx.try_recv().unwrap(),
        crate::runtime::WebServerMessage::Pong
    ));
    state.runtime.unregister_client("same", new, None);
    assert!(!state.runtime.has_connected_window("main"));
}

#[tokio::test]
async fn browser_download_prepares_and_streams_files_and_folders() {
    use crate::services::workspace::{ConnectionCapabilities, WorkspaceTab, WorkspaceTabStatus};
    use crate::sessions::{TransferFileStat, WorkerCmd};

    let fixture = TempDirGuard::new("fileterm-web-prepare-download");
    let state = test_state(&fixture);
    let workspace = &state.runtime.workspace;
    workspace.tabs.write().await.push(WorkspaceTab {
        id: "test-tab".into(),
        profile_id: "fixture-profile".into(),
        session_type: "sftp".into(),
        title: "Fixture".into(),
        layout: "file-only".into(),
        status: WorkspaceTabStatus::Connected,
        is_background: false,
        source: None,
        pane_root: None,
        pane_root_tab_id: None,
    });
    let mut session: crate::services::SessionSnapshot = serde_json::from_value(json!({
        "profileId": "fixture-profile", "aiSessionRevision": "1", "accessHost": "fixture:22", "summary": "Fixture",
        "terminalTranscript": "", "remotePath": "/", "followShellCwd": false, "remoteFilesLoading": false,
        "remoteFiles": [], "fileAccessMode": "user", "hasReusableSudoAuth": false, "connected": true,
        "capabilities": ConnectionCapabilities::for_session_type("sftp")
    })).unwrap();
    session.transfer_endpoint = Some("fixture-endpoint".into());
    workspace
        .sessions
        .write()
        .await
        .insert("test-tab".into(), session);
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    workspace
        .workers
        .write()
        .await
        .insert("test-tab".into(), tx);
    let runtime = state.runtime.clone();
    let (mode_tx, mut mode_rx) = tokio::sync::mpsc::unbounded_channel();
    let worker = tokio::spawn(async move {
        while let Some(command) = rx.recv().await {
            match command {
                WorkerCmd::ListRemoteFiles {
                    path, respond_to, ..
                } => {
                    assert_eq!(path, "/folder");
                    assert!(runtime.workspace.transfer_lifecycle.try_lock().is_ok());
                    respond_to
                        .send(Ok(vec![json!({
                            "name":"report.txt", "type":"file", "path":"/folder/report.txt"
                        })]))
                        .unwrap();
                }
                WorkerCmd::StatRemoteFile { respond_to, .. } => {
                    respond_to
                        .send(Ok(Some(TransferFileStat {
                            size: 7,
                            modified_at: Some(11),
                        })))
                        .unwrap();
                }
                WorkerCmd::DownloadRemoteFile {
                    sftp_concurrent_reads,
                    local_path,
                    respond_to,
                    ..
                } => {
                    mode_tx.send(sftp_concurrent_reads).unwrap();
                    tokio::fs::write(local_path, b"report\n").await.unwrap();
                    respond_to.send(Ok(())).unwrap();
                }
                _ => panic!("unexpected fixture worker command"),
            }
        }
    });
    let app = state.app.clone();
    let router = build_router(state);
    for (target_type, remote_path, preference) in [
        ("file", "/report.txt", None),
        ("folder", "/folder", Some(true)),
        ("file", "/report.txt", Some(true)),
        ("folder", "/folder", Some(false)),
    ] {
        if let Some(enabled) = preference {
            crate::commands::app_set_ui_preferences(
                app.clone(),
                serde_json::from_value(json!({"sftpConcurrentReads": enabled})).unwrap(),
            )
            .unwrap();
        }
        let request = Request::builder()
            .method("POST")
            .uri("/api/web/prepare-download")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "tabId":"test-tab", "remotePath": remote_path, "targetType": target_type
                })
                .to_string(),
            ))
            .unwrap();
        let prepared = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            router.clone().oneshot(request),
        )
        .await
        .unwrap()
        .unwrap();
        let status = prepared.status();
        let body = axum::body::to_bytes(prepared.into_body(), 1024 * 1024)
            .await
            .unwrap();
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        assert_eq!(mode_rx.try_recv().unwrap(), preference.unwrap_or(false));
        let prepared: Value = serde_json::from_slice(&body).unwrap();
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/web/downloads/{}",
                        prepared["token"].as_str().unwrap()
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 65536)
            .await
            .unwrap();
        if target_type == "file" {
            assert_eq!(&bytes[..], b"report\n");
        } else {
            use std::io::Read;
            let decoder = flate2::read::GzDecoder::new(&bytes[..]);
            let mut archive = tar::Archive::new(decoder);
            let mut contents = String::new();
            for entry in archive.entries().unwrap() {
                let mut entry = entry.unwrap();
                if entry.path().unwrap().ends_with("report.txt") {
                    entry.read_to_string(&mut contents).unwrap();
                }
            }
            assert_eq!(contents, "report\n");
        }
    }
    worker.abort();
}

#[tokio::test]
async fn discard_import_plan_via_web_rpc_preserves_other_plans() {
    let temp = TempDirGuard::new("fileterm-web-import-discard");
    let state = test_state(&temp);
    let app = state.app.clone();
    let source =
        r#"[{"name":"fixture","type":"ssh","host":"example.invalid","password":"fixture-secret"}]"#;
    let first = fileterm_runtime::services::connections::create_import_plan(&app, source, "a.json")
        .await
        .unwrap();
    let second =
        fileterm_runtime::services::connections::create_import_plan(&app, source, "b.json")
            .await
            .unwrap();
    let first = first["id"].as_str().unwrap();
    let second = second["id"].as_str().unwrap();
    let response = build_router(state).oneshot(
        Request::builder().method("POST").uri("/api/rpc")
            .header(HOST, "127.0.0.1:18420")
            .header(ORIGIN, "http://127.0.0.1:18420")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&json!({"command":"app_discard_connection_json_import", "args":{"planId":first}})).unwrap()))
            .unwrap()
    ).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let workspace = app.state::<crate::services::workspace::WorkspaceState>();
    let plans = workspace.connection_import_plans.read().await;
    assert!(!plans.contains_key(first));
    assert!(plans.contains_key(second));
}

#[tokio::test]
async fn history_compare_and_set_rpc_preserves_newer_entries() {
    let temp = TempDirGuard::new("fileterm-web-history-cas");
    let router = build_router(test_state(&temp));
    let call = |command: &str, args: Value| {
        Request::builder()
            .method("POST")
            .uri("/api/rpc")
            .header(HOST, "127.0.0.1:18420")
            .header(ORIGIN, "http://127.0.0.1:18420")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({ "command": command, "args": args })).unwrap(),
            ))
            .unwrap()
    };
    let send = |next: &str| {
        call(
            "app_compare_and_set_terminal_command_history",
            json!({
                "profileId": "profile", "expected": [], "entries": [{"command": next, "createdAt": 1}]
            }),
        )
    };
    let first = router.clone().oneshot(send("first")).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&axum::body::to_bytes(first.into_body(), 4096).await.unwrap())
            .unwrap();
    assert_eq!(body["data"], true);
    let stale = router.clone().oneshot(send("stale")).await.unwrap();
    assert_eq!(stale.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&axum::body::to_bytes(stale.into_body(), 4096).await.unwrap())
            .unwrap();
    assert_eq!(body["data"], false);
    let read = router
        .oneshot(call(
            "app_get_terminal_command_history",
            json!({"profileId": "profile"}),
        ))
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&axum::body::to_bytes(read.into_body(), 4096).await.unwrap())
            .unwrap();
    assert_eq!(body["data"], json!([{"command":"first", "createdAt":1}]));
}

#[tokio::test]
async fn checked_command_update_rpc_rejects_stale_template() {
    let temp = TempDirGuard::new("fileterm-web-command-edit-cas");
    let state = test_state(&temp);
    let original = json!({"id":"cmd", "type":"command-template", "name":"Example", "command":"old", "order":1, "appendCarriageReturn":true});
    fileterm_runtime::storage::write_json_array(
        &state.app,
        "commands.json",
        std::slice::from_ref(&original),
    )
    .unwrap();
    let router = build_router(state);
    let request = |command: &str| {
        Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header(HOST, "127.0.0.1:18420")
        .header(ORIGIN, "http://127.0.0.1:18420")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&json!({"command":"app_update_command_template_checked", "args":{
            "commandId":"cmd", "expected":original, "input":{"name":"Example", "command":command, "order":1, "appendCarriageReturn":true}
        }})).unwrap()))
        .unwrap()
    };
    let first = router.clone().oneshot(request("first")).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let stale = router.oneshot(request("stale")).await.unwrap();
    assert_ne!(stale.status(), StatusCode::OK);
}

#[tokio::test]
async fn ui_state_compare_and_set_rpc_rejects_stale_value() {
    let temp = TempDirGuard::new("fileterm-web-ui-state-cas");
    let router = build_router(test_state(&temp));
    let call = |expected: Value, value: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/rpc")
            .header(HOST, "127.0.0.1:18420")
            .header(ORIGIN, "http://127.0.0.1:18420")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({
                    "command": "app_compare_and_set_ui_state_item",
                    "args": {"key": "ssh-key-manager-ui", "expected": expected, "value": value}
                }))
                .unwrap(),
            ))
            .unwrap()
    };
    for (expected, value, result) in [
        (Value::Null, "first", true),
        (Value::Null, "stale", false),
        (json!("first"), "next", true),
    ] {
        let response = router.clone().oneshot(call(expected, value)).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: Value = serde_json::from_slice(
            &axum::body::to_bytes(response.into_body(), 4096)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(body["data"], result);
    }
}

#[tokio::test]
async fn proxy_test_rpc_connects_to_the_requested_target() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let temp = TempDirGuard::new("fileterm-web-proxy-target");
    let router = build_router(test_state(&temp));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let proxy = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut data = Vec::new();
        let mut buffer = [0u8; 256];
        loop {
            let count =
                tokio::time::timeout(std::time::Duration::from_secs(3), socket.read(&mut buffer))
                    .await
                    .unwrap()
                    .unwrap();
            if count == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..count]);
            if data.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        socket
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .unwrap();
        String::from_utf8_lossy(&data).to_string()
    });
    let request = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header(HOST, "127.0.0.1:18420")
        .header(ORIGIN, "http://127.0.0.1:18420")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(
                &json!({"command":"app_test_proxy_profile", "args":{"input":{
                    "type":"http", "host":"127.0.0.1", "port":port, "target":"example.test:443"
                }}}),
            )
            .unwrap(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(body["data"]["success"], true);
    assert!(proxy
        .await
        .unwrap()
        .starts_with("CONNECT example.test:443 HTTP/1.1\r\n"));
}

#[tokio::test]
async fn serial_transfer_rpc_rejects_a_stale_session_revision() {
    use crate::services::workspace::{WorkspaceState, WorkspaceTab, WorkspaceTabStatus};

    let temp = TempDirGuard::new("fileterm-web-serial-revision");
    let path = temp.path().join("synthetic.txt");
    std::fs::write(&path, b"fixture").unwrap();
    let state = test_state(&temp);
    let app = state.app.clone();
    let workspace = app.state::<WorkspaceState>();
    workspace.tabs.write().await.push(WorkspaceTab {
        id: "serial".into(),
        profile_id: "profile".into(),
        session_type: "serial".into(),
        title: "Serial".into(),
        layout: "terminal".into(),
        status: WorkspaceTabStatus::Connected,
        is_background: false,
        source: None,
        pane_root: None,
        pane_root_tab_id: None,
    });
    workspace.touch_ai_session_revision("serial").await;
    let router = build_router(state);
    let request = |revision: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/rpc")
            .header(HOST, "127.0.0.1:18420")
            .header(ORIGIN, "http://127.0.0.1:18420")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({"command":"app_serial_transfer", "args":{
                    "tabId":"serial", "direction":"send", "mode":"raw", "localPath":path,
                    "expectedSessionRevision":revision
                }}))
                .unwrap(),
            ))
            .unwrap()
    };
    let stale = router.clone().oneshot(request("0")).await.unwrap();
    assert_eq!(stale.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(stale.into_body(), 4096).await.unwrap();
    assert!(String::from_utf8_lossy(&body).contains("串口会话已更改"));
    assert!(workspace
        .serial_transfer_cancellations
        .read()
        .await
        .is_empty());
    let cancel = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header(HOST, "127.0.0.1:18420")
        .header(ORIGIN, "http://127.0.0.1:18420")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({"command":"app_serial_cancel_transfer", "args":{
                "tabId":"serial", "expectedSessionRevision":"0"
            }}))
            .unwrap(),
        ))
        .unwrap();
    let stale_cancel = router.oneshot(cancel).await.unwrap();
    assert_eq!(stale_cancel.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(stale_cancel.into_body(), 4096)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&body).contains("串口会话已更改"));
}

#[tokio::test]
async fn command_template_rpc_preserves_sparse_parameters_and_rejects_stale_targets() {
    use crate::services::workspace::{WorkspaceState, WorkspaceTab, WorkspaceTabStatus};

    let temp = TempDirGuard::new("fileterm-web-command-sparse");
    let state = test_state(&temp);
    let app = state.app.clone();
    let workspace = app.state::<WorkspaceState>();
    let template = "echo [p#3] [p#1] [p#1000000000]";
    crate::storage::write_json_array(
        &app,
        "commands.json",
        &[json!({"id":"cmd","command":template})],
    )
    .unwrap();
    workspace.tabs.write().await.push(WorkspaceTab {
        id: "tab".into(),
        profile_id: "profile".into(),
        session_type: "ssh".into(),
        title: "Server".into(),
        layout: "terminal-file".into(),
        status: WorkspaceTabStatus::Connected,
        is_background: false,
        source: None,
        pane_root: None,
        pane_root_tab_id: None,
    });
    let (sender, mut input) = tokio::sync::mpsc::unbounded_channel();
    workspace
        .terminal_inputs
        .write()
        .await
        .insert("tab".into(), sender);
    workspace.touch_ai_session_revision("tab").await;
    let router = build_router(state);
    let request = |options: Value| {
        Request::builder()
            .method("POST")
            .uri("/api/rpc")
            .header(HOST, "127.0.0.1:18420")
            .header(ORIGIN, "http://127.0.0.1:18420")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({"command":"app_execute_command_template","args":{
                    "tabId":"tab", "commandId":"cmd", "args":[], "options":options
                }}))
                .unwrap(),
            ))
            .unwrap()
    };
    let values = json!({"1":"one","3":"three","1000000000":"big"});
    let stale = router
        .clone()
        .oneshot(request(
            json!({"expectedTemplate":template,"parameterValues":values,"sessionRevision":"0"}),
        ))
        .await
        .unwrap();
    assert_eq!(stale.status(), StatusCode::BAD_REQUEST);
    assert!(input.try_recv().is_err());
    let changed = router
        .clone()
        .oneshot(request(
            json!({"expectedTemplate":"changed","parameterValues":values}),
        ))
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::BAD_REQUEST);
    assert!(input.try_recv().is_err());
    let result = router.oneshot(request(json!({"expectedTemplate":template,"parameterValues":values,"appendCarriageReturn":false}))).await.unwrap();
    assert_eq!(result.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(result.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(body["data"]["renderedCommand"], "echo three one big");
    assert_eq!(input.try_recv().unwrap().as_str(), "echo three one big");
}
