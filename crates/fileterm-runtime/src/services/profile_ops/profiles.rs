pub fn create_folder(
    app: &AppHandle,
    name: &str,
    parent_id: Option<&str>,
) -> Result<Value, AppError> {
    let _guard = lock_profile_pair(app)?;
    let mut folders = read_and_heal_connection_folders(app)?;
    let folder = serde_json::json!({
        "id": new_id("folder"),
        "type": "folder",
        "name": name,
        "parentId": parent_id,
        "order": chrono_now_ms(),
    });
    folders.insert(0, folder.clone());
    write_json_array(app, "folders.json", &folders)?;
    Ok(folder)
}

pub fn create_command_folder(
    app: &AppHandle,
    name: &str,
    parent_id: Option<&str>,
) -> Result<Value, AppError> {
    let (mut folders, _) = read_and_heal_command_library(app)?;
    let folder = serde_json::json!({
        "id": new_id("cmd-folder"),
        "type": "command-folder",
        "name": name,
        "parentId": parent_id,
        "order": chrono_now_ms(),
    });
    folders.insert(0, folder.clone());
    write_json_array(app, "command-folders.json", &folders)?;
    Ok(folder)
}

pub fn create_command_template(app: &AppHandle, input: Value) -> Result<Value, AppError> {
    let (_, mut commands) = read_and_heal_command_library(app)?;
    let mut command = ensure_object(&input);
    command.insert("id".to_string(), Value::String(new_id("cmd")));
    command.insert(
        "type".to_string(),
        Value::String("command-template".to_string()),
    );
    if command.get("order").and_then(Value::as_f64).is_none() {
        command.insert("order".to_string(), Value::Number(chrono_now_ms().into()));
    }
    if command.get("command").and_then(Value::as_str).is_none() {
        command.insert("command".to_string(), Value::String(String::new()));
    }
    if command
        .get("appendCarriageReturn")
        .and_then(Value::as_bool)
        .is_none()
    {
        command.insert("appendCarriageReturn".to_string(), Value::Bool(true));
    }
    let command = Value::Object(command);
    commands.insert(0, command.clone());
    write_json_array(app, "commands.json", &commands)?;
    Ok(command)
}

fn validate_changed_route_references(
    app: &AppHandle,
    profile: &Value,
    previous: Option<&Value>,
) -> Result<(), AppError> {
    let path = workspace_file(app, "profiles.json")?;
    let root = profile_secret_storage_root(&path)?;
    for (field, is_tunnel) in [("proxyProfileId", false), ("tunnelProfileId", true)] {
        let id = profile[field].as_str().filter(|id| !id.trim().is_empty());
        if id
            == previous
                .and_then(|value| value[field].as_str())
                .filter(|id| !id.trim().is_empty())
        {
            continue;
        }
        let Some(id) = id else { continue };
        if is_tunnel {
            let tunnel = crate::services::tunnels::get_internal(root, id)?
                .ok_or_else(|| AppError::Command("找不到所选的隧道配置，请刷新后重试".into()))?;
            if profile["type"] == "ssh" && tunnel.tunnel_type != "ssh" {
                return Err(AppError::Command("所选隧道不支持 SSH 连接".into()));
            }
        } else if crate::services::proxies::get_internal(root, id)?.is_none() {
            return Err(AppError::Command(
                "找不到所选的代理配置，请刷新后重试".into(),
            ));
        }
    }
    Ok(())
}

/// Create a new profile. `input` is the raw profile payload from the renderer.
pub fn create_profile(app: &AppHandle, input: Value) -> Result<Value, AppError> {
    create_profile_inner(app, input, false)
}

pub(crate) fn create_profile_from_form(app: &AppHandle, input: Value) -> Result<Value, AppError> {
    create_profile_inner(app, input, true)
}

