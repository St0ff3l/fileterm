#[derive(Debug, PartialEq, Eq)]
struct RemoteUploadPlan {
    upload_path: String,
    resume_offset: u64,
    partial_ready: bool,
}

struct RemoteUploadFinalize<'a> {
    partial_path: &'a str,
    staging_path: Option<&'a str>,
    destination_path: &'a str,
    source_size: u64,
    partial_ready: bool,
}

async fn stat_remote_transfer_size(
    app: &AppHandle,
    tab_id: &str,
    path: &str,
    cancellation: Option<&CancellationToken>,
) -> Result<Option<u64>, AppError> {
    let call = |respond_to, token| WorkerCmd::StatRemoteFile {
        path: path.to_string(),
        cancellation: token,
        respond_to,
    };
    let stat = match cancellation {
        Some(cancellation) => worker_call_with_cancel(app, tab_id, cancellation, call).await?,
        None => worker_call(app, tab_id, call).await?,
    };
    Ok(stat.map(|value| value.size))
}

async fn remove_remote_transfer_file(
    app: &AppHandle,
    tab_id: &str,
    path: &str,
    cancellation: Option<&CancellationToken>,
) -> Result<(), AppError> {
    let call = |respond_to, token| WorkerCmd::RemoveRemoteFile {
        path: path.to_string(),
        cancellation: token,
        respond_to,
    };
    match cancellation {
        Some(cancellation) => worker_call_with_cancel(app, tab_id, cancellation, call).await,
        None => worker_call(app, tab_id, call).await,
    }
}

async fn stat_remote_upload_progress(
    app: &AppHandle,
    tab_id: &str,
    partial_path: &str,
    staging_path: Option<&str>,
    cancellation: Option<&CancellationToken>,
) -> Option<u64> {
    if let Some(staging_path) = staging_path {
        if let Some(size) = stat_remote_transfer_size(app, tab_id, staging_path, cancellation)
            .await
            .ok()
            .flatten()
        {
            return Some(size);
        }
    }
    stat_remote_transfer_size(app, tab_id, partial_path, cancellation)
        .await
        .ok()
        .flatten()
}

async fn remove_remote_upload_artifacts(
    app: &AppHandle,
    tab_id: &str,
    partial_path: &str,
    staging_path: Option<&str>,
    cancellation: Option<&CancellationToken>,
) -> Result<(), AppError> {
    remove_remote_transfer_file(app, tab_id, partial_path, cancellation).await?;
    if let Some(staging_path) = staging_path {
        remove_remote_transfer_file(app, tab_id, staging_path, cancellation).await?;
    }
    Ok(())
}

async fn prepare_remote_upload(
    app: &AppHandle,
    tab_id: &str,
    partial_path: &str,
    staging_path: Option<&str>,
    source_size: u64,
    cancellation: Option<&CancellationToken>,
) -> Result<RemoteUploadPlan, AppError> {
    if let Some(staging_path) = staging_path {
        let partial_size =
            stat_remote_transfer_size(app, tab_id, partial_path, cancellation).await?;
        if partial_size == Some(source_size) {
            return Ok(RemoteUploadPlan {
                upload_path: partial_path.to_string(),
                resume_offset: source_size,
                partial_ready: true,
            });
        }
        if partial_size.is_some() {
            remove_remote_transfer_file(app, tab_id, partial_path, cancellation).await?;
        }

        let staging_size =
            stat_remote_transfer_size(app, tab_id, staging_path, cancellation).await?;
        let resume_offset = staging_size.unwrap_or(0);
        if resume_offset > source_size {
            return Err(transfer_error(
                "root staging 大于源文件，请丢弃断点后重新传输",
            ));
        }
        return Ok(RemoteUploadPlan {
            upload_path: staging_path.to_string(),
            resume_offset,
            partial_ready: false,
        });
    }

    let partial_size = stat_remote_transfer_size(app, tab_id, partial_path, cancellation).await?;
    let resume_offset = partial_size.unwrap_or(0);
    if resume_offset > source_size {
        return Err(transfer_error("断点文件大于源文件，请丢弃断点后重新传输"));
    }
    Ok(RemoteUploadPlan {
        upload_path: partial_path.to_string(),
        resume_offset,
        partial_ready: partial_size == Some(source_size),
    })
}

