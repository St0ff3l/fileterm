fn root_stat_shell_command(path: &str) -> String {
    format!(
        "if [ -e {} ] && [ ! -d {} ]; then stat -c '%s|%Y' -- {}; fi",
        shell_quote(path),
        shell_quote(path),
        shell_quote(path),
    )
}

fn root_editor_write_shell_command(staging_path: &str, expected_size: u64) -> String {
    format!(
        "set -e\numask 077\nbase64 -d > {}\ntest \"$(wc -c < {})\" -eq {}",
        shell_quote(staging_path),
        shell_quote(staging_path),
        expected_size,
    )
}

fn root_editor_verify_shell_command(path: &str, expected_size: u64) -> String {
    format!(
        "set -e\ntest \"$(wc -c < {})\" -eq {}",
        shell_quote(path),
        expected_size,
    )
}

async fn stat_root_remote_file(
    handle: &Handle<ClientHandler>,
    path: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
) -> Result<Option<TransferFileStat>, String> {
    // A missing .fileterm-part means a fresh upload, not a failed stat.
    // Keep the shell command successful in that case so exec status handling
    // can distinguish it from an actual root/su failure.
    let command = root_stat_shell_command(path);
    let output =
        exec_shell_file_command(handle, &command, access_method, sudo_user, sudo_password).await?;
    let Some((size, modified_at)) = output
        .trim()
        .lines()
        .next()
        .and_then(|line| line.split_once('|'))
    else {
        return Ok(None);
    };
    let size = size
        .trim()
        .parse::<u64>()
        .map_err(|_| "无法解析 root 文件大小".to_string())?;
    let modified_at = modified_at
        .trim()
        .parse::<u64>()
        .ok()
        .map(|value| value * 1000);
    Ok(Some(TransferFileStat { size, modified_at }))
}

async fn replace_root_remote_file(
    handle: &Handle<ClientHandler>,
    partial_path: &str,
    destination_path: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
) -> Result<(), String> {
    let parent = parent_remote_path(destination_path).unwrap_or_else(|| "/".to_string());
    let command = root_replace_remote_file_command(&parent, partial_path, destination_path);
    exec_shell_file_command(handle, &command, access_method, sudo_user, sudo_password)
        .await
        .map(|_| ())
}

fn root_replace_remote_file_command(
    parent: &str,
    partial_path: &str,
    destination_path: &str,
) -> String {
    format!(
        "set -e\nmkdir -p {parent}\nif [ -L {destination} ]; then\n  target=\"$(readlink -f -- {destination} 2>/dev/null || true)\"\n  if [ -n \"$target\" ] && [ -f \"$target\" ]; then\n    chown --reference=\"$target\" -- {partial} 2>/dev/null || true\n    chmod --reference=\"$target\" -- {partial} 2>/dev/null || true\n    mv -f -- {partial} \"$target\"\n  else\n    printf '%s\\n' 'Cannot resolve symlink target; original and staging retained' >&2\n    exit 1\n  fi\nelse\n  if [ -e {destination} ]; then\n    chown --reference={destination} -- {partial} 2>/dev/null || true\n    chmod --reference={destination} -- {partial} 2>/dev/null || true\n  fi\n  mv -f -- {partial} {destination}\nfi",
        parent = shell_quote(parent),
        partial = shell_quote(partial_path),
        destination = shell_quote(destination_path),
    )
}

// Shell-backed privileged file commands and binary-safe exec helpers.

/// POSIX shell quoting: wrap in single quotes, escape embedded single quotes.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn root_file_command(
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
    command: &str,
) -> (String, Option<String>) {
    let user = sudo_user.as_deref().unwrap_or("root");
    match access_method {
        RootFileAccessMethod::Sudo => {
            let full_command = if sudo_password.is_some() {
                format!(
                    "sudo -S -p '' -u {} sh -c {}",
                    shell_quote(user),
                    shell_quote(command)
                )
            } else {
                format!(
                    "sudo -n -u {} sh -c {}",
                    shell_quote(user),
                    shell_quote(command)
                )
            };
            (full_command, sudo_password.clone())
        }
        RootFileAccessMethod::Su => (
            format!(
                "su -s /bin/sh -c {} {}",
                shell_quote(command),
                shell_quote(user)
            ),
            sudo_password.clone(),
        ),
    }
}

