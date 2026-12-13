async fn read_file<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    path: &str,
    encoding: &str,
    max_bytes: usize,
) -> Result<String, String> {
    if let Ok(size) = ftp.size(path).await {
        crate::sessions::file_read::check_size(size, max_bytes)?;
    }
    let mut stream = ftp
        .retr_as_stream(path)
        .await
        .map_err(|error| error.to_string())?;
    let bytes = crate::sessions::file_read::read_bounded(&mut stream, max_bytes)
        .await
        .map_err(|error| format!("FTP connection closed after incomplete read: {error}"))?;
    ftp.finalize_retr_stream(stream)
        .await
        .map_err(|error| error.to_string())?;
    decode_bytes(&bytes, encoding)
}

async fn stage_editor_write<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    path: &str,
    content: &str,
    encoding: &str,
) -> Result<String, String> {
    let bytes = encode_text(content, encoding)?;
    ensure_dir(ftp, &parent_remote_path(path)).await?;
    let entries = list_files(ftp, &parent_remote_path(path)).await?;
    let destination = entries
        .iter()
        .find(|entry| entry["path"].as_str() == Some(path));
    if destination.is_some_and(|entry| entry["isSymlink"] == true || entry["type"] != "file") {
        return Err("FTP 编辑保存只支持普通文件，已阻止替换目录或符号链接".into());
    }
    let mode = destination
        .and_then(|entry| entry["permission"].as_str())
        .and_then(editor_file_mode);
    let staging = format!("{path}.fileterm-edit-{}", uuid::Uuid::new_v4());
    let uploaded = async {
        if mode.is_some() {
            let empty = ftp
                .put_with_stream(&staging)
                .await
                .map_err(|error| error.to_string())?;
            ftp.finalize_put_stream(empty)
                .await
                .map_err(|error| error.to_string())?;
            chmod_file(ftp, &staging, "600").await?;
        }
        let mut stream = ftp
            .put_with_stream(&staging)
            .await
            .map_err(|error| error.to_string())?;
        stream
            .write_all(&bytes)
            .await
            .map_err(|error| error.to_string())?;
        ftp.finalize_put_stream(stream)
            .await
            .map_err(|error| error.to_string())
    }
    .await;
    uploaded.map_err(|error| format!("FTP connection closed after failed editor upload; staging retained at {staging}: {error}"))?;
    let size = ftp
        .size(&staging)
        .await
        .map_err(|error| error.to_string())?;
    if size != bytes.len() {
        return Err("FTP 编辑临时文件大小校验失败，原文件未修改".into());
    }
    if let Some(owner_group) = destination
        .and_then(|entry| entry["ownerGroup"].as_str())
        .filter(|owner_group| !owner_group.is_empty())
    {
        let staged_entries = list_files(ftp, &parent_remote_path(path)).await?;
        let staged_owner_group = staged_entries
            .iter()
            .find(|entry| entry["path"].as_str() == Some(&staging))
            .and_then(|entry| entry["ownerGroup"].as_str());
        // FTP cannot portably preserve another owner/group during replacement.
        if staged_owner_group != Some(owner_group) {
            return Err(format!(
                "FTP 无法保留原文件属主或组，已停止替换，原文件未修改；临时文件：{staging}"
            ));
        }
    }
    if let Some(mode) = mode {
        chmod_file(ftp, &staging, &format!("{mode:o}")).await?;
    }
    Ok(staging)
}

fn editor_file_mode(permission: &str) -> Option<u32> {
    let bits = permission.as_bytes().get(1..10)?;
    let mut mode = 0;
    for (index, &bit) in bits.iter().enumerate() {
        match bit {
            b'-' | b'S' | b'T' => {}
            b'r' | b'w' | b'x' | b's' | b't' => mode |= 1 << (8 - index),
            _ => return None,
        }
        if matches!(bit, b's' | b'S') {
            mode |= if index == 2 {
                0o4000
            } else if index == 5 {
                0o2000
            } else {
                return None;
            };
        }
        if matches!(bit, b't' | b'T') {
            if index != 8 {
                return None;
            }
            mode |= 0o1000;
        }
    }
    Some(mode)
}

