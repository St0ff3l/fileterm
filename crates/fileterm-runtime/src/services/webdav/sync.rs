pub fn get_config(app: &AppHandle) -> Result<Value, AppError> {
    Ok(public_config(&read_config(app)?))
}

pub fn save_config(app: &AppHandle, input: Value) -> Result<Value, AppError> {
    let _guard = config_lock(app)?;
    let previous = read_config_unlocked(app)?;
    if input
        .get("revision")
        .and_then(Value::as_str)
        .is_some_and(|revision| revision != previous.revision.as_deref().unwrap_or(""))
    {
        return Err(command_error(
            "BACKUP_CONFIG_CONFLICT: 配置已在其他窗口更改，请保留草稿并重新加载 / Settings changed in another window; preserve your draft and reload.",
        ));
    }
    let mut next = config_from_input(previous, &input)?;
    next.revision = Some(uuid::Uuid::new_v4().to_string());
    write_config(app, &next)?;
    crate::services::logging::info(
        app,
        "webdav",
        format!(
            "configuration saved enabled={} insecure_tls={}",
            next.enabled,
            next.allow_insecure_tls == Some(true)
        ),
    );
    Ok(public_config(&next))
}

// A transfer must not restore the target or credentials captured at its start.
fn persist_sync_metadata(
    app: &AppHandle,
    started: &StoredConfig,
    finished: &StoredConfig,
) -> Result<bool, AppError> {
    let _guard = config_lock(app)?;
    let mut latest = read_config_unlocked(app)?;
    let mut identity = latest.clone();
    let mut expected = started.clone();
    identity.revision = None;
    expected.revision = None;
    identity.last_synced_at = None;
    identity.last_etag = None;
    identity.content_hash = None;
    expected.last_synced_at = None;
    expected.last_etag = None;
    expected.content_hash = None;
    if identity != expected {
        return Ok(false);
    }
    latest.last_synced_at = finished.last_synced_at.clone();
    latest.last_etag = finished.last_etag.clone();
    latest.content_hash = finished.content_hash.clone();
    write_config(app, &latest)?;
    Ok(true)
}

fn config_from_input(previous: StoredConfig, input: &Value) -> Result<StoredConfig, AppError> {
    let enabled = input
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(previous.enabled);
    let allow_insecure_tls = input
        .get("allowInsecureTls")
        .and_then(Value::as_bool)
        .unwrap_or(previous.allow_insecure_tls == Some(true));
    let url = input
        .get("url")
        .and_then(Value::as_str)
        .map(|value| normalize_base_url(value, allow_insecure_tls))
        .transpose()?
        .unwrap_or(previous.url);
    let remote_path = input
        .get("remotePath")
        .and_then(Value::as_str)
        .map(normalize_remote_path)
        .transpose()?
        .unwrap_or(previous.remote_path);
    let username = match input.get("username") {
        Some(Value::String(value)) if value.trim().is_empty() => None,
        Some(Value::String(value)) => Some(value.trim().to_string()),
        Some(Value::Null) => None,
        _ => previous.username,
    };
    let password = match input.get("password") {
        Some(Value::String(value)) if value.is_empty() => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(Value::Null) => None,
        _ => previous.password,
    };
    let next = StoredConfig {
        revision: previous.revision,
        enabled,
        url,
        username,
        remote_path,
        allow_insecure_tls: allow_insecure_tls.then_some(true),
        password,
        last_synced_at: previous.last_synced_at,
        last_etag: previous.last_etag,
        content_hash: previous.content_hash,
    };
    Ok(next)
}

/// Checks draft endpoint settings without enabling synchronization, saving the
/// draft, or changing the remote backup object.
pub async fn test_connection(app: &AppHandle, input: &Value) -> Result<Value, AppError> {
    crate::services::logging::info(app, "webdav", "connection test started");
    let result = async {
        let config = config_from_input(read_config(app)?, input)?;
        validate_config(&config, false)?;
        let response = authenticated(client()?.head(remote_url(&config)?), &config)
            .send()
            .await
            .map_err(|error| command_error(format!("WebDAV 预检失败: {error}")))?;
        if !response.status().is_success() && response.status() != StatusCode::NOT_FOUND {
            return Err(response_error("预检", response.status()));
        }
        Ok(serde_json::json!({ "action": "test", "message": "WebDAV 连接成功。" }))
    }
    .await;
    match &result {
        Ok(_) => crate::services::logging::info(app, "webdav", "connection test completed"),
        Err(error) => crate::services::logging::error(
            app,
            "webdav",
            format!("connection test failed: {error}"),
        ),
    }
    result
}

