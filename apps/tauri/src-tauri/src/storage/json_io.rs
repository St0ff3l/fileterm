fn commit_pending_files(pending: &[PendingFile]) -> Result<(), AppError> {
    let mut committed: Vec<(&Path, &Path)> = Vec::new();
    for file in pending {
        if let Some(parent) = file.target.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                rollback_committed(&committed);
                AppError::Storage(error.to_string())
            })?;
            if file.confidential {
                if let Err(error) = lock_down_directory(parent) {
                    rollback_committed(&committed);
                    return Err(error);
                }
            }
        }
        let had_current = file.target.exists();
        if had_current {
            if let Some(parent) = file.backup.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    rollback_committed(&committed);
                    AppError::Storage(error.to_string())
                })?;
                if let Err(error) = lock_down_directory(parent) {
                    rollback_committed(&committed);
                    return Err(error);
                }
            }
            if let Err(error) = fs::rename(&file.target, &file.backup) {
                rollback_committed(&committed);
                return Err(AppError::Storage(error.to_string()));
            }
        }
        if let Err(error) = fs::rename(&file.staged, &file.target) {
            if had_current {
                let _ = fs::rename(&file.backup, &file.target);
            }
            rollback_committed(&committed);
            return Err(AppError::Storage(error.to_string()));
        }
        if file.confidential {
            if let Err(error) = lock_down_file(&file.target) {
                let _ = fs::remove_file(&file.target);
                if had_current {
                    let _ = fs::rename(&file.backup, &file.target);
                }
                rollback_committed(&committed);
                return Err(error);
            }
        }
        committed.push((&file.target, &file.backup));
    }
    Ok(())
}

fn rollback_committed(committed: &[(&Path, &Path)]) {
    for (target, backup) in committed.iter().rev() {
        let _ = fs::remove_file(target);
        if backup.exists() {
            let _ = fs::rename(backup, target);
        }
    }
}

fn read_optional_json_file(path: &Path) -> Result<Option<Value>, AppError> {
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content)
            .map(Some)
            .map_err(|error| AppError::Serialization(error.to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AppError::Storage(error.to_string())),
    }
}

// Keep the lock on a separate inode across atomic replacements and app restarts.
pub(crate) fn lock_store(path: &Path) -> Result<fs::File, AppError> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| AppError::Storage(e.to_string()))?;
    file.lock().map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(file)
}

pub(crate) fn read_json_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, AppError> {
    let content = fs::read_to_string(path).map_err(|error| AppError::Storage(error.to_string()))?;
    serde_json::from_str(&content).map_err(|error| AppError::Serialization(error.to_string()))
}

#[cfg(unix)]
pub(crate) fn write_restricted_file(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| AppError::Storage(error.to_string()))?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    result.map_err(|error| restricted_write_error(path, error))
}

#[cfg(not(unix))]
pub(crate) fn write_restricted_file(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    use std::io::Write;

    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|error| AppError::Storage(error.to_string()))?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    result.map_err(|error| restricted_write_error(path, error))
}

fn restricted_write_error(path: &Path, error: std::io::Error) -> AppError {
    match fs::remove_file(path) {
        Ok(()) => AppError::Storage(error.to_string()),
        Err(cleanup_error) if cleanup_error.kind() == std::io::ErrorKind::NotFound => {
            AppError::Storage(error.to_string())
        }
        Err(cleanup_error) => {
            AppError::Storage(format!("{error}; 清理受限临时文件失败: {cleanup_error}"))
        }
    }
}

#[cfg(unix)]
fn lock_down_file(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| AppError::Storage(error.to_string()))
}

#[cfg(not(unix))]
fn lock_down_file(_path: &Path) -> Result<(), AppError> {
    // Windows relies on the per-user application-data directory ACL. A
    // platform-specific restricted ACL remains a release acceptance item.
    Ok(())
}

#[cfg(unix)]
fn lock_down_directory(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| AppError::Storage(error.to_string()))
}

#[cfg(not(unix))]
fn lock_down_directory(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn read_json_object(app: &AppHandle, name: &str) -> Result<Value, AppError> {
    let path = workspace_file(app, name)?;
    if !path.exists() {
        return Ok(serde_json::json!({}));
    }
    read_json_file(&path)
}

pub fn read_json_array(app: &AppHandle, name: &str) -> Result<Vec<Value>, AppError> {
    if name == "profiles.json" {
        return crate::services::profile_ops::read_and_heal_profiles(app)
            .map(|(profiles, _)| profiles);
    }
    let path = workspace_file(app, name)?;
    if path
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?
    {
        read_json_file(&path)
    } else {
        Ok(Vec::new())
    }
}

pub fn write_json_array(app: &AppHandle, name: &str, values: &[Value]) -> Result<(), AppError> {
    let path = workspace_file(app, name)?;
    let temp_path = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        uuid::Uuid::new_v4()
    ));
    let content = serde_json::to_string_pretty(values)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let mut file =
        fs::File::create(&temp_path).map_err(|error| AppError::Storage(error.to_string()))?;
    let written =
        std::io::Write::write_all(&mut file, content.as_bytes()).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Storage(error.to_string()));
    }
    replace_file_atomically(&temp_path, &path)
}

/// Commit same-directory staging with a single filesystem replacement.
pub fn replace_file_atomically(staged: &Path, target: &Path) -> Result<(), AppError> {
    if let Err(error) = fs::rename(staged, target) {
        let _ = fs::remove_file(staged);
        return Err(AppError::Storage(error.to_string()));
    }
    #[cfg(unix)]
    if let Some(parent) = target.parent() {
        // The replacement is already visible. A directory flush failure cannot
        // be rolled back safely; report it without undoing a committed write.
        if let Err(error) = fs::File::open(parent).and_then(|dir| dir.sync_all()) {
            crate::services::logging::error_global("storage", format!("无法刷新配置目录: {error}"));
        }
    }
    Ok(())
}

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4())
}
