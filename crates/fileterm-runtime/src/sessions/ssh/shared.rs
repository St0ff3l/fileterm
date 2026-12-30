// SSH worker based on russh (pure-Rust async SSH implementation).
//
// Migration from ssh2 (libssh2 C bindings) to russh 0.62 was performed to:
//  1. Enable true in-handshake host key verification via async
//     `check_server_key` handler (the renderer can prompt the user while
//     the handshake is in flight, and accept/reject before it completes).
//  2. Support MFA multi-prompt keyboard-interactive flows.
//  3. Drop the `vendored-openssl` C dependency and unify the build across
//     macOS / Windows / Linux.
//  4. Move from a manual `set_blocking(true/false)` juggle to a native
//     tokio task per session.

use crate::services::connection_operations as connection;
use crate::sessions::terminal_input::TerminalInput;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, LazyLock, Mutex as StdMutex,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use russh::client::{Handle, Handler};
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{
    AuthResult, Channel, ChannelMsg, ChannelWriteHalf, Disconnect, MethodKind, MethodSet, Sig,
};
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::fs::Metadata as SftpMetadata;
use russh_sftp::client::{Config as SftpConfig, SftpSession};
use russh_sftp::protocol::{OpenFlags, StatusCode};
use serde_json::Value;
use crate::runtime::{AppHandle, EventTarget};
use tokio::io::{
    copy_bidirectional, AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, Mutex, RwLock};
use tokio::time::{sleep, timeout};
use tokio_socks::tcp::Socks5Stream;
use tokio_util::sync::CancellationToken;

use crate::sessions::{
    reconnect::{port_from_profile, seconds_from_profile, KeepalivePolicy, ReconnectPolicy},
    TransferFileStat, WorkerCmd,
};
use crate::services::{
    transfers::is_root_upload_staging_path,
    workspace::{ConnectionCapabilities, RemoteDiskSpace, RemoteFileCapabilities},
    WorkspaceTabStatus,
};

const DEFAULT_SSH_KEY_FILES: [&str; 4] = ["id_ed25519", "id_ecdsa", "id_rsa", "id_dsa"];
const SSH_INTERACTION_TIMEOUT: Duration = Duration::from_secs(300);
// Connection tests are transient and have no workspace session to keep alive.
// Keep the prompt window long enough for a human to retrieve an OTP/security
// key response. The old 30s budget left a visible MFA dialog alive after the
// backend had already removed its pending request, so the next click returned
// "SSH interaction request is no longer pending".
const SSH_CONNECTION_TEST_INTERACTION_TIMEOUT: Duration = Duration::from_secs(120);
// A TCP connection, SSH protocol handshake, or password-auth reply can remain
// pending indefinitely on a broken server or middlebox. Keep each startup
// stage bounded so the workspace moves out of `connecting` and the user can
// retry instead of seeing a permanently reconnecting terminal.
const SSH_TRANSPORT_TIMEOUT: Duration = Duration::from_secs(30);
const SSH_PASSWORD_AUTH_TIMEOUT: Duration = Duration::from_secs(30);
/// A server may send several keyboard-interactive challenges (for example a
/// password prompt followed by an OTP prompt). Bound the number of visible
/// rounds so a broken PAM module cannot keep a connection attempt alive
/// forever.
const MAX_KEYBOARD_INTERACTIVE_ROUNDS: usize = 16;
/// RFC 4252 allows a method to complete with partial success and ask the
/// client to begin keyboard-interactive again for the next factor.
const MAX_KEYBOARD_INTERACTIVE_RESTARTS: usize = 8;
/// HTTP/SOCKS5 代理单步 IO 超时。代理服务器或中间网络卡住时，TCP 连接、
/// CONNECT 请求写入、响应逐字节读取都不能让外层 30s 超时全部消耗在
/// 单次 read 上——慢速代理可以每 29s 发一个字节拖满整个阶段。8s 覆盖
/// 正常代理 RTT，超时后立即给出明确错误。
const PROXY_IO_TIMEOUT: Duration = Duration::from_secs(8);
/// A remote PTY write must not pin the SSH worker forever when the server has
/// stopped consuming the channel or the channel window is exhausted.
const TERMINAL_WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const TERMINAL_INPUT_COALESCE_MESSAGES: usize = 64;
const TERMINAL_INPUT_COALESCE_BYTES: usize = 64 * 1024;
/// SIGINT is an out-of-band emergency path. Keep its wait short so a broken
/// SSH transport cannot make Ctrl+C look like a frozen desktop app.
const TERMINAL_INTERRUPT_TIMEOUT: Duration = Duration::from_millis(500);
/// PTY window-change (resize) requests share the SSH channel request path with
/// shell data. A stuck transport must not be allowed to pin the worker loop
/// when the renderer simply wants to inform the server of new cols/rows; treat
/// resize as best-effort and let the next cmd cycle proceed.
const TERMINAL_RESIZE_TIMEOUT: Duration = Duration::from_millis(500);
/// Hard ceiling for the per-tab terminal output batch buffer. Under sustained
/// high-throughput output (e.g. `pacman-key --populate`) the 16ms flush timer
/// can lose fairness to the shell reader branch; this guard forces a flush so
/// memory does not balloon and `emit_terminal_data` does not grow a multi-MB
/// chunk in one shot.
const TERMINAL_BATCH_BUFFER_FLUSH_THRESHOLD: usize = 64 * 1024;
/// Capability metadata is optional and must not occupy the single SFTP
/// request stream long enough to delay a user's first file action.
const INITIAL_CAPABILITY_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

