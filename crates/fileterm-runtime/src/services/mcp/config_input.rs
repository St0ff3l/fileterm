use super::*;
use crate::runtime::EventTarget;
use crate::services::workspace::{PendingSudoPassword, WorkspaceState};
use crate::sessions::WorkerCmd;
use std::net::IpAddr;
use tokio::{
    sync::oneshot,
    time::{timeout_at, Instant},
};

pub(super) const CREATE_REMOTE_ENV_FILE: &str = "create_remote_env_file";
pub(super) const INPUT_SINGLE: &str = "input_single";
pub(super) const INPUT_MULTIPLE: &str = "input_multiple";
pub(super) const CONFIG_INPUT_UNAVAILABLE: &str = "FILETERM_CONFIG_INPUT_UNAVAILABLE";
pub(super) const CONFIG_INPUT_CANCELLED: &str = "FILETERM_CONFIG_INPUT_CANCELLED";
pub(super) const CONFIG_INPUT_WRITE_FAILED: &str = "FILETERM_CONFIG_INPUT_WRITE_FAILED";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ConfigInputKind {
    IpAddress,
    Username,
    ApiKey,
    Token,
    Password,
    Secret,
}

impl ConfigInputKind {
    fn infer(name: &str) -> Self {
        let upper = name.to_ascii_uppercase();
        let parts: Vec<_> = upper
            .split(['_', '-', '.'])
            .filter(|part| !part.is_empty())
            .collect();
        if parts
            .iter()
            .any(|part| matches!(*part, "PASSWORD" | "PASSWD" | "PASSPHRASE" | "PASS" | "PWD"))
        {
            Self::Password
        } else if parts.windows(2).any(|parts| parts == ["API", "KEY"]) || parts.contains(&"APIKEY")
        {
            Self::ApiKey
        } else if parts.contains(&"TOKEN") {
            Self::Token
        } else if parts
            .iter()
            .any(|part| matches!(*part, "SECRET" | "KEY" | "CREDENTIAL" | "CREDENTIALS"))
        {
            Self::Secret
        } else if matches!(parts.last(), Some(&"USERNAME" | &"USER" | &"ACCOUNT")) {
            Self::Username
        } else if matches!(parts.last(), Some(&"IP" | &"IPV4" | &"IPV6"))
            || parts.ends_with(&["IP", "ADDRESS"])
        {
            Self::IpAddress
        } else {
            Self::Secret
        }
    }

    pub(crate) fn validate(self, value: &str) -> Result<(), AppError> {
        if value.trim().is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
            return Err(AppError::Command(
                "Enter a nonempty value on one line (up to 4096 bytes).".into(),
            ));
        }
        if self == Self::IpAddress && value.parse::<IpAddr>().is_err() {
            return Err(AppError::Command(
                "Enter a valid IPv4 or IPv6 address.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InputOperation {
    Env,
    Json,
    Text,
}

impl InputOperation {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "create_remote_env" => Ok(Self::Env),
            "create_remote_json" => Ok(Self::Json),
            "create_remote_text" => Ok(Self::Text),
            _ => Err("Unsupported local-input operation".into()),
        }
    }

    pub fn format(self) -> &'static str {
        match self {
            Self::Env => "raw",
            Self::Json => "json",
            Self::Text => "text",
        }
    }

    fn render(self, fields: Vec<(&str, String)>) -> Result<String, String> {
        match self {
            Self::Env => {
                use std::fmt::Write as _;
                let mut content = String::new();
                for (name, value) in fields {
                    // Compose env_file format: raw. Values are literal and cannot add lines.
                    writeln!(content, "{name}={value}").expect("writing to String is infallible");
                }
                Ok(content)
            }
            Self::Json => {
                let object: serde_json::Map<String, Value> = fields
                    .into_iter()
                    .map(|(name, value)| (name.to_string(), Value::String(value)))
                    .collect();
                serde_json::to_string_pretty(&object).map_err(|_| CONFIG_INPUT_WRITE_FAILED.into())
            }
            Self::Text => fields
                .into_iter()
                .next()
                .map(|(_, value)| value)
                .ok_or_else(|| CONFIG_INPUT_WRITE_FAILED.into()),
        }
    }
}

pub(super) struct InputField {
    pub name: String,
    title: Option<String>,
    purpose: Option<String>,
}