fn create_profile_inner(
    app: &AppHandle,
    input: Value,
    allow_password_copy: bool,
) -> Result<Value, AppError> {
    let (guard, mut profiles, folders) = read_profiles_for_update(app)?;
    let group = input
        .get("group")
        .and_then(|v| v.as_str())
        .unwrap_or(DEFAULT_GROUP)
        .to_string();
    let parent_id = folders
        .iter()
        .find(|f| f.get("name").and_then(|v| v.as_str()) == Some(group.as_str()))
        .and_then(|f| f.get("id").and_then(|v| v.as_str()))
        .map(|s| Value::String(s.to_string()))
        .unwrap_or(Value::Null);

    let id = new_id("profile");
    let mut profile = ensure_object(&input);
    normalize_svn_profile(&mut profile).map_err(AppError::Command)?;
    profile.remove(BACKUP_IDENTITY_FIELD);
    let ssh_route_draft = profile.remove("sshRouteRule");
    if profile.get("sshNetworkInterface") == Some(&Value::Null) {
        profile.remove("sshNetworkInterface");
    }
    if allow_password_copy {
        inherit_copied_login_password(&mut profile, &profiles)?;
    } else {
        profile.remove(COPY_LOGIN_PASSWORD_FIELD);
    }
    crate::services::totp::validate_profile(&profile)?;
    normalize_profile_secret_input(&mut profile, None);
    normalize_profile_device_role(&mut profile);
    normalize_profile_tags(&mut profile);
    profile.insert("id".to_string(), Value::String(id.clone()));
    profile.insert("group".to_string(), Value::String(group));
    profile.insert("parentId".to_string(), parent_id);
    if !profile.contains_key("order") {
        let now = chrono_now_ms();
        profile.insert("order".to_string(), Value::Number(now.into()));
    }
    let profile_value = Value::Object(profile);
    validate_changed_route_references(app, &profile_value, None)?;
    crate::services::ssh_network_interface::validate_save(&profile_value, &profiles)
        .map_err(AppError::Command)?;
    profiles.insert(0, profile_value.clone());

    crate::sessions::ssh::persist_new_profile_with_ssh_route(
        app,
        &profile_value,
        ssh_route_draft,
        || persist_profiles_locked(app, &profiles, guard),
    )?;
    Ok(profile_value)
}

#[cfg(test)]
pub fn replace_profiles(
    app: &AppHandle,
    expected: &[Value],
    inputs: Vec<Value>,
) -> Result<(), AppError> {
    replace_library(app, expected, inputs, &[], &[])
}

pub(crate) fn replace_library(
    app: &AppHandle,
    expected: &[Value],
    inputs: Vec<Value>,
    expected_folders: &[Value],
    folders: &[Value],
) -> Result<(), AppError> {
    let (guard, current, current_folders) = read_profiles_for_update(app)?;
    if current != expected || current_folders != expected_folders {
        return Err(AppError::Storage(
            "合并期间连接、文件夹或凭据已更改，请重新导入".into(),
        ));
    }
    let mut profiles = Vec::with_capacity(inputs.len());
    let now = chrono_now_ms();

    for (index, input) in inputs.into_iter().enumerate() {
        let mut profile = ensure_object(&input);
        normalize_svn_profile(&mut profile).map_err(AppError::Command)?;
        profile.remove(COPY_LOGIN_PASSWORD_FIELD);
        crate::services::totp::validate_profile(&profile)?;
        normalize_profile_secret_input(&mut profile, None);
        normalize_profile_tags(&mut profile);
        let profile_id = profile
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| new_id("profile"));
        profile.insert("id".to_string(), Value::String(profile_id));
        if profile.get("order").and_then(Value::as_f64).is_none() {
            profile.insert(
                "order".to_string(),
                Value::Number(now.saturating_add(index as i64).into()),
            );
        }
        profiles.push(Value::Object(profile));
    }

    let changes = (current_folders != folders).then_some((current_folders.as_slice(), folders));
    persist_library_locked(app, &profiles, guard, changes)
}