type SshShellWriteHalf = ChannelWriteHalf<russh::client::Msg>;
type SharedRemoteSshId = Arc<StdMutex<Option<Vec<u8>>>>;

/// Why the russh client handler stopped its transport. A shell channel can
/// close normally while the SSH connection is still healthy; that is not a
/// reason to recreate the whole session. Transport-level errors, on the
/// other hand, are the only failures that the worker's reconnect policy may
/// retry.
#[derive(Clone, Debug, Eq, PartialEq)]
enum SshDisconnectKind {
    Remote,
    Transport,
}

impl SshDisconnectKind {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Remote => "remote-disconnect",
            Self::Transport => "transport-error",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SshDisconnectInfo {
    kind: SshDisconnectKind,
    message: String,
}

type SharedSshDisconnectReason = Arc<StdMutex<Option<SshDisconnectInfo>>>;

struct OpenSshSession {
    transfer_endpoint: String,
    handle: Arc<Handle<ClientHandler>>,
    cleanup: SshSessionCleanup<ClientHandler>,
    remote_sshid: Vec<u8>,
    disconnect_reason: SharedSshDisconnectReason,
    /// `ForwardAgent` resolved for the final hop; the shell channel requests
    /// agent forwarding when set.
    agent_forwarding: bool,
}

/// Which endpoint in an SSH connection flow owns an authentication prompt.
/// A jump host and the final target are independent SSH sessions, even though
/// the latter transport travels through the former's direct-tcpip channel.
#[derive(Clone, Copy)]
enum SshAuthenticationTarget {
    Direct,
    JumpHost(u32),
    Target(u32),
}

impl SshAuthenticationTarget {
    fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::JumpHost(_) => "jump-host",
            Self::Target(_) => "target",
        }
    }

    fn hop_index(self) -> u32 {
        match self {
            Self::Direct => 0,
            Self::JumpHost(index) | Self::Target(index) => index,
        }
    }
}

/// Shared identity for every interactive request emitted during one connect
/// attempt. A jump host and its target have separate SSH handles but must be
/// presented as one ordered flow to the renderer.
#[derive(Clone)]
struct SshInteractionFlow {
    flow_id: String,
    next_sequence: Arc<AtomicU64>,
    // Callbacks can collapse cancellation into an authentication rejection.
    // Preserve the first cause across all hops, independent of local error text.
    failure: Arc<std::sync::OnceLock<&'static str>>,
    unattended_prompt: Option<Arc<StdMutex<Option<String>>>>,
}

impl SshInteractionFlow {
    fn new() -> Self {
        Self {
            flow_id: uuid::Uuid::new_v4().to_string(),
            next_sequence: Arc::new(AtomicU64::new(0)),
            failure: Arc::default(),
            unattended_prompt: None,
        }
    }