async fn ensure_dir<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    path: &str,
) -> Result<(), String> {
    let mut current = String::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        current.push('/');
        current.push_str(part);
        match ftp.mkdir(&current).await {
            Ok(()) => {}
            Err(error) if is_ftp_existing_path(&error) => {}
            Err(error @ FtpError::UnexpectedResponse(_)) => {
                // Xlight returns 521 for existing directories, without an "exists" message.
                let previous = ftp
                    .pwd()
                    .await
                    .map_err(|probe| format!("FTP MKD path={current:?}: {error}; PWD: {probe}"))?;
                ftp.cwd(&current).await.map_err(|probe| {
                    format!("FTP MKD path={current:?}: {error}; CWD verification: {probe}")
                })?;
                ftp.cwd(&previous)
                    .await
                    .map_err(|restore| format!("FTP CWD restore path={previous:?}: {restore}"))?;
            }
            Err(error) => return Err(format!("FTP MKD path={current:?}: {error}")),
        }
    }
    Ok(())
}

async fn delete_path<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    path: &str,
    target_type: &str,
    target_is_symlink: bool,
    depth: usize,
    visited: &mut HashSet<String>,
    entries: &mut usize,
) -> Result<(), String> {
    *entries = entries.saturating_add(1);
    if *entries > MAX_FTP_DELETE_ENTRIES {
        return Err(format!(
            "FTP 目录删除超过 {} 个条目，已停止以保护远端文件",
            MAX_FTP_DELETE_ENTRIES
        ));
    }
    if depth == 0 {
        let files = list_files(ftp, &parent_remote_path(path)).await?;
        crate::commands::verify_delete_entry(&files, path, target_type, target_is_symlink)
            .map_err(|e| e.to_string())?;
    }
    if target_is_symlink || target_type != "folder" {
        return ftp.rm(path).await.map_err(|error| error.to_string());
    }
    if depth >= MAX_FTP_DELETE_DEPTH {
        return Err(format!(
            "FTP 目录删除超过 {} 层，已停止以保护远端文件",
            MAX_FTP_DELETE_DEPTH
        ));
    }
    if !visited.insert(path.to_string()) {
        return Err(format!("FTP 目录删除检测到循环路径：{path}"));
    }
    let children = list_files(ftp, path).await?;
    for child in children
        .into_iter()
        .filter(|child| child.get("name").and_then(Value::as_str) != Some(".."))
    {
        let name = child["name"].as_str().unwrap_or_default();
        if name.is_empty()
            || name == "."
            || name.contains(['/', '\\', '\r', '\n', '\0'])
            || name.ends_with(':')
        {
            return Err("FTP 删除中止：目录条目名称无效".into());
        }
        let child_path = join_remote_path(path, name);
        let child_type = child.get("type").and_then(Value::as_str).unwrap_or("file");
        let child_is_symlink = child
            .get("isSymlink")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Box::pin(delete_path(
            ftp,
            &child_path,
            child_type,
            child_is_symlink,
            depth + 1,
            visited,
            entries,
        ))
        .await?;
    }
    ftp.rmdir(path).await.map_err(|error| error.to_string())
}

async fn stat_file<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    path: &str,
) -> Result<Option<TransferFileStat>, String> {
    match ftp.size(path).await {
        Ok(size) => Ok(Some(TransferFileStat {
            size: size as u64,
            modified_at: None,
        })),
        Err(error) if is_ftp_file_not_found(&error) => Ok(None),
        Err(error) if is_unsupported_ftp_command(&error.to_string()) => {
            match ftp_path_listing_entry(ftp, path)
                .await
                .map_err(|probe| format!("FTP SIZE path={path:?}: {error}; {probe}"))?
            {
                Some(entry) => Ok(Some(TransferFileStat {
                    size: entry.entry.size() as u64,
                    modified_at: None,
                })),
                None => Ok(None),
            }
        }
        Err(error) => {
            if ftp_path_is_missing(ftp, path, &error)
                .await
                .map_err(|probe| format!("FTP SIZE path={path:?}: {error}; {probe}"))?
            {
                Ok(None)
            } else {
                Err(format!("FTP SIZE path={path:?}: {error}"))
            }
        }
    }
}

