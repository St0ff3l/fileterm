use super::*;

pub(super) const REQUEST_SSH_TAB: &str = "request_ssh_tab";
pub(super) const USAGE: &str = "Usage: fileterm ssh --host HOST --user USER [--port PORT] [--title TITLE] [--empty-password]
Request a temporary, foreground SSH terminal in the running FileTerm app. Confirm the endpoint in FileTerm. Use --empty-password only when the gateway supplies authentication. Otherwise enter credentials in FileTerm.";

pub(super) fn cli_request(options: &[String]) -> Result<BridgeRequest, String> {
    let (values, flags) = parse_cli_options_with_flags(
        options,
        &["host", "user", "port", "title", "empty-password"],
        &["empty-password"],
    )
    // A stray argument can be the gateway ticket. Never echo it in a parse error.
    .map_err(|_| format!("Invalid SSH launch arguments. {USAGE}"))?;
    let mut params = cli_values_to_params(&values)?;
    params["empty_password"] = json!(flags.contains("empty-password"));
    SshLaunch::parse(&params)?;
    Ok(cli_bridge_request(REQUEST_SSH_TAB, params))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SshLaunch {
    host: String,
    user: String,
    port: Option<std::num::NonZeroU16>,
    title: Option<String>,
    #[serde(default)]
    empty_password: bool,
}

impl SshLaunch {
    pub(super) fn parse(params: &Value) -> Result<Self, String> {
        if !params.is_object() {
            return Err("Expected SSH launch options".into());
        }
        let mut launch: Self = Self::deserialize(params).map_err(|_| {
            "Expected --host and --user, optional --port (1-65535), --title and --empty-password"
        })?;
        if launch.host.chars().any(char::is_control) {
            return Err("Invalid SSH host".into());
        }
        launch.host = crate::services::connections::valid_host(&launch.host)
            .filter(|host| {
                host.len() <= 253
                    && host.chars().all(|ch| {
                        ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_' | ':' | '%')
                    })
            })
            .ok_or("Invalid SSH host")?;
        for value in std::iter::once(&launch.user).chain(launch.title.as_ref()) {
            if value.trim().is_empty()
                || value.len() > 256
                || value.contains(['{', '}'])
                || value.chars().any(|ch| {
                    ch.is_control()
                        || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                })
            {
                return Err("Invalid SSH user or title".into());
            }
        }
        Ok(launch)
    }

    fn port(&self) -> u16 {
        self.port.map_or(22, |port| port.get())
    }

    pub(super) fn approval(&self) -> ActionApprovalDetails {
        let host = &self.host;
        let port = self.port();
        // Teleport sends a session ticket as the SSH username. Only show the dial target.
        let endpoint = if host.contains(':') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        ActionApprovalDetails {
            title: "FileTerm 外部操作需要确认".into(),
            summary: "在前台打开一次性 SSH 终端，不保存连接".into(),
            target: Some(endpoint),
            details: None,
            destructive: false,
            requires_risk_acknowledgement: false,
        }
    }

    pub(super) fn profile(&self) -> Value {
        // A gateway ticket is for one interactive shell, not auxiliary SSH channels.
        json!({
            "type": "ssh", "name": self.title.as_ref().unwrap_or(&self.host),
            "host": self.host, "port": self.port(), "username": self.user,
            "authType": "password", "useEmptyPassword": self.empty_password,
            "reconnectMode": "none", "enableExecChannel": false, "sftpEnabled": false,
            "enableResourceMonitoring": false, "followShellCwd": false,
        })
    }
}

#[cfg(test)]
mod tests;