    fn record_failure(&self, code: &'static str) {
        let _ = self.failure.set(code);
    }

    fn failure_code(&self) -> &'static str {
        self.failure.get().copied().unwrap_or(connection::FILETERM_CONNECTION_FAILED)
    }

    fn next_sequence(&self) -> u64 {
        self.next_sequence.fetch_add(1, Ordering::Relaxed) + 1
    }
}

/// Metadata attached to every SSH interaction request. Keeping this context
/// in the backend makes request ordering authoritative instead of asking the
/// renderer to infer whether a prompt belongs to a jump host or target.
#[derive(Clone)]
struct SshInteractionContext {
    flow: SshInteractionFlow,
    tab_id: String,
    profile_id: String,
    connection_name: String,
    host: String,
    port: u16,
    authentication_target: SshAuthenticationTarget,
    hop_index: u32,
    interaction_window_label: Option<String>,
    /// The owning session's cancellation boundary. A prompt must disappear
    /// as soon as a tab is closed or a connection attempt is superseded;
    /// waiting only on the user-facing timeout leaves stale senders in
    /// `pending_interactions` for up to five minutes.
    cancellation: CancellationToken,
}

impl SshInteractionContext {
    #[allow(clippy::too_many_arguments)] // Context construction keeps the complete hop identity explicit.
    fn from_profile(
        flow: &SshInteractionFlow,
        tab_id: &str,
        profile: &Value,
        host: &str,
        port: u16,
        authentication_target: SshAuthenticationTarget,
        interaction_window_label: Option<String>,
        cancellation: CancellationToken,
    ) -> Self {
        let profile_id = profile
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let connection_name = profile
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(host)
            .to_string();
        Self {
            flow: flow.clone(),
            tab_id: tab_id.to_string(),
            profile_id,
            connection_name,
            host: host.to_string(),
            port,
            authentication_target,
            hop_index: authentication_target.hop_index(),
            interaction_window_label,
            cancellation,
        }
    }

    fn next_sequence(&self) -> u64 {
        self.flow.next_sequence()
    }

    /// Write a single, searchable interaction line without ever including
    /// prompt text or user-entered answers. Request/flow ids make jump-host
    /// and target-hop races diagnosable while the logger's redaction layer
    /// remains a final safety net for error strings.
    #[allow(clippy::too_many_arguments)] // The log line deliberately carries the full SSH interaction identity.
    fn log_interaction(
        &self,
        app: &AppHandle,
        level: &str,
        request_id: &str,
        kind: &str,
        stage: &str,
        sequence: u64,
        message: impl AsRef<str>,
    ) {
        crate::services::logging::session(
            app,
            level,
            "ssh",
            &self.tab_id,
            format!(
                "interaction flow_id={} request_id={} kind={} stage={} target={} hop={} sequence={} host={} port={} {}",
                self.flow.flow_id,
                request_id.escape_default(),
                kind,
                stage,
                self.authentication_target.as_str(),
                self.hop_index,
                sequence,
                self.host,
                self.port,
                message.as_ref(),
            ),
        );
    }
}

async fn remove_pending_ssh_interaction(app: &AppHandle, request_id: &str) -> (bool, usize) {
    let state = app
        .state::<crate::services::workspace::WorkspaceState>();
    let mut pending = state.pending_interactions.write().await;
    let removed = pending.remove(request_id).is_some();
    (removed, pending.len())
}

/// Last-resort cleanup for an interaction future that is dropped by an outer
/// cancellation boundary before it reaches its normal `select!` cleanup path.
/// This is intentionally silent when the request was already removed by the
/// renderer or the waiter; it only emits a diagnostic when it actually finds
/// and removes a stale sender.
struct PendingSshInteractionGuard {
    app: AppHandle,
    request_id: String,
    tab_id: String,
}

impl PendingSshInteractionGuard {
    fn new(app: &AppHandle, tab_id: &str, request_id: &str) -> Self {
        Self {
            app: app.clone(),
            request_id: request_id.to_string(),
            tab_id: tab_id.to_string(),
        }
    }
}

