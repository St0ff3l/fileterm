use super::*;

#[test]
fn queued_final_event_survives_dispatch_completion_race() {
    let (sender, mut receiver) = mpsc::channel(4);
    let requested = BridgeProgress::privileged_password_prompt(SUDO_PASSWORD_NEEDED, None);
    let completed = BridgeProgress::privileged_password_state(
        SUDO_PASSWORD_NEEDED,
        "input-completed",
        None,
    );
    sender.try_send(completed).unwrap();
    let response = finalize_bridge_interactions(
        BridgeResponse::success(json!({})),
        vec![requested],
        &mut receiver,
    );
    assert_eq!(response.interaction_history.len(), 2);
    assert_eq!(response.interaction_history[1].status, "input-completed");
}

#[test]
fn every_tool_output_schema_allows_only_sanitized_interaction_fields() {
    for tool in tool_definitions() {
        let schema = &tool["outputSchema"]["properties"]["interactionHistory"];
        assert_eq!(schema["type"], "array", "{}", tool["name"]);
        assert_eq!(schema["items"]["additionalProperties"], false);
        assert_eq!(schema["items"]["properties"].as_object().unwrap().len(), 3);
    }
}

#[test]
fn storage_and_response_errors_do_not_imply_disconnection_or_no_side_effects() {
    let storage = public_app_error(AppError::Storage("secret-path".to_string()));
    assert!(!storage.contains("secret-path"));
    assert_eq!(
        mcp_error_code(&storage),
        "FILETERM_STORAGE_OPERATION_FAILED"
    );
    let response = public_app_error(AppError::Serialization("secret-value".to_string()));
    assert!(!response.contains("secret-value"));
    for error in [&storage, &response, FILETERM_CLI_JSONL_REQUEST_CANCELLED] {
        let metadata =
            agent_error_metadata("write_remote_file", &json!({"tab_id": "tab-1"}), error);
        assert_eq!(metadata["outcome"], "unknown");
        assert_eq!(metadata["safeToRetry"], false);
        assert_eq!(metadata["recovery"]["type"], "inspect-before-retry");
    }
    assert_eq!(
        mcp_error_code(FILETERM_CONNECTION_FAILED),
        FILETERM_CONNECTION_FAILED
    );
}

#[test]
fn ssh_prompt_metadata_never_contains_prompts_answers_or_identifiers() {
    for kind in [
        "credentials",
        "host-verification",
        "key-passphrase",
        "keyboard-interactive",
    ] {
        let result = attach_interaction_history(
            json!({}),
            vec![BridgeProgress::ssh_interaction(
                kind,
                "input-completed",
                Some(json!("internal-id")),
            )],
        );
        let encoded = result.to_string();
        assert!(!encoded.contains("internal-id"));
        assert!(!encoded.contains("message"));
        assert_eq!(result["interactionHistory"][0]["status"], "input-completed");
    }
}

#[test]
fn connection_failures_use_fixed_messages_and_never_replay_login() {
    use crate::services::connection_operations::*;
    for (code, stage) in [
        (SSH_TCP_UNREACHABLE, "tcp"),
        (SSH_TCP_REFUSED, "tcp"),
        (SSH_TCP_TIMEOUT, "tcp"),
        (SSH_TCP_PERMISSION_DENIED, "tcp"),
        (SSH_TCP_FAILED, "tcp"),
        (SSH_ROUTE_FAILED, "route"),
        (SSH_AUTH_FAILURE, "authentication"),
        (SSH_AUTH_INCOMPLETE, "authentication"),
        (SSH_INTERACTION_CLOSED, "interaction"),
        (SSH_CREDENTIALS_CANCELLED, "interaction"),
        (SSH_CREDENTIALS_NEEDED, "interaction"),
        (SSH_CREDENTIALS_TIMEOUT, "interaction"),
        (SSH_HOST_VERIFICATION_CANCELLED, "host-verification"),
        (FILETERM_CONNECTION_CANCELLED, "connection"),
    ] {
        let error = connection_failure_error(code, "connection-1");
        for action in ["open_connection", "wait_for_connection"] {
            let params = json!({"operation_id": "connection-1", "profile_id": "secret-profile"});
            let result = tool_error_result(action, &params, error.clone());
            let metadata = &result["structuredContent"]["error"];
            assert_eq!(result["isError"], true);
            assert_eq!(metadata["code"], code);
            assert_eq!(metadata["stage"], stage);
            assert_eq!(metadata["safeToRetry"], false);
            assert_ne!(metadata["recovery"]["type"], "wait-same-operation");
            assert!(!result.to_string().contains("secret-profile"));
        }
    }
    let unknown = connection_failure_error("SSH_AUTH_FAILURE: private-key-path", "connection-1");
    assert_eq!(mcp_error_code(&unknown), FILETERM_CONNECTION_FAILED);
    assert!(!unknown.contains("private-key-path"));
}

