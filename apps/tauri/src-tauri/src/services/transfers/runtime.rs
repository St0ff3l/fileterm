#[derive(Default)]
pub(crate) struct TransferJournalState {
    revision: Option<String>,
    retry_pending: bool,
}

pub async fn ensure_loaded(app: &AppHandle) -> Result<(), AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let mut loaded = state.transfer_journal_loaded.lock().await;
    if *loaded {
        return Ok(());
    }
    let mut journal = state.transfer_journal_write.lock().await;
    let root = crate::storage::storage_root(app)?;
    let (tasks, version) = tokio::task::spawn_blocking(move || journal::load(&root))
        .await
        .map_err(|error| AppError::Storage(error.to_string()))??;
    *state.transfers.write().await = tasks;
    journal.revision = Some(version);
    drop(journal);
    *loaded = true;
    drop(loaded);
    // `retry_pending_local_cleanup` updates the now-loaded journal through the
    // normal patch path. Box this one-time continuation so the compiler does
    // not have to construct a recursively sized future for the fast-path
    // `ensure_loaded` call inside that patch path.
    Box::pin(retry_pending_local_cleanup(app)).await
}

pub async fn list(app: &AppHandle) -> Result<Vec<TransferTask>, AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let transfers = state
        .transfers
        .read()
        .await
        .iter()
        .map(TransferTask::to_ui_task)
        .collect();
    Ok(transfers)
}

async fn persist(app: &AppHandle) -> Result<(), AppError> {
    persist_if_needed(app, true).await
}

async fn persist_if_needed(app: &AppHandle, changed: bool) -> Result<(), AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let mut journal = state.transfer_journal_write.clone().lock_owned().await;
    if !changed && !journal.retry_pending {
        return Ok(());
    }
    journal.retry_pending = true;
    let transfers = state.transfers.clone();
    let root = crate::storage::storage_root(app)?;
    tokio::task::spawn_blocking(move || {
        let expected = journal
            .revision
            .as_ref()
            .ok_or_else(|| transfer_error("传输记录尚未加载"))?;
        let snapshot = {
            let mut tasks = transfers.blocking_write();
            prune_transfer_history(&mut tasks);
            journal::snapshot(&mut tasks)
        };
        match journal::save(&root, expected, &snapshot) {
            Ok(next) => {
                journal.revision = Some(next);
                journal.retry_pending = false;
                Ok(())
            }
            Err(error) => {
                // A rolled-back batch must stay eligible for the next checkpoint.
                for task in transfers.blocking_write().iter_mut() {
                    if let Some(manifest) = &mut task.manifest {
                        if !matches!(manifest.storage, ManifestStorage::Deferred { .. }) {
                            manifest.storage = ManifestStorage::New;
                        }
                    }
                }
                Err(error)
            }
        }
    })
    .await
    .map_err(|error| AppError::Storage(error.to_string()))?
}

// Transfer progress belongs to the main workspace window. Keep it separate
// from workspace snapshots so standalone editors do not rehydrate while a
// background upload or download advances.
async fn emit_task(app: &AppHandle, task: &TransferTask) {
    let _ = app.emit_to(
        EventTarget::webview_window("main"),
        "transfer:update",
        task.to_ui_task(),
    );
}

#[derive(Clone, Copy)]
enum PatchDelivery {
    Silent,
    Event,
    PersistedEvent,
}

async fn patch_task_inner(
    app: &AppHandle,
    transfer_id: &str,
    patch: impl FnOnce(&mut TransferTask),
    delivery: PatchDelivery,
    execution_result: bool,
) -> Result<Option<TransferTask>, AppError> {
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    // Silent 路径只更新内存状态，不需要事件载荷；跳过克隆可避免目录传输
    // 期间对含数万条目 manifest 的反复深拷贝（每次高达数十 MB）。
    let should_publish = !matches!(delivery, PatchDelivery::Silent);
    let task = {
        let mut tasks = state.transfers.write().await;
        let Some(task) = tasks.iter_mut().find(|task| task.id == transfer_id) else {
            return Ok(None);
        };
        patch(task);
        task.updated_at = Some(now_ms());
        should_publish.then(|| {
            if execution_result {
                task.clone()
            } else {
                task.to_ui_task()
            }
        })
    };
    if matches!(delivery, PatchDelivery::PersistedEvent) {
        persist(app).await?;
    }
    if let Some(task) = task.as_ref() {
        emit_task(app, task).await;
    }
    Ok(task)
}