impl Drop for PendingSshInteractionGuard {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let app = self.app.clone();
        let request_id = self.request_id.clone();
        let tab_id = self.tab_id.clone();
        runtime.spawn(async move {
            let (removed, pending_after) =
                remove_pending_ssh_interaction(&app, &request_id).await;
            if removed {
                crate::services::logging::warn(
                    &app,
                    &format!("ssh-interaction:{tab_id}"),
                    format!(
                        "pending interaction cleaned after task cancellation request_id={} pending={pending_after}",
                        request_id.escape_default()
                    ),
                );
            }
        });
    }
}

fn ssh_interaction_expires_at(deadline: Duration) -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    now.saturating_add(deadline.as_millis()).min(u64::MAX as u128) as u64
}

/// Wait for a renderer-owned SSH interaction while also observing the owning
/// session's cancellation token. Closing a tab must wake host-key, password,
/// key-passphrase, and KBI waits immediately; otherwise their oneshot senders
/// remain in the global pending map until the normal human-response timeout.
enum SshInteractionWaitResult {
    Response(Value),
    ReceiverClosed,
    Timeout,
    Cancelled,
}

async fn wait_for_ssh_interaction(
    interaction: &SshInteractionContext,
    rx: oneshot::Receiver<Value>,
    interaction_timeout: Duration,
) -> SshInteractionWaitResult {
    let result = tokio::select! {
        biased;
        _ = interaction.cancellation.cancelled() => SshInteractionWaitResult::Cancelled,
        response = timeout(interaction_timeout, rx) => match response {
            Ok(Ok(value)) => SshInteractionWaitResult::Response(value),
            Ok(Err(_)) => SshInteractionWaitResult::ReceiverClosed,
            Err(_) => SshInteractionWaitResult::Timeout,
        },
    };
    let code = match &result {
        SshInteractionWaitResult::Cancelled => connection::FILETERM_CONNECTION_CANCELLED,
        SshInteractionWaitResult::ReceiverClosed => connection::SSH_INTERACTION_CLOSED,
        SshInteractionWaitResult::Timeout => connection::SSH_CREDENTIALS_TIMEOUT,
        SshInteractionWaitResult::Response(value) if value["decision"] == "cancel" => {
            connection::SSH_HOST_VERIFICATION_CANCELLED
        }
        SshInteractionWaitResult::Response(value) if value["canceled"] == true => {
            connection::SSH_CREDENTIALS_CANCELLED
        }
        SshInteractionWaitResult::Response(_) => return result,
    };
    interaction.flow.record_failure(code);
    result
}

fn read_shared_remote_sshid(remote_sshid: &SharedRemoteSshId) -> Vec<u8> {
    remote_sshid
        .lock()
        .ok()
        .and_then(|value| value.clone())
        .unwrap_or_default()
}

fn default_sftp_capabilities() -> RemoteFileCapabilities {
    RemoteFileCapabilities {
        protocol: "sftp".to_string(),
        protocol_version: Some("3".to_string()),
        extensions: Vec::new(),
        // SFTP v3 has no portable server-side checksum request. Keep this
        // empty rather than claiming a shell-specific hash command is a
        // protocol capability.
        checksum_algorithms: Vec::new(),
        disk_space: None,
        server_copy: false,
        symlink: true,
        hardlink: false,
    }
}

