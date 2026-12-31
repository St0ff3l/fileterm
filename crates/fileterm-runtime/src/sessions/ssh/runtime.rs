pub fn start_ssh_worker(
    tab_id: String,
    profile: Value,
    mut cmd_rx: mpsc::Receiver<WorkerCmd>,
    mut terminal_input_rx: Option<mpsc::UnboundedReceiver<TerminalInput<String>>>,
    app: AppHandle,
    cancellation: CancellationToken,
) {
    tokio::spawn(async move {
        let tid = tab_id.clone();
        let reconnect_policy = ReconnectPolicy::from_profile(&profile);
        crate::services::logging::session(&app, "INFO", "ssh", &tid, "worker started");
        // The initial "连接主机...\r\n" notice is already in the session
        // snapshot's `terminal_transcript` (set by `app_open_profile`), so
        // the renderer hydrates it via `bootText` — no need to emit it here.
        // Emitting here would race the renderer's listener registration.
        //
        // 监督层：run_worker_loop 过去直接 await 在这个 spawn 里，循环内任何
        // panic（例如热路径上的 String 字节切片切到多字节字符内部）都会无声
        // 杀死任务——JoinHandle 无人 await，没有日志、没有状态更新，renderer
        // 永远显示"已连接"，终端冻结且 Ctrl+C 无效。现在把循环放进独立任务
        // 并 await 其 JoinHandle：panic 转成 JoinError 后走下面统一的失败
        // 收尾路径（错误日志 + transcript 提示 + 状态广播 + 自动重连判断）。
        // 关闭链路只用 CancellationToken（无 abort），所以 JoinError 一定
        // 是 panic，不是正常取消。
        //
        // panic 位置由 logging::install_panic_hook 在 panic 发生时即写入文件
        // 日志（scope=panic），这里只负责把 JoinError 分类后落到 per-tab 日志
        // 和 transcript，便于和 panic hook 那行交叉定位。
        let worker_app = app.clone();
        let worker_cancellation = cancellation.clone();
        let worker_profile = profile.clone();
        let flow = SshInteractionFlow::new();
        let worker_flow = flow.clone();
        let run_result = tokio::spawn(async move {
            run_worker_loop(
                &tab_id,
                &worker_profile,
                &mut cmd_rx,
                terminal_input_rx.as_mut(),
                &worker_app,
                worker_cancellation,
                worker_flow,
            )
            .await
        })
        .await
        .unwrap_or_else(|join_error| {
            // JoinError.Display 不带源码位置，所以这里只输出分类 + 系统消息；
            // 真正的 panic 位置在 panic hook 写的那行里。
            let kind = if join_error.is_cancelled() {
                "cancelled"
            } else if join_error.is_panic() {
                "panic"
            } else {
                "aborted"
            };
            Err(format!("worker task {kind}: {join_error}"))
        });
        if flow.next_sequence.load(Ordering::Relaxed) > 0
            && (cancellation.is_cancelled() || run_result.is_err())
        {
            let _ = app.emit("ssh:interaction-flow-ended", &flow.flow_id);
        }
        if cancellation.is_cancelled() {
            app.state::<crate::services::workspace::WorkspaceState>()
                .serial_reconnect_attempts
                .write()
                .await
                .remove(&tid);
            crate::services::logging::session(&app, "INFO", "ssh", &tid, "worker cancelled");
            return;
        }
        let should_reconnect = match &run_result {
            Err(_) => connection::ssh_allows_auto_reconnect(flow.failure_code()),
            Ok(exit) => exit.should_reconnect(),
        };
        let connection_was_stable = run_result
            .as_ref()
            .ok()
            .is_some_and(|exit| exit.connection_was_stable);
        if connection_was_stable {
            // Reset only after a connection was genuinely usable for a while.
            // An accept-then-drop loop must keep its attempt count so the
            // configured limit and exponential backoff remain effective.
            app.state::<crate::services::workspace::WorkspaceState>()
                .serial_reconnect_attempts
                .write()
                .await
                .remove(&tid);
        }
        let final_status = match run_result {
            Ok(exit) => {
                crate::services::logging::session(
                    &app,
                    "INFO",
                    "ssh",
                    &tid,
                    format!("worker exited: {}", exit.description()),
                );
                if exit.should_reconnect() {
                    emit_terminal_data(&app, &tid, "SSH 连接中断，正在准备重连...\r\n").await;
                } else {
                    emit_terminal_data(&app, &tid, "连接已断开\r\n").await;
                }
                WorkspaceTabStatus::Closed
            }
            Err(e) => {
                crate::services::logging::session(
                    &app,
                    "ERROR",
                    "ssh",
                    &tid,
                    format!("worker failed [{}]: {e}", flow.failure_code()),
                );
                emit_terminal_data(&app, &tid, &format!("连接失败: {}\r\n", e)).await;
                let failure_code = flow.failure_code();
                app.state::<crate::services::workspace::WorkspaceState>()
                    .connection_operations
                    .fail_for_tab(&tid, failure_code)
                    .await;
                WorkspaceTabStatus::Error
            }
        };
        update_tab_status_and_emit(&app, &tid, final_status).await;

        // ── Auto-reconnect with bounded exponential backoff ────────────────
        // The attempt counter lives in WorkspaceState so it survives the
        // worker replacement triggered below. A successful connection or an
        // explicit close clears it; repeated failures therefore cannot create
        // a tight reconnect loop and a configured maximum is enforceable.
        // Read the live session policy instead of the worker's startup copy.
        // The connection editor can change reconnectMode while this worker is
        // still alive, and the next disconnect must use that new policy.
        let reconnect_mode = {
            let state = app.state::<crate::services::workspace::WorkspaceState>();
            let sessions = state.sessions.read().await;
            let mode = sessions
                .get(&tid)
                .and_then(|session| session.reconnect_mode.clone())
                .or_else(|| crate::services::workspace::reconnect_mode_for_profile(&profile));
            mode.unwrap_or_else(|| "none".to_string())
        };
        if should_reconnect && reconnect_mode == "auto" {
            let next_attempt = {
                let state = app.state::<crate::services::workspace::WorkspaceState>();
                let mut attempts = state.serial_reconnect_attempts.write().await;
                let current = attempts.get(&tid).copied().unwrap_or(0);
                let next =
                    reconnect_policy.next_attempt_after_connection(current, connection_was_stable);
                if let Some(attempt) = next {
                    attempts.insert(tid.clone(), attempt);
                }
                next
            };
            let Some(attempt) = next_attempt else {
                crate::services::logging::session(
                    &app,
                    "ERROR",
                    "ssh",
                    &tid,
                    "auto-reconnect limit reached",
                );
                update_tab_status_and_emit(&app, &tid, WorkspaceTabStatus::Error).await;
                return;
            };
            let delay = reconnect_policy.delay_for_attempt(attempt);
            crate::services::logging::session(
                &app,
                "INFO",
                "ssh",
                &tid,
                format!(
                    "auto-reconnect scheduled attempt={attempt} delay_ms={}",
                    delay.as_millis()
                ),
            );
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = cancellation.cancelled() => {
                    crate::services::logging::session(
                        &app,
                        "DEBUG",
                        "ssh",
                        &tid,
                        "auto-reconnect canceled by session shutdown",
                    );
                    return;
                }
            }

            // Re-check: tab may have been closed or already reconnected by
            // the user during the delay.
            let state = app.state::<crate::services::workspace::WorkspaceState>();
            let should_reconnect = {
                let tabs = state.tabs.read().await;
                let sessions = state.sessions.read().await;
                match (tabs.iter().find(|tab| tab.id == tid), sessions.get(&tid)) {
                    (Some(tab), Some(session)) => {
                        let mode = session
                            .reconnect_mode
                            .as_deref()
                            .or_else(|| profile.get("reconnectMode").and_then(Value::as_str))
                            .unwrap_or("none");
                        !cancellation.is_cancelled()
                            && tab.status != WorkspaceTabStatus::Connecting
                            && !session.connected
                            && mode == "auto"
                            && session.summary != "连接已断开"
                            && session.summary != "Connection closed"
                    }
                    _ => false,
                }
            };

            if should_reconnect {
                crate::services::logging::session(
                    &app,
                    "INFO",
                    "ssh",
                    &tid,
                    "auto-reconnect firing",
                );
                // Trigger reconnect via the same path the renderer uses.
                let _ = crate::commands::app_reconnect_tab(app.clone(), tid.clone()).await;
            } else {
                crate::services::logging::session(
                    &app,
                    "DEBUG",
                    "ssh",
                    &tid,
                    "auto-reconnect canceled",
                );
            }
        }
    });
}