async fn finalize_remote_upload(
    app: &AppHandle,
    tab_id: &str,
    finalize: RemoteUploadFinalize<'_>,
    cancellation: Option<&CancellationToken>,
) -> Result<(), AppError> {
    if let Some(staging_path) = finalize.staging_path {
        if !finalize.partial_ready {
            let call = |respond_to, token| WorkerCmd::CommitRemoteStaging {
                staging_path: staging_path.to_string(),
                partial_path: finalize.partial_path.to_string(),
                cancellation: token,
                respond_to,
            };
            match cancellation {
                Some(cancellation) => {
                    worker_call_with_cancel(app, tab_id, cancellation, call).await?
                }
                None => worker_call(app, tab_id, call).await?,
            };
        }
        let committed_size =
            stat_remote_transfer_size(app, tab_id, finalize.partial_path, cancellation)
                .await?
                .unwrap_or(0);
        if committed_size != finalize.source_size {
            return Err(transfer_error(format!(
                "root 目标目录断点校验失败：{} bytes，期望 {}",
                committed_size, finalize.source_size
            )));
        }
    }

    let call = |respond_to, token| WorkerCmd::ReplaceRemoteFile {
        partial_path: finalize.partial_path.to_string(),
        destination_path: finalize.destination_path.to_string(),
        cancellation: token,
        respond_to,
    };
    match cancellation {
        Some(cancellation) => worker_call_with_cancel(app, tab_id, cancellation, call).await,
        None => worker_call(app, tab_id, call).await,
    }
}

async fn ensure_bound_transfer_session(
    state: &crate::services::workspace::WorkspaceState,
    task: &TransferTask,
    tab_id: &str,
) -> Result<(), AppError> {
    let endpoint = task
        .endpoint
        .as_deref()
        .ok_or_else(|| transfer_error("旧任务缺少可验证的服务器身份，请重新创建传输"))?;
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(tab_id)
        .filter(|session| session.connected)
        .ok_or_else(|| transfer_error("连接已断开，可在重连后继续传输"))?;
    if session.transfer_endpoint.as_deref() != Some(endpoint)
        || task.profile_id.as_deref() != Some(session.profile_id.as_str())
    {
        return Err(transfer_error("传输连接的服务器身份已改变"));
    }
    if task.file_access_mode.as_deref() != Some(session.file_access_mode.as_str()) {
        return Err(transfer_error(
            "文件访问权限模式已变化，请切换回创建任务时的视图",
        ));
    }
    Ok(())
}

async fn find_connected_tab(
    app: &AppHandle,
    profile_id: &str,
    task: &TransferTask,
) -> Option<String> {
    let endpoint = task
        .copy_source
        .as_ref()
        .map(|copy| copy.target_endpoint.as_str())
        .or(task.endpoint.as_deref())?;
    find_refreshable_tab(
        app,
        profile_id,
        task.file_access_mode.as_deref(),
        endpoint,
        task.tab_id.as_deref(),
    )
    .await
}

async fn task_for(app: &AppHandle, transfer_id: &str) -> Result<TransferTask, AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let task = state
        .transfers
        .read()
        .await
        .iter()
        .find(|task| task.id == transfer_id)
        .cloned()
        .ok_or_else(|| transfer_error("传输任务不存在"))?;
    if !matches!(
        task.manifest.as_ref().map(|m| &m.storage),
        Some(ManifestStorage::Deferred { .. })
    ) {
        return Ok(task);
    }
    let manifest = task.manifest.unwrap();
    let journal = state.transfer_journal_write.lock().await;
    let expected = journal
        .revision
        .clone()
        .ok_or_else(|| transfer_error("传输记录尚未加载"))?;
    let root = crate::storage::storage_root(app)?;
    let id = transfer_id.to_string();
    let loaded = tokio::task::spawn_blocking(move || {
        journal::load_manifest(&root, &expected, &id, manifest)
    })
    .await
    .map_err(|error| AppError::Storage(error.to_string()))??;
    let mut tasks = state.transfers.write().await;
    let task = tasks
        .iter_mut()
        .find(|task| task.id == transfer_id)
        .ok_or_else(|| transfer_error("传输任务不存在"))?;
    if matches!(
        task.manifest.as_ref().map(|m| &m.storage),
        Some(ManifestStorage::Deferred { .. })
    ) {
        task.manifest = Some(loaded);
    }
    Ok(task.clone())
}

