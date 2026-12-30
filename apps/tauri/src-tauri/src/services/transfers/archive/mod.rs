use super::*;
use russh::ChannelMsg;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::io::SyncIoBridge;
mod codec;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Options {
    paths: Vec<String>,
    gzip: bool,
}

pub(super) struct Job {
    worker: tokio::sync::mpsc::Sender<WorkerCmd>,
    upload: bool,
    gzip: bool,
    local: PathBuf,
    remote: String,
    names: Vec<String>,
}

pub(crate) async fn queue(
    app: &AppHandle,
    tab: String,
    upload: bool,
    first: String,
    dest: String,
    options: Value,
) -> Result<(), AppError> {
    let Options { paths, gzip } =
        serde_json::from_value(options).map_err(|_| transfer_error("无效的打包参数"))?;
    if paths.first() != Some(&first)
        || paths.len() > MAX_REMOTE_TREE_ENTRIES
        || !Path::new(if upload { &first } else { &dest }).is_absolute()
    {
        return Err(transfer_error("请选择同一目录下的文件"));
    }
    let parent = |p: &str| -> Option<(String, String)> {
        if upload {
            let path = Path::new(p);
            Some((
                path.parent()?.to_str()?.into(),
                path.file_name()?.to_str()?.into(),
            ))
        } else {
            let (dir, name) = p.rsplit_once('/')?;
            Some((if dir.is_empty() { "/" } else { dir }.into(), name.into()))
        }
    };
    let mut names = Vec::new();
    let mut unique = HashSet::new();
    let (base, _) = parent(&first).ok_or_else(|| transfer_error("无效的源路径"))?;
    for path in &paths {
        let (dir, name) = parent(path).ok_or_else(|| transfer_error("无效的源路径"))?;
        validate_transfer_name(&name, !upload && cfg!(windows))?;
        if dir != base || name.contains(['\r', '\n', '\\']) || !unique.insert(name.clone()) {
            return Err(transfer_error("打包路径无效、重复或不在同一目录"));
        }
        names.push(name);
    }
    let (local, remote) = if upload {
        (PathBuf::from(base), dest.clone())
    } else {
        (PathBuf::from(&dest), base)
    };
    if !remote.starts_with('/') || remote.contains(['\0', '\n', '\r']) {
        return Err(transfer_error("需要绝对远端路径"));
    }
    ensure_loaded(app).await?;
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _guard = state.transfer_lifecycle.lock().await;
    let (endpoint, mode, worker) = transfer_creation_session(&state, &tab).await?;
    let profile = state
        .tabs
        .read()
        .await
        .iter()
        .find(|t| t.id == tab && t.session_type == "ssh")
        .map(|t| t.profile_id.clone())
        .ok_or_else(|| transfer_error("打包仅支持 SSH"))?;
    if mode != "user"
        || !state.sessions.read().await.get(&tab).is_some_and(|s| {
            s.capabilities.shell_integration && s.device_mode.as_deref() != Some("network-device")
        })
    {
        return Err(transfer_error("请使用普通用户 SSH 会话"));
    }
    let local = if upload {
        local
    } else {
        resolve_download_root(&dest).await?
    };
    let now = now_ms();
    let mut task = TransferTask {
        id: format!("transfer-{}", uuid::Uuid::new_v4()),
        direction: if upload { "upload" } else { "download" }.into(),
        name: format!(
            "{} · {} ({})",
            if gzip { "TAR.GZ" } else { "TAR" },
            names[0],
            names.len()
        ),
        tab_id: Some(tab),
        profile_id: Some(profile),
        session_type: Some("ssh".into()),
        endpoint: Some(endpoint),
        file_access_mode: Some(mode),
        target_type: Some("folder".into()),
        source_path: Some(first),
        destination_path: None,
        status: "queued".into(),
        progress: 0.,
        message: None,
        speed: None,
        transferred_bytes: Some(0),
        total_bytes: None,
        copy_source: None,
        conflict_policy: None,
        download_root: None,
        partial_path: None,
        staging_path: None,
        source_identity: None,
        manifest: None,
        resumable: false,
        retry_attempt: None,
        cleanup_pending: false,
        created_at: Some(now),
        updated_at: Some(now),
    };
    {
        let tasks = state.transfers.read().await;
        for name in names.iter().rev() {
            task.destination_path = Some(if upload {
                join_remote_path(&dest, name)
            } else {
                Path::new(&dest).join(name).to_string_lossy().into_owned()
            });
            ensure_transfer_target_is_free(&tasks, &task)?;
        }
    }
    insert_transfer_with_mode(
        app,
        task,
        TransferStart::Archive(Job {
            worker,
            upload,
            gzip,
            local,
            remote,
            names,
        }),
    )
    .await?;
    Ok(())
}

