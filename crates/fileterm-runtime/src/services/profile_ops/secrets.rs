fn hydrate_profile_secrets(
    path: &std::path::Path,
    profiles: &mut [Value],
) -> Result<bool, AppError> {
    let mut legacy = false;
    let store = read_profile_secret_store(path)?;
    let storage_root = profile_secret_storage_root(path)?;
    for profile in profiles {
        let Some(profile_id) = profile.get("id").and_then(Value::as_str).map(str::to_owned) else {
            continue;
        };
        let Some(profile_object) = profile.as_object_mut() else {
            continue;
        };
        for field in [
            "password",
            "passphrase",
            "privateKeyPath",
            "sudoPassword",
            "suPassword",
            "otpSecret",
        ] {
            let Some(stored_value) =
                current_profile_secret(store.as_ref(), &profile_id, field).and_then(Value::as_str)
            else {
                continue;
            };
            let scope = format!("profile/{profile_id}/{field}");
            let (value, migrate) = crate::services::secret_crypto::decrypt_or_migrate(
                storage_root,
                &scope,
                stored_value,
            )?;
            legacy |= migrate;
            profile_object.insert(field.to_string(), Value::String(value));
        }
        if let Some(stored_value) =
            current_profile_secret(store.as_ref(), &profile_id, "proxyPassword")
                .and_then(Value::as_str)
        {
            let scope = format!("profile/{profile_id}/proxyPassword");
            let (value, migrate) = crate::services::secret_crypto::decrypt_or_migrate(
                storage_root,
                &scope,
                stored_value,
            )?;
            legacy |= migrate;
            if let Some(proxy) = profile_object
                .entry("proxy")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
            {
                proxy.insert("password".to_string(), Value::String(value));
            }
        }
        if let Some(proxy_profile_id) = profile_object
            .get("proxyProfileId")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
        {
            if let Ok(Some(stored_proxy)) =
                crate::services::proxies::get_internal(storage_root, proxy_profile_id)
            {
                let mut proxy_obj = Map::new();
                proxy_obj.insert("type".to_string(), Value::String(stored_proxy.proxy_type));
                proxy_obj.insert("host".to_string(), Value::String(stored_proxy.host));
                proxy_obj.insert("port".to_string(), Value::Number(stored_proxy.port.into()));
                if let Some(username) = stored_proxy.username {
                    proxy_obj.insert("username".to_string(), Value::String(username));
                }
                if let Ok(Some(pwd)) =
                    crate::services::proxies::get_secret_internal(storage_root, proxy_profile_id)
                {
                    proxy_obj.insert("password".to_string(), Value::String(pwd));
                }
                profile_object.insert("proxy".to_string(), Value::Object(proxy_obj));
            }
        }
    }
    Ok(legacy)
}

// Bind delayed saves to the original account and encrypted field, never a password hash.
fn credential_revision(app: &AppHandle, profile: &Value, field: &str) -> Result<String, AppError> {
    let store = read_profile_secret_store(&workspace_file(app, "profile-secrets.json")?)?;
    let id = profile["id"]
        .as_str()
        .ok_or_else(|| AppError::Storage("Profile not found".into()))?;
    let ciphertext = current_profile_secret(store.as_ref(), id, field);
    let identity = serde_json::json!([
        id,
        field,
        profile["type"],
        profile["host"],
        profile["port"],
        profile["username"],
        ciphertext
    ]);
    Ok(profile_digest(identity.to_string().as_bytes()))
}

pub(crate) fn read_privileged_credential(
    app: &AppHandle,
    profile_id: &str,
    field: &str,
) -> Result<(Option<String>, String), AppError> {
    if !matches!(field, "sudoPassword" | "suPassword") {
        return Err(AppError::Command(
            "Unsupported privileged profile secret".into(),
        ));
    }
    let (_guard, profiles, _) = read_profiles_for_update(app)?;
    let profile = profiles
        .iter()
        .find(|p| p["id"].as_str() == Some(profile_id))
        .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
    let password = profile[field]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Ok((password, credential_revision(app, profile, field)?))
}