async fn ensure_remote_directory(
    app: &AppHandle,
    tab_id: &str,
    directory: &str,
    cancellation: Option<&CancellationToken>,
) -> Result<(), AppError> {
    let normalized = directory.trim_end_matches('/');
    if normalized.is_empty() || normalized == "/" {
        return Ok(());
    }
    let parent = parent_remote_path(normalized);
    let name = normalized
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| transfer_error("远端目录无效"))?
        .to_string();
    let call = |respond_to, token| WorkerCmd::CreateRemoteDirectory {
        parent_path: parent,
        name,
        cancellation: token,
        respond_to,
    };
    match cancellation {
        Some(cancellation) => worker_call_with_cancel(app, tab_id, cancellation, call).await,
        None => worker_call(app, tab_id, call).await,
    }
}

fn parent_remote_path(path: &str) -> String {
    let normalized = path.trim_end_matches('/');
    match normalized.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => normalized[..index].to_string(),
    }
}

#[cfg(windows)]
fn windows_reparse_tag(path: &Path) -> std::io::Result<u32> {
    use std::fs::OpenOptions;
    use std::mem::size_of;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FileAttributeTagInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_TAG_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    // Open the directory entry itself. Without OPEN_REPARSE_POINT Windows may
    // resolve a junction/cloud provider before we can inspect its tag.
    let handle = OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    let success = unsafe {
        GetFileInformationByHandleEx(
            handle.as_raw_handle(),
            FileAttributeTagInfo,
            (&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    };
    if success == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(info.ReparseTag)
}

const UPLOAD_SCAN_IO_TIMEOUT: Duration = Duration::from_secs(30);

async fn upload_scan_io<T>(
    path: &Path,
    operation: &str,
    io: impl std::future::Future<Output = std::io::Result<T>>,
    timeout: Duration,
) -> Result<T, AppError> {
    // shortcut: a timeout releases the caller; use cancellable OS I/O if stuck worker threads need reclaiming.
    tokio::time::timeout(timeout, io)
        .await
        .map_err(|_| {
            transfer_error(format!(
                "{operation}超时（{} 秒）：{}",
                timeout.as_secs(),
                path.display()
            ))
        })?
        .map_err(|error| transfer_error(format!("无法{operation} {}: {error}", path.display())))
}

#[cfg(windows)]
async fn windows_reparse_rejection(
    path: &Path,
    metadata: &std::fs::Metadata,
) -> Result<Option<String>, AppError> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    use windows_sys::Win32::System::SystemServices::{
        IO_REPARSE_TAG_CLOUD, IO_REPARSE_TAG_CLOUD_MASK, IO_REPARSE_TAG_FILE_PLACEHOLDER,
        IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK, IO_REPARSE_TAG_WOF,
    };

    // WOF-compressed files and cloud placeholders are data files handled by
    // Windows transparently. They are reparse points, but not path redirects.

    let attributes = metadata.file_attributes();
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        return Ok(None);
    }
    let reparse_path = path.to_path_buf();
    let tag = upload_scan_io(
        path,
        "读取 Windows 重解析点标签",
        async move {
            tokio::task::spawn_blocking(move || windows_reparse_tag(&reparse_path))
                .await
                .map_err(std::io::Error::other)?
        },
        UPLOAD_SCAN_IO_TIMEOUT,
    )
    .await?;
    let cloud_placeholder =
        (tag & !IO_REPARSE_TAG_CLOUD_MASK) == (IO_REPARSE_TAG_CLOUD & !IO_REPARSE_TAG_CLOUD_MASK);
    if matches!(tag, IO_REPARSE_TAG_FILE_PLACEHOLDER | IO_REPARSE_TAG_WOF) || cloud_placeholder {
        return Ok(None);
    }
    let kind = if tag == IO_REPARSE_TAG_SYMLINK || tag == IO_REPARSE_TAG_MOUNT_POINT {
        "Windows 符号链接/Junction"
    } else {
        "Windows 不支持的重解析点"
    };
    Ok(Some(format!(
        "{kind}: path={} tag=0x{tag:08x} attributes=0x{attributes:08x}",
        path.display()
    )))
}