async fn inspect_sftp_capabilities(sftp: &SftpSession, path: &str) -> RemoteFileCapabilities {
    let mut capabilities = default_sftp_capabilities();
    capabilities.protocol_version = Some("3".to_string());
    match sftp.fs_info(path.to_string()).await {
        Ok(Some(info)) => {
            let block_size = info.fragment_size.max(1);
            capabilities.disk_space = Some(RemoteDiskSpace {
                available_bytes: info.blocks_avail.saturating_mul(block_size),
                total_bytes: info.blocks.saturating_mul(block_size),
            });
            capabilities
                .extensions
                .push("statvfs@openssh.com".to_string());
        }
        Ok(None) => {}
        Err(_) => {}
    }
    let probe_id = uuid::Uuid::new_v4();
    let base = path.trim_end_matches('/');
    let base = if base.is_empty() { "/" } else { base };
    let symlink_probe = if base == "/" {
        format!("/.fileterm-symlink-capability-{probe_id}")
    } else {
        format!("{base}/.fileterm-symlink-capability-{probe_id}")
    };
    // READLINK on a deliberately absent path is non-mutating. A normal
    // no-such-file response proves that the request is understood, while
    // an explicit unsupported/unknown-request response does not.
    capabilities.symlink = match sftp.read_link(&symlink_probe).await {
        Ok(_) => true,
        Err(error) => !sftp_operation_rejected(&error),
    };

    let hardlink_source = if base == "/" {
        format!("/.fileterm-hardlink-source-{probe_id}")
    } else {
        format!("{base}/.fileterm-hardlink-source-{probe_id}")
    };
    let hardlink_destination = if base == "/" {
        format!("/.fileterm-hardlink-destination-{probe_id}")
    } else {
        format!("{base}/.fileterm-hardlink-destination-{probe_id}")
    };
    // russh-sftp returns Ok(false) when hardlink@openssh.com was not
    // advertised. If the extension is present, an absent source normally
    // returns a server error; that still proves the operation is supported.
    capabilities.hardlink = match sftp.hardlink(&hardlink_source, &hardlink_destination).await {
        Ok(created) => {
            if created {
                let _ = sftp.remove_file(&hardlink_destination).await;
            }
            created
        }
        Err(error) => !sftp_operation_rejected(&error),
    };
    if capabilities.hardlink {
        capabilities
            .extensions
            .push("hardlink@openssh.com".to_string());
    }
    capabilities
}

fn sftp_operation_rejected(error: &SftpError) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    [
        "unsupported",
        "not supported",
        "not implemented",
        "unknown request",
        "operation unavailable",
    ]
    .iter()
    .any(|needle| message.contains(needle))
}

async fn inspect_ssh_exec_capabilities(
    handle: &Handle<ClientHandler>,
    operation_timeout: Duration,
) -> (bool, Vec<String>) {
    let probe = "if command -v cp >/dev/null 2>&1; then printf '__FILETERM_CP__\\n'; fi; if command -v sha256sum >/dev/null 2>&1; then printf '__FILETERM_SHA256SUM__\\n'; fi; if command -v shasum >/dev/null 2>&1; then printf '__FILETERM_SHASUM__\\n'; fi";
    let Ok(Ok((output, _))) = timeout(
        operation_timeout,
        crate::sessions::system_metrics::exec_command_with_status(handle, probe),
    )
    .await
    else {
        return (false, Vec::new());
    };
    let mut checksum_algorithms = Vec::new();
    if output.contains("__FILETERM_SHA256SUM__") || output.contains("__FILETERM_SHASUM__") {
        checksum_algorithms.push("SHA-256 (SSH exec)".to_string());
    }
    (output.contains("__FILETERM_CP__"), checksum_algorithms)
}

#[allow(clippy::too_many_arguments)] // Root-mode verification needs the same explicit credential context as the transfer.
async fn verify_sftp_transfer_sha256(
    handle: &Handle<ClientHandler>,
    local_hash: &str,
    remote_paths: &[String],
    file_access_mode: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
    checksum_timeout: Duration,
) -> Result<bool, String> {
    let command = remote_sha256_command(remote_paths);
    let (output, exit_status) = if file_access_mode == "root" {
        match exec_shell_file_command_with_timeout(
            handle,
            &command,
            access_method,
            sudo_user,
            sudo_password,
            checksum_timeout,
            "远端 SHA-256 校验超时",
        )
        .await
        {
            Ok(output) => (output, Some(0)),
            Err(error) if error == "远端 SHA-256 校验超时" => return Err(error),
            Err(error) => return Err(format!("远端 SHA-256 校验失败: {error}")),
        }
    } else {
        match timeout(
            checksum_timeout,
            crate::sessions::system_metrics::exec_command_with_status(handle, &command),
        )
        .await
        {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => return Err(format!("远端 SHA-256 校验失败: {error}")),
            Err(_) => return Err("远端 SHA-256 校验超时".to_string()),
        }
    };
    validate_transfer_sha256_output(local_hash, &output, exit_status)
}