pub async fn report_progress(app: &AppHandle, transfer_id: &str, transferred: u64, total: u64) {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let should_emit = {
        let mut last_events = state.transfer_last_event.lock().await;
        let now = std::time::Instant::now();
        let should_emit = progress_event_due(last_events.get(transfer_id).copied(), now);
        if should_emit {
            last_events.insert(transfer_id.to_string(), now);
        }
        should_emit
    };
    if !should_emit {
        return;
    }
    let speed = {
        let now = std::time::Instant::now();
        let mut samples = state.transfer_progress_samples.lock().await;
        match samples.get_mut(transfer_id) {
            Some(sample)
                if transferred >= sample.bytes
                    && now.saturating_duration_since(sample.sampled_at)
                        >= SPEED_SAMPLE_INTERVAL =>
            {
                let elapsed = now
                    .saturating_duration_since(sample.sampled_at)
                    .as_secs_f64();
                let bytes_per_second = (transferred - sample.bytes) as f64 / elapsed;
                sample.bytes = transferred;
                sample.sampled_at = now;
                format_transfer_speed(bytes_per_second)
            }
            Some(sample) if transferred < sample.bytes => {
                sample.bytes = transferred;
                sample.sampled_at = now;
                None
            }
            Some(_) => None,
            None => {
                samples.insert(
                    transfer_id.to_string(),
                    crate::services::workspace::TransferProgressSample {
                        bytes: transferred,
                        sampled_at: now,
                    },
                );
                None
            }
        }
    };
    let _ = patch_task(
        app,
        transfer_id,
        |task| apply_transfer_progress(task, transferred, total, speed),
        PatchDelivery::Event,
    )
    .await;
}

fn apply_transfer_progress(task: &mut TransferTask, transferred: u64, total: u64, speed: Option<String>) {
    if !matches!(task.status.as_str(), "running" | "verifying" | "finalizing") {
        return;
    }
    let status_has_advanced = matches!(task.status.as_str(), "verifying" | "finalizing");
    let (aggregate_transferred, aggregate_total) = if let Some(manifest) =
        task.manifest.as_mut().filter(|_| task.direction != "copy")
    {
        if let Some(index) = manifest.files.iter().position(|entry| entry.status == "running") {
            let entry = manifest.file_mut(index);
            entry.transferred_bytes = transferred.min(entry.source_identity.size);
        }
        manifest_totals(manifest)
    } else {
        (transferred, total)
    };
    if !status_has_advanced {
        task.status = "running".to_string();
    }
    task.transferred_bytes = Some(aggregate_transferred);
    task.total_bytes = Some(aggregate_total);
    task.progress = if aggregate_total == 0 {
        99.0
    } else {
        ((aggregate_transferred as f64 / aggregate_total as f64) * 100.0).min(99.0)
    };
    if !status_has_advanced && task.manifest.is_none() {
        task.message = Some(
            task.partial_path
                .clone()
                .unwrap_or_else(|| task.name.clone()),
        );
    }
    if !status_has_advanced {
        if let Some(speed) = speed {
            task.speed = Some(speed);
        }
    }
    task.resumable = true;
}

pub(crate) async fn worker_call<T>(
    app: &AppHandle,
    tab_id: &str,
    make_command: impl FnOnce(oneshot::Sender<Result<T, String>>, CancellationToken) -> WorkerCmd,
) -> Result<T, AppError> {
    worker_call_with_timeout(
        app,
        tab_id,
        TRANSFER_WORKER_CONTROL_TIMEOUT,
        None,
        make_command,
    )
    .await
}

pub(crate) async fn worker_call_with_cancel<T>(
    app: &AppHandle,
    tab_id: &str,
    cancellation: &CancellationToken,
    make_command: impl FnOnce(oneshot::Sender<Result<T, String>>, CancellationToken) -> WorkerCmd,
) -> Result<T, AppError> {
    worker_call_with_timeout(
        app,
        tab_id,
        TRANSFER_WORKER_CONTROL_TIMEOUT,
        Some(cancellation.clone()),
        make_command,
    )
    .await
}

