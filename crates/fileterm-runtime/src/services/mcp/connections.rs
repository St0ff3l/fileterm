// Connection open/wait, session lifecycle, and remote command actions.

// Only these fixed descriptions cross the desktop bridge. Local worker errors
// can contain hostnames, proxy details, profile names and server output.
fn connection_failure(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    use crate::services::connection_operations::*;
    [
        (SSH_TCP_UNREACHABLE, "tcp", "The host or network was unreachable before SSH authentication. Check routing, VPN and local network access."),
        (SSH_TCP_REFUSED, "tcp", "The TCP connection was refused. Check the SSH service and port."),
        (SSH_TCP_TIMEOUT, "tcp", "The transport connection timed out before the SSH handshake."),
        (SSH_TCP_PERMISSION_DENIED, "tcp", "The operating system denied the TCP connection. Check application network permissions and firewall rules."),
        (SSH_TCP_FAILED, "tcp", "The TCP connection could not be established before SSH authentication."),
        (SSH_ROUTE_FAILED, "route", "The configured SSH route, proxy or network interface could not establish a connection."),
        (SSH_CREDENTIALS_NEEDED, "interaction", "SSH credentials are required in FileTerm."),
        (SSH_CREDENTIALS_CANCELLED, "interaction", "The SSH credential prompt returned a cancellation."),
        (SSH_CREDENTIALS_TIMEOUT, "interaction", "The SSH prompt expired before a response arrived."),
        (SSH_INTERACTION_CLOSED, "interaction", "The SSH prompt channel closed or was unavailable. Restore the FileTerm main window."),
        (SSH_HOST_VERIFICATION_CANCELLED, "host-verification", "SSH host verification was cancelled."),
        (SSH_AUTH_FAILURE, "authentication", "SSH authentication was rejected. Check the configured login method in FileTerm."),
        (SSH_AUTH_INCOMPLETE, "authentication", "SSH authentication could not complete. Check the FileTerm connection log."),
        (FILETERM_CONNECTION_CANCELLED, "connection", "The connection attempt was stopped before it completed."),
        (FILETERM_CONNECTION_FAILED, "connection", "FileTerm could not establish the saved connection."),
    ].into_iter().find(|(known, _, _)| code == *known)
}

fn connection_failure_error(code: &str, operation_id: &str) -> String {
    let (code, _, message) = connection_failure(code).unwrap_or((
        FILETERM_CONNECTION_FAILED, "connection", "FileTerm could not establish the saved connection.",
    ));
    format!("{code}: {message} (operation_id={operation_id})")
}

async fn open_connection(
    app: &AppHandle,
    params: &Value,
    source: WorkspaceSessionSource,
    progress_sender: Option<mpsc::Sender<BridgeProgress>>,
    progress_token: Option<Value>,
) -> Result<Value, String> {
    let profile_id = required_string(params, "profile_id", 256)?;
    let execution_mode = requested_execution_mode(params)?;
    let (operation, created) = app
        .state::<crate::services::workspace::WorkspaceState>()
        .connection_operations
        .begin_or_join(profile_id.clone())
        .await;
    let (tab_id, snapshot) = if created {
        match crate::commands::app_open_profile_with_operation(
            app.clone(),
            profile_id,
            operation.id.clone(),
            execution_mode == EXECUTION_MODE_BACKGROUND,
            source,
        )
        .await
        {
            Ok((tab_id, snapshot)) => (Some(tab_id), snapshot),
            Err(error) => {
                app.state::<crate::services::workspace::WorkspaceState>()
                    .connection_operations
                    .fail_for_operation(&operation.id, FILETERM_CONNECTION_FAILED)
                    .await;
                return Err(public_app_error(error));
            }
        }
    } else {
        let info = app
            .state::<crate::services::workspace::WorkspaceState>()
            .connection_operations
            .info(&operation.id)
            .await
            .map_err(|error| format!("{MCP_CONNECTION_OPERATION_NOT_FOUND}: {error}"))?;
        let snapshot = crate::commands::get_workspace_snapshot(app.clone())
            .await
            .map_err(public_app_error)?;
        (info.tab_id, snapshot)
    };
    let wait_for_ready = optional_bool(params, "wait_for_ready")?.unwrap_or(true);
    if !wait_for_ready {
        let status = match operation.receiver.borrow().clone() {
            ConnectionOperationState::Connected => "connected",
            ConnectionOperationState::Pending | ConnectionOperationState::Connecting => {
                "connecting"
            }
            ConnectionOperationState::Failed { code } => {
                return Err(connection_failure_error(&code, &operation.id));
            }
        };
        return Ok(with_execution_mode(
            connection_operation_result(
                compact_snapshot(&snapshot, tab_id.as_deref(), "open_connection"),
                &operation.id,
                status,
                false,
            ),
            execution_mode,
        ));
    }
    let result = wait_for_connection_operation(
        app,
        &operation.id,
        params,
        progress_sender,
        progress_token,
        "open_connection",
    )
    .await?;
    Ok(with_execution_mode(result, execution_mode))
}

