// The prompt payload is kept explicit at this boundary so the password source,
// target identity, and local-only display fields cannot be accidentally mixed
// with the visible terminal input route.
#[allow(clippy::too_many_arguments)]
async fn request_sudo_password_prompt(
    app: &AppHandle,
    state: &crate::services::workspace::WorkspaceState,
    tab_id: &str,
    expected_session_revision: Option<&str>,
    kind: PrivilegedCommandKind,
    host: &str,
    shell_user: Option<&str>,
    cwd: Option<&str>,
    command: &str,
    privileged_prompt_notice: Option<PrivilegedPromptNotice>,
    cancellation: Option<&CancellationToken>,
) -> Result<(String, bool), AppError> {
    let needed_code = match kind {
        PrivilegedCommandKind::Sudo => SUDO_PASSWORD_NEEDED,
        PrivilegedCommandKind::Su => SU_PASSWORD_NEEDED,
    };
    let notify = |status: &str| {
        if let Some(notice) = privileged_prompt_notice.as_ref() {
            notice(needed_code, status);
        }
    };
    if !state.has_sudo_password_renderer().await || !main_window_exists(app) {
        notify("unavailable");
        return Err(AppError::Command(needed_code.to_string()));
    }
    app.show_main_window();
    let current_session_revision = state.ai_session_revision(tab_id).await.to_string();
    let expected_session_revision = expected_session_revision
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&current_session_revision)
        .to_string();
    let request_id = format!("sudo-password-{}", uuid::Uuid::new_v4());
    let (sender, receiver) = oneshot::channel();
    let pending = crate::services::workspace::PendingSudoPassword {
        tab_id: tab_id.to_string(),
        expected_session_revision,
        sender,
        config_field: None,
    };
    if !state
        .insert_pending_sudo_password(request_id.clone(), pending)
        .await
    {
        notify("unavailable");
        return Err(AppError::Command(needed_code.to_string()));
    }
    let payload = serde_json::json!({
        "requestId": request_id,
        "tabId": tab_id,
        "kind": match kind {
            PrivilegedCommandKind::Sudo => "sudo",
            PrivilegedCommandKind::Su => "su",
        },
        "host": host,
        "shellUser": shell_user,
        "cwd": cwd,
        "command": command,
    });
    if let Err(error) = app.emit("sudo:password-request", payload) {
        notify("unavailable");
        state
            .pending_sudo_passwords
            .write()
            .await
            .remove(&request_id);
        crate::services::logging::warn(
            app,
            "security",
            format!("privileged password prompt delivery failed: {error}"),
        );
        return Err(AppError::Command(needed_code.to_string()));
    }
    notify("requested");

    let response = match cancellation {
        Some(cancellation) => tokio::select! {
            _ = cancellation.cancelled() => {
                state
                    .pending_sudo_passwords
                    .write()
                    .await
                    .remove(&request_id);
                emit_sudo_password_prompt_cancelled(app, &request_id);
                notify("aborted");
                return Err(remote_exec_cancelled_error());
            }
            response = timeout(PRIVILEGED_PASSWORD_PROMPT_TIMEOUT, receiver) => response,
        },
        None => timeout(PRIVILEGED_PASSWORD_PROMPT_TIMEOUT, receiver).await,
    };
    let response = match response {
        Ok(Ok(response)) => response,
        failure => {
            notify(if failure.is_err() { "timed-out" } else { "cancelled" });
            state
                .pending_sudo_passwords
                .write()
                .await
                .remove(&request_id);
            emit_sudo_password_prompt_cancelled(app, &request_id);
            return Err(AppError::Command(
                match kind {
                    PrivilegedCommandKind::Sudo => SUDO_PASSWORD_CANCELLED,
                    PrivilegedCommandKind::Su => SU_PASSWORD_CANCELLED,
                }
                .to_string(),
            ));
        }
    };
    if let Err(error) = check_cancellation(cancellation) {
        notify("aborted");
        return Err(error);
    }
    if response.cancelled {
        notify("cancelled");
        return Err(AppError::Command(
            match kind {
                PrivilegedCommandKind::Sudo => SUDO_PASSWORD_CANCELLED,
                PrivilegedCommandKind::Su => SU_PASSWORD_CANCELLED,
            }
            .to_string(),
        ));
    }
    let password = response.value.ok_or_else(|| {
        notify("unavailable");
        AppError::Command(
            match kind {
                PrivilegedCommandKind::Sudo => SUDO_PASSWORD_NEEDED,
                PrivilegedCommandKind::Su => SU_PASSWORD_NEEDED,
            }
            .to_string(),
        )
    })?;
    validate_privileged_password(&password)?;
    notify("input-completed");
    Ok((password, response.save))
}

fn remote_exec_cancelled_error() -> AppError {
    AppError::Command(AI_REQUEST_CANCELLED.to_string())
}