pub fn read_sudo_password(app: &AppHandle, profile_id: &str) -> Result<Option<String>, AppError> {
    Ok(read_privileged_credential(app, profile_id, "sudoPassword")?.0)
}

// Detached commands may run for hours. Keep only the encrypted candidate until exit.
pub(crate) struct PendingPrivilegedCredential {
    profile_id: String,
    field: &'static str,
    encrypted: Value,
}

impl PendingPrivilegedCredential {
    pub(crate) fn new(
        app: &AppHandle,
        profile_id: &str,
        field: &'static str,
        value: &str,
    ) -> Result<Self, AppError> {
        if !matches!(field, "sudoPassword" | "suPassword") || value.is_empty() {
            return Err(AppError::Command(
                "Invalid privileged profile secret".into(),
            ));
        }
        let root = crate::storage::storage_root(app)?;
        let encrypted = encrypted_profile_secret(&root, None, profile_id, field, value)?;
        Ok(Self {
            profile_id: profile_id.to_owned(),
            field,
            encrypted,
        })
    }

    pub(crate) fn save(self, app: &AppHandle, revision: &str) -> Result<(), AppError> {
        let (_guard, profiles, _) = read_profiles_for_update(app)?;
        let profile = profiles
            .iter()
            .find(|p| p["id"].as_str() == Some(&self.profile_id))
            .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
        if credential_revision(app, profile, self.field)? != revision {
            return Err(AppError::Storage(
                "连接或提权密码已更改，已保留最新配置".into(),
            ));
        }
        let path = workspace_file(app, "profile-secrets.json")?;
        let mut store = read_profile_secret_store(&path)?
            .unwrap_or_else(|| serde_json::json!({"version":1,"profiles":{}}));
        // An installation key can disappear or change while a detached job is running.
        let scope = format!("profile/{}/{}", self.profile_id, self.field);
        let ciphertext = self.encrypted["value"]
            .as_str()
            .ok_or_else(|| AppError::Storage("提权凭据格式无效".into()))?;
        let _verified = zeroize::Zeroizing::new(crate::services::secret_crypto::decrypt(
            profile_secret_storage_root(&path)?,
            &scope,
            ciphertext,
        )?);
        store["profiles"][&self.profile_id][self.field] = self.encrypted;
        let content = serde_json::to_vec_pretty(&store)
            .map_err(|e| AppError::Serialization(e.to_string()))?;
        write_secure_secret_file(&path, &content)
    }
}

/// Delete a profile by id.
pub fn delete_profile(app: &AppHandle, profile_id: &str) -> Result<(), AppError> {
    let (guard, mut profiles, _) = read_profiles_for_update(app)?;
    profiles.retain(|p| p.get("id").and_then(|v| v.as_str()) != Some(profile_id));
    persist_profiles_locked(app, &profiles, guard)
}

/// Record a successful user-initiated open so renderer "recent connections"
/// can use the same persisted `lastUsedAt` ordering as Electron.
pub fn touch_profile(app: &AppHandle, profile_id: &str) -> Result<(), AppError> {
    let (_guard, mut profiles, _) = read_profiles_for_update(app)?;
    let mut found = false;
    for profile in &mut profiles {
        if profile.get("id").and_then(Value::as_str) == Some(profile_id) {
            if let Some(object) = profile.as_object_mut() {
                object.insert(
                    "lastUsedAt".to_string(),
                    Value::Number(chrono_now_ms().into()),
                );
                found = true;
            }
            break;
        }
    }
    if !found {
        return Err(AppError::Storage("Profile not found".to_string()));
    }
    let stripped: Vec<Value> = profiles.iter().map(strip_secret_fields).collect();
    write_json_array(app, "profiles.json", &stripped)
}