/// Add a post-authentication frame to commands executed through `su`.
///
/// A PTY combines the password prompt and command output into one stream. The
/// marker is printed only after `su` has accepted the password, so consumers
/// can discard the prompt without guessing at localized text or corrupting a
/// `stat`/`base64` payload.
fn su_exec_command(command: &str) -> String {
    format!(
        "printf '%s\\n' {}; {}",
        shell_quote(SU_EXEC_OUTPUT_MARKER),
        command
    )
}

fn strip_su_exec_output(output: &str) -> Result<String, String> {
    let Some(marker_start) = output.find(SU_EXEC_OUTPUT_MARKER) else {
        return Err("su root 文件命令未返回认证后的输出标记".to_string());
    };
    let body = &output[marker_start + SU_EXEC_OUTPUT_MARKER.len()..];
    // PTY line discipline may translate LF to CRLF. Normalize it before
    // parsing `find -printf` rows or other line-oriented root command output.
    Ok(body
        .trim_start_matches(['\r', '\n'])
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

async fn request_root_exec_pty(channel: &Channel<russh::client::Msg>) -> Result<(), String> {
    timeout(
        SUDO_VERIFY_TIMEOUT,
        channel.request_pty(
            true,
            "xterm-256color",
            80,
            24,
            0,
            0,
            &[
                (russh::Pty::ECHO, 0),
                (russh::Pty::ECHOE, 0),
                (russh::Pty::ECHOK, 0),
                (russh::Pty::ECHONL, 0),
                (russh::Pty::TTY_OP_ISPEED, 115200),
                (russh::Pty::TTY_OP_OSPEED, 115200),
            ],
        ),
    )
    .await
    .map_err(|_| "su 认证超时：服务器未响应 PTY 请求".to_string())?
    .map_err(|error| format!("su 文件通道无法申请 PTY: {error}"))
}

/// Authenticate a `su` exec channel and return any bytes that followed the
/// post-authentication marker in the same SSH packet.  Streaming upload and
/// download use this handshake before sending/decoding their payload.
async fn wait_for_su_output_marker(
    channel: &mut Channel<russh::client::Msg>,
    password: Option<&str>,
) -> Result<Vec<u8>, String> {
    let marker = SU_EXEC_OUTPUT_MARKER.as_bytes();
    let mut output = Vec::new();
    let mut password_sent = password.is_none();
    loop {
        let message = timeout(SUDO_VERIFY_TIMEOUT, channel.wait())
            .await
            .map_err(|_| "su 认证超时：服务器未在 10 秒内响应".to_string())?;
        let Some(message) = message else {
            break;
        };
        match message {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                if output.len() < 64 * 1024 {
                    output.extend_from_slice(data.as_ref());
                }
                let visible = visible_shell_text(&String::from_utf8_lossy(&output));
                let lower = visible.to_ascii_lowercase();
                let marker_seen = output.windows(marker.len()).any(|window| window == marker);
                if !password_sent
                    && !marker_seen
                    && (lower.contains("password") || visible.contains("密码"))
                {
                    if let Some(password) = password {
                        channel
                            .data_bytes(format!("{password}\n").into_bytes())
                            .await
                            .map_err(|error| error.to_string())?;
                    }
                    password_sent = true;
                }
                if let Some(start) = output
                    .windows(marker.len())
                    .position(|window| window == marker)
                {
                    return Ok(output[start + marker.len()..].to_vec());
                }
            }
            ChannelMsg::ExitStatus {
                exit_status: status,
            } => {
                let detail = String::from_utf8_lossy(&output).trim().to_string();
                if root_access_auth_failed(&detail.to_lowercase())
                    || detail.to_lowercase().contains("password")
                    || detail.contains("密码")
                {
                    return Err("su 认证失败：密码错误或未授予 su 权限".to_string());
                }
                let detail = if detail.is_empty() {
                    String::new()
                } else {
                    format!("：{}", detail.chars().take(512).collect::<String>())
                };
                return Err(format!("su 文件命令失败（exit={status}）{detail}"));
            }
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    let detail = String::from_utf8_lossy(&output).trim().to_string();
    if root_access_auth_failed(&detail.to_lowercase())
        || detail.to_lowercase().contains("password")
        || detail.contains("密码")
    {
        Err("su 认证失败：密码错误或未授予 su 权限".to_string())
    } else {
        Err("su root 文件命令未返回认证后的输出标记".to_string())
    }
}

async fn wait_for_root_stream_exit(
    channel: &mut Channel<russh::client::Msg>,
) -> Result<u32, String> {
    let mut exit_status = None;
    let mut detail = String::new();
    loop {
        let message = timeout(SUDO_VERIFY_TIMEOUT, channel.wait())
            .await
            .map_err(|_| "root 文件传输完成后远端命令未退出，已超时".to_string())?;
        let Some(message) = message else {
            break;
        };
        match message {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                if detail.len() < 4096 {
                    detail.push_str(&String::from_utf8_lossy(data.as_ref()));
                }
            }
            ChannelMsg::ExitStatus {
                exit_status: status,
            } => {
                exit_status = Some(status);
            }
            ChannelMsg::Eof | ChannelMsg::Close if exit_status.is_some() => break,
            ChannelMsg::Eof | ChannelMsg::Close => {}
            _ => {}
        }
    }
    let status = exit_status.ok_or_else(|| "root 文件传输未返回退出状态".to_string())?;
    if status != 0 {
        let detail = detail.trim();
        let detail = if detail.is_empty() {
            String::new()
        } else {
            format!("：{}", detail.chars().take(512).collect::<String>())
        };
        return Err(format!("root 文件传输命令失败（exit={status}）{detail}"));
    }
    Ok(status)
}

/// Execute a `su -c` command through a PTY and complete the password
/// handshake before sending any command input. Some PAM/su combinations drop
/// bytes that arrive before the password prompt, even though a normal shell
/// accepts them from the PTY input queue. The marker printed by
/// `su_exec_command` also gives passwordless/root callers a safe point at
/// which to send payload data.
const SU_EXEC_OUTPUT_CAP: usize = 64 * 1024;

#[allow(clippy::too_many_arguments)]
async fn exec_su_command_with_pty_input<H: russh::client::Handler>(
    handle: &Handle<H>,
    command: &str,
    password: Option<&str>,
    input: Option<&[u8]>,
    send_eof: bool,
    command_timeout: Duration,
    command_timeout_message: &str,
    output_cap: usize,
) -> Result<(String, Option<u32>), String> {
    let auth_started_at = Instant::now();
    let auth_timeout_message = "su 认证超时：服务器未在 10 秒内响应";
    let mut channel = timeout(SUDO_VERIFY_TIMEOUT, handle.channel_open_session())
        .await
        .map_err(|_| auth_timeout_message.to_string())?
        .map_err(|error| error.to_string())?;
    let auth_remaining = SUDO_VERIFY_TIMEOUT.saturating_sub(auth_started_at.elapsed());
    timeout(auth_remaining, request_root_exec_pty(&channel))
        .await
        .map_err(|_| auth_timeout_message.to_string())??;
    let auth_remaining = SUDO_VERIFY_TIMEOUT.saturating_sub(auth_started_at.elapsed());
    timeout(auth_remaining, channel.exec(true, command))
        .await
        .map_err(|_| auth_timeout_message.to_string())?
        .map_err(|error| error.to_string())?;

    let marker = SU_EXEC_OUTPUT_MARKER.as_bytes();
    let mut output = Vec::new();
    let mut password_sent = password.is_none();
    let mut input_sent = input.is_none();
    let mut exit_status = None;
    let mut marker_seen = false;
    let mut password_prompt_seen = false;

    loop {
        let wait_timeout = if marker_seen {
            command_timeout
        } else {
            SUDO_VERIFY_TIMEOUT.saturating_sub(auth_started_at.elapsed())
        };
        let wait_timeout_message = if marker_seen {
            command_timeout_message
        } else {
            auth_timeout_message
        };
        let message = timeout(wait_timeout, channel.wait())
            .await
            .map_err(|_| wait_timeout_message.to_string())?;
        let Some(message) = message else {
            break;
        };
        match message {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                let bytes = data.as_ref();
                if output.len() < output_cap {
                    let remaining = output_cap - output.len();
                    output.extend_from_slice(&bytes[..bytes.len().min(remaining)]);
                }
                if !marker_seen {
                    marker_seen = output.windows(marker.len()).any(|window| window == marker);
                    if !marker_seen && !password_sent && !password_prompt_seen {
                        let visible = visible_shell_text(&String::from_utf8_lossy(&output));
                        password_prompt_seen =
                            visible.to_ascii_lowercase().contains("password") || visible.contains("密码");
                    }
                }

                if !password_sent && (password_prompt_seen || marker_seen) {
                    if let Some(password) = password {
                        if password_prompt_seen {
                            channel
                                .data_bytes(format!("{password}\n").into_bytes())
                                .await
                                .map_err(|error| error.to_string())?;
                        }
                    }
                    password_sent = true;
                }
                if marker_seen && !input_sent {
                    if let Some(input) = input {
                        channel
                            .data_bytes(input.to_vec())
                            .await
                            .map_err(|error| error.to_string())?;
                        if send_eof {
                            channel
                                .data_bytes(vec![0x04])
                                .await
                                .map_err(|error| error.to_string())?;
                        }
                    }
                    input_sent = true;
                }
            }
            ChannelMsg::ExitStatus {
                exit_status: status,
            } => {
                exit_status = Some(status);
            }
            ChannelMsg::Eof | ChannelMsg::Close if exit_status.is_some() => break,
            ChannelMsg::Eof | ChannelMsg::Close => {}
            _ => {}
        }
    }

    Ok((String::from_utf8_lossy(&output).into_owned(), exit_status))
}

/// Run a short shell command through the independent exec channel, preserving
/// the root prompt deadline used by existing file operations.
async fn exec_shell_file_command(
    handle: &Handle<ClientHandler>,
    command: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
) -> Result<String, String> {
    let timeout_message = if access_method == RootFileAccessMethod::Su || sudo_password.is_some() {
        "root 认证超时：服务器未在 10 秒内响应，可能密码错误或网络中断"
    } else {
        "root 认证超时：服务器未在 10 秒内响应"
    };
    exec_shell_file_command_with_timeout(
        handle,
        command,
        access_method,
        sudo_user,
        sudo_password,
        SUDO_VERIFY_TIMEOUT,
        timeout_message,
    )
    .await
}

async fn exec_shell_file_command_with_timeout(
    handle: &Handle<ClientHandler>,
    command: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
    command_timeout: Duration,
    timeout_message: &str,
) -> Result<String, String> {
    let (output, status, _) = exec_root_shell_command_with_status(
        handle,
        command,
        access_method,
        sudo_user,
        sudo_password,
        command_timeout,
        timeout_message,
        None,
    )
    .await?;
    if status != 0 {
        let detail = output.trim();
        let detail = if detail.is_empty() {
            String::new()
        } else {
            format!("：{}", detail.chars().take(512).collect::<String>())
        };
        return Err(format!("root 文件命令失败（exit={status}）{detail}"));
    }
    Ok(output)
}

#[allow(clippy::too_many_arguments)]
async fn exec_root_shell_command_with_status<H: russh::client::Handler>(
    handle: &Handle<H>,
    command: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
    command_timeout: Duration,
    timeout_message: &str,
    output_cap: Option<usize>,
) -> Result<(String, u32, bool), String> {
    let command = if access_method == RootFileAccessMethod::Su {
        su_exec_command(command)
    } else {
        command.to_string()
    };
    let (full_cmd, password) = root_file_command(access_method, sudo_user, sudo_password, &command);

    // The whole command needs a deadline: a bad root credential may keep the
    // PTY open, while SHA-256 commands use a size-derived deadline.
    let (output, exit_status, truncated) = if access_method == RootFileAccessMethod::Su {
        let output_cap = output_cap.unwrap_or(SU_EXEC_OUTPUT_CAP);
        let (output, status) = match timeout(
            command_timeout,
            exec_su_command_with_pty_input(
                handle,
                &full_cmd,
                password.as_deref(),
                None,
                false,
                command_timeout,
                timeout_message,
                output_cap,
            ),
        )
        .await
        {
            Ok(inner) => inner?,
            Err(_) => return Err(timeout_message.to_string()),
        };
        let truncated = output.len() >= output_cap;
        (output, status, truncated)
    } else {
        let stdin = password.map(|password| format!("{password}\n")).unwrap_or_default();
        let result = timeout(
            command_timeout,
            crate::sessions::system_metrics::exec_command_with_stdin_status_timeout_detailed(
                handle, &full_cmd, &stdin, false, command_timeout, output_cap,
            ),
        )
        .await
        .map_err(|_| timeout_message.to_string())??;
        if result.timed_out {
            return Err(timeout_message.to_string());
        }
        (result.output, result.exit_code, result.output_truncated)
    };

    let lower = output.to_lowercase();
    if exit_status != Some(0)
        && (root_access_auth_failed(&lower)
            || lower.contains("a password is required")
            || lower.contains("no password was provided")
            || lower.contains("sudo: permission denied")
            || (access_method == RootFileAccessMethod::Su
                && (lower.contains("password") || output.contains("密码"))
                && !output.contains(SU_EXEC_OUTPUT_MARKER)))
    {
        return Err(match access_method {
            RootFileAccessMethod::Sudo => "sudo 认证失败：密码错误或未授予 sudo 权限".to_string(),
            RootFileAccessMethod::Su => "su 认证失败：密码错误或未授予 su 权限".to_string(),
        });
    }

    let status = exit_status.ok_or_else(|| "root 文件命令未返回退出状态".to_string())?;
    let output = if access_method == RootFileAccessMethod::Su {
        match strip_su_exec_output(&output) {
            Ok(body) => body,
            Err(error) if status == 0 => return Err(error),
            Err(_) => output,
        }
    } else {
        output
    };
    Ok((output, status, truncated))
}

pub(crate) fn effective_remote_file_type(
    is_dir: bool,
    is_link: bool,
    link_target_is_dir: bool,
) -> &'static str {
    if is_dir || (is_link && link_target_is_dir) {
        "folder"
    } else {
        "file"
    }
}