fn check_cancellation(cancellation: Option<&CancellationToken>) -> Result<(), AppError> {
    if cancellation.is_some_and(|token| token.is_cancelled()) {
        return Err(remote_exec_cancelled_error());
    }
    Ok(())
}

fn emit_sudo_password_prompt_cancelled(app: &AppHandle, request_id: &str) {
    let _ = app.emit(
        "sudo:password-request-cancelled",
        serde_json::json!({ "requestId": request_id }),
    );
}

fn main_window_exists(app: &AppHandle) -> bool {
    app.has_window("main")
}

fn privileged_command_kind(command: &str) -> Option<PrivilegedCommandKind> {
    let trimmed = command.trim_start();
    if trimmed == "sudo"
        || trimmed
            .strip_prefix("sudo")
            .is_some_and(starts_with_shell_space)
    {
        return Some(PrivilegedCommandKind::Sudo);
    }
    if trimmed == "su"
        || trimmed
            .strip_prefix("su")
            .is_some_and(starts_with_shell_space)
    {
        return Some(PrivilegedCommandKind::Su);
    }
    None
}

fn starts_with_shell_space(value: &str) -> bool {
    value.chars().next().is_some_and(char::is_whitespace)
}

fn validate_privileged_password(password: &str) -> Result<(), AppError> {
    if password.is_empty()
        || password.len() > MAX_REMOTE_EXEC_SECRET_BYTES
        || password.chars().any(char::is_control)
    {
        return Err(AppError::Command(
            "Privileged command password input is invalid".to_string(),
        ));
    }
    Ok(())
}

// Inspect only the leading command. A quoted script passed to sh -c runs after sudo.
fn sudo_input_redirected(suffix: &str) -> bool {
    let mut quote = None;
    let mut chars = suffix.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), _) => {}
            (_, '\\') => {
                chars.next();
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, '<') => return true,
            (None, ';' | '|' | '\n') => break,
            (None, '&') if chars.as_str().starts_with('&') => break,
            _ => {}
        }
    }
    false
}

pub(crate) fn wrap_sudo_command(
    command: &str,
) -> Result<(String, crate::sessions::system_metrics::ExecPty), AppError> {
    use crate::sessions::system_metrics::ExecPty;
    let suffix = command
        .trim_start()
        .strip_prefix("sudo")
        .unwrap_or_default();
    if !sudo_input_redirected(suffix) {
        return Ok((format!("sudo -S -p ''{suffix}"), ExecPty::None));
    }
    // The shell installs a here-document or file on fd 0 before invoking sudo.
    // Leave it untouched and authenticate on the channel's controlling terminal.
    let mut takes_argument = false;
    for word in suffix.split_whitespace() {
        if takes_argument {
            takes_argument = false;
            continue;
        }
        if !word.starts_with('-') || word == "--" {
            break;
        }
        if matches!(word, "--stdin" | "--prompt" | "--askpass")
            || word.starts_with("--prompt=")
            || (!word.starts_with("--") && word.contains(['S', 'p', 'A']))
        {
            return Err(AppError::Command("Remove sudo -S, -p or -A when redirecting stdin. FileTerm handles authentication on a separate terminal.".into()));
        }
        takes_argument = matches!(word, "-u" | "--user" | "-g" | "--group" | "-D" | "--chdir");
    }
    let marker = format!("__FILETERM_SUDO_{}__", uuid::Uuid::new_v4().simple());
    Ok((format!("sudo -p '{marker}'{suffix}"), ExecPty::Sudo(marker)))
}

fn resolve_privileged_password(
    kind: PrivilegedCommandKind,
    explicit_password: Option<String>,
    saved_password: Option<String>,
) -> Result<String, AppError> {
    let password = explicit_password.or(saved_password).ok_or_else(|| {
        AppError::Command(
            match kind {
                PrivilegedCommandKind::Sudo => SUDO_PASSWORD_NEEDED,
                PrivilegedCommandKind::Su => SU_PASSWORD_NEEDED,
            }
            .to_string(),
        )
    })?;
    validate_privileged_password(&password)?;
    Ok(password)
}

fn detect_privileged_auth_failure(output: &str, kind: PrivilegedCommandKind) -> bool {
    output.lines().any(|line| {
        let line = line.trim().to_ascii_lowercase();
        match kind {
            PrivilegedCommandKind::Sudo => {
                matches!(
                    line.as_str(),
                    "sorry, try again."
                        | "sudo: incorrect password"
                        | "sudo: authentication failure"
                        | "sudo: a password is required"
                ) || line
                    .strip_prefix("sudo: ")
                    .and_then(|s| s.split_once(' '))
                    .is_some_and(|(count, reason)| {
                        count.parse::<u32>().is_ok()
                            && matches!(
                                reason,
                                "incorrect password attempt" | "incorrect password attempts"
                            )
                    })
            }
            PrivilegedCommandKind::Su => matches!(
                line.as_str(),
                "su: authentication failure"
                    | "su: incorrect password"
                    | "su: sorry"
                    | "su: sorry."
            ),
        }
    })
}