fn requested_execution_mode(params: &Value) -> Result<&'static str, String> {
    match optional_string(params, "execution_mode", 32)? {
        None => Ok(EXECUTION_MODE_BACKGROUND),
        Some(mode) if mode == EXECUTION_MODE_BACKGROUND => Ok(EXECUTION_MODE_BACKGROUND),
        Some(mode) if mode == EXECUTION_MODE_VISIBLE_TERMINAL => {
            Ok(EXECUTION_MODE_VISIBLE_TERMINAL)
        }
        Some(_) => Err(format!(
            "execution_mode must be {EXECUTION_MODE_BACKGROUND} or {EXECUTION_MODE_VISIBLE_TERMINAL}"
        )),
    }
}

async fn wait_for_connection(
    app: &AppHandle,
    params: &Value,
    progress_sender: Option<mpsc::Sender<BridgeProgress>>,
    progress_token: Option<Value>,
) -> Result<Value, String> {
    let operation_id = required_string(params, "operation_id", 256)?;
    wait_for_connection_operation(
        app,
        &operation_id,
        params,
        progress_sender,
        progress_token,
        "wait_for_connection",
    )
    .await
}

async fn wait_for_connection_operation(
    app: &AppHandle,
    operation_id: &str,
    params: &Value,
    progress_sender: Option<mpsc::Sender<BridgeProgress>>,
    progress_token: Option<Value>,
    operation_name: &str,
) -> Result<Value, String> {
    let timeout_ms = optional_u64(params, "timeout_ms")?.unwrap_or(MCP_CONNECTION_WAIT_DEFAULT_MS);
    if !(1_000..=MCP_CONNECTION_WAIT_MAX_MS).contains(&timeout_ms) {
        return Err(format!(
            "timeout_ms must be between 1000 and {MCP_CONNECTION_WAIT_MAX_MS}"
        ));
    }

    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);

    let info = app
        .state::<crate::services::workspace::WorkspaceState>()
        .connection_operations
        .info(operation_id)
        .await
        .map_err(|error| format!("{MCP_CONNECTION_OPERATION_NOT_FOUND}: {error}"))?;
    if let Some(sender) = progress_sender.as_ref() {
        let _ = sender.try_send(BridgeProgress::connection_waiting(progress_token.clone()));
    }

    let mut receiver = info.receiver;
    let mut observed_interactions = Vec::new();
    loop {
        // Read state first so a terminal result cannot overtake the last prompt event.
        let state = receiver.borrow_and_update().clone();
        let current = app
            .state::<crate::services::workspace::WorkspaceState>()
            .connection_operations
            .info(operation_id)
            .await
            .map_err(|_| MCP_CONNECTION_OPERATION_NOT_FOUND.to_string())?;
        let tab_id = current.tab_id;
        let interactions = current.interactions;
        if let Some(sender) = progress_sender.as_ref() {
            for (index, interaction) in interactions.iter().enumerate() {
                if observed_interactions.get(index) != Some(interaction) {
                    let _ = sender.try_send(BridgeProgress::ssh_interaction(
                        interaction.kind,
                        interaction.status,
                        progress_token.clone(),
                    ));
                }
            }
        }
        observed_interactions = interactions;
        match state {
            ConnectionOperationState::Connected => {
                let Some(tab_id) = tab_id.as_deref() else {
                    // The registry publishes Connecting only after attaching
                    // the tab, but keep this path defensive for a future
                    // operation source that may complete without a tab.
                    return Err(format!(
                        "{MCP_CONNECTION_OPERATION_NOT_READY}: connection worker has no session tab"
                    ));
                };
                let snapshot = crate::commands::get_workspace_snapshot(app.clone())
                    .await
                    .map_err(public_app_error)?;
                return Ok(connection_operation_result(
                    compact_snapshot(&snapshot, Some(tab_id), operation_name),
                    operation_id,
                    "connected",
                    false,
                ));
            }
            ConnectionOperationState::Failed { code } => {
                return Err(connection_failure_error(&code, operation_id));
            }
            ConnectionOperationState::Pending | ConnectionOperationState::Connecting => {}
        }

        match tokio::time::timeout_at(deadline, receiver.changed()).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => {
                return Err(format!(
                    "{FILETERM_CONNECTION_FAILED}: connection operation ended unexpectedly (operation_id={operation_id})"
                ));
            }
            Err(_) => {
                let snapshot = crate::commands::get_workspace_snapshot(app.clone())
                    .await
                    .map_err(public_app_error)?;
                let compact = tab_id
                    .as_deref()
                    .map(|tab_id| compact_snapshot(&snapshot, Some(tab_id), operation_name))
                    .unwrap_or_else(|| json!({ "operation": operation_name, "session": null }));
                return Ok(connection_operation_result(
                    compact,
                    operation_id,
                    "connecting",
                    true,
                ));
            }
        }
    }
}