/// Read a file via the active root strategy + base64 (binary-safe over exec).
/// Decodes the result using the given encoding (mirrors Electron's
/// `readRemoteFileViaShell` + `decodeBuffer`).
const ROOT_READ_BASE64_START: &str = "__FILETERM_READ_BASE64_START__";
const ROOT_READ_BASE64_END: &str = "__FILETERM_READ_BASE64_END__";

const ROOT_READ_LIMIT_EXIT: u32 = 42;

fn root_read_shell_command(path: &str, max_bytes: usize) -> String {
    // sudo/PTY implementations may put diagnostics on the same collected
    // stream as stdout. Frame the payload so those diagnostics can never be
    // mistaken for base64 data. `set -e` keeps a missing/unreadable file a
    // failed command instead of turning it into a successful empty read.
    let path = shell_quote(path);
    format!(
        "set -e\ntest -f {path}\nsize=$(LC_ALL=C wc -c < {path})\nif [ \"$size\" -gt {max_bytes} ]; then exit {ROOT_READ_LIMIT_EXIT}; fi\nprintf '%s\\n' {}\nbase64 < {path} 2>/dev/null\nprintf '%s\\n' {}",
        shell_quote(ROOT_READ_BASE64_START),
        shell_quote(ROOT_READ_BASE64_END),
    )
}