#[allow(clippy::too_many_arguments)] // Resume, cancellation, and progress controls are protocol-level inputs.
async fn upload_file<T: TokioTlsStream + Send + 'static>(
    ftp: &mut ImplAsyncFtpStream<T>,
    local_path: &str,
    total: u64,
    remote_path: &str,
    resume_offset: u64,
    transfer_id: &str,
    cancel: tokio_util::sync::CancellationToken,
    app: Option<&AppHandle>,
    io_timeout: Duration,
) -> Result<String, String> {
    ftp_io_with_timeout(
        io_timeout,
        "upload parent directory",
        ensure_dir(ftp, &parent_remote_path(remote_path)),
    )
    .await?;
    let mut buffer = vec![0_u8; crate::sessions::TRANSFER_IO_BUFFER_BYTES];
    let mut attempt_offset = resume_offset;
    let mut rebuilt_from_zero = false;

    loop {
        let mut local = crate::sessions::upload_source::UploadSource::open(
            local_path,
            total,
            attempt_offset,
            &cancel,
        )
        .await?;
        if attempt_offset > 0 {
            let mut checkpoint = ftp_io_with_timeout(
                io_timeout,
                "open upload checkpoint",
                ftp.retr_as_stream(remote_path),
            )
            .await?;
            crate::sessions::upload_source::verify_resume_prefix(
                &mut checkpoint,
                attempt_offset,
                &local.hash(),
                &cancel,
                io_timeout,
            )
            .await?;
            ftp_io_with_timeout(
                io_timeout,
                "finish upload checkpoint",
                ftp.finalize_retr_stream(checkpoint),
            )
            .await?;
            if attempt_offset == total {
                return Ok(local.hash());
            }
        }
        let mut stream = if attempt_offset > 0 {
            match ftp_io_with_timeout(
                io_timeout,
                "open append stream",
                ftp.append_with_stream(remote_path),
            )
            .await
            {
                Ok(stream) => stream,
                Err(append_error) => {
                    ftp_io_with_timeout(
                        io_timeout,
                        "prepare resumed upload",
                        ftp.resume_transfer(attempt_offset as usize),
                    )
                    .await
                    .map_err(|rest_error| {
                        format!("FTP 续传失败：APPE={append_error}；REST={rest_error}")
                    })?;
                    ftp_io_with_timeout(
                        io_timeout,
                        "open resumed upload",
                        ftp.put_with_stream(remote_path),
                    )
                    .await
                    .map_err(|stor_error| {
                        format!("FTP 续传失败：APPE={append_error}；REST+STOR={stor_error}")
                    })?
                }
            }
        } else {
            ftp_io_with_timeout(
                io_timeout,
                "open upload stream",
                ftp.put_with_stream(remote_path),
            )
            .await
            .map_err(|error| error.to_string())?
        };
        let mut transferred = attempt_offset;
        if let Some(app) = app {
            crate::services::transfers::report_progress(app, transfer_id, transferred, total).await;
        }
        loop {
            let count = tokio::select! {
                _ = cancel.cancelled() => { let _ = timeout(io_timeout, ftp.abort(stream)).await; return Err(TRANSFER_CANCELED.to_string()); }
                result = ftp_io_with_timeout(io_timeout, "read local upload", local.read(&mut buffer, &cancel)) => result?,
            };
            if count == 0 {
                break;
            }
            tokio::select! {
                _ = cancel.cancelled() => { let _ = timeout(io_timeout, ftp.abort(stream)).await; return Err(TRANSFER_CANCELED.to_string()); }
                result = ftp_io_with_timeout(io_timeout, "write FTP upload", stream.write_all(&buffer[..count])) => result?,
            }
            transferred += count as u64;
            if let Some(app) = app {
                crate::services::transfers::report_progress(app, transfer_id, transferred, total)
                    .await;
            }
        }
        ftp_io_with_timeout(
            io_timeout,
            "finalize upload",
            ftp.finalize_put_stream(stream),
        )
        .await?;

        let uploaded_size = ftp_io_with_timeout(io_timeout, "verify uploaded size", async {
            stat_file(ftp, remote_path)
                .await?
                .map(|stat| stat.size)
                .ok_or_else(|| format!("FTP 上传后远端文件不存在: {remote_path:?}"))
        })
        .await
        .map_err(|error| format!("FTP 上传后无法校验断点大小: {error}"))?;
        if uploaded_size == total {
            return Ok(local.hash());
        }
        if attempt_offset == 0 || rebuilt_from_zero {
            return Err(format!(
                "FTP 上传校验失败：远端 {uploaded_size} bytes，期望 {total}"
            ));
        }

        ftp_io_with_timeout(
            io_timeout,
            "remove invalid resumed upload",
            ftp.rm(remote_path),
        )
        .await
        .map_err(|error| format!("FTP 续传结果不可信，且无法删除断点: {error}"))?;
        attempt_offset = 0;
        rebuilt_from_zero = true;
    }
}

