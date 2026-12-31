pub async fn queue_upload(app: &AppHandle, _file_names: Vec<String>) -> Result<(), AppError> {
    ensure_loaded(app).await?;
    // The following `upload_file` invocations create durable tasks with source,
    // destination and resume metadata.  Do not create anonymous placeholders:
    // they cannot be resumed or canceled and would otherwise remain forever.
    Ok(())
}

pub async fn create_upload(
    app: &AppHandle,
    tab_id: String,
    local_path: String,
    remote_directory: String,
    target_name: Option<String>,
    conflict_policy: Option<TransferConflictPolicy>,
) -> Result<(), AppError> {
    let request_id = format!("transfer-{}", uuid::Uuid::new_v4());
    let started = std::time::Instant::now();
    crate::services::logging::info(
        app, &format!("transfer:{request_id}"),
        format!("upload requested tab={tab_id} source={local_path:?} remote_directory={remote_directory:?} target_name={target_name:?}"),
    );
    let result = create_upload_task(
        app,
        tab_id,
        local_path,
        remote_directory,
        target_name,
        conflict_policy,
        request_id.clone(),
    )
    .await;
    match &result {
        Ok(()) => crate::services::logging::info(
            app,
            &format!("transfer:{request_id}"),
            format!("upload queued elapsed_ms={}", started.elapsed().as_millis()),
        ),
        Err(error) => crate::services::logging::error(
            app,
            &format!("transfer:{request_id}"),
            format!(
                "upload creation failed elapsed_ms={} error={error}",
                started.elapsed().as_millis()
            ),
        ),
    }
    result
}