/// Update an existing profile.
pub fn update_profile(app: &AppHandle, profile_id: &str, input: Value) -> Result<Value, AppError> {
    let (guard, mut profiles, folders) = read_profiles_for_update(app)?;
    let previous_idx = profiles
        .iter()
        .position(|p| p.get("id").and_then(|v| v.as_str()) == Some(profile_id))
        .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
    let previous = profiles[previous_idx].clone();

    let group = input
        .get("group")
        .and_then(|v| v.as_str())
        .unwrap_or(DEFAULT_GROUP)
        .to_string();
    let parent_id = folders
        .iter()
        .find(|f| f.get("name").and_then(|v| v.as_str()) == Some(group.as_str()))
        .and_then(|f| f.get("id").and_then(|v| v.as_str()))
        .map(|s| Value::String(s.to_string()))
        .unwrap_or(Value::Null);

    let mut profile = ensure_object(&input);
    normalize_svn_profile(&mut profile).map_err(AppError::Command)?;
    profile.remove(BACKUP_IDENTITY_FIELD);
    profile.remove(COPY_LOGIN_PASSWORD_FIELD);
    if profile.get("sshNetworkInterface") == Some(&Value::Null) {
        profile.remove("sshNetworkInterface");
    }
    let changes_desktop_protocol = profile.get("type") != previous.get("type")
        && (matches!(
            profile.get("type").and_then(Value::as_str),
            Some("rdp" | "vnc")
        ) || matches!(previous["type"].as_str(), Some("rdp" | "vnc")));
    let previous_credentials = (!changes_desktop_protocol
        && svn_credentials_match(&profile, &previous))
    .then_some(&previous);
    for key in [
        "desktopViewMode",
        "desktopResolution",
        "rdpDesktopScale",
        "desktopFrameRate",
        "desktopRetinaScale",
        "desktopMapCmdToCtrl",
        "rdpMonitorLayout",
    ] {
        profile.remove(key);
        if !changes_desktop_protocol {
            if let Some(value) = previous.get(key) {
                profile.insert(key.to_string(), value.clone());
            }
        }
    }
    preserve_trusted_host_fingerprint(&mut profile, previous_credentials);
    profile.remove("sshRouteRule");
    crate::services::totp::validate_profile(&profile)?;
    normalize_profile_secret_input(&mut profile, previous_credentials);
    normalize_profile_device_role(&mut profile);
    normalize_profile_tags(&mut profile);
    profile.insert("id".to_string(), Value::String(profile_id.to_string()));
    profile.insert("group".to_string(), Value::String(group));
    profile.insert("parentId".to_string(), parent_id);

    // Preserve local ordering and private restore identity across renderer edits.
    for key in ["order", "lastUsedAt", BACKUP_IDENTITY_FIELD] {
        if let Some(v) = previous.get(key) {
            profile.insert(key.to_string(), v.clone());
        }
    }

    let profile_value = Value::Object(profile);
    validate_changed_route_references(app, &profile_value, Some(&previous))?;
    crate::services::ssh_network_interface::validate_save(&profile_value, &profiles)
        .map_err(AppError::Command)?;
    if [
        "tags",
        "type",
        "authType",
        "proxy",
        "proxyProfileId",
        "sshNetworkInterface",
        "jumpProfileIds",
        "jumpProfileId",
    ]
    .iter()
    .any(|field| profile_value[*field] != previous[*field])
    {
        crate::sessions::ssh::validate_ssh_route_profile(app, &profile_value)?;
    }
    profiles[previous_idx] = profile_value.clone();

    persist_profiles_locked(app, &profiles, guard)?;
    Ok(profile_value)
}

pub fn set_file_pane_mode(app: &AppHandle, profile_id: &str, mode: &str) -> Result<(), AppError> {
    let (guard, mut profiles, _) = read_profiles_for_update(app)?;
    set_file_pane_mode_in_profiles(&mut profiles, profile_id, mode)?;
    persist_profiles_locked(app, &profiles, guard)
}