fn connection_operation_result(
    mut result: Value,
    operation_id: &str,
    status: &str,
    timed_out: bool,
) -> Value {
    if let Some(object) = result.as_object_mut() {
        object.insert(
            "connectionOperationId".to_string(),
            Value::String(operation_id.to_string()),
        );
        object.insert(
            "connectionStatus".to_string(),
            Value::String(status.to_string()),
        );
        object.insert("timedOut".to_string(), Value::Bool(timed_out));
    }
    let agent = connection_agent_metadata(&result, operation_id, status, timed_out);
    attach_agent_metadata(result, agent)
}

fn with_execution_mode(mut result: Value, execution_mode: &str) -> Value {
    if let Some(object) = result.as_object_mut() {
        object.insert(
            "executionMode".to_string(),
            Value::String(execution_mode.to_string()),
        );
    }
    result
}

async fn activate_session(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let mut snapshot = crate::commands::app_attach_background_session(app.clone(), tab_id.clone())
        .await
        .map_err(public_app_error)?;
    let root_tab_id = snapshot
        .get("tabs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|tab| tab.get("id").and_then(Value::as_str) == Some(tab_id.as_str()))
        .and_then(|tab| {
            tab.get("paneRootTabId")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .or_else(|| {
                    tab.get("paneRoot")
                        .filter(|value| value.is_object())
                        .map(|_| tab_id.clone())
                })
        });
    if let Some(root_tab_id) = root_tab_id {
        snapshot = crate::commands::app_set_active_pane(app.clone(), root_tab_id, tab_id.clone())
            .await
            .map_err(public_app_error)?;
    }
    app.show_main_window();
    Ok(compact_snapshot(
        &snapshot,
        Some(&tab_id),
        "activate_session",
    ))
}

async fn reconnect_session(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let snapshot = crate::commands::app_reconnect_tab(app.clone(), tab_id.clone())
        .await
        .map_err(public_app_error)?;
    Ok(compact_snapshot(
        &snapshot,
        Some(&tab_id),
        "reconnect_session",
    ))
}

async fn disconnect_session(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let snapshot = crate::commands::app_disconnect_tab(app.clone(), tab_id.clone())
        .await
        .map_err(public_app_error)?;
    Ok(compact_snapshot(
        &snapshot,
        Some(&tab_id),
        "disconnect_session",
    ))
}

async fn close_session(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let snapshot = crate::commands::app_close_tab(app.clone(), tab_id.clone())
        .await
        .map_err(public_app_error)?;
    Ok(compact_snapshot(&snapshot, Some(&tab_id), "close_session"))
}

async fn execute_remote_command(
    app: &AppHandle,
    params: &Value,
    progress_sender: Option<mpsc::Sender<BridgeProgress>>,
    progress_token: Option<Value>,
    cancellation: Option<&tokio_util::sync::CancellationToken>,
    expected_session_revision: Option<String>,
) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command = required_text(params, "command", 64 * 1024)?;
    let cwd = optional_string(params, "cwd", 4_096)?;
    let timeout_ms = optional_u64(params, "timeout_ms")?;
    let sudo_password = optional_secret_string(params, "sudo_password", 4 * 1024)?;
    let su_password = optional_secret_string(params, "su_password", 4 * 1024)?;
    let save_sudo_password = optional_bool(params, "save_sudo_password")?.unwrap_or(false);
    let save_su_password = optional_bool(params, "save_su_password")?.unwrap_or(false);
    let privileged_prompt_notice = progress_sender.map(|sender| {
        let progress_token = progress_token.clone();
        Arc::new(move |needed_code: &str, status: &str| {
            let _ = sender.try_send(BridgeProgress::privileged_password_state(
                needed_code,
                status,
                progress_token.clone(),
            ));
        }) as crate::services::action_review::PrivilegedPromptNotice
    });
    let request = crate::services::action_review::RemoteExecRequest {
        tab_id: tab_id.clone(),
        command,
        cwd,
        timeout_ms,
        expected_session_revision,
        sudo_password,
        su_password,
        save_sudo_password,
        save_su_password,
        allow_local_privileged_prompt: true,
        privileged_prompt_notice,
    };
    let result = match cancellation {
        Some(cancellation) => {
            crate::services::action_review::execute_background_remote_command_cancellable(
                app,
                request,
                cancellation,
            )
            .await
        }
        None => {
            crate::services::action_review::execute_background_remote_command(app, request).await
        }
    }
    .map_err(public_app_error)?;
    let response = json!({
        "tabId": tab_id,
        "executionMode": EXECUTION_MODE_BACKGROUND,
        "result": result,
    });
    let agent = synchronous_command_agent_metadata(&response);
    Ok(attach_agent_metadata(response, agent))
}