fn remote_sha256_command(remote_paths: &[String]) -> String {
    let candidates = remote_paths
        .iter()
        .map(|path| shell_quote(path))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "for candidate in {candidates}; do if [ -f \"$candidate\" ]; then if command -v sha256sum >/dev/null 2>&1; then sha256sum -- \"$candidate\"; elif command -v shasum >/dev/null 2>&1; then shasum -a 256 -- \"$candidate\"; else printf '__FILETERM_SHA256_UNAVAILABLE__\\n'; fi; exit $?; fi; done; printf '__FILETERM_CHECKSUM_PATH_NOT_FOUND__\\n'; exit 1"
    )
}

/// SFTP aliases need an observed shell path for checksums run through SSH exec.
fn sftp_transfer_checksum_paths(
    remote_path: &str,
    file_access_mode: &str,
    shell_cwd: Option<&str>,
) -> Vec<String> {
    if file_access_mode == "user" {
        let mut candidates = shell_file_path_candidates(remote_path, shell_cwd);
        if let Some(shell_root) = shell_cwd.and_then(synology_volume_prefix) {
            let shell_path = format!("{shell_root}/{}", remote_path.trim_start_matches('/'));
            if let Some(index) = candidates.iter().position(|path| path == &shell_path) {
                candidates.swap(0, index);
            }
        }
        candidates
    } else {
        vec![remote_path.to_string()]
    }
}

fn validate_transfer_sha256_output(
    local_hash: &str,
    output: &str,
    exit_status: Option<u32>,
) -> Result<bool, String> {
    let status = exit_status.ok_or_else(|| "远端 SHA-256 校验失败：命令未返回退出状态".to_string())?;
    if output.trim() == "__FILETERM_CHECKSUM_PATH_NOT_FOUND__" {
        return Err("远端 SHA-256 校验失败：SFTP 路径在 SSH shell 命名空间中不存在".to_string());
    }
    if status != 0 {
        return Err(format!("远端 SHA-256 校验失败：命令退出码 {status}"));
    }
    if output.trim() == "__FILETERM_SHA256_UNAVAILABLE__" {
        return Ok(false);
    }
    let Some(remote_hash) = crate::sessions::file_integrity::parse_sha256_output(output) else {
        return Err("远端未返回可识别的 SHA-256 校验和".to_string());
    };
    if remote_hash != local_hash {
        return Err(format!(
            "SFTP 传输校验失败：本地 {local_hash}，远端 {remote_hash}"
        ));
    }
    Ok(true)
}

async fn write_shell_data(
    writer: &SshShellWriteHalf,
    data: impl Into<TerminalInput<Vec<u8>>>,
) -> Result<(), String> {
    let mut input = data.into();
    let bytes = std::mem::take(&mut input.data);
    let result = timeout(TERMINAL_WRITE_TIMEOUT, writer.data_bytes(bytes))
        .await
        .map_err(|_| "SSH terminal write timed out".to_string())?
        .map_err(|error| error.to_string());
    drop(input);
    result
}

// Input-loop yielding must not turn an already queued burst into one SSH write per fragment.
fn coalesce_terminal_writes(
    mut first: TerminalInput<Vec<u8>>,
    receiver: &mut mpsc::UnboundedReceiver<TerminalInput<Vec<u8>>>,
) -> TerminalInput<Vec<u8>> {
    for _ in 1..TERMINAL_INPUT_COALESCE_MESSAGES {
        if first.len() >= TERMINAL_INPUT_COALESCE_BYTES {
            break;
        }
        let Ok(next) = receiver.try_recv() else {
            break;
        };
        first.append(next);
    }
    first
}

fn contains_interrupt_byte(data: &str) -> bool {
    data.as_bytes().contains(&0x03)
}

/// Keep user keystrokes away from the interactive line editor while the
/// internal shell hook is being installed. The shell echoes input through the
/// same PTY, so prompt detection cannot safely distinguish a literal `#` typed
/// by the user from a root prompt. Ctrl+C remains an emergency escape hatch:
/// it must reach the remote shell immediately so a stuck setup can be
/// cancelled.
fn should_buffer_terminal_input_during_shell_setup(
    waiting_for_initial_prompt: bool,
    setup_echo_pending: bool,
    data: &str,
) -> bool {
    (waiting_for_initial_prompt || setup_echo_pending) && !contains_interrupt_byte(data)
}