pub async fn upload(app: &AppHandle, mode: Option<&str>) -> Result<Value, AppError> {
    crate::services::logging::info(app, "webdav", "upload started");
    let result = upload_inner(app, parse_upload_mode(mode)?).await;
    match &result {
        Ok(_) => crate::services::logging::info(app, "webdav", "upload completed"),
        Err(error) => {
            crate::services::logging::error(app, "webdav", format!("upload failed: {error}"))
        }
    }
    result
}

async fn upload_inner(app: &AppHandle, mode: UploadMode) -> Result<Value, AppError> {
    let mut config = configured(app, true)?;
    let started = config.clone();
    let client = client()?;
    let (remote_exists, mut remote_etag) = head_payload(&client, &config).await?;
    tracing::info!(
        category = "integration", scope = "webdav",
        remote_exists, etag_present = remote_etag.is_some(),
        saved_etag_present = config.last_etag.is_some(), mode = ?mode,
        strategy = if remote_exists { "match-existing-version" } else { "create-if-absent" },
        "upload preflight"
    );
    let password = backup_prompt::request(app, "upload", "WebDAV").await?;
    let (payload, content_hash) = if mode == UploadMode::MergeCloud && remote_exists {
        let (remote_bytes, downloaded_etag) = download_payload(&client, &config).await?;
        remote_etag = Some(downloaded_etag.ok_or_else(|| {
            command_error("WebDAV 合并需要服务器返回 ETag，已停止上传以避免覆盖其他设备的更新")
        })?);
        merge_bundle_with_local(app, &remote_bytes, &password).await?
    } else {
        export_bundle(app, &password).await?
    };
    let next_etag = upload_payload(&client, &config, payload, remote_exists, remote_etag.as_deref()).await?;
    config.last_etag = next_etag;
    config.last_synced_at = Some(export_timestamp());
    config.content_hash = Some(content_hash);
    let target_changed = !persist_sync_metadata(app, &started, &config)?;
    let message = match mode {
        UploadMode::OverwriteCloud => "已用本地连接配置和 SSH 密钥库覆盖 WebDAV 云端备份。",
        UploadMode::MergeCloud => "已将本地连接配置和 SSH 密钥库合并到 WebDAV 云端备份。",
    };
    Ok(serde_json::json!({
        "action": "upload",
        "mode": match mode {
            UploadMode::OverwriteCloud => "overwrite-cloud",
            UploadMode::MergeCloud => "merge-cloud",
        },
        "targetChanged": target_changed,
        "message": if target_changed { format!("{message} 操作期间备份目标已更改，本次操作使用的是原目标。") } else { message.to_string() },
    }))
}

async fn head_payload(
    client: &Client,
    config: &StoredConfig,
) -> Result<(bool, Option<String>), AppError> {
    let response = authenticated(client.head(remote_url(config)?), config)
        .send()
        .await
        .map_err(|error| command_error(format!("WebDAV 预检失败: {error}")))?;
    let remote_exists = response.status().is_success();
    if !remote_exists && response.status() != StatusCode::NOT_FOUND {
        return Err(response_error("预检", response.status()));
    }
    Ok((remote_exists, remote_exists.then(|| etag(response.headers())).flatten()))
}

/// A confirmed missing object can be recreated; an existing unrecognized version cannot.
pub(crate) fn validate_upload_version(
    last_etag: Option<&str>,
    remote_exists: bool,
    remote_etag: Option<&str>,
) -> Result<(), AppError> {
    if remote_exists && last_etag.is_some() && last_etag != remote_etag {
        return Err(command_error(
            "远端配置自上次同步后已变更。请先下载并确认冲突，再上传。",
        ));
    }
    Ok(())
}

/// Upload a prepared profile bundle with optimistic-concurrency protection.
///
/// This boundary intentionally takes the HTTP client and serialized payload as
/// arguments so the protocol exchange can be exercised against a real WebDAV
/// endpoint without a Tauri application data directory.  The caller remains
/// responsible for persisting the returned ETag only after the PUT succeeds.
/// The precondition is the version read before preparing the payload (GET for
/// merge), never a fresh HEAD that could authorize overwriting unseen changes.
async fn upload_payload(
    client: &Client,
    config: &StoredConfig,
    payload: Vec<u8>,
    remote_exists: bool,
    remote_etag: Option<&str>,
) -> Result<Option<String>, AppError> {
    let remote = remote_url(config)?;
    validate_upload_version(config.last_etag.as_deref(), remote_exists, remote_etag)?;
    let mut request = authenticated(
        client
            .put(remote)
            .header("content-type", "application/json; charset=utf-8")
            .body(payload),
        config,
    );
    request = match remote_etag {
        Some(value) => request.header(IF_MATCH, value),
        None => request.header(IF_NONE_MATCH, "*"),
    };
    let response = request
        .send()
        .await
        .map_err(|error| command_error(format!("WebDAV 上传失败: {error}")))?;
    if response.status() == StatusCode::PRECONDITION_FAILED {
        return Err(command_error("WebDAV ETag 冲突：远端文件已被其他设备修改"));
    }
    if !response.status().is_success() {
        return Err(response_error("上传", response.status()));
    }
    // A missing response ETag must not retain the now-obsolete version.
    Ok(etag(response.headers()))
}

