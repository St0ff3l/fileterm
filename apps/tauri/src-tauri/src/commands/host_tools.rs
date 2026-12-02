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

pub async fn app_query_host_tool(
    app: AppHandle,
    tab_id: String,
    revision: String,
    query: HostToolQuery,
) -> Result<Value, AppError> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    {
        let sessions = state.sessions.read().await;
        let eligible = sessions.get(&tab_id).is_some_and(|session| {
            session.connected
                && session.capabilities.shell_integration
                && session.device_mode.as_deref() != Some("network-device")
        });
        if !eligible {
            return Err(AppError::Command("HOST_TOOLS_SESSION_UNAVAILABLE".into()));
        }
    }

    use HostToolQuery::*;
    let command = match query {
        Services => "LC_ALL=C SYSTEMD_COLORS=0 systemctl list-units --type=service --all --plain --no-pager --no-legend --full".into(),
        Containers => "docker ps -a --no-trunc --format '{{json .}}'".into(),
        ContainerStats => "docker stats --no-stream --no-trunc --format '{{json .}}'".into(),
        ContainerDetails { id } => {
            let id = host_tool_container_id(&id)?;
            format!("docker container inspect --format 'Status: {{{{.State.Status}}}}\nStarted: {{{{.State.StartedAt}}}}\nFinished: {{{{.State.FinishedAt}}}}\nExit code: {{{{.State.ExitCode}}}}\nRestarts: {{{{.RestartCount}}}}\nPorts: {{{{json .NetworkSettings.Ports}}}}\nMounts: {{{{json .Mounts}}}}' {id}")
        }
        ContainerLogs { id } => format!(
            "docker logs --tail 200 --timestamps {}",
            host_tool_container_id(&id)?
        ),
        Processes => "LC_ALL=C ps -ww -eo pid,ppid,user,pcpu,pmem,etime,stat,args".into(),
        Tmux => "export LC_ALL=C; result=$(tmux list-sessions -F '#{session_id} #{session_windows} #{session_attached} #{session_name}' 2>&1); status=$?; case \"$result\" in 'no server running on '*|'no sessions'|'error connecting to '*'(No such file or directory)') exit 0;; esac; printf '%s\\n' \"$result\"; exit \"$status\"".into(),
    };
    let result = crate::services::action_review::execute_remote_command(
        &app,
        crate::services::action_review::RemoteExecRequest {
            tab_id,
            command,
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
