use super::*;
use russh::{keys, server};

#[test]
fn ssh_launch_rejects_unexpanded_templates_and_untrusted_profile_fields() {
    let params = json!({"host": "[::1]", "user": "TP--fixture", "title": "192.0.2.8"});
    let launch = SshLaunch::parse(&params).unwrap();
    assert_eq!(launch.approval().target.as_deref(), Some("[::1]:22"));
    assert_eq!(launch.profile()["useEmptyPassword"], false);
    for (key, value) in [
        ("host", json!("{host_ip}")),
        ("host", json!("ssh://example.com")),
        ("host", json!("example.com\n")),
        ("user", json!("{user_name}")),
        ("title", json!("unsafe\ntitle")),
        ("port", json!(65536)),
        ("port", json!(0)),
        ("password", json!("secret")),
        ("profile_id", json!("saved")),
        ("trustedHostFingerprint", json!("untrusted")),
        ("command", json!("uname")),
    ] {
        let mut invalid = params.clone();
        invalid[key] = value;
        assert!(SshLaunch::parse(&invalid).is_err(), "{key}");
    }
}

struct Gateway(&'static str);

impl server::Handler for Gateway {
    type Error = russh::Error;

    async fn auth_password(
        &mut self,
        user: &str,
        password: &str,
    ) -> Result<server::Auth, Self::Error> {
        assert_eq!(user, "TP--fixture");
        assert_eq!(password, self.0);
        Ok(server::Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: russh::ChannelId,
        _: &str,
        _: u32,
        _: u32,
        _: u32,
        _: u32,
        _: &[(russh::Pty, u32)],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn shell_request(
        &mut self,
        channel: russh::ChannelId,
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }
}

#[tokio::test]
async fn ssh_launch_opens_only_a_user_confirmed_foreground_pty() {
    check_launch("").await;
    check_launch("manual-fixture").await;
}

async fn check_launch(password: &'static str) {
    let root = env::temp_dir().join(format!("fileterm-ssh-launch-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let runtime = crate::runtime::StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let app = AppHandle::from_web(runtime.clone());
    let (tx, _rx) = mpsc::channel(1);
    runtime.register_client("test".into(), "main".into(), tx);
    let mut events = runtime.subscribe_events();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let mut args = format!(
        "--host 127.0.0.1 --port {} --user TP--fixture --title 192.0.2.8",
        address.port()
    )
    .split_whitespace()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    if password.is_empty() {
        args.push("--empty-password".into());
    }
    let request = cli_request(&args).unwrap();
    let mut prefs = crate::commands::app_get_ui_preferences(app.clone()).unwrap();
    let save = |prefs: &crate::commands::UiPreferences| {
        fs::write(
            crate::storage::state_path(&app).unwrap(),
            serde_json::to_vec(prefs).unwrap(),
        )
        .unwrap();
    };
    prefs.mcp_agent.operation_policy = "read-only".into();
    save(&prefs);
    assert!(enforce_mcp_access_policy(&app, &request)
        .await
        .unwrap_err()
        .contains(MCP_POLICY_READ_ONLY));
    prefs.mcp_agent.operation_policy = "full-access".into();
    save(&prefs);
    let log_path = root.join("calls.jsonl");
    let mut mcp_request = request.clone();
    mcp_request.source = WorkspaceSessionSource::Mcp;
    assert!(enforce_mcp_access_policy(&app, &mcp_request)
        .await
        .unwrap_err()
        .contains(MCP_SCOPE_DENIED));
    for approved in [false, true] {
        let mut audit = McpCallAudit::begin(Ok(log_path.clone()), &request);
        let dispatch = dispatch_bridge_request(&app, request.clone(), None, None, &mut audit);
        let respond = async {
            let event = events.recv().await.unwrap();
            assert_eq!(event.event, "action:approval-request");
            assert_eq!(event.payload["target"], address.to_string());
            assert!(!event.payload.to_string().contains("TP--fixture"));
            assert!(runtime.workspace.tabs.read().await.is_empty());
            crate::services::action_review::resolve_action_approval(
                &app,
                event.payload["requestId"].as_str().unwrap(),
                approved,
            )
            .await
            .unwrap();
        };
        let (result, ()) = timeout(Duration::from_secs(5), async {
            tokio::join!(dispatch, respond)
        })
        .await
        .unwrap();
        audit.finish(result.as_ref().map_err(String::as_str));
        if approved {
            assert_eq!(result.unwrap(), json!({"opened": true}));
        } else {
            assert!(result.unwrap_err().contains("rejected"));
            assert!(runtime.workspace.tabs.read().await.is_empty());
        }
    }
    assert!(!fs::read_to_string(log_path)
        .unwrap()
        .contains("TP--fixture"));

    let server = tokio::spawn(async move {
        let config = server::Config {
            keys: vec![keys::PrivateKey::random(
                &mut rand::rng(),
                keys::ssh_key::Algorithm::Ed25519,
            )
            .unwrap()],
            auth_rejection_time: Duration::from_millis(1),
            ..Default::default()
        };
        let (stream, _) = listener.accept().await.unwrap();
        let session = server::run_stream(Arc::new(config), stream, Gateway(password))
            .await
            .unwrap();
        let _ = session.await;
    });
    let tab_id = runtime
        .workspace
        .active_tab_id
        .read()
        .await
        .clone()
        .unwrap();
    timeout(Duration::from_secs(8), async {
        loop {
            let event = events.recv().await.unwrap();
            let payload = event.payload;
            assert!(
                !payload.to_string().contains("TP--fixture"),
                "{}",
                event.event
            );
            if event.event == "ssh:interaction" && payload["kind"] == "credentials" {
                assert!(!password.is_empty());
                assert_eq!(payload["passwordOnly"], true);
                assert!(payload["username"].is_null());
                crate::commands::app_resolve_ssh_interaction(
                    app.clone(),
                    payload["requestId"].as_str().unwrap().to_owned(),
                    json!({"kind":"credentials","authType":"password","username":"","password":password}),
                )
                .await
                .unwrap();
            } else if event.event == "ssh:interaction" {
                assert_eq!(payload["kind"], "host-verification");
                assert_eq!(payload["host"], "127.0.0.1");
                crate::commands::app_resolve_ssh_interaction(
                    app.clone(),
                    payload["requestId"].as_str().unwrap().to_owned(),
                    json!({"kind":"host-verification", "decision":"accept-once"}),
                )
                .await
                .unwrap();
            }
            if event.event == "workspace:snapshot"
                && payload["sessions"][&tab_id]["connected"] == true
            {
                assert_eq!(payload["profiles"], json!([]));
                assert_eq!(payload["activeTabId"], tab_id);
                assert_eq!(payload["tabs"][0]["layout"], "terminal-only");
                assert_eq!(payload["tabs"][0]["title"], "192.0.2.8");
                assert_eq!(payload["tabs"][0]["isBackground"], false);
                let compact = compact_snapshot(&payload, None, "open_connection");
                assert!(compact["activeTabId"].is_null() && compact["session"].is_null());
                break;
            }
        }
    })
    .await
    .unwrap();
    assert!(
        crate::commands::app_detach_session_to_background(app.clone(), tab_id.clone())
            .await
            .is_err()
    );
    assert!(
        crate::commands::app_hide_session_to_background(app.clone(), tab_id.clone())
            .await
            .is_err()
    );
    prefs.mcp_agent.connection_scope = "all-saved-connections".into();
    save(&prefs);
    assert_eq!(
        get_session_context(&app, &json!({})).await.unwrap()["items"],
        json!([])
    );
    let control = cli_bridge_request(
        "execute_visible_command",
        json!({"tab_id":tab_id,"command":"ls"}),
    );
    assert!(enforce_mcp_access_policy(&app, &control)
        .await
        .unwrap_err()
        .contains(MCP_SCOPE_DENIED));
    crate::commands::app_close_tab(app.clone(), tab_id)
        .await
        .unwrap();
    server.abort();
    fs::remove_dir_all(root).unwrap();
}