// Paths travel as lines on stdin, never as shell syntax or command-line arguments.
fn script(upload: bool, gzip: bool) -> String {
    let body = if upload {
        r#"
for n do test ! -e "$n" && test ! -L "$n" || { echo "Already exists: $n" >&2; exit 1; }; done
stage=$(mktemp -d ./.fileterm-XXXXXXXX)
trap "rm -rf -- \"$stage\"" EXIT
trap "exit 1" HUP INT TERM
tar -x@f - -C "$stage"
test -f "$stage/$marker"
for n do
 test -e "$stage/$n"
 test ! -e "$n" && test ! -L "$n" || exit 1
 mv -n "$stage/$n" ./
 test ! -e "$stage/$n"
done
"#
    } else {
        r#"
export COPYFILE_DISABLE=1
exec tar -c@f - "$@"
"#
    };
    format!(
        r#"/bin/sh -c 'set -eu
umask 077
export PATH=/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin
unset CDPATH TAR_OPTIONS GZIP
command -v tar >/dev/null || {{ echo "tar unavailable" >&2; exit 1; }}
printf "\000fileterm-tar\000"
IFS= read -r dir
cd "$dir"
IFS= read -r marker
set --
while IFS= read -r name; do
 test -n "$name" || break
 set -- "$@" "./$name"
done
test "$#" -gt 0
{}'"#,
        body.replace("@f", if gzip { "zf" } else { "f" })
    )
}

// Do not send paths or payloads to a forced command or an unsupported shell.
async fn wait_ready(reader: &mut russh::ChannelReadHalf) -> Result<(), AppError> {
    let mut banner = Vec::new();
    while let Some(msg) = reader.wait().await {
        match msg {
            ChannelMsg::Data { data } => {
                if banner.len() + data.len() > 4096 {
                    break;
                }
                banner.extend_from_slice(&data);
                if banner.ends_with(b"\0fileterm-tar\0") {
                    return Ok(());
                }
            }
            ChannelMsg::Eof
            | ChannelMsg::Close
            | ChannelMsg::Failure
            | ChannelMsg::ExitSignal { .. }
            | ChannelMsg::ExitStatus { .. } => break,
            _ => {}
        }
    }
    Err(transfer_error("远端需要 POSIX shell 和 tar 命令"))
}

impl Job {
    pub(super) async fn run(
        self,
        app: &AppHandle,
        task: &TransferTask,
        tab: &str,
        cancel: CancellationToken,
    ) -> Result<(), AppError> {
        let upload = self.upload;
        let bytes = self.stream(app, &task.id, &cancel).await?;
        patch_task_for_execution(
            app,
            &task.id,
            |t| {
                t.status = "done".into();
                t.progress = 100.;
                t.speed = None;
                t.message = None;
                t.total_bytes = Some(bytes);
                t.transferred_bytes = Some(bytes);
            },
            PatchDelivery::PersistedEvent,
        )
        .await?;
        if upload {
            let _ = refresh_remote_listing(app, tab).await;
        }
        Ok(())
    }

