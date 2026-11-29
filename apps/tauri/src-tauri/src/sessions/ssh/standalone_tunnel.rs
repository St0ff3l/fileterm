pub(crate) async fn run_standalone_tunnel(
    app: &AppHandle,
    profile: &Value,
    raw_rules: Vec<Value>,
    unattended: bool,
    cancellation: CancellationToken,
    on_running: impl FnOnce() + Send,
) -> Result<(), String> {
    let rules: Vec<SshTunnelRule> = raw_rules
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|error| format!("Invalid SSH forwarding rule: {error}"))?;
    if rules.is_empty() {
        return Err("No SSH forwarding rules configured".into());
    }

    let mut flow = SshInteractionFlow::new();
    let runtime_id = format!("standalone-tunnel-{}", flow.flow_id);
    if unattended {
        flow.unattended_prompt = Some(Arc::new(StdMutex::new(None)));
    }
    let session = open_session(
        profile,
        app,
        &runtime_id,
        SSH_INTERACTION_TIMEOUT,
        Some("main".into()),
        flow.clone(),
        cancellation.clone(),
        None,
    )
    .await
    .map_err(|error| {
        flow.unattended_prompt
            .as_ref()
            .and_then(|prompt| prompt.lock().unwrap().take())
            .unwrap_or(error)
    });
    if !unattended {
        let _ = app.emit("ssh:standalone-tunnel-auth-ended", flow.flow_id);
    }
    let session = session?;
    let mut manager = TunnelManager::new(&runtime_id, app, session.handle.clone());

    let result = tokio::select! {
        biased;
        _ = cancellation.cancelled() => Ok(()),
        result = async {
            let mut ids = Vec::with_capacity(rules.len());
            for rule in rules {
                if ids.contains(&rule.id) {
                    return Err(format!("Duplicate SSH forwarding rule: {}", rule.id));
                }
                ids.push(rule.id.clone());
                manager.register(rule, false)?;
            }
            for id in ids {
                manager.start(&id).await?;
            }
            on_running();

            let mut check = tokio::time::interval(Duration::from_secs(1));
            loop {
                check.tick().await;
                if session.handle.is_closed() {
                    return Err(session.disconnect_reason.lock().ok()
                        .and_then(|reason| reason.as_ref().map(|info| info.message.clone()))
                        .unwrap_or_else(|| "SSH transport closed".into()));
                }
                if manager.local_stops.values().any(|(_, task)| task.is_finished()) {
                    return Err("An SSH tunnel listener stopped unexpectedly".into());
                }
            }
        } => result,
    };

    // Closing the dedicated transport releases remote listeners and streams,
    // including requests that the server acknowledged after local cancellation.
    manager.forward_cancellation.cancel();
    for (_, (stop, task)) in manager.local_stops.drain() {
        let _ = stop.send(());
        let _ = task.await;
    }
    app.state::<crate::services::WorkspaceState>()
        .remote_forwards
        .write()
        .await
        .remove(&runtime_id);
    session.cleanup.close().await;
    result
}