pub fn start_sftp_worker(
    tab_id: String,
    profile: Value,
    cmd_rx: mpsc::Receiver<WorkerCmd>,
    app: AppHandle,
    cancellation: CancellationToken,
) {
    start_ssh_worker(tab_id, profile, cmd_rx, None, app, cancellation);
}

// ─────────────────────────────────────────────────────────────────────────────
// Handler implementation
// ─────────────────────────────────────────────────────────────────────────────

async fn emit_ssh_interaction(
    app: &AppHandle,
    interaction: &SshInteractionContext,
    payload: &Value,
) -> Result<(), crate::AppError> {
    let request_id = payload
        .get("requestId")
        .and_then(Value::as_str)
        .unwrap_or("-");
    let flow_id = payload.get("flowId").and_then(Value::as_str).unwrap_or("-");
    let tab_id = payload.get("tabId").and_then(Value::as_str).unwrap_or("-");
    let kind = payload
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let stage = payload
        .get("stage")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let target = payload
        .get("authenticationTarget")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let hop = payload
        .get("hopIndex")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let sequence = payload
        .get("sequence")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    if let Some(prompt) = &interaction.flow.unattended_prompt {
        let error = format!("SSH startup requires {kind}; start the tunnel manually to continue");
        *prompt.lock().unwrap() = Some(error.clone());
        return Err(crate::AppError::Command(error));
    }
    let external = app.state::<crate::services::workspace::WorkspaceState>()
        .connection_operations
        .request_interaction(tab_id, request_id, kind)
        .await;
    let (result, route) = match interaction
        .interaction_window_label
        .as_deref()
        .filter(|label| app.has_window(label))
    {
        Some(label) => (
            app.emit_to(
                EventTarget::webview_window(label),
                "ssh:interaction",
                payload,
            ),
            format!("window:{label}"),
        ),
        None if external && payload["protocol"] != "rdp"
            && interaction.interaction_window_label.as_deref() == Some("main") =>
        {
            interaction.flow.record_failure(connection::SSH_INTERACTION_CLOSED);
            return Err(crate::AppError::Command("SSH interaction channel closed".to_string()));
        }
        None => (
            app.emit("ssh:interaction", payload),
            "broadcast".to_string(),
        ),
    };
    if result.is_err() {
        interaction.flow.record_failure(connection::SSH_INTERACTION_CLOSED);
    }
    crate::services::logging::session(
        app,
        if result.is_ok() { "DEBUG" } else { "WARN" },
        "ssh",
        tab_id,
        format!(
            "interaction emitted flow_id={} request_id={} kind={} stage={} target={} hop={} sequence={} route={} result={}",
            flow_id,
            request_id.escape_default(),
            kind,
            stage,
            target,
            hop,
            sequence,
            route,
            result
                .as_ref()
                .err()
                .map(ToString::to_string)
                .unwrap_or_else(|| "ok".to_string()),
        ),
    );
    result
}

