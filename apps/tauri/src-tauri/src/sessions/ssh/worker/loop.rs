async fn run_worker_loop(
    tab_id: &str,
    profile: &Value,
    cmd_rx: &mut mpsc::Receiver<WorkerCmd>,
    terminal_input_rx: Option<&mut mpsc::UnboundedReceiver<TerminalInput<String>>>,
    app: &AppHandle,
    cancellation: CancellationToken,
    flow: SshInteractionFlow,
) -> Result<SshWorkerExit, String> {
    if profile.get("type").and_then(Value::as_str) == Some("sftp") {
        return run_sftp_only_worker_loop(tab_id, profile, cmd_rx, app, cancellation, flow).await;
    }
    let terminal_input_rx = terminal_input_rx
        .ok_or_else(|| "SSH worker requires a terminal input channel".to_string())?;
    // Every detached channel task belongs to this connection attempt. Drop
    // cancels pending listings/writers even when the remote shell exits first.
    let cancellation = cancellation.child_token();
    let _connection_lifetime = cancellation.clone().drop_guard();
    let host = profile
        .get("host")
        .and_then(|h| h.as_str())
        .unwrap_or("127.0.0.1")
        .to_string();
    let port = port_from_profile(profile, 22, "SSH")?;
    let configured_username = profile
        .get("username")
        .and_then(|u| u.as_str())
        .unwrap_or("root")
        .to_string();
    let normalized_username = crate::sessions::system_metrics::normalize_jumpserver_cli_username(
        &configured_username,
        &host,
    );
    let username_normalized = normalized_username.is_some();
    let configured_user_segments = configured_username
        .split(['@', '#'])
        .filter(|part| !part.trim().is_empty())
        .count();
    let mut routed_profile = profile.clone();
    if let Some(normalized_username) = normalized_username.as_ref() {
        routed_profile["username"] = Value::String(normalized_username.clone());
        crate::services::logging::session(
            app,
            "INFO",
            "ssh",
            tab_id,
            format!(
                "JumpServer username normalized source_shape=full-cli-destination target_shape=direct-asset configured_user_segments={} normalized_user_segments=3 host_match=true",
                configured_user_segments,
            ),
        );
    }
    let profile = &routed_profile;
    let username = normalized_username.unwrap_or(configured_username);
    let jump_host_configured = profile
        .get("jumpProfileIds")
        .and_then(Value::as_array)
        .map(|ids| !ids.is_empty())
        .unwrap_or_else(|| {
            profile
                .get("jumpProfileId")
                .and_then(Value::as_str)
                .is_some()
        });
    let direct_login_hint =
        crate::sessions::system_metrics::jumpserver_direct_login_hint(&username);
    let route_hint = if jump_host_configured {
        "transparent-jump-host"
    } else if direct_login_hint.is_some() {
        "jumpserver-direct-asset"
    } else {
        "direct-or-interactive"
    };
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!(
            "SSH route classified route_hint={route_hint} jump_profile_configured={jump_host_configured} direct_login_hint={} username_normalized={username_normalized} configured_user_segments={} direct_login_user_segments={}",
            direct_login_hint.unwrap_or("none"),
            configured_user_segments,
            username
                .split(['@', '#'])
                .filter(|part| !part.trim().is_empty())
                .count()
        ),
    );

    let startup_started_at = Instant::now();

    // ── Main session (one authenticated handle for shell + auxiliary channels)
    // Servers with strict MaxSessions reject parallel sessions, so we reuse
    // one authenticated handle for every channel when the target route is
    // known. Menu-driven gateways are the exception: their auxiliary channels
    // start a new unselected menu and are deferred after platform probing.
    let session = match tokio::select! {
        biased;
        _ = cancellation.cancelled() => Err("SSH connection canceled".to_string()),
        result = open_session(
            profile,
            app,
            tab_id,
            SSH_INTERACTION_TIMEOUT,
            Some("main".to_string()),
            flow,
            cancellation.clone(),
            None,
        ) => result,
    } {
        Ok(h) => h,
        Err(error) => {
            crate::services::logging::session(
                app,
                "ERROR",
                "ssh",
                tab_id,
                format!("open_session failed: {error}"),
            );
            return Err(error);
        }
    };
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!(
            "SSH session established route_hint={route_hint} startup_elapsed_ms={}",
            startup_started_at.elapsed().as_millis()
        ),
    );
    let transfer_endpoint = session.transfer_endpoint;
    let agent_forwarding = session.agent_forwarding;
    let remote_sshid = session.remote_sshid;
    let disconnect_reason = session.disconnect_reason;
    let _session_cleanup = session.cleanup;
    let handle = session.handle;
    let resolution = resolve_ssh_device_mode(profile, &remote_sshid);
    log_ssh_device_mode_resolution(app, tab_id, profile, &remote_sshid, resolution);
    let effective_profile = profile_with_resolved_device_mode(profile, resolution);
    let profile = &effective_profile;
    apply_resolved_device_mode_to_workspace(app, tab_id, profile).await;
    let network_device_mode = is_network_device_profile(profile);
    let exec_channel_enabled = effective_exec_channel_enabled(profile);
    let terminal_type = ssh_terminal_type(profile);
    let operation_timeout = file_operation_timeout(profile);
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!(
            "effective SSH session mode={} terminal_type={terminal_type}",
            resolution.mode.as_log_value()
        ),
    );

    // ── Shell channel ──────────────────────────────────────────────────────
    // Bound channel creation and request enqueueing, and stop immediately
    // when the user closes the tab during startup.
    // Slow hosts need the configured connection budget after authentication too.
    let shell_startup_timeout = ssh_connect_timeout(profile);
    let mut shell_channel = wait_for_shell_startup_step(
        "channel_open_session",
        shell_startup_timeout,
        &cancellation,
        handle.channel_open_session(),
    )
    .await?;
    let mut early_messages = std::collections::VecDeque::new();
    if agent_forwarding {
        // Like `ssh -A`: the remote side opens auth-agent channels back to us,
        // which the client handler bridges to the local agent.
        wait_for_shell_startup_step(
            "request_agent_forward",
            shell_startup_timeout,
            &cancellation,
            shell_channel.agent_forward(false),
        )
        .await?;
        crate::services::logging::session(app, "INFO", "ssh", tab_id, "agent forwarding requested");
    }
    wait_for_shell_startup_step(
        "request_pty",
        shell_startup_timeout,
        &cancellation,
        shell_channel.request_pty(
            true,
            terminal_type,
            80,
            24,
            0,
            0,
            &[
                (russh::Pty::TTY_OP_ISPEED, 115200),
                (russh::Pty::TTY_OP_OSPEED, 115200),
            ],
        ),
    )
    .await?;
    wait_for_shell_startup_step(
        "PTY acknowledgement",
        shell_startup_timeout,
        &cancellation,
        expect_shell_startup_reply(&mut shell_channel, &mut early_messages),
    )
    .await?;
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!("pty requested terminal_type={terminal_type}"),
    );
    wait_for_shell_startup_step(
        "request_shell",
        shell_startup_timeout,
        &cancellation,
        shell_channel.request_shell(true),
    )
    .await?;
    wait_for_shell_startup_step(
        "Shell acknowledgement",
        shell_startup_timeout,
        &cancellation,
        expect_shell_startup_reply(&mut shell_channel, &mut early_messages),
    )
    .await?;
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!(
            "shell channel ready startup_elapsed_ms={}",
            startup_started_at.elapsed().as_millis()
        ),
    );
    let (shell_reader, shell_writer) = shell_channel.split();
    let shell_writer = Arc::new(shell_writer);

    // Normal terminal bytes are serialized here so a slow SSH channel cannot
    // block the session event loop. Ctrl+C bypasses this queue below via the
    // SSH SIGINT request and also keeps its raw 0x03 byte as a fallback.
    let (terminal_write_tx, mut terminal_write_rx) =
        mpsc::unbounded_channel::<TerminalInput<Vec<u8>>>();
    let terminal_writer = Arc::clone(&shell_writer);
    let terminal_writer_cancellation = cancellation.clone();
    let terminal_writer_app = app.clone();
    let terminal_writer_tab_id = tab_id.to_string();
    let input_options = SshInteractiveInputOptions::from_profile(profile);
    let _terminal_writer_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = terminal_writer_cancellation.cancelled() => break,
                data = terminal_write_rx.recv() => {
                    let Some(data) = data else { break };
                    let mut data = if input_options.character_input || input_options.encoding != "utf-8" {
                        data
                    } else {
                        coalesce_terminal_writes(data, &mut terminal_write_rx)
                    };
                    let receipts = std::mem::take(&mut data.write_receipts);
                    let result = write_ssh_interactive_input(&terminal_writer, data, input_options.encoding, &terminal_writer_cancellation).await;
                    for receipt in receipts {
                        let _ = receipt.send(result.clone());
                    }
                    if let Err(error) = result {
                        if error.ends_with("cannot encode one or more characters") {
                            crate::sessions::terminal::emit_terminal_data(
                                &terminal_writer_app,
                                &terminal_writer_tab_id,
                                &format!("\r\n[SSH] {error}; input was not sent\r\n"),
                            ).await;
                        }
                        crate::services::logging::session(
                            &terminal_writer_app,
                            "WARN",
                            "ssh",
                            &terminal_writer_tab_id,
                            format!("terminal write failed: {error}"),
                        );
                    }
                }
            }
        }
    });

    // Publish shell readiness immediately. Platform, SFTP and metrics are
    // optional and run concurrently with the terminal event loop.
    let connected_at = Instant::now();
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let startup = SshWorkerStartupContext {
        app,
        tab_id,
        profile,
        handle: &handle,
        host: &host,
        port,
        username: &username,
        platform: "unknown",
        operation_timeout,
        network_device_mode,
        exec_channel_enabled,
        metrics_request_pty: false,
        interactive_gateway: false,
        route_hint,
        cancellation: &cancellation,
        state: &state,
    };
    initialize_ssh_session_snapshot(&startup).await;
    if let Some(session) = state.sessions.write().await.get_mut(tab_id) {
        session.transfer_endpoint = Some(transfer_endpoint);
    }
    update_tab_status_and_emit_without_snapshot(app, tab_id, WorkspaceTabStatus::Connected).await;
    schedule_workspace_snapshot_emit(app);
    emit_terminal_data(app, tab_id, "连接主机成功\r\n").await;
    crate::services::logging::session(
        app,
        "INFO",
        "ssh",
        tab_id,
        format!(
            "terminal ready startup_elapsed_ms={} auxiliary=background",
            startup_started_at.elapsed().as_millis()
        ),
    );
    let transfer_sftp_slot: TransferSftpSlot = Arc::new(Mutex::new(None));
    let metrics_shutdown = cancellation.child_token();
    let (auxiliary_tx, auxiliary_rx) = oneshot::channel();
    let auxiliary_startup = async {
        let ready = include!("auxiliary_startup.rs");
        let _ = auxiliary_tx.send(ready);
    };
    let context = SshSessionContext {
        app: app.clone(),
        tab_id: tab_id.to_string(),
        profile: (*profile).clone(),
        handle: Arc::clone(&handle),
        shell_writer,
        sftp: None,
        transfer_sftp_slot,
        operation_timeout,
        network_device_mode,
        exec_channel_enabled,
        sftp_unavailable_reason: Some("SFTP initialization in progress".to_string()),
        cancellation: cancellation.clone(),
        disconnect_reason,
        connected_at,
        metrics_shutdown: metrics_shutdown.clone(),
        shell_setup_script: None,
        terminal_write_tx,
    };
    let worker_result = run_with_auxiliary_startup(
        run_worker_event_loop(
            context,
            shell_reader,
            early_messages,
            cmd_rx,
            terminal_input_rx,
            auxiliary_rx,
        ),
        auxiliary_startup,
    )
    .await;
    metrics_shutdown.cancel();
    worker_result
}