/// Update only the `trustedHostFingerprint` field on a profile. Called from
/// the SSH worker's `check_server_key` when the user picks "accept-and-save".
/// This avoids clobbering other profile fields (which a full `update_profile`
/// would require) and is safe to call from the worker context.
pub async fn update_trusted_host_fingerprint(
    app: &AppHandle,
    profile_id: &str,
    fingerprint: &str,
    host: &str,
    port: u16,
) -> Result<(), AppError> {
    crate::services::logging::info(app, "profile", "saving trusted host fingerprint");
    let app = app.clone();
    let profile_id = profile_id.to_string();
    let fingerprint = fingerprint.to_string();
    let host = host.to_string();
    tokio::task::spawn_blocking(move || {
        let (_guard, mut profiles, _) = read_profiles_for_update(&app)?;
        let profile = profiles
            .iter_mut()
            .find(|p| p["id"].as_str() == Some(profile_id.as_str()))
            .ok_or_else(|| AppError::Command("保存主机指纹失败：连接已被删除".into()))?;
        if profile["host"]
            .as_str()
            .is_some_and(|saved| !saved.trim().eq_ignore_ascii_case(&host))
            || profile["port"].as_u64().unwrap_or(22) != u64::from(port)
        {
            return Err(AppError::Command("保存主机指纹失败：连接地址已改变".into()));
        }
        profile["trustedHostFingerprint"] = Value::String(fingerprint);
        let public_profiles: Vec<Value> = profiles.iter().map(strip_secret_fields).collect();
        write_json_array(&app, "profiles.json", &public_profiles)
    })
    .await
    .map_err(|e| AppError::Storage(format!("join error: {}", e)))?
}

/// Explicitly clear the SSH host key trust record for a profile.
pub fn clear_trusted_host_fingerprint(app: &AppHandle, profile_id: &str) -> Result<(), AppError> {
    let (guard, mut profiles, _) = read_profiles_for_update(app)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.get("id").and_then(Value::as_str) == Some(profile_id))
        .ok_or_else(|| AppError::Storage("Profile not found".to_string()))?;
    let object = profile
        .as_object_mut()
        .ok_or_else(|| AppError::Storage("Profile is invalid".to_string()))?;
    object.insert(
        "trustedHostFingerprint".to_string(),
        Value::String(String::new()),
    );
    persist_profiles_locked(app, &profiles, guard)
}

fn profile_secret_storage_root(path: &std::path::Path) -> Result<&std::path::Path, AppError> {
    path.parent()
        .ok_or_else(|| AppError::Storage("无法解析连接凭据存储目录".to_string()))
}

fn current_profile_secret<'a>(
    current: Option<&'a Value>,
    profile_id: &str,
    field: &str,
) -> Option<&'a Value> {
    current?
        .get("profiles")?
        .get(profile_id)?
        .get(field)?
        .get("value")
}

fn encrypted_profile_secret(
    storage_root: &std::path::Path,
    current: Option<&Value>,
    profile_id: &str,
    field: &str,
    plaintext: &str,
) -> Result<Value, AppError> {
    let scope = format!("profile/{profile_id}/{field}");
    if let Some(existing) = current_profile_secret(current, profile_id, field)
        .and_then(Value::as_str)
        .filter(|existing| crate::services::secret_crypto::is_encrypted(existing))
    {
        if crate::services::secret_crypto::decrypt(storage_root, &scope, existing)? == plaintext {
            return Ok(serde_json::json!({
                "storage": crate::services::secret_crypto::ENCRYPTED_STORAGE,
                "value": existing,
            }));
        }
    }
    Ok(serde_json::json!({
        "storage": crate::services::secret_crypto::ENCRYPTED_STORAGE,
        "value": crate::services::secret_crypto::encrypt(storage_root, &scope, plaintext)?,
    }))
}

