// Remote path and permission commands.

fn validate_remote_name(name: &str) -> Result<(), AppError> {
    if name.is_empty()
        || matches!(name, "." | "..")
        || name.contains('/')
        || name.chars().any(|character| character.is_control())
    {
        return Err(AppError::Command(
            "名称必须是远端目录中的单个有效文件名".to_string(),
        ));
    }
    Ok(())
}

// Remote paths always use POSIX separators, including when FileTerm runs on
// Windows. Do not use the host's Path parser for refresh paths: a backslash is
// a valid remote filename character.
fn remote_parent_path(path: &str) -> String {
    let normalized = path.trim_end_matches('/');
    match normalized.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => normalized[..index].to_string(),
    }
}

fn validate_remote_directory_path(path: &str) -> Result<(), AppError> {
    if path.is_empty() || path.len() > 4096 || path.contains('\0') {
        return Err(AppError::Command(
            "Invalid remote directory path".to_string(),
        ));
    }
    Ok(())
}

async fn refresh_mutated_remote_directory(
    app: &AppHandle,
    tab_id: &str,
    directory: &str,
) -> Result<(), AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let visible = state
        .sessions
        .read()
        .await
        .get(tab_id)
        .map(|session| session.remote_path.clone());
    // Independent transfer/tree panes must not replace the terminal pane's listing with a different directory.
    if !visible
        .as_deref()
        .is_some_and(|visible| visible.trim_end_matches('/') == directory.trim_end_matches('/'))
    {
        return Ok(());
    }
    let files = send_worker_file_cmd(app, tab_id, |respond_to, cancellation| {
        WorkerCmd::ListRemoteFiles {
            path: directory.to_string(),
            cancellation,
            respond_to,
        }
    })
    .await?;
    if let Some(session) = state.sessions.write().await.get_mut(tab_id) {
        if session.connected {
            apply_remote_mutation_listing(
                &session.remote_path,
                directory,
                &mut session.remote_files,
                files,
            );
        }
    }
    Ok(())
}

fn apply_remote_mutation_listing(
    visible: &str,
    requested: &str,
    current: &mut Vec<serde_json::Value>,
    incoming: Vec<serde_json::Value>,
) {
    if visible.trim_end_matches('/') == requested.trim_end_matches('/') {
        *current = incoming;
    }
}

pub async fn app_list_remote_directory(
    app: AppHandle,
    tab_id: String,
    target_path: String,
) -> Result<Vec<serde_json::Value>, AppError> {
    validate_remote_directory_path(&target_path)?;
    {
        let state = app.state::<crate::services::workspace::WorkspaceState>();
        let sessions = state.sessions.read().await;
        let session = sessions
            .get(&tab_id)
            .ok_or_else(|| AppError::Command("Session not found".to_string()))?;
        if !session.connected || !session.capabilities.files {
            return Err(AppError::Command(
                "Remote file access is unavailable".to_string(),
            ));
        }
    }
    // Tree expansion must not replace the workspace's current directory or files.
    send_worker_file_cmd(&app, &tab_id, |respond_to, cancellation| {
        WorkerCmd::ListRemoteFiles {
            path: target_path,
            cancellation,
            respond_to,
        }
    })
    .await
}

pub async fn app_open_remote_path(
    app: AppHandle,
    tab_id: String,
    target_path: String,
) -> Result<serde_json::Value, AppError> {
    refresh_remote_files(&app, &tab_id, &target_path).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let target_changed = {
        let sessions = state.sessions.read().await;
        sessions
            .get(&tab_id)
            .map(|session| session.shell_cwd.is_none() && session.remote_path != target_path)
            .unwrap_or(false)
    };
    {
        let mut sessions = state.sessions.write().await;
        if let Some(session) = sessions.get_mut(&tab_id) {
            session.remote_path = target_path;
        }
    }
    if target_changed {
        state.touch_ai_session_revision(&tab_id).await;
    }
    get_workspace_snapshot(app).await
}