pub(super) struct InputRequest {
    pub tab_id: String,
    pub path: String,
    pub service: String,
    pub operation: InputOperation,
    pub overwrite: bool,
    pub fields: Vec<InputField>,
}

fn input_display_text(params: &Value, key: &str, limit: usize) -> Result<String, String> {
    let text = required_string(params, key, limit * 4)?;
    if text.chars().count() > limit || text.chars().any(char::is_control) {
        return Err(format!(
            "{key} must be at most {limit} characters on one line"
        ));
    }
    Ok(text)
}

impl InputRequest {
    pub fn parse(action: &str, params: &Value) -> Result<Self, String> {
        validate_tool_arguments(&format!("fileterm_{action}"), params)?;
        let legacy = action == CREATE_REMOTE_ENV_FILE;
        let operation = if legacy {
            InputOperation::Env
        } else {
            InputOperation::parse(&required_string(params, "operation", 64)?)?
        };
        let tab_id = required_string(params, "tab_id", 256)?;
        let path = required_string(params, "path", 4096)?;
        let file_name = path.rsplit('/').next().unwrap_or_default();
        if !path.starts_with('/')
            || file_name.is_empty()
            || path.chars().any(char::is_control)
            || path.split('/').any(|part| matches!(part, "." | ".."))
        {
            return Err("Use an absolute path in the current SSH file view".into());
        }
        if operation == InputOperation::Env && !file_name.ends_with(".env") {
            return Err("The environment file path must end in .env".into());
        }
        let service = input_display_text(params, "service", 128)?;
        let items = if action == INPUT_SINGLE {
            std::slice::from_ref(params.get("field").ok_or("A field is required")?)
        } else {
            let minimum = if legacy { 1 } else { 2 };
            params
                .get("fields")
                .and_then(Value::as_array)
                .filter(|fields| (minimum..=8).contains(&fields.len()))
                .ok_or_else(|| format!("Supply {minimum} to 8 field descriptions"))?
                .as_slice()
        };
        if operation == InputOperation::Text && items.len() != 1 {
            return Err("The private-text operation accepts exactly one field".into());
        }
        let mut fields = Vec::with_capacity(items.len());
        for item in items {
            let (name, title, purpose) = if legacy && item.is_string() {
                (item.as_str().unwrap_or_default().to_string(), None, None)
            } else {
                let field = item.as_object().ok_or("Invalid field descriptor")?;
                if field
                    .keys()
                    .any(|key| !matches!(key.as_str(), "name" | "title" | "purpose"))
                    || (legacy && field.contains_key("purpose"))
                {
                    return Err("Fields accept descriptions only: name, title and purpose".into());
                }
                let title = (!legacy || field.contains_key("title"))
                    .then(|| input_display_text(item, "title", 100))
                    .transpose()?;
                let purpose = (!legacy)
                    .then(|| input_display_text(item, "purpose", 240))
                    .transpose()?;
                (required_string(item, "name", 64)?, title, purpose)
            };
            let valid_name = !name.is_empty()
                && name.len() <= 64
                && name.bytes().enumerate().all(|(index, byte)| {
                    byte.is_ascii_alphabetic()
                        || byte == b'_'
                        || (index > 0
                            && (byte.is_ascii_digit()
                                || (operation != InputOperation::Env
                                    && matches!(byte, b'-' | b'.'))))
                });
            if !valid_name {
                return Err("Invalid input field name".into());
            }
            if fields
                .iter()
                .any(|existing: &InputField| existing.name.eq_ignore_ascii_case(&name))
            {
                return Err("Duplicate input field name".into());
            }
            fields.push(InputField {
                name,
                title,
                purpose,
            });
        }
        Ok(Self {
            tab_id,
            path,
            service,
            operation,
            overwrite: optional_bool(params, "overwrite")?.unwrap_or(false),
            fields,
        })
    }
}

