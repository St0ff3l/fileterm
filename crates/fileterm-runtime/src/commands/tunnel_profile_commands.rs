pub async fn app_list_tunnel_profiles(app: AppHandle) -> Result<Vec<serde_json::Value>, AppError> {
    let _guard = lock_library_after_transfer_hydration(&app).await?;
    let mut profiles = crate::services::tunnels::list(&app)?;
    let state = app.state::<crate::services::WorkspaceState>();
    for profile in &mut profiles {
        if let Some(id) = profile["id"].as_str() {
            profile["standaloneStatus"] = state.standalone_tunnels.snapshot(id);
        }
    }
    Ok(profiles)
}

pub async fn app_save_tunnel_profile(
    app: AppHandle,
    input: crate::services::tunnels::SaveTunnelInput,
) -> Result<serde_json::Value, AppError> {
    let _guard = lock_library_after_transfer_hydration(&app).await?;
    let state = app.state::<crate::services::WorkspaceState>();
    if let Some(id) = input.id.as_deref() {
        state.standalone_tunnels.ensure_inactive(id)?;
    }
    let saved = crate::services::tunnels::save(&app, input)?;
    if let Some(id) = saved["id"].as_str() {
        state.standalone_tunnels.forget_failure(id);
    }
    Ok(saved)
}

pub async fn app_delete_tunnel_profile(app: AppHandle, id: String) -> Result<(), AppError> {
    let _guard = lock_library_after_transfer_hydration(&app).await?;
    let state = app.state::<crate::services::WorkspaceState>();
    state.standalone_tunnels.ensure_inactive(&id)?;
    crate::services::tunnels::delete(&app, &id)?;
    state.standalone_tunnels.forget_failure(&id);
    Ok(())
}

pub async fn app_set_standalone_tunnel_running(
    app: AppHandle,
    id: String,
    running: bool,
) -> Result<serde_json::Value, AppError> {
    let _guard = lock_library_after_transfer_hydration(&app).await?;
    crate::services::tunnels::standalone::set_running(&app, &id, running)
}