pub async fn app_set_follow_shell_cwd(
    app: AppHandle,
    tab_id: String,
    enabled: bool,
) -> Result<serde_json::Value, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let is_local_terminal = state
        .tabs
        .read()
        .await
        .iter()
        .any(|tab| tab.id == tab_id && tab.session_type == "local");
    if is_local_terminal {
        {
            let mut sessions = state.sessions.write().await;
            if let Some(session) = sessions.get_mut(&tab_id) {
                session.follow_shell_cwd = enabled;
                if enabled {
                    if let Some(cwd) = session.shell_cwd.clone() {
                        session.remote_path = cwd;
                    }
                }
            }
        }
        return get_workspace_snapshot(app).await;
    }

    let cwd_to_follow = {
        let mut sessions = state.sessions.write().await;
        if let Some(session) = sessions.get_mut(&tab_id) {
            // Network-device and exec-disabled SSH sessions deliberately do
            // not expose shell integration. Keep this command-side gate in
            // addition to the renderer capability checks so a stale/legacy
            // FileManager request cannot re-enable CWD tracking after the
            // worker has classified the session.
            let effective_enabled = enabled && session.capabilities.shell_integration;
            session.follow_shell_cwd = effective_enabled;
            if effective_enabled
                && session.shell_cwd.as_deref() != Some(session.remote_path.as_str())
            {
                session
                    .shell_cwd
                    .clone()
                    .map(|cwd| (cwd, session.file_access_mode != "root"))
            } else {
                None
            }
        } else {
            None
        }
    };

    // Match Electron's recovery behaviour: enabling follow must immediately
    // catch the file pane up to the most recently reported shell directory.
    // Waiting for another `cd` leaves the toggle active while the pane remains
    // stale forever when the initial listing happened to fail.
    if let Some((cwd, use_sftp_namespace)) = cwd_to_follow {
        match refresh_remote_files_for_shell_cwd(&app, &tab_id, &cwd, use_sftp_namespace).await {
            Ok(resolved_path) => {
                let mut sessions = state.sessions.write().await;
                if let Some(session) = sessions.get_mut(&tab_id) {
                    if session.follow_shell_cwd
                        && session.shell_cwd.as_deref() == Some(cwd.as_str())
                    {
                        session.remote_path = resolved_path;
                    }
                }
            }
            Err(error) => {
                // CWD reporting is best-effort in Electron too. A directory
                // the SFTP user cannot read must not make the toggle itself
                // fail or interfere with the interactive terminal.
                crate::services::logging::ssh_debug(
                    &app,
                    &tab_id,
                    format!("CWD follow recovery failed for {cwd}: {error}"),
                );
            }
        }
    }
    get_workspace_snapshot(app).await
}

pub async fn app_read_remote_file(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    encoding: Option<String>,
) -> Result<String, AppError> {
    read_remote_file_bounded(
        &app,
        &tab_id,
        target_path,
        encoding,
        crate::sessions::file_read::TEXT_EDITOR_MAX_BYTES,
    )
    .await
}

pub(crate) async fn read_remote_file_bounded(
    app: &AppHandle,
    tab_id: &str,
    target_path: String,
    encoding: Option<String>,
    max_bytes: usize,
) -> Result<String, AppError> {
    let enc = encoding.unwrap_or_else(|| "utf-8".to_string());
    send_worker_file_cmd(app, tab_id, |tx, cancellation| WorkerCmd::ReadRemoteFile {
        path: target_path,
        encoding: enc,
        max_bytes,
        cancellation,
        respond_to: tx,
    })
    .await
}

pub async fn app_write_remote_file(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    content: String,
    encoding: Option<String>,
) -> Result<serde_json::Value, AppError> {
    let enc = encoding.unwrap_or_else(|| "utf-8".to_string());
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::WriteRemoteFile {
            path: target_path.clone(),
            content,
            encoding: enc,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent = remote_parent_path(&target_path);
    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent).await;
    get_workspace_snapshot(app).await
}

pub async fn app_create_remote_directory(
    app: AppHandle,
    tab_id: String,
    parent_path: String,
    name: String,
) -> Result<serde_json::Value, AppError> {
    validate_remote_name(&name)?;
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::CreateRemoteDirectory {
            parent_path: parent_path.clone(),
            name,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent_path).await;
    get_workspace_snapshot(app).await
}

pub async fn app_create_remote_file(
    app: AppHandle,
    tab_id: String,
    parent_path: String,
    name: String,
) -> Result<serde_json::Value, AppError> {
    validate_remote_name(&name)?;
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::CreateRemoteFile {
            parent_path: parent_path.clone(),
            name,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent_path).await;
    get_workspace_snapshot(app).await
}