async fn collect_local_tree(
    root: &Path,
) -> Result<(Vec<PathBuf>, Vec<(PathBuf, TransferFileIdentity)>), AppError> {
    let root_metadata = upload_scan_io(
        root,
        "读取本地目录",
        tokio::fs::symlink_metadata(root),
        UPLOAD_SCAN_IO_TIMEOUT,
    )
    .await?;
    #[cfg(windows)]
    if let Some(reason) = windows_reparse_rejection(root, &root_metadata).await? {
        return Err(transfer_error(format!("无法递归扫描本地目录：{reason}")));
    }
    if root_metadata.file_type().is_symlink() {
        return Err(transfer_error(format!(
            "无法递归扫描本地目录：不支持符号链接或 Windows Junction：{}",
            root.display()
        )));
    }
    if !root_metadata.is_dir() {
        return Err(transfer_error(format!(
            "无法递归扫描本地目录：源路径不是目录：{}",
            root.display()
        )));
    }
    let mut directories = Vec::new();
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let mut entries = upload_scan_io(
            &directory,
            "读取本地目录",
            tokio::fs::read_dir(&directory),
            UPLOAD_SCAN_IO_TIMEOUT,
        )
        .await?;
        while let Some(entry) = upload_scan_io(
            &directory,
            "读取本地目录项",
            entries.next_entry(),
            UPLOAD_SCAN_IO_TIMEOUT,
        )
        .await?
        {
            let path = entry.path();
            // Use a single no-follow lookup for both the entry type and identity.
            let metadata = upload_scan_io(
                &path,
                "读取本地文件属性",
                tokio::fs::symlink_metadata(&path),
                UPLOAD_SCAN_IO_TIMEOUT,
            )
            .await?;
            #[cfg(windows)]
            if let Some(reason) = windows_reparse_rejection(&path, &metadata).await? {
                return Err(transfer_error(format!("无法递归扫描本地目录：{reason}")));
            }
            let file_type = metadata.file_type();
            if file_type.is_symlink() {
                return Err(transfer_error(format!(
                    "无法递归扫描本地目录：不支持符号链接或 Windows Junction：{}",
                    path.display()
                )));
            }
            if file_type.is_dir() {
                directories.push(path.clone());
                pending.push(path);
            } else if file_type.is_file() {
                files.push((
                    path,
                    TransferFileIdentity {
                        size: metadata.len(),
                        modified_at: metadata
                            .modified()
                            .ok()
                            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                            .map(|value| value.as_millis() as u64),
                    },
                ));
            } else {
                return Err(transfer_error(format!(
                    "无法递归扫描本地目录：遇到不支持的文件类型（可能是重解析点）：{}",
                    path.display()
                )));
            }
        }
    }
    directories.sort();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok((directories, files))
}

// Convert separators using native path components, never characters inside a
// filename (a backslash is a valid filename character on Unix).
fn local_upload_relative_path(root: &Path, source: &Path) -> Result<String, AppError> {
    use std::path::Component;
    let invalid = || transfer_error(format!("无法无损映射本地上传路径：{}", source.display()));
    let relative = source.strip_prefix(root).map_err(|_| invalid())?;
    let mut names = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(name) => names.push(name.to_str().ok_or_else(invalid)?),
            _ => return Err(invalid()),
        }
    }
    if names.is_empty() || source.to_str().is_none() {
        return Err(invalid());
    }
    Ok(names.join("/"))
}