pub(crate) struct PrivilegedCompletion {
    app: AppHandle,
    kind: PrivilegedCommandKind,
    revision: String,
    used_saved_password: bool,
    save: Option<crate::services::profile_ops::PendingPrivilegedCredential>,
}

impl std::fmt::Debug for PrivilegedCompletion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PrivilegedCompletion")
    }
}

impl PrivilegedCompletion {
    fn finish(self, exit: Option<u32>, output: &str) -> Result<(), AppError> {
        let state = self
            .app
            .state::<crate::services::workspace::WorkspaceState>();
        if exit == Some(1) && detect_privileged_auth_failure(output, self.kind) {
            if self.used_saved_password {
                // Prompt on the next request without deleting or replaying anything.
                state
                    .rejected_privileged_credentials
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(self.revision);
            }
            return Err(AppError::Command(
                match self.kind {
                    PrivilegedCommandKind::Sudo => SUDO_AUTH_FAILURE,
                    PrivilegedCommandKind::Su => SU_AUTH_FAILURE,
                }
                .into(),
            ));
        }
        if let (Some(0), Some(password)) = (exit, self.save) {
            password.save(&self.app, &self.revision)?;
            state
                .rejected_privileged_credentials
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&self.revision);
        }
        Ok(())
    }

    pub(crate) fn finish_background(self, exit: Option<u32>, output: &[u8]) {
        let app = self.app.clone();
        if let Err(AppError::Storage(_) | AppError::Serialization(_)) =
            self.finish(exit, &String::from_utf8_lossy(output))
        {
            crate::services::logging::warn(&app, "security", "后台命令结束后未能保存提权密码");
        }
    }
}

impl PrivilegedCommandKind {
    fn field(self) -> &'static str {
        match self {
            Self::Sudo => "sudoPassword",
            Self::Su => "suPassword",
        }
    }
}

fn prepare_remote_exec(
    app: &AppHandle,
    profile_id: &str,
    command: &str,
    sudo_password: Option<String>,
    su_password: Option<String>,
    save_sudo_password: bool,
    save_su_password: bool,
) -> Result<PreparedRemoteExec, AppError> {
    let kind = privileged_command_kind(command);
    let has_any_credential_input =
        sudo_password.is_some() || su_password.is_some() || save_sudo_password || save_su_password;
    let Some(kind) = kind else {
        if has_any_credential_input {
            return Err(AppError::Command(
                "Privileged password parameters require a sudo or su command".to_string(),
            ));
        }
        return Ok(PreparedRemoteExec {
            command: command.to_string(),
            stdin: None,
            request_pty: false.into(),
            completion: None,
        });
    };

    let (explicit_password, save_password) = match kind {
        PrivilegedCommandKind::Sudo => {
            if su_password.is_some() || save_su_password {
                return Err(AppError::Command(
                    "su password parameters cannot be used with a sudo command".to_string(),
                ));
            }
            (sudo_password, save_sudo_password)
        }
        PrivilegedCommandKind::Su => {
            if sudo_password.is_some() || save_sudo_password {
                return Err(AppError::Command(
                    "sudo password parameters cannot be used with a su command".to_string(),
                ));
            }
            (su_password, save_su_password)
        }
    };

    if save_password && explicit_password.is_none() {
        return Err(AppError::Command(
            "Saving a privileged password requires a one-shot password value".to_string(),
        ));
    }
    let field = kind.field();
    let (command, request_pty) = match kind {
        PrivilegedCommandKind::Sudo => wrap_sudo_command(command)?,
        PrivilegedCommandKind::Su => (command.to_owned(), true.into()),
    };
    let (mut saved_password, revision) =
        crate::services::profile_ops::read_privileged_credential(app, profile_id, field)?;
    if app
        .state::<crate::services::workspace::WorkspaceState>()
        .rejected_privileged_credentials
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&revision)
    {
        saved_password = None;
    }
    let used_saved_password = explicit_password.is_none();
    let password = resolve_privileged_password(kind, explicit_password, saved_password)?;
    Ok(PreparedRemoteExec {
        command,
        stdin: Some(format!("{password}\n")),
        request_pty,
        completion: Some(PrivilegedCompletion {
            app: app.clone(),
            kind,
            revision,
            used_saved_password,
            save: save_password
                .then(|| {
                    crate::services::profile_ops::PendingPrivilegedCredential::new(
                        app, profile_id, field, &password,
                    )
                })
                .transpose()?,
        }),
    })
}