#[allow(clippy::too_many_arguments)] // Resume, cancellation, and progress controls are protocol-level inputs.
async fn download_file<T: TokioTlsStream + Send + 'static>(
    ftp: &mut ImplAsyncFtpStream<T>,
    remote_path: &str,
    local_path: &str,
    resume_offset: u64,
    transfer_id: &str,
    cancel: tokio_util::sync::CancellationToken,
    app: &AppHandle,
    io_timeout: Duration,
) -> Result<(), String> {
    let total = ftp_io_with_timeout(io_timeout, "read download size", ftp.size(remote_path))
        .await
        .map_err(|error| error.to_string())? as u64;
    if resume_offset > total {
        return Err("FTP 下载断点大于源文件".to_string());
    }
    let mut local = crate::sessions::transfer_file_safety::open_local_download_checkpoint(
        local_path,
        resume_offset,
    )
    .await?;
    local
        .seek(std::io::SeekFrom::Start(resume_offset))
        .await
        .map_err(|error| error.to_string())?;
    if resume_offset > 0 {
        ftp_io_with_timeout(
            io_timeout,
            "prepare resumed download",
            ftp.resume_transfer(resume_offset as usize),
        )
        .await
        .map_err(|error| error.to_string())?;
    }
    let mut stream = ftp_io_with_timeout(
        io_timeout,
        "open download stream",
        ftp.retr_as_stream(remote_path),
    )
    .await
    .map_err(|error| error.to_string())?;
    let mut buffer = vec![0_u8; crate::sessions::TRANSFER_IO_BUFFER_BYTES];
    let mut transferred = resume_offset;
    crate::services::transfers::report_progress(app, transfer_id, transferred, total).await;
    loop {
        let count = tokio::select! {
            _ = cancel.cancelled() => { let _ = timeout(io_timeout, ftp.abort(stream)).await; return Err(TRANSFER_CANCELED.to_string()); }
            result = ftp_io_with_timeout(io_timeout, "read FTP download", stream.read(&mut buffer)) => result?,
        };
        if count == 0 {
            break;
        }
        tokio::select! {
            _ = cancel.cancelled() => { let _ = timeout(io_timeout, ftp.abort(stream)).await; return Err(TRANSFER_CANCELED.to_string()); }
            result = ftp_io_with_timeout(io_timeout, "write local download", local.write_all(&buffer[..count])) => result?,
        }
        transferred += count as u64;
        crate::services::transfers::report_progress(app, transfer_id, transferred, total).await;
    }
    ftp_io_with_timeout(
        io_timeout,
        "finalize download",
        ftp.finalize_retr_stream(stream),
    )
    .await
}

async fn replace_file<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    partial: &str,
    destination: &str,
) -> Result<(), String> {
    replace_file_with_policy(ftp, partial, destination, None)
        .await
        .map(|_| ())
}