async fn collect_remote_tree(
    app: &AppHandle,
    tab_id: &str,
    root: &str,
) -> Result<(Vec<String>, Vec<(String, TransferFileIdentity)>), AppError> {
    let mut directories = Vec::new();
    let mut files = Vec::new();
    let mut pending = vec![(root.to_string(), 0usize)];
    let mut visited_directories = HashSet::new();
    let mut entry_count = 0usize;
    let mut total_bytes = 0u64;
    while let Some((directory, depth)) = pending.pop() {
        if !visited_directories.insert(directory.clone()) {
            return Err(transfer_error(format!(
                "远端目录传输检测到循环路径：{directory}"
            )));
        }
        let entries = worker_call(app, tab_id, |respond_to, cancellation| {
            WorkerCmd::ListRemoteFiles {
                path: directory.clone(),
                cancellation,
                respond_to,
            }
        })
        .await?;
        for entry in entries {
            entry_count = entry_count.saturating_add(1);
            if entry_count > MAX_REMOTE_TREE_ENTRIES {
                return Err(transfer_error(format!(
                    "远端目录传输超过 {} 个条目，已停止以保护本机资源",
                    MAX_REMOTE_TREE_ENTRIES
                )));
            }
            let name = entry
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            if name == "." || name == ".." || name.is_empty() {
                continue;
            }
            let path = entry
                .get("path")
                .and_then(|value| value.as_str())
                .filter(|value| !value.is_empty())
                .ok_or_else(|| transfer_error("远端目录返回了无效路径"))?
                .to_string();
            // Reject escaping/unrepresentable paths before traversing or statting them.
            relative_remote_path(root, &path)?;
            if entry
                .get("isSymlink")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                return Err(transfer_error(format!("目录传输不跟随符号链接：{path}")));
            }
            if entry.get("type").and_then(|value| value.as_str()) == Some("folder") {
                if depth >= MAX_REMOTE_TREE_DEPTH {
                    return Err(transfer_error(format!(
                        "远端目录传输超过 {} 层，已停止以保护本机资源",
                        MAX_REMOTE_TREE_DEPTH
                    )));
                }
                directories.push(path.clone());
                pending.push((path, depth + 1));
                continue;
            }
            let identity = worker_call(app, tab_id, |respond_to, cancellation| {
                WorkerCmd::StatRemoteFile {
                    path: path.clone(),
                    cancellation,
                    respond_to,
                }
            })
            .await?
            .ok_or_else(|| transfer_error(format!("无法读取远端文件信息: {path}")))?;
            total_bytes = total_bytes
                .checked_add(identity.size)
                .ok_or_else(|| transfer_error("远端目录总大小超出支持范围"))?;
            if total_bytes > MAX_REMOTE_TREE_BYTES {
                return Err(transfer_error(format!(
                    "远端目录总大小超过 {} GiB，已停止以保护本机资源",
                    MAX_REMOTE_TREE_BYTES / (1024 * 1024 * 1024)
                )));
            }
            files.push((
                path,
                TransferFileIdentity {
                    size: identity.size,
                    modified_at: identity.modified_at,
                },
            ));
        }
    }
    directories.sort();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok((directories, files))
}

fn relative_remote_path(root: &str, path: &str) -> Result<String, AppError> {
    fn normalized_segments(value: &str) -> Result<Vec<&str>, AppError> {
        let mut segments = Vec::new();
        for segment in value.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop().ok_or_else(|| {
                        transfer_error(format!("远端路径包含越界父目录：{value}"))
                    })?;
                }
                _ => segments.push(segment),
            }
        }
        Ok(segments)
    }

    let root_segments = normalized_segments(root)?;
    let path_segments = normalized_segments(path)?;
    let relative = path_segments
        .strip_prefix(root_segments.as_slice())
        .filter(|segments| !segments.is_empty())
        .ok_or_else(|| transfer_error(format!("路径 {path} 不在根目录 {root} 内")))?;
    for segment in relative {
        validate_transfer_name(segment, cfg!(windows))?;
    }
    Ok(relative.join("/"))
}

fn manifest_totals(manifest: &TransferManifest) -> (u64, u64) {
    let total = manifest
        .files
        .iter()
        .map(|entry| entry.source_identity.size)
        .sum();
    let transferred = manifest
        .files
        .iter()
        .map(|entry| {
            if entry.status == "done" {
                entry.source_identity.size
            } else {
                entry.transferred_bytes
            }
        })
        .sum();
    (transferred, total)
}

fn format_transfer_speed(bytes_per_second: f64) -> Option<String> {
    if !bytes_per_second.is_finite() || bytes_per_second <= 0.0 {
        return None;
    }
    const UNITS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = bytes_per_second;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let precision = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    Some(format!("{value:.precision$} {}", UNITS[unit]))
}