#[tokio::test]
async fn background_ssh_reports_the_original_failure_to_mcp_waiters() {
    use crate::runtime::StandaloneRuntime;
    use crate::services::connection_operations::*;
    use tokio::time::timeout;

    let root = env::temp_dir().join(format!("fileterm-ssh-errors-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let app = AppHandle::from_web(runtime.clone());
    // macOS may leave a bound, non-listening socket pending. Close it first.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let profile = crate::services::profile_ops::create_profile(
        &app,
        json!({
            "type": "ssh", "name": "Private Authentication failed", "host": "127.0.0.1",
            "port": port, "authType": "password",
            "username": "private-user", "reconnectMode": "auto"
        }),
    )
    .unwrap();
    let params = json!({"profile_id": profile["id"], "timeout_ms": 5000});
    let open = |params| open_connection(&app, params, WorkspaceSessionSource::Mcp, None, None);
    let error = open(&params).await.unwrap_err();
    assert_eq!(mcp_error_code(&error), SSH_INTERACTION_CLOSED);
    assert!(runtime
        .workspace
        .pending_interactions
        .read()
        .await
        .is_empty());

    let (tx, _rx) = mpsc::channel(1);
    runtime.register_client("test".into(), "main".into(), tx);
    let mut events = runtime.subscribe_events();
    let start = json!({"profile_id": profile["id"], "wait_for_ready": false});
    drop(listener);
    for expected in [
        SSH_INTERACTION_CLOSED,
        SSH_CREDENTIALS_CANCELLED,
        FILETERM_CONNECTION_CANCELLED,
        SSH_TCP_REFUSED,
    ] {
        let result = open(&start).await.unwrap();
        let request = timeout(Duration::from_secs(3), async {
            loop {
                let event = events.recv().await.unwrap();
                if event.event == "ssh:interaction" {
                    break event.payload;
                }
            }
        })
        .await
        .unwrap();
        let request_id = request["requestId"].as_str().unwrap().to_string();
        let tab_id = request["tabId"].as_str().unwrap();
        if expected == SSH_INTERACTION_CLOSED {
            runtime
                .workspace
                .pending_interactions
                .write()
                .await
                .remove(&request_id);
        } else if expected == FILETERM_CONNECTION_CANCELLED {
            crate::commands::app_close_tab(app.clone(), tab_id.into())
                .await
                .unwrap();
        } else {
            let response = if expected == SSH_CREDENTIALS_CANCELLED {
                json!({"kind":"credentials", "canceled":true})
            } else {
                json!({"kind":"credentials", "username":"private-user", "password":"private-value"})
            };
            crate::commands::app_resolve_ssh_interaction(app.clone(), request_id, response)
                .await
                .unwrap();
        }
        let wait = json!({"operation_id": result["connectionOperationId"], "timeout_ms": 5000});
        let (progress, mut progress_events) = mpsc::channel(8);
        let error = wait_for_connection(&app, &wait, Some(progress), None)
            .await
            .unwrap_err();
        if expected == SSH_CREDENTIALS_CANCELLED {
            let mut cancelled = false;
            while let Ok(event) = progress_events.try_recv() {
                cancelled |= event.status == "cancelled";
            }
            assert!(cancelled);
        }
        assert_eq!(mcp_error_code(&error), expected);
        for private in [
            "Private",
            "private-user",
            "private-value",
            "127.0.0.1",
            tab_id,
        ] {
            assert!(!error.contains(private));
        }
        if expected == FILETERM_CONNECTION_CANCELLED {
            timeout(Duration::from_secs(3), async {
                loop {
                    let event = events.recv().await.unwrap();
                    if event.event == "ssh:interaction-flow-ended"
                        && event.payload == request["flowId"]
                    {
                        break;
                    }
                }
            })
            .await
            .unwrap();
        } else {
            crate::commands::app_close_tab(app.clone(), tab_id.into())
                .await
                .unwrap();
        }
        let final_error = wait_for_connection(&app, &wait, None, None)
            .await
            .unwrap_err();
        assert_eq!(error, final_error);
    }
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn rejected_saved_login_is_terminal_and_preserves_credentials() {
    use crate::runtime::StandaloneRuntime;
    use crate::services::profile_ops;
    use russh::{keys, server, MethodKind, MethodSet};

    struct RejectLogin;
    impl server::Handler for RejectLogin {
        type Error = russh::Error;
    }

    let root = env::temp_dir().join(format!("fileterm-ssh-errors-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let mut events = runtime.subscribe_events();
    let app = AppHandle::from_web(runtime.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let key =
        keys::PrivateKey::random(&mut rand::rng(), keys::ssh_key::Algorithm::Ed25519).unwrap();
    let profile = profile_ops::create_profile(&app, json!({
        "type": "ssh", "name": "Test server", "host": "127.0.0.1",
        "port": listener.local_addr().unwrap().port(), "authType": "password",
        "username": "fixture", "password": "test-only", "reconnectMode": "auto",
        "trustedHostFingerprint": key.public_key().fingerprint(keys::HashAlg::Sha256).to_string(),
    })).unwrap();
    let server = tokio::spawn(async move {
        let config = server::Config {
            keys: vec![key],
            methods: MethodSet::from(&[MethodKind::Password][..]),
            auth_rejection_time: Duration::from_millis(1),
            ..Default::default()
        };
        let (socket, _) = listener.accept().await.unwrap();
        let session = server::run_stream(Arc::new(config), socket, RejectLogin)
            .await
            .unwrap();
        let _ = session.await;
    });
    let params = json!({"profile_id": profile["id"], "timeout_ms": 5000});
    let error = open_connection(&app, &params, WorkspaceSessionSource::Mcp, None, None)
        .await
        .unwrap_err();
    assert_eq!(mcp_error_code(&error), "SSH_AUTH_FAILURE");
    assert!(runtime
        .workspace
        .serial_reconnect_attempts
        .read()
        .await
        .is_empty());
    let (profiles, _) = profile_ops::read_and_heal_profiles(&app).unwrap();
    assert!(profiles[0]["password"] == "test-only");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let event = events.recv().await.unwrap();
            if event.event == "workspace:snapshot"
                && event.payload["tabs"].as_array().is_some_and(|tabs| {
                    tabs.iter().any(|tab| {
                        tab["profileId"] == profile["id"] && tab["status"] == "error"
                    })
                })
            {
                break;
            }
        }
    })
    .await
    .expect("SSH worker did not publish its final error snapshot");
    server.abort();
    let _ = server.await;
    crate::services::logging::flush();
    fs::remove_dir_all(root).unwrap();
}