pub(super) async fn run_local_input(
    app: &AppHandle,
    bridge: &BridgeRequest,
    progress: Option<&mpsc::Sender<BridgeProgress>>,
    token: Option<Value>,
    cancellation: Option<&CancellationToken>,
) -> Result<Value, String> {
    let request = InputRequest::parse(&bridge.action, &bridge.params)?;
    let state = app.state::<WorkspaceState>();
    if app.is_web() || !app.has_window("main") {
        return Err(CONFIG_INPUT_UNAVAILABLE.into());
    }
    let revision = state.ai_session_revision(&request.tab_id).await;
    let (host, root) = {
        let sessions = state.sessions.read().await;
        let session = sessions
            .get(&request.tab_id)
            .filter(|session| {
                session.connected && matches!(session.file_access_mode.as_str(), "user" | "root")
            })
            .ok_or("FILETERM_SESSION_NOT_FOUND")?;
        (
            session.access_host.clone(),
            session.file_access_mode == "root",
        )
    };
    let ssh = state
        .tabs
        .read()
        .await
        .iter()
        .any(|tab| tab.id == request.tab_id && tab.session_type == "ssh");
    if !ssh {
        return Err("Private configuration files require an SSH session".into());
    }
    let worker = state
        .workers
        .read()
        .await
        .get(&request.tab_id)
        .cloned()
        .ok_or("FILETERM_SESSION_NOT_FOUND")?;
    let deadline = Instant::now() + PRIVILEGED_PASSWORD_PROMPT_TIMEOUT;
    let cancellation = cancellation.cloned().unwrap_or_default();
    let mut values = Vec::with_capacity(request.fields.len());
    for (index, field) in request.fields.iter().enumerate() {
        let kind = ConfigInputKind::infer(&field.name);
        let value = request_value(
            app,
            &state,
            &request,
            &host,
            root,
            revision,
            index,
            field,
            kind,
            deadline,
            &cancellation,
            progress,
            &token,
        )
        .await?;
        values.push((field.name.as_str(), value));
    }
    // The user may have changed connection scope while the input cards were open.
    enforce_mcp_access_policy(app, bridge).await?;
    if state.ai_session_revision(&request.tab_id).await != revision || cancellation.is_cancelled() {
        return Err(CONFIG_INPUT_CANCELLED.into());
    }
    let write_cancellation = cancellation.child_token();
    let _cancel_on_drop = write_cancellation.clone().drop_guard();
    let (respond_to, result) = oneshot::channel();
    let cmd = WorkerCmd::CreatePrivateConfigFile {
        path: request.path.clone(),
        root,
        overwrite: request.overwrite,
        content: request.operation.render(values)?,
        cancellation: write_cancellation,
        respond_to,
    };
    tokio::select! {
        biased;
        _ = cancellation.cancelled() => return Err(CONFIG_INPUT_CANCELLED.into()),
        result = timeout(Duration::from_secs(5), worker.send(cmd)) => {
            if !matches!(result, Ok(Ok(()))) {
                return Err(CONFIG_INPUT_WRITE_FAILED.into());
            }
        }
    }
    match timeout(Duration::from_secs(90), result).await {
        Ok(Ok(Ok(()))) => Ok(json!({
            "created": true,
            "path": request.path,
            "format": request.operation.format()
        })),
        _ => Err(CONFIG_INPUT_WRITE_FAILED.into()),
    }
}