async fn replace_file_with_policy<T: TokioTlsStream + Send>(
    ftp: &mut ImplAsyncFtpStream<T>,
    partial: &str,
    destination: &str,
    replace_existing: Option<bool>,
) -> Result<bool, String> {
    if let Some(replace) = replace_existing {
        let entries = list_files(ftp, &parent_remote_path(destination)).await?;
        let entry = |path: &str| {
            entries
                .iter()
                .find(|entry| entry["path"].as_str() == Some(path))
        };
        let regular = |entry: &Value| entry["type"] == "file" && entry["isSymlink"] != true;
        if !entry(partial).is_some_and(regular) {
            return Err("提交断点不是普通文件".into());
        }
        if let Some(target) = entry(destination) {
            if !replace {
                return Ok(false);
            }
            if !regular(target) {
                return Err("目标不是普通文件，拒绝覆盖".into());
            }
        }
    }
    if replace_existing == Some(false) {
        ftp.rename(partial, destination)
            .await
            .map_err(|error| error.to_string())?;
        return Ok(true);
    }
    let backup = crate::sessions::transfer_file_safety::remote_backup_path(destination);
    let moved_destination = match ftp.rename(destination, backup.as_str()).await {
        Ok(()) => true,
        Err(rename_error) => match stat_file(ftp, destination).await {
            Ok(Some(_)) => {
                return Err(format!(
                    "FTP 无法备份现有目标文件，已保留断点：{rename_error}"
                ));
            }
            Ok(None) => false,
            Err(size_error) => {
                return Err(format!(
                    "FTP 无法确认目标文件是否存在，为避免覆盖现有文件已保留断点：{rename_error}；检查失败：{size_error}"
                ));
            }
        },
    };
    if let Err(error) = ftp.rename(partial, destination).await {
        if moved_destination {
            if let Err(rollback_error) = ftp.rename(backup.as_str(), destination).await {
                return Err(format!(
                    "FTP 文件替换失败，旧文件保留在 {backup}：{error}；回滚失败：{rollback_error}"
                ));
            }
        }
        return Err(format!("FTP 文件替换失败，断点已保留：{error}"));
    }
    if moved_destination {
        let _ = ftp.rm(backup).await;
    }
    Ok(true)
}

fn parent_remote_path(path: &str) -> String {
    let path = path.trim_end_matches('/');
    match path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => path[..index].to_string(),
    }
}

fn join_remote_path(directory: &str, name: &str) -> String {
    if directory == "/" || directory.is_empty() {
        format!("/{name}")
    } else {
        format!("{}/{name}", directory.trim_end_matches('/'))
    }
}

fn format_bytes(bytes: u64) -> String {
    // 统一使用 SI 单位（1000 进制），与 ssh.rs::format_bytes 和
    // local_files.rs::format_size 保持一致；同一文件在 SFTP / FTP / 本地
    // 三个视图下显示的大小必须一致，否则用户会认为是不同文件。
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

async fn relay_ftp_file<T: TokioTlsStream + Send + 'static>(
    ftp: &mut ImplAsyncFtpStream<T>,
    request: crate::sessions::relay_io::RelayRequest,
    stream: &mut tokio::io::DuplexStream,
    cancel: &tokio_util::sync::CancellationToken,
    io_timeout: Duration,
) -> Result<(), String> {
    use crate::sessions::relay_io::copy_exact;
    if request.upload {
        ftp_io_with_timeout(
            io_timeout,
            "relay parent",
            ensure_dir(ftp, &parent_remote_path(&request.path)),
        )
        .await?;
        let mut remote = if request.offset > 0 {
            // APPE preserves the verified prefix; never silently fall back to truncating STOR.
            ftp_io_with_timeout(
                io_timeout,
                "relay append",
                ftp.append_with_stream(&request.path),
            )
            .await?
        } else {
            ftp_io_with_timeout(
                io_timeout,
                "relay upload",
                ftp.put_with_stream(&request.path),
            )
            .await?
        };
        copy_exact(stream, &mut remote, request.length, cancel, io_timeout).await?;
        ftp_io_with_timeout(
            io_timeout,
            "relay upload close",
            ftp.finalize_put_stream(remote),
        )
        .await
    } else {
        let total =
            ftp_io_with_timeout(io_timeout, "relay size", ftp.size(&request.path)).await? as u64;
        if request.offset > 0 {
            let offset = usize::try_from(request.offset).map_err(|_| "FTP offset 超出范围")?;
            ftp_io_with_timeout(io_timeout, "relay offset", ftp.resume_transfer(offset)).await?;
        }
        let mut remote = ftp_io_with_timeout(
            io_timeout,
            "relay download",
            ftp.retr_as_stream(&request.path),
        )
        .await?;
        copy_exact(&mut remote, stream, request.length, cancel, io_timeout).await?;
        stream.shutdown().await.map_err(|e| e.to_string())?;
        // Prefix verification deliberately stops before EOF. Closing this dedicated
        // connection avoids leaving a partial RETR reply on the browsing connection.
        if request.offset + request.length == total {
            ftp_io_with_timeout(
                io_timeout,
                "relay download close",
                ftp.finalize_retr_stream(remote),
            )
            .await
        } else {
            drop(remote);
            Ok(())
        }
    }
}