pub struct ClientHandler {
    app: AppHandle,
    tab_id: String,
    profile_id: String,
    host: String,
    port: u16,
    saved_host: String,
    saved_port: u16,
    trusted_fingerprint: Option<String>,
    host_verification_waiting: Arc<AtomicBool>,
    interaction_timeout: Duration,
    remote_sshid: SharedRemoteSshId,
    /// The WebView that owns this SSH interaction. Connection tests run in a
    /// standalone form window, so broadcasting the request to every WebView
    /// can race with window startup and leave the handshake waiting forever.
    /// Normal sessions use the main workspace window; if the target is gone,
    /// the emitter below still falls back to the app-wide event for recovery.
    interaction: SshInteractionContext,
    disconnect_reason: SharedSshDisconnectReason,
    /// OpenSSH known_hosts files for hops resolved from `~/.ssh/config`. A
    /// recorded matching key is trusted without prompting, like `ssh`.
    known_hosts_files: Vec<std::path::PathBuf>,
    strict_host_key_checking: bool,
    /// `ForwardAgent` for this hop: `Some(None)` forwards the platform default
    /// agent, `Some(Some(path))` a specific socket / named pipe.
    agent_forward_socket: Option<Option<String>>,
}

impl ClientHandler {
    fn log_agent_forward_failure(&self, error: &str) {
        crate::services::logging::session(
            &self.app,
            "WARN",
            "ssh",
            &self.tab_id,
            format!("SSH agent forwarding rejected: {error}"),
        );
    }
}