async fn start_remote_command(
    app: &AppHandle,
    source: WorkspaceSessionSource,
    params: &Value,
    progress_sender: Option<mpsc::Sender<BridgeProgress>>,
    progress_token: Option<Value>,
    cancellation: Option<&tokio_util::sync::CancellationToken>,
    expected_session_revision: Option<String>,
) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command = required_text(params, "command", 64 * 1024)?;
    let can_reply = !matches!(command.split_whitespace().next(), Some("sudo" | "su"));
    let cwd = optional_string(params, "cwd", 4_096)?;
    let timeout_ms = optional_u64(params, "timeout_ms")?;
    let sudo_password = optional_secret_string(params, "sudo_password", 4 * 1024)?;
    let su_password = optional_secret_string(params, "su_password", 4 * 1024)?;
    let privileged_prompt_notice = progress_sender.map(|sender| {
        let progress_token = progress_token.clone();
        Arc::new(move |needed_code: &str, status: &str| {
            let _ = sender.try_send(BridgeProgress::privileged_password_state(
                needed_code,
                status,
                progress_token.clone(),
            ));
        }) as crate::services::action_review::PrivilegedPromptNotice
    });
    let request = crate::services::action_review::RemoteExecRequest {
        tab_id: tab_id.clone(),
        command,
        cwd,
        timeout_ms,
        expected_session_revision,
        sudo_password,
        su_password,
        save_sudo_password: false,
        save_su_password: false,
        allow_local_privileged_prompt: true,
        privileged_prompt_notice,
    };
    let result = match cancellation {
        Some(cancellation) => {
            crate::services::action_review::start_background_remote_command_cancellable(
                app,
                request,
                cancellation,
            )
            .await
        }
        None => crate::services::action_review::start_background_remote_command(app, request).await,
    }
    .map_err(public_app_error)?;
    // Only the detached, non-credential channel keeps stdin open for a reply.
    if can_reply {
        let state = app.state::<crate::services::workspace::WorkspaceState>();
        if let Ok(job) = state
            .background_remote_commands
            .lookup_for_tab(&result.tab_id, &result.command_id)
            .await
        {
            tokio::spawn(handle_remote_confirmations(app.clone(), source, job));
        }
    }
    let response = json!({
        "tabId": result.tab_id,
        "executionMode": EXECUTION_MODE_BACKGROUND,
        "commandId": result.command_id,
        "startedAt": result.started_at,
        "timeoutMs": result.timeout_ms,
        "status": "running",
    });
    let agent = command_start_agent_metadata(
        response
            .get("tabId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        response
            .get("commandId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    Ok(attach_agent_metadata(response, agent))
}

async fn read_remote_command(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command_id = required_string(params, "command_id", 256)?;
    let offset = optional_u64(params, "offset")?.unwrap_or(0);
    let max_bytes = optional_u64(params, "max_bytes")?
        .unwrap_or(64 * 1024)
        .try_into()
        .map_err(|_| "max_bytes is too large".to_string())?;
    let wait_ms = optional_u64(params, "wait_ms")?.unwrap_or(0);
    if wait_ms > 30_000 {
        return Err("wait_ms must be between 0 and 30000".to_string());
    }
    let snapshot = app
        .state::<crate::services::workspace::WorkspaceState>()
        .background_remote_commands
        .read(
            &tab_id,
            &command_id,
            offset,
            max_bytes,
            Duration::from_millis(wait_ms),
        )
        .await?;
    let response = serde_json::to_value(snapshot).map_err(|error| error.to_string())?;
    let agent = background_command_agent_metadata(&response, "read");
    Ok(attach_agent_metadata(response, agent))
}

async fn terminate_remote_command(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command_id = required_string(params, "command_id", 256)?;
    let snapshot = app
        .state::<crate::services::workspace::WorkspaceState>()
        .background_remote_commands
        .terminate(&tab_id, &command_id)
        .await?;
    let response = serde_json::to_value(snapshot).map_err(|error| error.to_string())?;
    let agent = background_command_agent_metadata(&response, "terminate");
    Ok(attach_agent_metadata(response, agent))
}

async fn close_remote_command(app: &AppHandle, params: &Value) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command_id = required_string(params, "command_id", 256)?;
    app.state::<crate::services::workspace::WorkspaceState>()
        .background_remote_commands
        .close(&tab_id, &command_id)
        .await?;
    let response = json!({
        "tabId": tab_id,
        "commandId": command_id,
        "closed": true,
    });
    let agent = command_close_agent_metadata(
        response
            .get("tabId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        response
            .get("commandId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    Ok(attach_agent_metadata(response, agent))
}

async fn execute_visible_command(
    app: &AppHandle,
    params: &Value,
    expected_revision: Option<&str>,
) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    let command = required_text(params, "command", 64 * 1024)?;
    let timeout_ms = optional_u64(params, "timeout_ms")?;
    let result = crate::services::action_review::execute_visible_terminal_command(
        app,
        &tab_id,
        &command,
        timeout_ms,
        expected_revision,
    )
    .await
    .map_err(public_app_error)?;
    let response = json!({
        "tabId": tab_id,
        "executionMode": EXECUTION_MODE_VISIBLE_TERMINAL,
        "accepted": true,
        "result": result,
    });
    let agent = visible_command_agent_metadata(&response);
    Ok(attach_agent_metadata(response, agent))
}

fn prepare_mcp_template(app: &AppHandle, params: &Value) -> Result<(String, bool), String> {
    let command_id = required_string(params, "command_id", 256)?;
    let args = optional_string_array(params, "args", 64, 4_096)?;
    let template = crate::commands::prepare_command_template(
        app,
        &command_id,
        args.as_deref().unwrap_or_default(),
        params.get("options"),
    )
    .map_err(public_app_error)?;
    if template.0.len() > 64 * 1024 {
        return Err("渲染后的命令超过 FileTerm 大小限制".into());
    }
    Ok(template)
}

async fn execute_command_template(
    app: &AppHandle,
    params: &Value,
    approved_template: Option<(String, bool)>,
    expected_revision: Option<&str>,
) -> Result<Value, String> {
    let tab_id = required_string(params, "tab_id", 256)?;
    crate::services::action_review::ensure_visible_terminal_session_active(app, &tab_id)
        .await
        .map_err(public_app_error)?;
    let (command, append_enter) = match approved_template {
        Some(template) => template,
        None => prepare_mcp_template(app, params)?,
    };
    let payload = if append_enter {
        format!("{command}\r")
    } else {
        command.clone()
    };
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    crate::commands::send_exact_active_terminal_input(&state, &tab_id, expected_revision, payload)
        .await
        .map_err(public_app_error)?;
    Ok(json!({ "tabId": tab_id, "result": { "renderedCommand": command } }))
}