fn extract_root_read_base64(output: &str) -> Result<String, String> {
    let start = output
        .find(ROOT_READ_BASE64_START)
        .ok_or_else(|| "root 文件命令未返回 base64 起始标记".to_string())?;
    let payload_start = start + ROOT_READ_BASE64_START.len();
    let payload = &output[payload_start..];
    let end = payload
        .find(ROOT_READ_BASE64_END)
        .ok_or_else(|| "root 文件命令未返回 base64 结束标记".to_string())?;
    Ok(payload[..end]
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect())
}

fn root_read_output_cap(max_bytes: usize) -> usize {
    // Include Base64 expansion, PTY CRLF wrapping and room for framing and prompts.
    let encoded_limit = max_bytes.div_ceil(3) * 4;
    encoded_limit + encoded_limit.div_ceil(64) * 2 + SU_EXEC_OUTPUT_CAP
}

fn decode_root_read_output(output: &str, encoding: &str, max_bytes: usize) -> Result<String, String> {
    let trimmed = extract_root_read_base64(output)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&trimmed)
        .map_err(|error| format!("base64 decode failed: {error}"))?;
    crate::sessions::file_read::check_size(bytes.len(), max_bytes)?;
    decode_bytes(&bytes, encoding)
}

#[allow(clippy::too_many_arguments)]
async fn exec_read_file_via_shell<H: russh::client::Handler>(
    handle: &Handle<H>,
    path: &str,
    encoding: &str,
    max_bytes: usize,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
    operation_timeout: Duration,
) -> Result<String, String> {
    let cmd = root_read_shell_command(path, max_bytes);
    let (output, status, truncated) = exec_root_shell_command_with_status(
        handle,
        &cmd,
        access_method,
        sudo_user,
        sudo_password,
        operation_timeout,
        "root 文件读取超时",
        Some(root_read_output_cap(max_bytes)),
    )
    .await?;
    if status == ROOT_READ_LIMIT_EXIT {
        return Err(format!(
            "File exceeds the {max_bytes} byte text read limit; download it instead"
        ));
    }
    if status != 0 {
        return Err(format!("root 文件读取失败（exit={status}）"));
    }
    if truncated {
        return Err(format!("root 文件读取输出被截断，编辑器最多读取 {max_bytes} 字节"));
    }
    decode_root_read_output(&output, encoding, max_bytes)
}