/// Build the complete secret store from the current profile set. Rebuilding
/// instead of incrementally merging guarantees that deleted profiles cannot
/// leave orphan credentials behind. Existing matching ciphertext is reused so
/// normal reads do not rotate values just because AES-GCM has a fresh nonce.
fn build_profile_secrets(
    path: &std::path::Path,
    profiles: &[Value],
    current: Option<&Value>,
) -> Result<Value, AppError> {
    let storage_root = profile_secret_storage_root(path)?;
    let mut secrets_profiles = Map::new();
    for profile in profiles {
        let id = match profile.get("id").and_then(|v| v.as_str()) {
            Some(s) => s.to_string(),
            None => continue,
        };
        let mut entry = Map::new();
        for key in [
            "password",
            "passphrase",
            "privateKeyPath",
            "sudoPassword",
            "suPassword",
            "otpSecret",
        ] {
            if let Some(value) = profile.get(key).and_then(Value::as_str) {
                entry.insert(
                    key.to_string(),
                    encrypted_profile_secret(storage_root, current, &id, key, value)?,
                );
            }
        }
        if let Some(password) = profile["proxy"]["password"].as_str() {
            // Shared proxy credentials belong to the proxy store, even after runtime hydration.
            let has_shared_proxy = proxy_assignments::saved_proxy_id(profile).is_some_and(|id| {
                crate::services::proxies::get_internal(storage_root, id)
                    .is_ok_and(|proxy| proxy.is_some())
            });
            if !has_shared_proxy {
                entry.insert(
                    "proxyPassword".to_string(),
                    encrypted_profile_secret(
                        storage_root,
                        current,
                        &id,
                        "proxyPassword",
                        password,
                    )?,
                );
            }
        }
        if !entry.is_empty() {
            secrets_profiles.insert(id, Value::Object(entry));
        }
    }

    Ok(serde_json::json!({
        "version": 1,
        "profiles": secrets_profiles,
    }))
}

#[cfg(unix)]
fn lock_down_secret_file(path: &std::path::Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| AppError::Storage(error.to_string()))
}

#[cfg(not(unix))]
fn lock_down_secret_file(_path: &std::path::Path) -> Result<(), AppError> {
    // Windows ACL semantics are inherited from the per-user app-data
    // directory. Keep this best-effort behavior aligned with Electron.
    Ok(())
}

fn remove_file_if_present(path: &std::path::Path) -> Result<(), AppError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::Storage(error.to_string())),
    }
}

fn write_secure_secret_file(path: &std::path::Path, content: &[u8]) -> Result<(), AppError> {
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp_path = path.with_file_name(format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    crate::storage::write_restricted_file(&temp_path, content)?;
    crate::storage::replace_file_atomically(&temp_path, path)
}

fn read_profile_secret_store(path: &std::path::Path) -> Result<Option<Value>, AppError> {
    match std::fs::read_to_string(path) {
        Ok(content) => {
            let store: Value = serde_json::from_str(&content)
                .map_err(|error| AppError::Serialization(error.to_string()))?;
            let valid = store["profiles"].as_object().is_some_and(|entries| {
                entries.values().all(|entry| {
                    entry.as_object().is_some_and(|fields| {
                        fields.values().all(|field| {
                            field["value"].as_str().is_some_and(|value| {
                                match field.get("storage").and_then(Value::as_str) {
                                    Some(crate::services::secret_crypto::ENCRYPTED_STORAGE) => {
                                        crate::services::secret_crypto::is_encrypted(value)
                                    }
                                    Some("plain-text-fallback") | None => true,
                                    Some(_) => false,
                                }
                            })
                        })
                    })
                })
            });
            if !valid || store.get("version").is_some_and(|version| version != 1) {
                return Err(AppError::Storage(
                    "连接凭据格式异常或版本不支持，已保留原文件".into(),
                ));
            }
            Ok(Some(store))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AppError::Storage(error.to_string())),
    }
}

#[cfg(test)]
fn persist_profile_secrets_at(path: &std::path::Path, profiles: &[Value]) -> Result<(), AppError> {
    let current = read_profile_secret_store(path)?;
    let content =
        serde_json::to_vec_pretty(&build_profile_secrets(path, profiles, current.as_ref())?)
            .map_err(|error| AppError::Serialization(error.to_string()))?;
    write_secure_secret_file(path, &content)
}

fn read_optional_file(path: &std::path::Path) -> Result<Option<Vec<u8>>, AppError> {
    match std::fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AppError::Storage(error.to_string())),
    }
}

fn restore_secret_file(path: &std::path::Path, content: Option<&[u8]>) -> Result<(), AppError> {
    match content {
        Some(content) => write_secure_secret_file(path, content),
        None => remove_file_if_present(path),
    }
}

