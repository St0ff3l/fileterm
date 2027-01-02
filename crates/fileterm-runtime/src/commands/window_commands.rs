// Workspace mutation and native window commands.
pub async fn app_workspace_mutation(
    app: AppHandle,
    operation: String,
    payload: serde_json::Value,
) -> Result<serde_json::Value, AppError> {
    let _guard = lock_library_after_transfer_hydration(&app).await?;
    match operation.as_str() {
        "create-profile" => {
            if let Some(input) = payload.get("input").cloned() {
                crate::services::profile_ops::create_profile(&app, input)?;
            }
        }
        "create-folder" => {
            let name = payload
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("新建分类");
            let parent_id = payload.get("parentId").and_then(|id| id.as_str());
            crate::services::profile_ops::create_folder(&app, name, parent_id)?;
        }
        "create-command-folder" => {
            let name = payload
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("新建命令分类");
            let parent_id = payload.get("parentId").and_then(|id| id.as_str());
            crate::services::profile_ops::create_command_folder(&app, name, parent_id)?;
        }
        "create-command" => {
            if let Some(input) = payload.get("input").cloned() {
                crate::services::profile_ops::create_command_template(&app, input)?;
            }
        }
        _ => {
            return Err(AppError::Command(format!(
                "Unsupported operation: {operation}"
            )))
        }
    }
    get_workspace_snapshot_and_emit(&app).await
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenWindowInput {
    pub kind: String,
    pub mode: Option<String>,
    pub profile_id: Option<String>,
    pub command_id: Option<String>,
    pub folder_id: Option<String>,
    pub command: Option<String>,
    pub append_carriage_return: Option<bool>,
    pub source: Option<String>,
    pub path: Option<String>,
    pub name: Option<String>,
    pub tab_id: Option<String>,
    pub encoding: Option<String>,
}

// ==========================================
// Phase 3 commands implementation
// ==========================================

pub(crate) async fn get_workspace_snapshot_unlocked(
    app: AppHandle,
) -> Result<serde_json::Value, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _snapshot_guard = state.workspace_snapshot_lock.lock().await;
    let workspace_revision = state
        .next_workspace_snapshot_revision
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .saturating_add(1);

    let tabs = state.tabs.read().await.clone();
    let active_tab_id = state.active_tab_id.read().await.clone();
    let mut sessions = state.sessions.read().await.clone();
    let ai_session_revisions = state.ai_session_revisions.read().await.clone();
    for (tab_id, session) in &mut sessions {
        session.ai_session_revision = ai_session_revisions
            .get(tab_id)
            .copied()
            .unwrap_or_default()
            .to_string();
    }
    let transfers: Vec<crate::services::transfers::TransferTask> = state
        .transfers
        .read()
        .await
        .iter()
        .map(crate::services::transfers::TransferTask::to_ui_task)
        .collect();
    let active_pane_tab_id_by_root = state.active_pane_tab_id_by_root.read().await.clone();

    // Read + heal profiles, then strip secrets before exposing in snapshot.
    let (profiles_with_secrets, folders) =
        crate::services::profile_ops::read_and_heal_profiles(&app)?;
    let profiles: Vec<serde_json::Value> = profiles_with_secrets
        .iter()
        .map(crate::services::profile_ops::strip_secret_fields_public)
        .collect();
    let (command_folders, commands) =
        crate::services::profile_ops::read_and_heal_command_library(&app)?;

    Ok(serde_json::json!({
        "workspaceRevision": workspace_revision,
        "profiles": profiles,
        "folders": folders,
        "commandFolders": command_folders,
        "commandTemplates": commands,
        "tabs": tabs,
        "activeTabId": active_tab_id,
        "transfers": transfers,
        "sessions": sessions,
        "activePaneTabIdByRoot": active_pane_tab_id_by_root,
    }))
}