async fn stream_root_file(
    handle: &Handle<ClientHandler>,
    cmd: String,
    bytes: &[u8],
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
) -> Result<(), String> {
    let command = if access_method == RootFileAccessMethod::Su {
        su_exec_command(&cmd)
    } else {
        cmd
    };
    let (full_cmd, password) = root_file_command(access_method, sudo_user, sudo_password, &command);
    let encoded_input = if access_method == RootFileAccessMethod::Su {
        // A PTY normally runs in canonical mode, whose input line limit is
        // commonly 4096 bytes. Keep every base64 line below that limit while
        // preserving 3-byte block boundaries so concatenated lines decode to
        // the original bytes exactly.
        let mut lines = String::new();
        for chunk in bytes.chunks(3000) {
            lines.push_str(&base64::engine::general_purpose::STANDARD.encode(chunk));
            lines.push('\n');
        }
        if lines.is_empty() {
            lines.push('\n');
        }
        lines
    } else {
        format!(
            "{}\n",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    };
    let (output, exit_status) = if access_method == RootFileAccessMethod::Su {
        exec_su_command_with_pty_input(
            handle,
            &full_cmd,
            password.as_deref(),
            Some(encoded_input.as_bytes()),
            true,
            SUDO_VERIFY_TIMEOUT,
            "su 认证超时：服务器未在 10 秒内响应",
            SU_EXEC_OUTPUT_CAP,
        )
        .await?
    } else {
        let stdin = if let Some(pwd) = password {
            format!("{}\n{}", pwd, encoded_input)
        } else {
            encoded_input
        };
        crate::sessions::system_metrics::exec_command_with_stdin_status(handle, &full_cmd, &stdin)
            .await?
    };
    let lower = output.to_lowercase();
    if root_access_auth_failed(&lower)
        || (access_method == RootFileAccessMethod::Su
            && (lower.contains("password") || output.contains("密码"))
            && !output.contains(SU_EXEC_OUTPUT_MARKER))
    {
        return Err(match access_method {
            RootFileAccessMethod::Sudo => "sudo authentication failed".to_string(),
            RootFileAccessMethod::Su => "su authentication failed".to_string(),
        });
    }
    let status = exit_status.ok_or_else(|| "root 写入命令未返回退出状态".to_string())?;
    if status != 0 {
        return Err(format!("root 写入命令失败（exit={status}）"));
    }
    if access_method == RootFileAccessMethod::Su {
        strip_su_exec_output(&output)?;
    }

    Ok(())
}

/// Write a file via the active root strategy + base64 (binary-safe). Encodes the content
/// using the given encoding before base64-wrapping (mirrors Electron's
/// `writeRemoteFileViaShell` + `encodeText`).
async fn exec_write_file_via_shell(
    handle: &Handle<ClientHandler>,
    path: &str,
    content: &str,
    encoding: &str,
    access_method: RootFileAccessMethod,
    sudo_user: &Option<String>,
    sudo_password: &Option<String>,
) -> Result<(), String> {
    let bytes = encode_text(content, encoding)?;
    let staging_path = editor_staging_path(path);
    // Never stream editor content directly into the destination. The old
    // `base64 -d | tee destination` pipeline truncated the original first,
    // and a failed/truncated base64 stage could still be reported successful
    // because the shell returned tee's status.
    let cmd = root_editor_write_shell_command(&staging_path, bytes.len() as u64);
    stream_root_file(handle, cmd, &bytes, access_method, sudo_user, sudo_password).await?;
    replace_root_remote_file(
        handle,
        &staging_path,
        path,
        access_method,
        sudo_user,
        sudo_password,
    )
    .await
    .map_err(|error| format!("远端文件提交失败（临时文件保留：{staging_path}）：{error}"))?;

    exec_shell_file_command(
        handle,
        &root_editor_verify_shell_command(path, bytes.len() as u64),
        access_method,
        sudo_user,
        sudo_password,
    )
    .await
    .map(|_| ())
    .map_err(|error| format!("远端文件提交后校验失败：{error}"))?;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// Formatting helpers
// ─────────────────────────────────────────────────────────────────────────────