#[allow(clippy::too_many_arguments)] // Durable conflict policy is independent of the optional target name.
async fn create_upload_task(
    app: &AppHandle,
    tab_id: String,
    local_path: String,
    remote_directory: String,
    target_name: Option<String>,
    conflict_policy: Option<TransferConflictPolicy>,
    task_id: String,
) -> Result<(), AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let metadata = upload_scan_io(
        Path::new(&local_path),
        "读取本地上传路径",
        tokio::fs::symlink_metadata(&local_path),
        UPLOAD_SCAN_IO_TIMEOUT,
    )
    .await?;
    if metadata.file_type().is_symlink() {
        return Err(transfer_error(
            "不支持通过符号链接上传，请选择其实际文件或目录",
        ));
    }
    let (endpoint, file_access_mode, worker) = transfer_creation_session(&state, &tab_id).await?;
    let tab = state
        .tabs
        .read()
        .await
        .iter()
        .find(|tab| tab.id == tab_id)
        .cloned()
        .ok_or_else(|| transfer_error("目标标签页不存在"))?;
    let name = target_name.unwrap_or_else(|| task_name(&local_path));
    validate_transfer_name(&name, false)?;
    let destination_path = join_remote_path(&remote_directory, &name);
    if metadata.is_dir() {
        crate::services::logging::info(app, &format!("transfer:{task_id}"), format!("local directory scan started source={local_path:?} protocol={} access={file_access_mode}", tab.session_type));
        let scan_started = std::time::Instant::now();
        let (directories, files) = collect_local_tree(Path::new(&local_path)).await?;
        let scanned_directory_count = directories.len();
        let scanned_file_count = files.len();
        let scanned_total_bytes = files.iter().map(|(_, identity)| identity.size).sum::<u64>();
        crate::services::logging::info(
            app,
            &format!("transfer:{task_id}"),
            format!(
                "local directory scan completed directories={} files={} total_bytes={} elapsed_ms={}",
                scanned_directory_count, scanned_file_count, scanned_total_bytes, scan_started.elapsed().as_millis()
            ),
        );
        let mut manifest_directories = vec![destination_path.clone()];
        for directory in directories {
            let relative = local_upload_relative_path(Path::new(&local_path), &directory)?;
            manifest_directories.push(join_remote_path(&destination_path, &relative));
        }
        let manifest_files = files
            .into_iter()
            .map(|(source, source_identity)| {
                let relative_path = local_upload_relative_path(Path::new(&local_path), &source)?;
                let entry_destination = join_remote_path(&destination_path, &relative_path);
                let entry_partial = partial_path(&entry_destination);
                let entry_staging =
                    (file_access_mode == "root").then(|| root_staging_path(&relative_path));
                Ok(TransferManifestEntry {
                    relative_path,
                    source_path: source.to_string_lossy().into_owned(),
                    destination_path: entry_destination,
                    partial_path: entry_partial,
                    staging_path: entry_staging,
                    source_identity,
                    status: "pending".to_string(),
                    transferred_bytes: 0,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let manifest = TransferManifest {
            storage: ManifestStorage::New,
            version: 1,
            directories: manifest_directories,
            files: manifest_files,
        };
        let (_, total) = manifest_totals(&manifest);
        let now = now_ms();
        let mut task = TransferTask {
            id: task_id,
            direction: "upload".to_string(),
            copy_source: None,
            conflict_policy: None,
            name,
            progress: 0.0,
            status: "queued".to_string(),
            message: Some("等待上传目录".to_string()),
            speed: None,
            transferred_bytes: Some(0),
            total_bytes: Some(total),
            tab_id: Some(tab_id),
            profile_id: Some(tab.profile_id),
            session_type: Some(tab.session_type),
            endpoint: Some(endpoint),
            download_root: None,
            file_access_mode: Some(file_access_mode),
            target_type: Some("folder".to_string()),
            source_path: Some(local_path),
            destination_path: Some(destination_path),
            partial_path: None,
            staging_path: None,
            source_identity: None,
            manifest: Some(manifest),
            resumable: true,
            retry_attempt: None,
            cleanup_pending: false,
            created_at: Some(now),
            updated_at: Some(now),
        };
        prepare_conflict_task(&mut task, conflict_policy)?;
        enqueue_transfer(app, task, &worker).await?;
        return Ok(());
    }
    if !metadata.is_file() {
        return Err(transfer_error("仅支持上传普通文件或目录"));
    }
    let partial = partial_path(&destination_path);
    let staging = (file_access_mode == "root").then(|| root_staging_path(&name));
    let now = now_ms();
    let mut task = TransferTask {
        id: task_id,
        direction: "upload".to_string(),
        copy_source: None,
        conflict_policy: None,
        name,
        progress: 0.0,
        status: "queued".to_string(),
        message: Some("等待上传".to_string()),
        speed: None,
        transferred_bytes: Some(0),
        total_bytes: Some(metadata.len()),
        tab_id: Some(tab_id.clone()),
        profile_id: Some(tab.profile_id),
        session_type: Some(tab.session_type),
        endpoint: Some(endpoint),
        download_root: None,
        file_access_mode: Some(file_access_mode),
        target_type: Some("file".to_string()),
        source_path: Some(local_path),
        partial_path: Some(partial),
        staging_path: staging,
        destination_path: Some(destination_path),
        source_identity: Some(TransferFileIdentity {
            size: metadata.len(),
            modified_at: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis() as u64),
        }),
        manifest: None,
        resumable: true,
        retry_attempt: None,
        cleanup_pending: false,
        created_at: Some(now),
        updated_at: Some(now),
    };
    prepare_conflict_task(&mut task, conflict_policy)?;
    enqueue_transfer(app, task, &worker).await?;
    Ok(())
}

pub(crate) const DOWNLOAD_REMOTE_FILE_NOT_FOUND: &str = "远端下载文件不存在";

pub async fn create_download(
    app: &AppHandle,
    tab_id: String,
    remote_path: String,
    local_directory: String,
    target_name: Option<String>,
    conflict_policy: Option<TransferConflictPolicy>,
) -> Result<String, AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let (endpoint, file_access_mode, worker) = transfer_creation_session(&state, &tab_id).await?;
    let tab = state
        .tabs
        .read()
        .await
        .iter()
        .find(|tab| tab.id == tab_id)
        .cloned()
        .ok_or_else(|| transfer_error("目标标签页不存在"))?;
    let size = worker_call(app, &tab_id, |respond_to, cancellation| {
        WorkerCmd::StatRemoteFile {
            path: remote_path.clone(),
            cancellation,
            respond_to,
        }
    })
    .await?
    .ok_or_else(|| transfer_error(DOWNLOAD_REMOTE_FILE_NOT_FOUND))?;
    let name = download_target_name(&remote_path, target_name, cfg!(windows))?;
    let local_directory = resolve_download_root(&local_directory).await?;
    let destination_path = local_directory.join(&name).to_string_lossy().into_owned();
    let now = now_ms();
    let mut task = TransferTask {
        id: format!("transfer-{}", uuid::Uuid::new_v4()),
        direction: "download".to_string(),
        copy_source: None,
        conflict_policy: None,
        name,
        progress: 0.0,
        status: "queued".to_string(),
        message: Some("等待下载".to_string()),
        speed: None,
        transferred_bytes: Some(0),
        total_bytes: Some(size.size),
        tab_id: Some(tab_id.clone()),
        profile_id: Some(tab.profile_id),
        session_type: Some(tab.session_type),
        endpoint: Some(endpoint),
        download_root: Some(local_directory),
        file_access_mode: Some(file_access_mode),
        target_type: Some("file".to_string()),
        source_path: Some(remote_path),
        partial_path: Some(partial_path(&destination_path)),
        staging_path: None,
        destination_path: Some(destination_path),
        source_identity: Some(TransferFileIdentity {
            size: size.size,
            modified_at: size.modified_at,
        }),
        manifest: None,
        resumable: true,
        retry_attempt: None,
        cleanup_pending: false,
        created_at: Some(now),
        updated_at: Some(now),
    };
    prepare_conflict_task(&mut task, conflict_policy)?;
    let task_id = enqueue_transfer(app, task, &worker).await?;
    Ok(task_id)
}

pub async fn create_download_directory(
    app: &AppHandle,
    tab_id: String,
    remote_path: String,
    local_directory: String,
    target_name: Option<String>,
    conflict_policy: Option<TransferConflictPolicy>,
) -> Result<String, AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let (endpoint, file_access_mode, worker) = transfer_creation_session(&state, &tab_id).await?;
    let tab = state
        .tabs
        .read()
        .await
        .iter()
        .find(|tab| tab.id == tab_id)
        .cloned()
        .ok_or_else(|| transfer_error("目标标签页不存在"))?;
    let name = download_target_name(&remote_path, target_name, cfg!(windows))?;
    let local_directory = resolve_download_root(&local_directory).await?;
    let destination_root = local_directory.join(&name);
    let (directories, files) = collect_remote_tree(app, &tab_id, &remote_path).await?;
    let mut manifest_directories = vec![destination_root.to_string_lossy().into_owned()];
    for directory in directories {
        let relative = relative_remote_path(&remote_path, &directory)?;
        manifest_directories.push(
            destination_root
                .join(relative)
                .to_string_lossy()
                .into_owned(),
        );
    }
    let manifest_files = files
        .into_iter()
        .map(|(source_path, source_identity)| {
            let relative_path = relative_remote_path(&remote_path, &source_path)?;
            let destination_path = destination_root
                .join(&relative_path)
                .to_string_lossy()
                .into_owned();
            Ok(TransferManifestEntry {
                relative_path,
                source_path,
                partial_path: partial_path(&destination_path),
                staging_path: None,
                destination_path,
                source_identity,
                status: "pending".to_string(),
                transferred_bytes: 0,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let manifest = TransferManifest {
        storage: ManifestStorage::New,
        version: 1,
        directories: manifest_directories,
        files: manifest_files,
    };
    let (_, total) = manifest_totals(&manifest);
    let now = now_ms();
    let mut task = TransferTask {
        id: format!("transfer-{}", uuid::Uuid::new_v4()),
        direction: "download".to_string(),
        copy_source: None,
        conflict_policy: None,
        name,
        progress: 0.0,
        status: "queued".to_string(),
        message: Some("等待下载目录".to_string()),
        speed: None,
        transferred_bytes: Some(0),
        total_bytes: Some(total),
        tab_id: Some(tab_id),
        profile_id: Some(tab.profile_id),
        session_type: Some(tab.session_type),
        endpoint: Some(endpoint),
        download_root: Some(local_directory),
        file_access_mode: Some(file_access_mode),
        target_type: Some("folder".to_string()),
        source_path: Some(remote_path),
        destination_path: Some(destination_root.to_string_lossy().into_owned()),
        partial_path: None,
        staging_path: None,
        source_identity: None,
        manifest: Some(manifest),
        resumable: true,
        retry_attempt: None,
        cleanup_pending: false,
        created_at: Some(now),
        updated_at: Some(now),
    };
    prepare_conflict_task(&mut task, conflict_policy)?;
    let task_id = enqueue_transfer(app, task, &worker).await?;
    Ok(task_id)
}

async fn transfer_creation_session(
    state: &crate::services::workspace::WorkspaceState,
    tab_id: &str,
) -> Result<(String, String, tokio::sync::mpsc::Sender<WorkerCmd>), AppError> {
    let worker = state
        .workers
        .read()
        .await
        .get(tab_id)
        .cloned()
        .ok_or_else(|| transfer_error("传输会话未连接"))?;
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(tab_id)
        .filter(|session| session.connected)
        .ok_or_else(|| transfer_error("传输会话未连接"))?;
    let endpoint = session
        .transfer_endpoint
        .clone()
        .ok_or_else(|| transfer_error("未能确认传输会话身份"))?;
    Ok((endpoint, session.file_access_mode.clone(), worker))
}

async fn enqueue_transfer(
    app: &AppHandle,
    task: TransferTask,
    scanned_worker: &tokio::sync::mpsc::Sender<WorkerCmd>,
) -> Result<String, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _lifecycle = state.transfer_lifecycle.lock().await;
    let tab_id = task.tab_id.as_deref().unwrap_or_default();
    let (endpoint, mode, worker) = transfer_creation_session(&state, tab_id).await?;
    if !worker.same_channel(scanned_worker)
        || task.endpoint.as_deref() != Some(&endpoint)
        || task.file_access_mode.as_deref() != Some(&mode)
    {
        return Err(transfer_error("准备传输时会话已改变，请重新创建任务"));
    }
    insert_and_start_transfer(app, task).await
}

// Caller holds transfer_lifecycle until the job is durable and started.
async fn insert_and_start_transfer(app: &AppHandle, task: TransferTask) -> Result<String, AppError> {
    insert_transfer_with_mode(app, task, TransferStart::Fresh).await
}

async fn insert_transfer_with_mode(app: &AppHandle, task: TransferTask, mode: TransferStart) -> Result<String, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    {
        let mut tasks = state.transfers.write().await;
        ensure_transfer_target_is_free(&tasks, &task)?;
        tasks.push(task.clone());
    }
    if let Err(error) = persist(app).await {
        state
            .transfers
            .write()
            .await
            .retain(|queued| queued.id != task.id);
        return Err(error);
    }
    emit_task(app, &task).await;
    start(app.clone(), task.id.clone(), mode).await?;
    Ok(task.id)
}
