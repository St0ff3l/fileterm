// 目录传输中单个文件条目的一次性执行：源身份校验 → 已完成跳过探测 →
// 断点计划 → 数据传输 → 大小校验 → 原子提交。
// 重试策略（瞬时退避/永久跳过）由 directory_execution.rs 的编排层负责。

/// 单个目录条目一次尝试的结果。
enum DirectoryEntryAttempt {
    /// 本次尝试完成传输并提交（rename/finalize 已执行）。
    Transferred,
    Skipped,
    /// 目标已存在且大小吻合，无需重传（断点恢复时的跳过路径）。
    AlreadyDone,
}

/// 执行一个目录条目的完整单次尝试：源身份校验 → 已完成跳过探测 →
/// 断点计划 → 数据传输 → 大小校验 → 原子提交。
///
/// 调用方负责瞬时/永久错误分类、重试退避与失败条目标记。
#[allow(clippy::too_many_arguments)]
async fn transfer_directory_entry_once(
    app: &AppHandle,
    transfer_id: &str,
    tab_id: &str,
    direction: &str,
    download_root: Option<&Path>,
    conflict_policy: Option<TransferConflictPolicy>,
    cancel: &CancellationToken,
    resume_requested: bool,
    sftp_concurrent_reads: bool,
    manifest: &mut TransferManifest,
    index: usize,
    current_transferred: u64,
    total_bytes: u64,
    throttler: &mut DirectoryTransferThrottler,
) -> Result<DirectoryEntryAttempt, AppError> {
    let entry = manifest.files[index].clone();
    if let Some(root) = download_root {
        check_download_file_parent(root, &entry.partial_path, true).await?;
        check_download_file_parent(root, &entry.destination_path, true).await?;
    }
    tracing::trace!(category = "transfer", scope = "transfer", %transfer_id, entry_index = index, "Directory transfer entry started");
    if skip_existing_transfer_target(
        app,
        tab_id,
        direction,
        &entry.destination_path,
        conflict_policy,
        cancel,
    )
    .await?
    {
        if direction == "upload" {
            remove_remote_transfer_file(app, tab_id, &entry.partial_path, Some(cancel)).await?;
        } else {
            remove_local_partial(&entry.partial_path).await?;
        }
        return Ok(DirectoryEntryAttempt::Skipped);
    }
    let current_identity = if direction == "upload" {
        stat_local_transfer_file_result(&entry.source_path)
            .await
            .map_err(|error| {
                transfer_error(format!(
                    "无法读取本地上传文件 {}: {error}",
                    entry.source_path
                ))
            })?
            .ok_or_else(|| {
                transfer_error(format!(
                    "上传源文件不存在或无法读取：{} ({})",
                    entry.relative_path, entry.source_path
                ))
            })?
    } else {
        let stat = worker_call_with_cancel(app, tab_id, cancel, |respond_to, token| {
            WorkerCmd::StatRemoteFile {
                path: entry.source_path.clone(),
                cancellation: token,
                respond_to,
            }
        })
        .await?
        .ok_or_else(|| {
            transfer_error(format!(
                "下载源文件不存在或无法读取：{}",
                entry.relative_path
            ))
        })?;
        TransferFileIdentity {
            size: stat.size,
            modified_at: stat.modified_at,
        }
    };
    if !same_transfer_identity(&current_identity, &entry.source_identity) {
        return Err(transfer_error(format!(
            "源文件已发生变化，不能继续目录断点：{}",
            entry.relative_path
        )));
    }

    if entry.status == "done" {
        let destination = if direction == "upload" {
            worker_call_with_cancel(app, tab_id, cancel, |respond_to, token| {
                WorkerCmd::StatRemoteFile {
                    path: entry.destination_path.clone(),
                    cancellation: token,
                    respond_to,
                }
            })
            .await?
            .map(|value| TransferFileIdentity {
                size: value.size,
                modified_at: value.modified_at,
            })
        } else {
            stat_local_transfer_file(&entry.destination_path).await
        };
        if destination
            .as_ref()
            .is_some_and(|value| value.size == entry.source_identity.size)
        {
            return Ok(DirectoryEntryAttempt::AlreadyDone);
        }
    }

    // The last durable batch may predate this file. Only adopt a pending checkpoint owned by this task.
    let is_fresh_entry = !resume_requested
        || (entry.status == "pending"
            && entry.transferred_bytes == 0
            && entry.partial_path
                != owned_checkpoint(&entry.destination_path, transfer_id, direction == "download"));
    let (upload_plan, offset) = if direction == "upload" {
        if is_fresh_entry {
            let upload_path = entry
                .staging_path
                .clone()
                .unwrap_or_else(|| entry.partial_path.clone());
            (
                RemoteUploadPlan {
                    upload_path,
                    resume_offset: 0,
                    partial_ready: false,
                },
                0,
            )
        } else {
            let plan = prepare_remote_upload(
                app,
                tab_id,
                &entry.partial_path,
                entry.staging_path.as_deref(),
                entry.source_identity.size,
                Some(cancel),
            )
            .await?;
            let offset = plan.resume_offset;
            (plan, offset)
        }
    } else {
        let offset = if is_fresh_entry {
            0
        } else {
            stat_local_transfer_file(&entry.partial_path)
                .await
                .map(|value| value.size)
                .unwrap_or(0)
        };
        (
            RemoteUploadPlan {
                upload_path: String::new(),
                resume_offset: offset,
                partial_ready: false,
            },
            offset,
        )
    };
    if offset > entry.source_identity.size {
        return Err(transfer_error(format!(
            "断点文件大于源文件：{}",
            entry.relative_path
        )));
    }

    manifest.files[index].status = "running".to_string();
    manifest.files[index].transferred_bytes = offset;

    let start_delivery = throttler.delivery_for_file_start();
    update_directory_manifest(
        app,
        transfer_id,
        manifest,
        DirectoryManifestPatch {
            changed_entry: Some(index),
            status: "running",
            message: Some(if offset > 0 {
                format!("{}（从 {offset} bytes 继续）", entry.relative_path)
            } else {
                entry.relative_path.clone()
            }),
            transferred: current_transferred.saturating_add(offset),
            total: total_bytes,
            delivery: start_delivery,
        },
    )
    .await?;

    if direction == "upload" {
        worker_data_call_with_cancel(app, tab_id, cancel, |respond_to, token| {
            WorkerCmd::UploadLocalFile {
                local_path: entry.source_path.clone(),
                source_size: entry.source_identity.size,
                remote_path: upload_plan.upload_path.clone(),
                resume_offset: offset,
                transfer_id: transfer_id.to_string(),
                cancel: token,
                verify_checksum: false,
                respond_to,
            }
        })
        .await?;
        // Check the staged size before committing for both SSH and FTP.
        let uploaded =
            stat_remote_transfer_size(app, tab_id, &upload_plan.upload_path, Some(cancel))
                .await?
                .ok_or_else(|| {
                    transfer_error(format!(
                        "传输校验失败：远端文件不存在：{}",
                        upload_plan.upload_path
                    ))
                })?;
        if uploaded != entry.source_identity.size {
            return Err(transfer_error(format!(
                "传输校验失败：{} 实际 {uploaded} 字节，期望 {}",
                entry.relative_path, entry.source_identity.size
            )));
        }
    } else {
        let root = download_root.ok_or_else(|| transfer_error("缺少本地下载根目录"))?;
        check_download_file_parent(root, &entry.partial_path, true).await?;
        worker_data_call_with_cancel(app, tab_id, cancel, |respond_to, token| {
            WorkerCmd::DownloadRemoteFile {
                sftp_concurrent_reads,
                remote_path: entry.source_path.clone(),
                local_path: entry.partial_path.clone(),
                resume_offset: offset,
                transfer_id: transfer_id.to_string(),
                cancel: token,
                verify_checksum: false,
                respond_to,
            }
        })
        .await?;
    }
    if let Some(root) = download_root {
        check_download_file_parent(root, &entry.partial_path, true).await?;
        check_download_file_parent(root, &entry.destination_path, true).await?;
    }
    if cancel.is_cancelled() {
        // 消息内容无关紧要：调用方在分类前先检查取消令牌并静默返回。
        return Err(transfer_error("transfer canceled"));
    }

    tracing::info!(category = "transfer", scope = "transfer", %transfer_id, entry_index = index, stage = "size-verification", "Transfer stage started");
    let completed_size = if direction == "upload" {
        entry.source_identity.size
    } else {
        stat_local_transfer_file(&entry.partial_path)
            .await
            .map(|value| value.size)
            .unwrap_or(0)
    };
    if completed_size != entry.source_identity.size {
        return Err(transfer_error(format!(
            "传输校验失败：{} 断点大小为 {completed_size}，期望 {}",
            entry.relative_path, entry.source_identity.size
        )));
    }

    tracing::info!(category = "transfer", scope = "transfer", %transfer_id, entry_index = index, stage = "size-verification", actual_bytes = completed_size, "Transfer stage completed");
    tracing::info!(category = "transfer", scope = "transfer", %transfer_id, entry_index = index, stage = "commit", "Transfer stage started");
    let committed = if direction == "upload" {
        if let Some(policy) = conflict_policy {
            commit_remote_transfer(
                app,
                tab_id,
                &entry.partial_path,
                &entry.destination_path,
                policy,
            )
            .await?
        } else {
            finalize_remote_upload(
                app,
                tab_id,
                RemoteUploadFinalize {
                    partial_path: &entry.partial_path,
                    staging_path: entry.staging_path.as_deref(),
                    destination_path: &entry.destination_path,
                    source_size: entry.source_identity.size,
                    partial_ready: upload_plan.partial_ready,
                },
                Some(cancel),
            )
            .await?;
            true
        }
    } else {
        commit_local_transfer(
            Path::new(&entry.partial_path),
            Path::new(&entry.destination_path),
            conflict_policy,
        )
        .await?
    };
    tracing::info!(category = "transfer", scope = "transfer", %transfer_id, entry_index = index, stage = "commit", committed, "Transfer stage completed");
    if !committed {
        if direction == "upload" {
            remove_remote_transfer_file(app, tab_id, &entry.partial_path, None).await?;
        } else {
            remove_local_partial(&entry.partial_path).await?;
        }
    }

    Ok(if committed {
        DirectoryEntryAttempt::Transferred
    } else {
        DirectoryEntryAttempt::Skipped
    })
}