    async fn stream(
        self,
        app: &AppHandle,
        id: &str,
        cancel: &CancellationToken,
    ) -> Result<u64, AppError> {
        let (tx, rx) = oneshot::channel();
        let open = async {
            self.worker
                .send(WorkerCmd::ArchiveChannel(tx))
                .await
                .map_err(|_| transfer_error("SSH 会话已断开"))?;
            rx.await
                .map_err(|_| transfer_error("SSH 通道已关闭"))?
                .map_err(transfer_error)
        };
        let channel = tokio::select! {
            _ = cancel.cancelled() => return Err(transfer_error("已取消")),
            res = tokio::time::timeout(TRANSFER_WORKER_CONTROL_TIMEOUT, open) =>
                res.map_err(|_|transfer_error("SSH 通道超时"))??,
        };
        let marker = format!(".fileterm-{}", uuid::Uuid::new_v4());
        let header = format!("{}\n{}\n{}\n\n", self.remote, marker, self.names.join("\n"));
        let upload = self.upload;
        let gzip = self.gzip;
        let (mut reader, writer) = channel.split();
        let (mut pipe, bridge) = tokio::io::duplex(512 * 1024);
        let cancel_job = cancel.child_token();
        let _stop = cancel_job.clone().drop_guard();
        let codec = tokio::task::spawn_blocking(move || {
            let io = SyncIoBridge::new(bridge);
            if upload {
                codec::pack(io, &self.local, &self.names, gzip, &marker, &cancel_job).map(|_| None)
            } else {
                codec::unpack(io, &self.local, &self.names, gzip, &cancel_job)
                    .map(|stage| Some((stage, self.local, self.names)))
            }
        });
        let err = |e: std::io::Error| transfer_error(e.to_string());
        let mut bytes = 0;
        let mut previous = 0;
        let mut last = std::time::Instant::now();
        let mut status = None;
        let mut stderr = Vec::new();
        let mut buf = vec![0; 128 * 1024];
        let mut sending = upload;
        let transfer = async {
            writer
                .exec(true, script(upload, gzip))
                .await
                .map_err(|e| transfer_error(e.to_string()))?;
            tokio::time::timeout(TRANSFER_WORKER_CONTROL_TIMEOUT, wait_ready(&mut reader))
                .await
                .map_err(|_| transfer_error("远端打包握手超时"))??;
            writer
                .data_bytes(header)
                .await
                .map_err(|e| transfer_error(e.to_string()))?;
            if !upload {
                writer
                    .eof()
                    .await
                    .map_err(|e| transfer_error(e.to_string()))?;
            }
            loop {
                tokio::select! {
                    msg = reader.wait() => match msg {
                        Some(ChannelMsg::Data { data }) if !upload => {
                            pipe.write_all(&data).await.map_err(err)?;
                            bytes += data.len() as u64;
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) =>
                            stderr.extend(data.iter().take(4096 - stderr.len())),
                        Some(ChannelMsg::ExitStatus { exit_status }) => status = Some(exit_status),
                        Some(ChannelMsg::Failure | ChannelMsg::ExitSignal { .. }) =>
                            return Err(transfer_error("远端无法执行 tar")),
                        Some(ChannelMsg::Close) | None => break,
                        _ => {}
                    },
                    n = pipe.read(&mut buf), if sending => {
                        let n = n.map_err(err)?;
                        if n == 0 {
                            sending = false;
                            writer.eof().await.map_err(|e| transfer_error(e.to_string()))?;
                        } else {
                            writer.data_bytes(buf[..n].to_vec()).await.map_err(|e| transfer_error(e.to_string()))?;
                            bytes += n as u64;
                        }
                    }
                }
                if last.elapsed() >= UPDATE_INTERVAL {
                    let speed = format_transfer_speed(
                        (bytes - previous) as f64 / last.elapsed().as_secs_f64(),
                    );
                    previous = bytes;
                    patch_task_for_execution(
                        app,
                        id,
                        |t| {
                            t.transferred_bytes = Some(bytes);
                            t.message = None;
                            t.speed = speed;
                        },
                        PatchDelivery::Event,
                    )
                    .await?;
                    last = std::time::Instant::now();
                }
            }
            Ok::<_, AppError>(())
        };
        let transfer = tokio::select! {
            _ = cancel.cancelled() => Err(transfer_error("已取消")),
            result = tokio::time::timeout(TRANSFER_WORKER_DATA_TIMEOUT, transfer) =>
                result.unwrap_or_else(|_| Err(transfer_error("打包传输超时"))),
        };
        if transfer.is_err() {
            let _ = tokio::time::timeout(Duration::from_secs(2), writer.close()).await;
        }
        drop(pipe);
        let result = codec.await.map_err(|e| transfer_error(e.to_string()))?;
        if let Err(e) = &result {
            if e.kind() != std::io::ErrorKind::BrokenPipe
                && (stderr.is_empty() || status == Some(0))
            {
                return Err(transfer_error(e.to_string()));
            }
        }
        transfer?;
        if status != Some(0) || sending {
            return Err(transfer_error(format!(
                "远端打包传输失败 ({status:?}) {}",
                String::from_utf8_lossy(&stderr)
            )));
        }
        if let Some((stage, local, names)) = result.map_err(err)? {
            if cancel.is_cancelled() {
                return Err(transfer_error("已取消"));
            }
            codec::commit(stage, &local, &names).map_err(err)?;
        }
        Ok(bytes)
    }
}