impl Handler for ClientHandler {
    type Error = russh::Error;

    async fn server_channel_open_agent_forward(
        &mut self,
        channel: Channel<russh::client::Msg>,
        reply: russh::client::ChannelOpenHandle,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        let Some(socket) = self.agent_forward_socket.clone() else {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        };
        let agent = match timeout(
            SSH_AGENT_FORWARD_CONNECT_TIMEOUT,
            connect_ssh_agent_socket(socket.as_deref()),
        )
        .await
        {
            Ok(Ok(agent)) => agent,
            Ok(Err(error)) => {
                self.log_agent_forward_failure(&error);
                reply.reject(russh::ChannelOpenFailure::ConnectFailed).await;
                return Ok(());
            }
            Err(_) => {
                self.log_agent_forward_failure("local SSH agent connect timed out");
                reply.reject(russh::ChannelOpenFailure::ConnectFailed).await;
                return Ok(());
            }
        };
        reply.accept().await;
        tokio::spawn(async move {
            let mut agent = agent.into_inner();
            let mut stream = channel.into_stream();
            let _ = copy_bidirectional(&mut stream, &mut agent).await;
        });
        Ok(())
    }

    async fn disconnected(
        &mut self,
        reason: russh::client::DisconnectReason<Self::Error>,
    ) -> Result<(), Self::Error> {
        let (info, transport_error) = match reason {
            russh::client::DisconnectReason::ReceivedDisconnect(info) => (
                SshDisconnectInfo {
                    kind: SshDisconnectKind::Remote,
                    message: format!("code={:?} message={}", info.reason_code, info.message),
                },
                None,
            ),
            russh::client::DisconnectReason::Error(error) => {
                let message = error.to_string();
                (
                    SshDisconnectInfo {
                        kind: SshDisconnectKind::Transport,
                        message,
                    },
                    Some(error),
                )
            }
        };
        if let Ok(mut slot) = self.disconnect_reason.lock() {
            if slot.is_none() {
                *slot = Some(info.clone());
            }
        }
        crate::services::logging::session(
            &self.app,
            if matches!(info.kind, SshDisconnectKind::Transport) {
                "ERROR"
            } else {
                "WARN"
            },
            "ssh",
            &self.tab_id,
            format!(
                "SSH transport disconnected kind={} reason={}",
                info.kind.as_str(),
                info.message
            ),
        );
        if let Some(error) = transport_error {
            Err(error)
        } else {
            Ok(())
        }
    }

