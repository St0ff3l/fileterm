async fn connect_target_through_jump(
    jump_handle: &Handle<ClientHandler>,
    config: Arc<russh::client::Config>,
    handler: ClientHandler,
    host: &str,
    port: u16,
    connect_timeout: Duration,
    interaction_timeout: Duration,
) -> Result<Handle<ClientHandler>, String> {
    let host_verification_waiting = handler.host_verification_waiting.clone();
    let log_app = handler.app.clone();
    let log_tab_id = handler.tab_id.clone();
    let channel = open_jump_channel(jump_handle, host, port, connect_timeout).await?;
    crate::services::logging::session(
        &log_app,
        "INFO",
        "ssh",
        &log_tab_id,
        format!("socket connected via jump host target={host}:{port}"),
    );
    let result = wait_for_ssh_handshake_with_network_timeout(
        "SSH handshake via jump host",
        host_verification_waiting,
        connect_timeout,
        interaction_timeout,
        async {
            russh::client::connect_stream(config, channel.into_stream(), handler)
                .await
                .map_err(|error| format!("SSH connect via jump host failed: {error}"))
        },
    )
    .await;
    if result.is_ok() {
        crate::services::logging::session(
            &log_app,
            "INFO",
            "ssh",
            &log_tab_id,
            "SSH handshake completed via jump host",
        );
    }
    result
}

async fn open_jump_channel<H: Handler>(
    jump_handle: &Handle<H>,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<Channel<russh::client::Msg>, String> {
    wait_for_ssh_stage("SSH jump-host channel setup", connect_timeout, async {
        jump_handle
            .channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0)
            .await
            .map_err(|error| format!("Jump Host direct-tcpip failed: {error}"))
    })
    .await
}

#[cfg(feature = "remote-desktop")]
pub(crate) struct DesktopForward {
    pub(crate) stream: russh::ChannelStream<russh::client::Msg>,
    _cleanup: SshSessionCleanup<ClientHandler>,
}

#[cfg(feature = "remote-desktop")]
pub(crate) async fn forward_desktop_stream(
    app: &AppHandle,
    profile_id: &str,
    host: &str,
    port: u16,
    tab_id: &str,
    window_label: String,
) -> Result<DesktopForward, String> {
    let profile = {
        let state = app.state::<crate::services::WorkspaceState>();
        let _guard = state.library_mutation.lock().await;
        let (profiles, _) = crate::services::profile_ops::read_and_heal_profiles(app)
            .map_err(|error| error.to_string())?;
        let profile = profiles.into_iter()
            .find(|profile| profile["id"] == profile_id && profile["type"] == "ssh")
            .ok_or("SSH forwarding profile could not be found")?;
        crate::commands::resolve_connection_defaults(app, &profile)
            .map_err(|error| error.to_string())?
    };
    let session = open_session(
        &profile,
        app,
        tab_id,
        SSH_INTERACTION_TIMEOUT,
        Some(window_label),
        SshInteractionFlow::new(),
        CancellationToken::new(),
        None,
    ).await?;
    let channel = open_jump_channel(&session.handle, host, port, Duration::from_secs(10)).await?;
    Ok(DesktopForward { stream: channel.into_stream(), _cleanup: session.cleanup })
}