pub(crate) async fn worker_data_call_with_cancel<T>(
    app: &AppHandle,
    tab_id: &str,
    cancellation: &CancellationToken,
    make_command: impl FnOnce(oneshot::Sender<Result<T, String>>, CancellationToken) -> WorkerCmd,
) -> Result<T, AppError> {
    worker_call_with_timeout(
        app,
        tab_id,
        TRANSFER_WORKER_DATA_TIMEOUT,
        Some(cancellation.clone()),
        make_command,
    )
    .await
}

async fn worker_call_with_timeout<T>(
    app: &AppHandle,
    tab_id: &str,
    response_timeout: Duration,
    cancellation: Option<CancellationToken>,
    make_command: impl FnOnce(oneshot::Sender<Result<T, String>>, CancellationToken) -> WorkerCmd,
) -> Result<T, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let sender = state
        .workers
        .read()
        .await
        .get(tab_id)
        .cloned()
        .ok_or_else(|| transfer_error("传输会话未连接"))?;
    dispatch_worker_command(sender, response_timeout, cancellation, make_command).await
}

async fn dispatch_worker_command<T>(
    sender: tokio::sync::mpsc::Sender<WorkerCmd>,
    response_timeout: Duration,
    cancellation: Option<CancellationToken>,
    make_command: impl FnOnce(oneshot::Sender<Result<T, String>>, CancellationToken) -> WorkerCmd,
) -> Result<T, AppError> {
    let (respond_to, result) = oneshot::channel();
    // Operation timeouts must stop the worker without marking the whole run
    // as user-canceled, otherwise its error never reaches fail_if_running.
    let cancellation = cancellation
        .map(|parent| parent.child_token())
        .unwrap_or_default();
    let _cancel_on_drop = cancellation.clone().drop_guard();
    let command = make_command(respond_to, cancellation.clone());
    let send_result = tokio::select! {
        biased;
        _ = cancellation.cancelled() => return Err(transfer_error("传输已取消")),
        result = tokio::time::timeout(TRANSFER_WORKER_SEND_TIMEOUT, sender.send(command)) => result,
    };
    match send_result {
        Ok(Ok(())) => {}
        Ok(Err(_)) => return Err(transfer_error("传输会话已关闭")),
        Err(_) => {
            cancellation.cancel();
            return Err(transfer_error("传输操作发送超时"));
        }
    }

    let response = tokio::select! {
        biased;
        _ = cancellation.cancelled() => return Err(transfer_error("传输已取消")),
        result = tokio::time::timeout(response_timeout, result) => result,
    };
    let response = match response {
        Ok(Ok(response)) => response,
        Ok(Err(_)) => return Err(transfer_error("传输会话未返回结果")),
        Err(_) => {
            cancellation.cancel();
            return Err(transfer_error("传输操作响应超时，后台操作已取消"));
        }
    };
    response.map_err(transfer_error)
}

// Most patches need only the UI projection. Only starting execution needs
// the durable manifest; progress updates never clone that collection.
async fn patch_task(
    app: &AppHandle,
    transfer_id: &str,
    patch: impl FnOnce(&mut TransferTask),
    delivery: PatchDelivery,
) -> Result<Option<TransferTask>, AppError> {
    patch_task_inner(app, transfer_id, patch, delivery, false).await
}

pub(crate) async fn mark_sha256_verifying(app: &AppHandle, transfer_id: &str) {
    if let Err(error) = patch_task(
        app,
        transfer_id,
        |task| {
            if !apply_sha256_verifying(task) {
                tracing::debug!(category = "transfer", scope = "transfer", %transfer_id, status = %task.status, "Ignored late SHA-256 verification update");
            }
        },
        PatchDelivery::Event,
    )
    .await
    {
        tracing::warn!(category = "transfer", scope = "transfer", %transfer_id, %error, "Unable to publish SHA-256 verification status");
    }
}

async fn patch_task_for_execution(
    app: &AppHandle,
    transfer_id: &str,
    patch: impl FnOnce(&mut TransferTask),
    delivery: PatchDelivery,
) -> Result<Option<TransferTask>, AppError> {
    patch_task_inner(app, transfer_id, patch, delivery, true).await
}

fn apply_sha256_verifying(task: &mut TransferTask) -> bool {
    if !matches!(task.status.as_str(), "running" | "verifying") {
        return false;
    }
    task.status = "verifying".to_string();
    task.message = Some("正在校验 SHA-256...".to_string());
    task.speed = None;
    true
}