    async fn kex_done(
        &mut self,
        _shared_secret: Option<&[u8]>,
        _names: &russh::Names,
        session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        if let Ok(mut remote_sshid) = self.remote_sshid.lock() {
            *remote_sshid = Some(session.remote_sshid().to_vec());
        }
        Ok(())
    }

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = fingerprint_sha256_base64(&server_public_key.public_key());
        crate::services::logging::session(
            &self.app,
            "DEBUG",
            "ssh",
            &self.tab_id,
            format!(
                "host-key verification host={} port={}",
                self.host, self.port
            ),
        );
        let known_hosts = ssh_config_known_hosts_match(
            &self.known_hosts_files,
            &self.host,
            self.port,
            &server_public_key.public_key(),
        );
        if let Some(trusted) = ssh_host_key_trust_decision(
            self.strict_host_key_checking,
            self.trusted_fingerprint.as_deref(),
            &fp,
            known_hosts,
        ) {
            crate::services::logging::session(
                &self.app,
                if trusted { "INFO" } else { "WARN" },
                "ssh",
                &self.tab_id,
                if trusted {
                    "host-key matched configured trust policy"
                } else {
                    "StrictHostKeyChecking yes: rejecting unknown or changed host key"
                },
            );
            return Ok(trusted);
        }
        if self.trusted_fingerprint.is_some() || known_hosts == KnownHostsMatch::Changed {
            crate::services::logging::session(
                &self.app,
                "WARN",
                "ssh",
                &self.tab_id,
                "host-key mismatch; requesting user verification",
            );
        }
        let known = self.trusted_fingerprint.clone();
        let request_id = uuid::Uuid::new_v4().to_string();
        let sequence = self.interaction.next_sequence();
        let expires_at = ssh_interaction_expires_at(self.interaction_timeout);
        let (tx, rx) = oneshot::channel::<Value>();
        let pending_count = {
            let state = self
                .app
                .state::<crate::services::workspace::WorkspaceState>();
            let mut pending = state.pending_interactions.write().await;
            pending.insert(request_id.clone(), tx);
            pending.len()
        };
        let _pending_cleanup =
            PendingSshInteractionGuard::new(&self.app, &self.interaction.tab_id, &request_id);
        self.host_verification_waiting
            .store(true, Ordering::Release);
        self.interaction.log_interaction(
            &self.app,
            "DEBUG",
            &request_id,
            "host-verification",
            "host-key",
            sequence,
            format!(
                "queued known_fingerprint={} pending={} timeout_secs={}",
                known.is_some(),
                pending_count,
                self.interaction_timeout.as_secs(),
            ),
        );
        // Emit a `host-verification` interaction request. The payload shape
        // matches `SshHostVerificationRequest` in packages/core so the
        // renderer's `useSshInteractions` hook recognises it and shows the
        // accept/reject dialog. The renderer resolves via
        // `app_resolve_ssh_interaction`, which forwards the response back
        // through the oneshot channel.
        let payload = serde_json::json!({
            "requestId": request_id,
            "kind": "host-verification",
            "flowId": self.interaction.flow.flow_id,
            "tabId": self.tab_id,
            "profileId": self.profile_id,
            "connectionName": self.interaction.connection_name,
            "authenticationTarget": self.interaction.authentication_target.as_str(),
            "hopIndex": self.interaction.hop_index,
            "stage": "host-key",
            "sequence": sequence,
            "expiresAt": expires_at,
            "host": self.host,
            "port": self.port,
            "fingerprint": fp,
            "knownFingerprint": known,
        });
        let emit_result = emit_ssh_interaction(&self.app, &self.interaction, &payload).await;
        if emit_result.is_err() {
            self.host_verification_waiting
                .store(false, Ordering::Release);
            let (_, pending_after) = remove_pending_ssh_interaction(&self.app, &request_id).await;
            self.interaction.log_interaction(
                &self.app,
                "WARN",
                &request_id,
                "host-verification",
                "host-key",
                sequence,
                format!("event emission failed pending={pending_after}"),
            );
            return Ok(false);
        }
        let response =
            wait_for_ssh_interaction(&self.interaction, rx, self.interaction_timeout).await;
        // The renderer normally removes this entry when it resolves the
        // interaction. A timeout has no renderer response, so clean it up
        // here to prevent stale host-key requests from affecting later
        // connection attempts.
        let (_, pending_after) = remove_pending_ssh_interaction(&self.app, &request_id).await;
        self.host_verification_waiting
            .store(false, Ordering::Release);
        let decision = match response {
            SshInteractionWaitResult::Response(response) => {
                let decision = response
                    .get("decision")
                    .and_then(|v| v.as_str())
                    .unwrap_or("cancel")
                    .to_string();
                self.interaction.log_interaction(
                    &self.app,
                    "INFO",
                    &request_id,
                    "host-verification",
                    "host-key",
                    sequence,
                    format!("resolved decision={} pending={pending_after}", decision),
                );
                decision
            }
            SshInteractionWaitResult::ReceiverClosed => {
                self.interaction.log_interaction(
                    &self.app,
                    "WARN",
                    &request_id,
                    "host-verification",
                    "host-key",
                    sequence,
                    format!("renderer receiver closed pending={pending_after}"),
                );
                "cancel".to_string()
            }
            SshInteractionWaitResult::Timeout => {
                self.interaction.log_interaction(
                    &self.app,
                    "WARN",
                    &request_id,
                    "host-verification",
                    "host-key",
                    sequence,
                    format!(
                        "expired reason=interaction-timeout timeout_secs={} pending={pending_after}",
                        self.interaction_timeout.as_secs()
                    ),
                );
                "cancel".to_string()
            }
            SshInteractionWaitResult::Cancelled => {
                self.interaction.log_interaction(
                    &self.app,
                    "INFO",
                    &request_id,
                    "host-verification",
                    "host-key",
                    sequence,
                    format!("canceled reason=connection-cancelled pending={pending_after}"),
                );
                "cancel".to_string()
            }
        };
        match decision.as_str() {
            "accept-and-save" if crate::services::workspace::is_temporary_ssh(&self.tab_id) => Ok(true),
            // An unsaved test target has no profile yet. Both editors carry the
            // accepted key in the draft until Save. Config-only jumps also lack
            // an ID but must still use their own OpenSSH trust store.
            "accept-and-save" if defer_host_key_to_form(
                &self.tab_id,
                &self.profile_id,
                self.interaction.authentication_target,
            ) => Ok(true),
            "accept-and-save" => {
                // Persist the trusted fingerprint so future connects
                // short-circuit the prompt.
                let library_mutation = self
                    .app
                    .state::<crate::services::workspace::WorkspaceState>()
                    .library_mutation
                    .clone();
                let _guard = library_mutation.lock().await;
                let result = if self.profile_id.is_empty() {
                    // Configuration-only jump hosts are saved in OpenSSH known_hosts.
                    ssh_config_learn_known_host(
                        &self.known_hosts_files,
                        &self.host,
                        self.port,
                        &server_public_key.public_key(),
                    )
                } else {
                    crate::services::profile_ops::update_trusted_host_fingerprint(
                        &self.app,
                        &self.profile_id,
                        &fp,
                        &self.saved_host,
                        self.saved_port,
                    )
                    .await
                    .map_err(|error| error.to_string())
                };
                if let Err(error) = result {
                    crate::services::logging::session(
                        &self.app,
                        "ERROR",
                        "ssh",
                        &self.tab_id,
                        &error,
                    );
                    return Err(russh::Error::IO(std::io::Error::other(error)));
                }
                self.trusted_fingerprint = Some(fp);
                Ok(true)
            }
            "accept-once" => Ok(true),
            _ => Ok(false),
        }
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<russh::client::Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: russh::client::ChannelOpenHandle,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        let state = self
            .app
            .state::<crate::services::workspace::WorkspaceState>();
        let target = {
            let forwards = state.remote_forwards.read().await;
            forwards
                .get(&self.tab_id)
                .and_then(|rules| {
                    rules.iter().find(|rule| {
                        rule.bind_port == connected_port
                            && remote_bind_host_matches(&rule.bind_host, connected_address)
                    })
                })
                .cloned()
        };