#[cfg(feature = "remote-desktop")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn set_desktop_display(
    app: &AppHandle,
    profile_id: &str,
    view_mode: Option<String>,
    resolution: Option<String>,
    rdp_scale: Option<u32>,
    frame_rate: Option<u32>,
    retina_scale: Option<bool>,
    map_cmd_to_ctrl: Option<bool>,
    monitor_layout: Option<String>,
    graphics_mode: Option<String>,
) -> Result<(), AppError> {
    if view_mode
        .as_deref()
        .is_some_and(|mode| !matches!(mode, "fit" | "actual" | "stretch"))
        || resolution.as_deref().is_some_and(|mode| {
            !matches!(mode, "keep" | "follow")
                && crate::sessions::desktop_settings::parse_resolution(mode).is_none()
        })
        || rdp_scale.is_some_and(|scale| !crate::sessions::desktop_settings::valid_rdp_scale(scale))
        || frame_rate.is_some_and(|rate| !matches!(rate, 10 | 15 | 25 | 30 | 60))
        || monitor_layout
            .as_deref()
            .is_some_and(|layout| !matches!(layout, "single" | "dual" | "match-local"))
        || graphics_mode
            .as_deref()
            .is_some_and(|mode| !matches!(mode, "quality" | "smooth"))
    {
        return Err(AppError::Command(
            "Invalid remote desktop display setting".into(),
        ));
    }
    let (guard, mut profiles, _) = read_profiles_for_update(app)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| {
            profile["id"].as_str() == Some(profile_id)
                && matches!(profile["type"].as_str(), Some("rdp" | "vnc"))
        })
        .ok_or_else(|| AppError::Storage("Desktop connection not found".into()))?;
    if (rdp_scale.is_some() || monitor_layout.is_some() || graphics_mode.is_some())
        && profile["type"] != "rdp"
    {
        return Err(AppError::Command(
            "Windows display scaling, graphics mode, and multi-monitor layout require RDP".into(),
        ));
    }
    if let Some(mode) = view_mode {
        profile["desktopViewMode"] = Value::String(mode);
    }
    if let Some(resolution) = resolution {
        profile["desktopResolution"] = Value::String(resolution);
    }
    if let Some(scale) = rdp_scale {
        profile["rdpDesktopScale"] = Value::from(scale);
    }
    if let Some(rate) = frame_rate {
        profile["desktopFrameRate"] = Value::from(rate);
    }
    if let Some(retina) = retina_scale {
        profile["desktopRetinaScale"] = Value::Bool(retina);
    }
    if let Some(map_cmd) = map_cmd_to_ctrl {
        profile["desktopMapCmdToCtrl"] = Value::Bool(map_cmd);
    }
    if let Some(layout) = monitor_layout {
        profile["rdpMonitorLayout"] = Value::String(layout);
    }
    if let Some(mode) = graphics_mode {
        profile["rdpGraphicsMode"] = Value::String(mode);
    }
    persist_profiles_locked(app, &profiles, guard)
}

pub fn set_default_directory(
    app: &AppHandle,
    profile_id: &str,
    pane: &str,
    path: &str,
) -> Result<(), AppError> {
    let (guard, mut profiles, _) = read_profiles_for_update(app)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.get("id").and_then(Value::as_str) == Some(profile_id))
        .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
    set_default_directory_in_profile(profile, pane, path)?;
    persist_profiles_locked(app, &profiles, guard)
}

fn set_default_directory_in_profile(
    profile: &mut Value,
    pane: &str,
    path: &str,
) -> Result<(), AppError> {
    if path.trim().is_empty() || path.contains('\0') || path.len() > 32768 {
        return Err(AppError::Command(
            "Invalid default directory path".to_string(),
        ));
    }
    let field = match pane {
        "local" => "localPath",
        "remote" if profile["type"] == "svn" => {
            return Err(AppError::Command(
                "Edit the SVN connection to change its repository URL".into(),
            ));
        }
        "remote" => "remotePath",
        _ => return Err(AppError::Command("Invalid file pane".to_string())),
    };
    let is_ssh = profile.get("type").and_then(Value::as_str) == Some("ssh");
    let profile = profile
        .as_object_mut()
        .ok_or_else(|| AppError::Storage("Invalid profile".to_string()))?;
    profile.insert(field.to_string(), Value::String(path.to_string()));
    if pane == "remote" && is_ssh {
        profile.insert("followShellCwd".to_string(), Value::Bool(false));
    }
    Ok(())
}

fn set_file_pane_mode_in_profiles(
    profiles: &mut [Value],
    profile_id: &str,
    mode: &str,
) -> Result<(), AppError> {
    if !matches!(mode, "local" | "remote-tree") {
        return Err(AppError::Command("Invalid file pane mode".to_string()));
    }
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.get("id").and_then(Value::as_str) == Some(profile_id))
        .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
    let profile = profile
        .as_object_mut()
        .ok_or_else(|| AppError::Storage("Invalid profile".to_string()))?;
    profile.insert("filePaneMode".to_string(), Value::String(mode.to_string()));
    Ok(())
}