pub async fn app_copy_remote_path(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    destination_path: String,
    target_type: String,
) -> Result<serde_json::Value, AppError> {
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::CopyRemotePath {
            target_path,
            destination_path: destination_path.clone(),
            target_type,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent = remote_parent_path(&destination_path);
    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent).await;
    get_workspace_snapshot(app).await
}

pub async fn app_move_remote_path(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    destination_path: String,
) -> Result<serde_json::Value, AppError> {
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::MoveRemotePath {
            target_path: target_path.clone(),
            destination_path: destination_path.clone(),
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent_src = remote_parent_path(&target_path);
    let parent_dest = remote_parent_path(&destination_path);

    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent_src).await;
    if parent_src != parent_dest {
        let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent_dest).await;
    }
    get_workspace_snapshot(app).await
}

pub async fn app_rename_remote_path(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    new_name: String,
) -> Result<serde_json::Value, AppError> {
    validate_remote_name(&new_name)?;
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::RenameRemotePath {
            target_path: target_path.clone(),
            new_name,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent = remote_parent_path(&target_path);
    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent).await;
    get_workspace_snapshot(app).await
}

pub(crate) fn validate_remote_delete_path(path: &str) -> Result<(), AppError> {
    if !path.split('/').any(|part| !part.is_empty() && part != ".")
        || path.split('/').any(|part| part == "..")
        || path.trim_end_matches('/').ends_with("/.")
        || path.contains('\0')
    {
        return Err(AppError::Command("拒绝删除根目录或不明确的远端路径".into()));
    }
    Ok(())
}

pub(crate) fn verify_delete_entry(
    files: &[serde_json::Value],
    path: &str,
    kind: &str,
    link: bool,
) -> Result<(), AppError> {
    let mut matches = files
        .iter()
        .filter(|entry| entry["path"].as_str() == Some(path));
    if matches.next().is_some_and(|entry| {
        entry["isSymlink"].as_bool() == Some(link) && (link || entry["type"].as_str() == Some(kind))
    }) && matches.next().is_none()
    {
        return Ok(());
    }
    Err(AppError::Command(
        "无法确认删除目标或类型已改变，请刷新后重试".into(),
    ))
}

pub(crate) async fn verify_delete_request(
    app: &AppHandle,
    tab: &str,
    path: &str,
    kind: &str,
    link: bool,
) -> Result<(), AppError> {
    validate_remote_delete_path(path)?;
    if path.contains(['\r', '\n']) || path.ends_with('/') {
        return Err(AppError::Command("无法确认删除路径".into()));
    }
    let files = send_worker_file_cmd(app, tab, |respond_to, cancellation| {
        WorkerCmd::ListRemoteFiles {
            path: remote_parent_path(path),
            cancellation,
            respond_to,
        }
    })
    .await?;
    verify_delete_entry(&files, path, kind, link)
}

#[test]
fn deletion_requires_verified_link_identity() {
    let files = [serde_json::json!({"path":"/a","type":"file","isSymlink":false})];
    assert!(verify_delete_entry(&files, "/a", "file", false).is_ok());
    assert!(verify_delete_entry(&files, "/a", "file", true).is_err());
    assert!(verify_delete_entry(&files, "/a", "folder", false).is_err());
    assert!(verify_delete_entry(&files, "/b", "file", false).is_err());
}