        let Some(target) = target else {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        };

        reply.accept().await;
        let tab_id = self.tab_id.clone();
        let app = self.app.clone();
        tokio::spawn(async move {
            let result = async {
                // 加 timeout：远端转发的目标 host 卡住时 TcpStream::connect
                // 会永久 await，spawn task 不退出，远端发起方也一直等。
                // 10 秒覆盖正常 RTT，超时后清理 task 让远端拿到连接重置。
                let mut local = timeout(
                    Duration::from_secs(10),
                    TcpStream::connect((&*target.target_host, target.target_port)),
                )
                .await
                .map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "remote forward target connect timed out",
                    )
                })??;
                let mut remote = channel.into_stream();
                copy_bidirectional(&mut local, &mut remote).await?;
                Ok::<(), std::io::Error>(())
            }
            .await;
            if let Err(error) = result {
                crate::services::logging::session(
                    &app,
                    "WARN",
                    "tunnel",
                    &tab_id,
                    format!("remote forward connection failed: {error}"),
                );
            }
        });
        Ok(())
    }
}

#[cfg(feature = "remote-desktop")]
pub(crate) async fn request_rdp_certificate_trust(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
    fingerprint: &str,
) -> Result<bool, String> {
    let host = profile["host"].as_str().unwrap_or_default().trim();
    let port = port_from_profile(profile, 3389, "RDP")?;
    let interaction = SshInteractionContext::from_profile(
        &SshInteractionFlow::new(),
        tab_id,
        profile,
        host,
        port,
        SshAuthenticationTarget::Direct,
        Some(window_label),
        CancellationToken::new(),
    );
    let deadline = Duration::from_secs(120);
    let request_id = uuid::Uuid::new_v4().to_string();
    let (sender, receiver) = oneshot::channel();
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _cleanup = PendingSshInteractionGuard::new(app, tab_id, &request_id);
    state
        .pending_interactions
        .write()
        .await
        .insert(request_id.clone(), sender);
    let payload = serde_json::json!({
        "requestId": request_id,
        "kind": "host-verification",
        "protocol": "rdp",
        "flowId": interaction.flow.flow_id,
        "tabId": tab_id,
        "profileId": interaction.profile_id,
        "connectionName": interaction.connection_name,
        "authenticationTarget": "direct",
        "hopIndex": 0,
        "stage": "host-key",
        "sequence": interaction.next_sequence(),
        "expiresAt": ssh_interaction_expires_at(deadline),
        "host": host,
        "port": port,
        "fingerprint": fingerprint
    });
    emit_ssh_interaction(app, &interaction, &payload)
        .await
        .map_err(|error| error.to_string())?;
    let response = wait_for_ssh_interaction(&interaction, receiver, deadline).await;
    remove_pending_ssh_interaction(app, &request_id).await;
    match response {
        SshInteractionWaitResult::Response(response)
            if response["kind"] == "host-verification" && response["canceled"] != true =>
        {
            match response["decision"].as_str() {
                Some("accept-once") => Ok(false),
                Some("accept-and-save") => Ok(true),
                _ => Err("RDP certificate was not trusted".into()),
            }
        }
        SshInteractionWaitResult::Timeout => Err("RDP certificate confirmation timed out".into()),
        _ => Err("RDP certificate was not trusted".into()),
    }
}
