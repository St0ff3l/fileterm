#[cfg(feature = "remote-desktop")]
pub mod desktop;
#[cfg(feature = "remote-desktop")]
pub(crate) mod desktop_settings;
mod file_encoding;
pub(crate) mod file_integrity;
pub(crate) mod file_read;
pub mod ftp;
pub mod local_files;
pub mod local_terminal;
pub(crate) mod network_connections;
pub(crate) mod reconnect;
pub(crate) mod relay_io;
pub mod serial;
pub mod ssh;
#[cfg(feature = "desktop-tools")]
pub mod svn;
pub mod system_metrics;
pub mod telnet;
mod telnet_direct;
pub mod terminal;
pub(crate) mod terminal_input;
pub(crate) mod transfer_endpoint;
pub(crate) mod transfer_file_safety;
mod upload_source;
#[cfg(feature = "desktop-tools")]
pub mod version_control;

/// 传输数据块的读取/写入缓冲大小。
///
/// SFTP 单请求上限约 256KB（`max_packet_len` 扣除协议开销），低于该值的
/// buffer 会等比缩小在飞窗口（RTT 越大吞吐损失越明显）。该值同时作为
/// FTP 数据流与 root 模式 exec 流的本地读块大小，只摊薄系统调用开销，
/// 不改变协议行为。
pub(crate) const TRANSFER_IO_BUFFER_BYTES: usize = 256 * 1024;

pub enum WorkerCmd {
    WriteTerminal(terminal_input::TerminalInput<String>),
    SerialControl {
        action: SerialControlAction,
        value: Option<bool>,
        duration_ms: Option<u64>,
        respond_to: tokio::sync::oneshot::Sender<Result<SerialLineStatus, String>>,
    },
    SerialTransfer {
        request: SerialTransferRequest,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<SerialTransferResult, String>>,
    },
    ResizeTerminal {
        cols: u32,
        rows: u32,
        width: u32,
        height: u32,
    },
    ReadNetworkConnections {
        respond_to: tokio::sync::oneshot::Sender<Result<serde_json::Value, String>>,
    },
    ReadRootHostTool {
        command: String,
        revision: String,
        password: Option<String>,
        respond_to: tokio::sync::oneshot::Sender<Result<serde_json::Value, String>>,
    },
    #[cfg(feature = "desktop-tools")]
    ArchiveChannel(
        tokio::sync::oneshot::Sender<Result<russh::Channel<russh::client::Msg>, String>>,
    ),
    #[cfg(feature = "desktop-tools")]
    VersionControl(version_control::transport::RemoteCommand),
    ExecuteRemoteCommand {
        command: String,
        cwd: Option<String>,
        timeout_ms: u64,
        stdin: Option<String>,
        request_pty: system_metrics::ExecPty,
        cancellation: Option<tokio_util::sync::CancellationToken>,
        respond_to: tokio::sync::oneshot::Sender<Result<serde_json::Value, String>>,
    },
    StartBackgroundRemoteCommand {
        command: String,
        cwd: Option<String>,
        timeout_ms: u64,
        stdin: Option<String>,
        request_pty: system_metrics::ExecPty,
        start_cancellation: Option<tokio_util::sync::CancellationToken>,
        lifetime_cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<serde_json::Value, String>>,
    },
    ListRemoteFiles {
        path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    ReadRemoteFile {
        path: String,
        encoding: String,
        max_bytes: usize,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<String, String>>,
    },
    WriteRemoteFile {
        path: String,
        content: String,
        encoding: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    CreatePrivateConfigFile {
        path: String,
        root: bool,
        overwrite: bool,
        content: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    CreateRemoteDirectory {
        parent_path: String,
        name: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    CreateRemoteFile {
        parent_path: String,
        name: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    CopyRemotePath {
        target_path: String,
        destination_path: String,
        target_type: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    MoveRemotePath {
        target_path: String,
        destination_path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    RenameRemotePath {
        target_path: String,
        new_name: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    DeleteRemotePath {
        target_path: String,
        target_type: String,
        target_is_symlink: bool,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    ChangeRemotePermissions {
        target_path: String,
        permissions: u32,
        recursive: bool,
        apply_to: String, // "all" | "files" | "directories"
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    SetRemoteFileAccessMode {
        mode: String,
        root_access_method: Option<String>,
        sudo_user: Option<String>,
        sudo_password: Option<String>,
        use_saved_password: bool,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    ListSshTunnels {
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    CreateSshTunnel {
        rule: serde_json::Value,
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    StartSshTunnel {
        rule_id: String,
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    StopSshTunnel {
        rule_id: String,
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    DeleteSshTunnel {
        rule_id: String,
        respond_to: tokio::sync::oneshot::Sender<Result<Vec<serde_json::Value>, String>>,
    },
    StatRemoteFile {
        path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<Option<TransferFileStat>, String>>,
    },
    RelayFile {
        request: relay_io::RelayRequest,
        stream: tokio::io::DuplexStream,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    UploadLocalFile {
        local_path: String,
        source_size: u64,
        remote_path: String,
        resume_offset: u64,
        transfer_id: String,
        cancel: tokio_util::sync::CancellationToken,
        verify_checksum: bool,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    DownloadRemoteFile {
        sftp_concurrent_reads: bool,
        remote_path: String,
        local_path: String,
        resume_offset: u64,
        transfer_id: String,
        cancel: tokio_util::sync::CancellationToken,
        verify_checksum: bool,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    ReplaceRemoteFile {
        partial_path: String,
        destination_path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    CommitRemoteFile {
        partial_path: String,
        destination_path: String,
        replace_existing: bool,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<bool, String>>,
    },
    CommitRemoteStaging {
        staging_path: String,
        partial_path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    RemoveRemoteFile {
        path: String,
        cancellation: tokio_util::sync::CancellationToken,
        respond_to: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    Disconnect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialControlAction {
    SetDtr,
    SetRts,
    PulseDtr,
    PulseRts,
    SendBreak,
    ClearBuffers,
    Reset,
    Status,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialLineStatus {
    pub dtr: Option<bool>,
    pub rts: Option<bool>,
    pub dtr_readback: bool,
    pub rts_readback: bool,
    pub rts_manual: bool,
    pub cts: Option<bool>,
    pub dsr: Option<bool>,
    pub ring: Option<bool>,
    pub carrier_detect: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialTransferDirection {
    Send,
    Receive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialTransferMode {
    Raw,
    Xmodem,
    Ymodem,
    Zmodem,
    Kermit,
}

#[derive(Clone, Debug)]
pub struct SerialTransferRequest {
    pub direction: SerialTransferDirection,
    pub mode: SerialTransferMode,
    /// Send: the source file. Receive: the exact target file or destination directory.
    pub local_path: String,
    /// Y/ZMODEM and Kermit sends can negotiate multiple files; other modes use the first path.
    pub local_paths: Vec<String>,
    /// XMODEM has no file-size field. Preserve final-block padding by default so a binary
    /// receive never silently drops trailing 0x1A bytes; legacy trimming remains opt-in.
    pub xmodem_preserve_padding: bool,
    pub session_revision: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialTransferResult {
    pub bytes_transferred: u64,
    pub local_path: String,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialTransferProgress {
    pub tab_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_revision: Option<String>,
    pub direction: String,
    pub mode: String,
    pub local_path: String,
    pub status: String,
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_second: Option<u64>,
    pub block: Option<u64>,
    pub message: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TransferFileStat {
    pub size: u64,
    pub modified_at: Option<u64>,
}