#[allow(clippy::too_many_arguments)]
async fn request_value(
    app: &AppHandle,
    state: &WorkspaceState,
    request: &InputRequest,
    host: &str,
    root: bool,
    revision: u64,
    index: usize,
    field: &InputField,
    kind: ConfigInputKind,
    deadline: Instant,
    cancellation: &CancellationToken,
    progress: Option<&mpsc::Sender<BridgeProgress>>,
    token: &Option<Value>,
) -> Result<String, String> {
    if cancellation.is_cancelled() || Instant::now() >= deadline {
        return Err(CONFIG_INPUT_CANCELLED.into());
    }
    let request_id = format!("config-input-{}", uuid::Uuid::new_v4());
    let (sender, receiver) = oneshot::channel();
    let accepted = state
        .insert_pending_sudo_password(
            request_id.clone(),
            PendingSudoPassword {
                tab_id: request.tab_id.clone(),
                expected_session_revision: revision.to_string(),
                sender,
                config_field: Some(kind),
            },
        )
        .await;
    if !accepted {
        return Err(CONFIG_INPUT_UNAVAILABLE.into());
    }
    let window = || EventTarget::webview_window("main");
    app.show_main_window();
    let delivered = app
        .emit_to(
            window(),
            "sudo:password-request",
            json!({
                "kind": "config",
                "requestId": request_id,
                "tabId": request.tab_id,
                "host": host,
                "path": request.path,
                "root": root,
                "overwrite": request.overwrite,
                "service": request.service,
                "field": field.name,
                "title": field.title,
                "purpose": field.purpose,
                "format": request.operation.format(),
                "fieldKind": kind,
                "position": index + 1,
                "total": request.fields.len(),
            }),
        )
        .is_ok();
    let notice = |status: &str, code: &str| {
        if let Some(progress) = progress {
            let _ = progress.try_send(BridgeProgress {
                kind: "progress".into(),
                event: "config-input-prompt".into(),
                status: status.into(),
                code: code.into(),
                message: "Configuration input is handled in the FileTerm window. Wait for the current call; do not request the value in chat or repeat the call.".into(),
                progress_token: token.clone(),
            });
        }
    };
    let response = if delivered {
        notice("requested", "FILETERM_CONFIG_INPUT_REQUESTED");
        tokio::select! {
            _ = cancellation.cancelled() => None,
            value = timeout_at(deadline, receiver) => value.ok().and_then(Result::ok),
        }
    } else {
        None
    };
    state
        .pending_sudo_passwords
        .write()
        .await
        .remove(&request_id);
    let Some(value) = response
        .filter(|value| !value.cancelled)
        .and_then(|value| value.value)
    else {
        let _ = app.emit_to(
            window(),
            "sudo:password-request-cancelled",
            json!({"requestId": request_id}),
        );
        let code = if delivered {
            CONFIG_INPUT_CANCELLED
        } else {
            CONFIG_INPUT_UNAVAILABLE
        };
        notice(
            if delivered {
                "cancelled"
            } else {
                "unavailable"
            },
            code,
        );
        return Err(code.into());
    };
    notice("input-completed", "FILETERM_CONFIG_INPUT_COMPLETED");
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_context_and_agent_titles_without_accepting_values() {
        let mut params = json!({
            "tab_id": "example", "path": "/srv/database.extra.env", "service": "PostgreSQL",
            "fields": ["BIND_IP", {"name": "POSTGRES_PASSWORD", "title": "输入数据库密码"}]
        });
        let request = InputRequest::parse(CREATE_REMOTE_ENV_FILE, &params).unwrap();
        assert_eq!(request.fields[1].title.as_deref(), Some("输入数据库密码"));
        params["fields"][1]["value"] = json!("sample");
        assert!(InputRequest::parse(CREATE_REMOTE_ENV_FILE, &params).is_err());
        params["fields"] = json!(["POSTGRES_PASSWORD", "postgres_password"]);
        assert!(InputRequest::parse(CREATE_REMOTE_ENV_FILE, &params).is_err());
        params["fields"] = json!(["bad=field"]);
        assert!(InputRequest::parse(CREATE_REMOTE_ENV_FILE, &params).is_err());
    }

    #[test]
    fn generic_input_routes_validate_shape_and_deliver_to_the_selected_consumer() {
        let field = json!({
            "name": "api-key", "title": "Enter the API key", "purpose": "Authenticate API requests"
        });
        let single = json!({
            "tab_id": "example", "path": "/srv/service.key", "service": "Admin API",
            "operation": "create_remote_text", "field": field
        });
        let request = InputRequest::parse(INPUT_SINGLE, &single).unwrap();
        assert_eq!(request.operation, InputOperation::Text);
        assert!(!request.overwrite);
        let mut replacement = single.clone();
        replacement["overwrite"] = json!(true);
        assert!(
            InputRequest::parse(INPUT_SINGLE, &replacement)
                .unwrap()
                .overwrite
        );
        replacement["overwrite"] = json!("true");
        assert!(InputRequest::parse(INPUT_SINGLE, &replacement).is_err());
        assert_eq!(
            request.fields[0].purpose.as_deref(),
            Some("Authenticate API requests")
        );
        assert_eq!(
            request
                .operation
                .render(vec![("api-key", "literal=$test".into())])
                .unwrap(),
            "literal=$test"
        );
        assert!(InputRequest::parse(INPUT_MULTIPLE, &single).is_err());

        let mut multiple = json!({
            "tab_id": "example", "path": "/srv/service.json", "service": "Admin API",
            "operation": "create_remote_json", "fields": [
                {"name": "admin", "title": "Enter the user name", "purpose": "Identify the administrator"},
                field
            ]
        });
        let request = InputRequest::parse(INPUT_MULTIPLE, &multiple).unwrap();
        assert_eq!(request.fields[0].name, "admin");
        let body = request
            .operation
            .render(vec![("admin", "user".into()), ("api-key", "a=b".into())])
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"admin": "user", "api-key": "a=b"})
        );
        multiple["fields"][0]["value"] = json!("must be rejected");
        assert!(InputRequest::parse(INPUT_MULTIPLE, &multiple).is_err());
        multiple["fields"][0]
            .as_object_mut()
            .unwrap()
            .remove("value");
        multiple["operation"] = json!("create_remote_text");
        assert!(InputRequest::parse(INPUT_MULTIPLE, &multiple).is_err());
        multiple["operation"] = json!("arbitrary_command");
        assert!(InputRequest::parse(INPUT_MULTIPLE, &multiple).is_err());
    }

    #[test]
    fn recognizes_fields_and_validates_values_on_the_desktop() {
        for (name, kind) in [
            ("BIND_IP", ConfigInputKind::IpAddress),
            ("APP_IP_ADDRESS", ConfigInputKind::IpAddress),
            ("POSTGRES_USER", ConfigInputKind::Username),
            ("OPENAI_API_KEY", ConfigInputKind::ApiKey),
            ("DOCKER_REGISTRY_TOKEN", ConfigInputKind::Token),
            ("POSTGRES_PASSWORD", ConfigInputKind::Password),
            ("UNKNOWN", ConfigInputKind::Secret),
        ] {
            assert_eq!(ConfigInputKind::infer(name), kind);
        }
        assert!(ConfigInputKind::IpAddress.validate("::1").is_ok());
        assert!(ConfigInputKind::IpAddress
            .validate("123.456.78.90")
            .is_err());
        assert!(ConfigInputKind::Password
            .validate("sample\nOTHER=value")
            .is_err());
        assert!(ConfigInputKind::Token
            .validate("sample='literal$\"")
            .is_ok());
    }

    #[tokio::test]
    async fn local_input_respects_connection_scope() {
        let dir = std::env::temp_dir().join(format!("fileterm-scope-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime::WebRuntime::new(dir.clone(), dir.clone(), dir.clone());
        runtime.workspace.tabs.write().await.push(
            serde_json::from_value(json!({
                "id": "tab", "profileId": "target", "sessionType": "ssh", "title": "Test",
                "layout": "terminal-file", "status": "connected", "isBackground": true
            }))
            .unwrap(),
        );
        let app = AppHandle::from_web(runtime);
        let mut prefs = crate::commands::app_get_ui_preferences(app.clone()).unwrap();
        let field = json!({"name":"PASSWORD","title":"Password","purpose":"Test login"});
        let token = json!({"name":"TOKEN","title":"Token","purpose":"Test token"});
        // The web runtime reaches the input handler but cannot display a desktop prompt.
        for (scope, allowed, operation, expected) in [
            (
                "all-saved-connections",
                "other",
                "full-access",
                CONFIG_INPUT_UNAVAILABLE,
            ),
            (
                "selected-connections",
                "target",
                "full-access",
                CONFIG_INPUT_UNAVAILABLE,
            ),
            (
                "selected-connections",
                "other",
                "full-access",
                MCP_SCOPE_DENIED,
            ),
            (
                "all-saved-connections",
                "target",
                "read-only",
                MCP_POLICY_READ_ONLY,
            ),
        ] {
            prefs.mcp_agent.connection_scope = scope.into();
            prefs.mcp_agent.allowed_profile_ids = vec![allowed.into()];
            prefs.mcp_agent.operation_policy = operation.into();
            fs::write(
                crate::storage::state_path(&app).unwrap(),
                serde_json::to_vec(&prefs).unwrap(),
            )
            .unwrap();
            for (action, mut params) in [
                (
                    INPUT_SINGLE,
                    json!({"operation":"create_remote_text","field":field}),
                ),
                (
                    INPUT_MULTIPLE,
                    json!({"operation":"create_remote_env","fields":[field,token]}),
                ),
                (CREATE_REMOTE_ENV_FILE, json!({"fields":["PASSWORD"]})),
            ] {
                params["tab_id"] = json!("tab");
                params["path"] = json!("/tmp/test.env");
                params["service"] = json!("Test");
                let request =
                    serde_json::from_value(json!({"action":action,"params":params})).unwrap();
                let mut audit = McpCallAudit::begin(Ok(dir.join("calls.jsonl")), &request);
                let error = dispatch_bridge_request(&app, request, None, None, &mut audit)
                    .await
                    .unwrap_err();
                assert_eq!(
                    mcp_error_code(&error),
                    expected,
                    "{scope} {allowed} {action}: {error}"
                );
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
