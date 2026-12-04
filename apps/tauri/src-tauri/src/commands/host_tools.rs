#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HostToolQuery {
    Services,
    Containers,
    ContainerStats,
    ContainerDetails { id: String },
    ContainerLogs { id: String },
    Processes,
    Tmux,
}

const DOCKER_LOOKUP: &str = r#"docker_cli() {
    if command -v docker >/dev/null 2>&1; then
        docker "$@"
        return
    fi
    for executable in /usr/local/bin/docker /var/packages/ContainerManager/target/usr/bin/docker /var/packages/Docker/target/usr/bin/docker; do
        if [ -f "$executable" ] && [ -x "$executable" ]; then
            "$executable" "$@"
            return
        fi
    done
    printf '%s\n' HOST_TOOLS_DOCKER_UNAVAILABLE
    return 127
}
"#;

const TMUX_LIST: &str = r#"if ! command -v tmux >/dev/null 2>&1; then
    printf '%s\n' HOST_TOOLS_TMUX_UNAVAILABLE
    exit 127
fi
export LC_ALL=C
result=$(tmux list-sessions -F '#{session_id} #{session_windows} #{session_attached} #{session_name}' 2>&1)
status=$?
case "$result" in
    'no server running on '*|'no sessions'|'error connecting to '*'(No such file or directory)') exit 0;;
esac
printf '%s\n' "$result"
exit "$status"
"#;

pub async fn app_query_host_tool(
    app: AppHandle,
    tab_id: String,
    revision: String,
    query: HostToolQuery,
    as_root: bool,
    sudo_password: Option<String>,
) -> Result<Value, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let profile_id = {
        let sessions = state.sessions.read().await;
        let session = sessions.get(&tab_id).filter(|session| {
            session.connected
                && session.capabilities.shell_integration
                && session.device_mode.as_deref() != Some("network-device")
        }).ok_or_else(|| AppError::Command("HOST_TOOLS_SESSION_UNAVAILABLE".into()))?;
        session.profile_id.clone()
    };

    use HostToolQuery::*;
    let root_container_query = as_root && matches!(
        query, Containers | ContainerStats | ContainerDetails { .. } | ContainerLogs { .. }
    );
    let command = match query {
        Services => "LC_ALL=C SYSTEMD_COLORS=0 systemctl list-units --type=service --all --plain --no-pager --no-legend --full".into(),
        Containers => format!("{DOCKER_LOOKUP}docker_cli ps -a --no-trunc --format '{{{{json .}}}}'"),
        ContainerStats => format!("{DOCKER_LOOKUP}docker_cli stats --no-stream --no-trunc --format '{{{{json .}}}}'"),
        ContainerDetails { id } => {
            let id = host_tool_container_id(&id)?;
            format!("{DOCKER_LOOKUP}docker_cli container inspect --format 'Status: {{{{.State.Status}}}}\nStarted: {{{{.State.StartedAt}}}}\nFinished: {{{{.State.FinishedAt}}}}\nExit code: {{{{.State.ExitCode}}}}\nRestarts: {{{{.RestartCount}}}}\nPorts: {{{{json .NetworkSettings.Ports}}}}\nMounts: {{{{json .Mounts}}}}' {id}")
        }
        ContainerLogs { id } => format!(
            "{DOCKER_LOOKUP}docker_cli logs --tail 200 --timestamps {}",
            host_tool_container_id(&id)?
        ),
        Processes => "LC_ALL=C ps -ww -eo pid,ppid,user,pcpu,pmem,etime,stat,args".into(),
        Tmux => TMUX_LIST.into(),
    };
    if root_container_query {
        if state.ai_session_revision(&tab_id).await.to_string() != revision {
            return Err(AppError::Command("HOST_TOOLS_SESSION_UNAVAILABLE".into()));
        }
        let password = match sudo_password {
            Some(password) if password.len() <= 8192 && !password.chars().any(char::is_control) => {
                if password.is_empty() { None } else { Some(password) }
            }
            Some(_) => return Err(AppError::Command("HOST_TOOLS_INVALID_SUDO_PASSWORD".into())),
            None => crate::services::profile_ops::read_sudo_password(&app, &profile_id)?,
        };
        return send_worker_cmd_with_response_timeout(
            &app,
            &tab_id,
            std::time::Duration::from_secs(15),
            |respond_to| WorkerCmd::ReadRootHostTool { command, revision, password, respond_to },
        ).await;
    }
    let result = crate::services::action_review::execute_remote_command(
        &app,
        crate::services::action_review::RemoteExecRequest {
            tab_id,
            command: format!("sh -c '{}'", command.replace('\'', "'\"'\"'")),
            cwd: None,
            timeout_ms: Some(10_000),
            expected_session_revision: Some(revision),
            sudo_password: None,
            su_password: None,
            save_sudo_password: false,
            save_su_password: false,
            allow_local_privileged_prompt: false,
            privileged_prompt_notice: None,
        },
    )
    .await?;
    serde_json::to_value(result).map_err(|error| AppError::Serialization(error.to_string()))
}

fn host_tool_container_id(id: &str) -> Result<&str, AppError> {
    if id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err(AppError::Command("HOST_TOOLS_INVALID_CONTAINER".into()))
    }
}