pub async fn app_delete_remote_path(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    target_type: String,
    target_is_symlink: bool,
) -> Result<serde_json::Value, AppError> {
    validate_remote_delete_path(&target_path)?;
    if target_path.ends_with('/') {
        return Err(AppError::Command("请使用不带尾部分隔符的删除路径".into()));
    }
    // A request to remove a link must remain non-recursive if the target changed.
    let target_type = if target_is_symlink {
        "file".into()
    } else {
        target_type
    };
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::DeleteRemotePath {
            target_path: target_path.clone(),
            target_type,
            target_is_symlink,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent = remote_parent_path(&target_path);
    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent).await;
    get_workspace_snapshot(app).await
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PermissionApplyTarget {
    All,
    Files,
    Directories,
}

impl PermissionApplyTarget {
    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Files => "files",
            Self::Directories => "directories",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemotePermissionChangeOptions {
    mode: String,
    #[serde(default)]
    recursive: bool,
    #[serde(default)]
    apply_to: Option<PermissionApplyTarget>,
}

fn parse_remote_permission_mode(mode: &str) -> Result<u32, AppError> {
    let trimmed = mode.trim();
    if !(3..=4).contains(&trimmed.len())
        || !trimmed
            .chars()
            .all(|character| matches!(character, '0'..='7'))
    {
        return Err(AppError::Command(
            "权限值必须是 3 到 4 位八进制数字，例如 755".to_string(),
        ));
    }
    u32::from_str_radix(trimmed, 8).map_err(|error| AppError::Command(error.to_string()))
}

pub async fn app_change_remote_permissions(
    app: AppHandle,
    tab_id: String,
    target_path: String,
    options: RemotePermissionChangeOptions,
) -> Result<serde_json::Value, AppError> {
    let permissions = parse_remote_permission_mode(&options.mode)?;
    let recursive = options.recursive;
    let apply_to = options
        .apply_to
        .unwrap_or(PermissionApplyTarget::All)
        .as_str()
        .to_string();
    send_worker_file_cmd(&app, &tab_id, |tx, cancellation| {
        WorkerCmd::ChangeRemotePermissions {
            target_path: target_path.clone(),
            permissions,
            recursive,
            apply_to,
            cancellation,
            respond_to: tx,
        }
    })
    .await?;

    let parent = remote_parent_path(&target_path);
    let _ = refresh_mutated_remote_directory(&app, &tab_id, &parent).await;
    get_workspace_snapshot(app).await
}

pub async fn app_set_remote_file_access_mode(
    app: AppHandle,
    tab_id: String,
    mode: String,
    options: Option<serde_json::Value>,
) -> Result<serde_json::Value, AppError> {
    let sudo_user = options
        .as_ref()
        .and_then(|o| o.get("sudoUser"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let sudo_password = options
        .as_ref()
        .and_then(|o| o.get("sudoPassword"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let root_access_method = options
        .as_ref()
        .and_then(|o| o.get("rootAccessMethod"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let use_saved_password = options
        .as_ref()
        .and_then(|o| o.get("useSavedPassword"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    send_worker_cmd(&app, &tab_id, |tx| WorkerCmd::SetRemoteFileAccessMode {
        mode: mode.clone(),
        root_access_method,
        sudo_user,
        sudo_password,
        use_saved_password,
        respond_to: tx,
    })
    .await?;

    // The worker resolves root paths in the shell namespace. On return to
    // user mode map that physical path back through the SFTP service. Refresh
    // here so a renderer closure cannot reopen its pre-switch SFTP alias.
    let path = {
        let state = app.state::<crate::services::workspace::WorkspaceState>();
        let sessions = state.sessions.read().await;
        sessions
            .get(&tab_id)
            .map(|session| session.remote_path.clone())
    };
    if let Some(path) = path {
        let resolved =
            match refresh_remote_files_for_shell_cwd(&app, &tab_id, &path, mode == "user").await {
                Ok(path) => path,
                Err(error)
                    if mode == "user"
                        && crate::sessions::ssh::is_sftp_path_not_found_message(
                            &error.to_string(),
                        ) =>
                {
                    // Privileged CWDs such as /root need not be exported by SFTP.
                    refresh_remote_files(&app, &tab_id, "/").await?;
                    "/".to_string()
                }
                Err(error) => return Err(error),
            };
        let state = app.state::<crate::services::workspace::WorkspaceState>();
        if let Some(session) = state.sessions.write().await.get_mut(&tab_id) {
            session.remote_path = resolved;
        };
    }

    get_workspace_snapshot(app).await
}

#[cfg(test)]
#[path = "tests/independent_mutation_listing_tests.rs"]
mod independent_mutation_listing_tests;
#[cfg(test)]
#[path = "tests/remote_name_tests.rs"]
mod remote_name_tests;

#[cfg(test)]
#[test]
fn rejects_remote_delete_roots_before_dispatch() {
    for path in ["", "/", ".", "//./", "/root/..", "/root/.", "../file"] {
        assert!(validate_remote_delete_path(path).is_err(), "{path:?}");
    }
    assert!(validate_remote_delete_path("/root/report.txt").is_ok());
}