pub async fn download(app: &AppHandle, mode: Option<&str>) -> Result<Value, AppError> {
    crate::services::logging::info(app, "webdav", "download started");
    let result = download_inner(app, parse_download_mode(mode)?).await;
    match &result {
        Ok(value) => crate::services::logging::info(
            app,
            "webdav",
            format!(
                "download completed imported={} updated={} ssh_keys_imported={} ssh_keys_updated={} skipped={}",
                value.get("imported").and_then(Value::as_u64).unwrap_or(0),
                value.get("updated").and_then(Value::as_u64).unwrap_or(0),
                value.get("sshKeysImported").and_then(Value::as_u64).unwrap_or(0),
                value.get("sshKeysUpdated").and_then(Value::as_u64).unwrap_or(0),
                value.get("skipped").and_then(Value::as_u64).unwrap_or(0)
            ),
        ),
        Err(error) => {
            crate::services::logging::error(app, "webdav", format!("download failed: {error}"))
        }
    }
    result
}

async fn download_inner(app: &AppHandle, mode: DownloadMode) -> Result<Value, AppError> {
    let mut config = configured(app, true)?;
    let started = config.clone();
    let client = client()?;
    let (bytes, remote_etag) = download_payload(&client, &config).await?;
    let password = if backup_crypto::requires_password(&bytes)
        .map_err(|error| command_error(error.to_string()))?
    {
        Some(backup_prompt::request(app, "download", "WebDAV").await?)
    } else {
        None
    };
    let summary = import_bundle(
        app,
        &bytes,
        password.as_ref().map(|value| value.as_str()),
        mode,
    )
    .await?;
    config.last_etag = remote_etag;
    config.last_synced_at = Some(export_timestamp());
    config.content_hash = Some(sha256_hex(&bytes));
    let target_changed = !persist_sync_metadata(app, &started, &config)?;
    let action = match mode {
        DownloadMode::OverwriteLocal => format!(
            "已用 WebDAV 云端备份覆盖本地连接：导入 {} 个，替换 {} 个，跳过 {} 个无效项。SSH 密钥新增 {} 个，更新 {} 个。",
            summary.imported, summary.replaced, summary.skipped,
            summary.ssh_keys_imported, summary.ssh_keys_updated
        ),
        DownloadMode::MergeLocal => format!(
            "已将 WebDAV 云端备份合并到本地：新增 {} 个，更新 {} 个，跳过 {} 个无效项。SSH 密钥新增 {} 个，更新 {} 个。",
            summary.imported, summary.updated, summary.skipped,
            summary.ssh_keys_imported, summary.ssh_keys_updated
        ),
    };
    let message = if summary.legacy_plaintext {
        format!("{action} 该备份未加密，建议重新上传以生成加密备份。")
    } else {
        action
    };
    Ok(serde_json::json!({
        "action": "download",
        "mode": match mode {
            DownloadMode::OverwriteLocal => "overwrite-local",
            DownloadMode::MergeLocal => "merge-local",
        },
        "targetChanged": target_changed,
        "message": if target_changed { format!("{message} 操作期间备份目标已更改，本次操作使用的是原目标。") } else { message.to_string() },
        "foldersChanged": summary.folders_changed,
        "imported": summary.imported,
        "updated": summary.updated,
        "replaced": summary.replaced,
        "skipped": summary.skipped,
        "sshKeysImported": summary.ssh_keys_imported,
        "sshKeysUpdated": summary.ssh_keys_updated,
        "legacyPlaintext": summary.legacy_plaintext,
    }))
}

/// Fetches a remote bundle without mutating local profiles. Keeping the HTTP
/// exchange at this boundary makes real WebDAV GET + ETag + integrity tests
/// possible without a Tauri application data directory.
async fn download_payload(
    client: &Client,
    config: &StoredConfig,
) -> Result<(Vec<u8>, Option<String>), AppError> {
    let response = authenticated(client.get(remote_url(config)?), config)
        .send()
        .await
        .map_err(|error| command_error(format!("WebDAV 下载失败: {error}")))?;
    if !response.status().is_success() {
        return Err(response_error("下载", response.status()));
    }
    let remote_etag = etag(response.headers());
    let bytes =
        crate::services::webdav::read_bounded_bundle(response, MAX_BUNDLE_BYTES, "WebDAV").await?;
    Ok((bytes, remote_etag))
}