fn flush_deferred_terminal_input(
    pending: &mut Vec<TerminalInput<Vec<u8>>>,
    terminal_write_tx: &mpsc::UnboundedSender<TerminalInput<Vec<u8>>>,
) -> Result<(), String> {
    for data in pending.drain(..) {
        terminal_write_tx
            .send(data)
            .map_err(|_| "Terminal writer stopped".to_string())?;
    }
    Ok(())
}

/// Trim a rolling string buffer to its last `keep` bytes without splitting a
/// multi-byte UTF-8 character. Plain byte-index slicing (`s[len - keep..]`)
/// panics when the cut lands inside a CJK character or a U+FFFD replacement
/// char emitted by `from_utf8_lossy`. Inside a spawned tokio task such a
/// panic silently kills the SSH worker / output pump: the JoinHandle is
/// dropped, no state update reaches the renderer, and the terminal looks
/// frozen with Ctrl+C dead — the exact "跑脚本卡住" report. Every rolling
/// buffer on the terminal hot path must go through this helper.
fn trim_string_front(value: &mut String, keep: usize) {
    if value.len() <= keep {
        return;
    }
    let mut start = value.len() - keep;
    while start < value.len() && !value.is_char_boundary(start) {
        start += 1;
    }
    value.drain(..start);
}

fn ssh_connect_timeout(profile: &Value) -> Duration {
    seconds_from_profile(
        profile,
        "connectTimeoutSeconds",
        SSH_TRANSPORT_TIMEOUT,
        Duration::from_secs(5),
        Duration::from_secs(300),
    )
}

async fn wait_for_ssh_stage<T>(
    stage: &str,
    deadline: Duration,
    operation: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let timeout_label = timeout_label(deadline);
    timeout(deadline, operation)
        .await
        .map_err(|_| format!("{stage} timed out after {timeout_label}"))?
}

fn timeout_label(deadline: Duration) -> String {
    if deadline.as_secs() > 0 {
        format!("{} seconds", deadline.as_secs())
    } else {
        format!("{} ms", deadline.as_millis())
    }
}

/// A host-key confirmation is part of the SSH handshake, but it is an
/// intentional user decision rather than stalled network I/O. Pause the
/// normal handshake budget while that explicit prompt is visible, while still
/// bounding transport work and user interaction independently.
async fn wait_for_ssh_handshake_with_network_timeout<T>(
    stage: &str,
    host_verification_waiting: Arc<AtomicBool>,
    network_timeout: Duration,
    interaction_timeout: Duration,
    operation: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    wait_for_ssh_handshake_with_timeouts(
        stage,
        host_verification_waiting,
        network_timeout,
        interaction_timeout,
        operation,
    )
    .await
}

async fn wait_for_ssh_handshake_with_timeouts<T>(
    stage: &str,
    host_verification_waiting: Arc<AtomicBool>,
    network_timeout: Duration,
    interaction_timeout: Duration,
    operation: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let mut network_elapsed = Duration::ZERO;
    let mut verification_elapsed = Duration::ZERO;
    let mut last_tick = Instant::now();
    tokio::pin!(operation);

    loop {
        tokio::select! {
            result = &mut operation => return result,
            _ = sleep(Duration::from_millis(100)) => {
                let now = Instant::now();
                let elapsed = now.saturating_duration_since(last_tick);
                last_tick = now;

                if host_verification_waiting.load(Ordering::Acquire) {
                    verification_elapsed += elapsed;
                    if verification_elapsed >= interaction_timeout {
                        return Err(format!(
                            "SSH host-key verification timed out after {}",
                            timeout_label(interaction_timeout)
                        ));
                    }
                } else {
                    network_elapsed += elapsed;
                    if network_elapsed >= network_timeout {
                        return Err(format!("{stage} timed out after {}", timeout_label(network_timeout)));
                    }
                }
            }
        }
    }
}

fn resource_monitoring_enabled(profile: &Value) -> bool {
    profile
        .get("enableResourceMonitoring")
        .and_then(Value::as_bool)
        != Some(false)
}

fn exec_channel_enabled(profile: &Value) -> bool {
    profile.get("enableExecChannel").and_then(Value::as_bool) != Some(false)
}