/// Persist both halves of the profile store. Secrets are written first; if
/// the public profile write fails, the previous secret file is restored so a
/// failed operation cannot silently strand a profile without its credentials.
#[cfg(test)]
fn persist_profiles(app: &AppHandle, profiles: &[Value]) -> Result<(), AppError> {
    persist_profiles_locked(app, profiles, lock_profile_pair(app)?)
}

fn persist_profiles_locked(
    app: &AppHandle,
    profiles: &[Value],
    guard: std::fs::File,
) -> Result<(), AppError> {
    persist_library_locked(app, profiles, guard, None)
}

fn persist_library_locked(
    app: &AppHandle,
    profiles: &[Value],
    _guard: std::fs::File,
    folders: Option<(&[Value], &[Value])>,
) -> Result<(), AppError> {
    let secrets_path = workspace_file(app, "profile-secrets.json")?;
    let previous_secrets = read_optional_file(&secrets_path)?;
    let previous: Option<Value> = previous_secrets
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let mut pending = build_profile_secrets(&secrets_path, profiles, previous.as_ref())?;
    let profile_path = workspace_file(app, "profiles.json")?;
    if previous.is_none()
        && !profile_path
            .try_exists()
            .map_err(|error| AppError::Storage(error.to_string()))?
    {
        write_json_array(app, "profiles.json", &[])?;
    }
    // A missing ID in a partial public file is not an explicit deletion.
    let before: Vec<Value> = crate::storage::read_json_file(&profile_path)?;
    if let Some(old) = previous.as_ref().and_then(|v| v["profiles"].as_object()) {
        let known: std::collections::HashSet<_> = before
            .iter()
            .chain(profiles)
            .filter_map(|p| p["id"].as_str())
            .collect();
        for (id, values) in old {
            if !known.contains(id.as_str()) {
                pending["profiles"][id] = values.clone();
            }
        }
    }
    let content = serde_json::to_vec_pretty(&pending)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let public_profiles: Vec<Value> = profiles.iter().map(strip_secret_fields).collect();
    let marker = prepare_profile_rollback(
        app,
        &public_profiles,
        previous_secrets.as_deref(),
        folders.map(|(old, _)| old),
    )?;
    write_secure_secret_file(&secrets_path, &content)?;
    // The public profile swap commits the transaction. A folder-only change
    // needs just the atomic folder swap when the public list is unchanged.
    let commit = || {
        if let Some((_, next)) = folders {
            write_json_array(app, "folders.json", next)?;
        }
        if marker.is_some() {
            write_json_array(app, "profiles.json", &public_profiles)?;
        }
        Ok(())
    };
    if let Err(error) = commit() {
        restore_secret_file(&secrets_path, previous_secrets.as_deref())?;
        if let Some((old, _)) = folders {
            write_json_array(app, "folders.json", old)?;
        }
        return Err(error);
    }
    if let Some(path) = marker {
        remove_file_if_present(&path)?;
    }
    Ok(())
}

/// Migrate matching fields without pruning credentials absent from the read snapshot.
fn reconcile_profile_secrets(app: &AppHandle, profiles: &[Value]) -> Result<(), AppError> {
    let path = workspace_file(app, "profile-secrets.json")?;
    let current = read_profile_secret_store(&path)?;
    let mut expected = build_profile_secrets(&path, profiles, current.as_ref())?;
    if let Some(entries) = current.as_ref().and_then(|v| v["profiles"].as_object()) {
        for (id, fields) in entries {
            if expected["profiles"].get(id).is_none() {
                expected["profiles"][id] = fields.clone();
            }
        }
    }

    let expected_has_secrets = expected["profiles"]
        .as_object()
        .is_some_and(|profiles| !profiles.is_empty());
    if current.as_ref() != Some(&expected) && (path.exists() || expected_has_secrets) {
        let content = serde_json::to_vec_pretty(&expected)
            .map_err(|error| AppError::Serialization(error.to_string()))?;
        write_secure_secret_file(&path, &content)?;
    }
    if path.exists() {
        lock_down_secret_file(&path)?;
    }
    Ok(())
}

fn chrono_now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
