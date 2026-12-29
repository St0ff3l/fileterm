use fileterm_lib::{
    commands::{self, HostToolQuery},
    runtime::AppHandle,
};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Module {
    Services,
    Containers,
    Processes,
    Tmux,
}

impl Module {
    fn query(self) -> HostToolQuery {
        match self {
            Self::Services => HostToolQuery::Services,
            Self::Containers => HostToolQuery::Containers,
            Self::Processes => HostToolQuery::Processes,
            Self::Tmux => HostToolQuery::Tmux,
        }
    }
}

#[derive(Default, Debug)]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) summary: String,
    pub(super) fields: Vec<(&'static str, String)>,
    pub(super) cpu: f32,
    pub(super) memory: f32,
}

impl Row {
    pub(super) fn matches(&self, filter: &str) -> bool {
        filter.is_empty()
            || [&self.id, &self.name, &self.summary]
                .into_iter()
                .chain(self.fields.iter().map(|(_, s)| s))
                .any(|s| s.to_lowercase().contains(filter))
    }
}

fn parse_row(module: Module, line: &str) -> Option<Row> {
    let mut parts = line.split_whitespace();
    match module {
        Module::Services => {
            let id = parts.next()?.to_owned();
            if !id.ends_with(".service") {
                return None;
            }
            let load = parts.next()?;
            let active = parts.next()?;
            let sub = parts.next()?;
            Some(Row {
                name: id.clone(),
                id,
                summary: format!("{active} · {sub}"),
                fields: vec![
                    ("load", load.into()),
                    ("description", parts.collect::<Vec<_>>().join(" ")),
                ],
                ..Row::default()
            })
        }
        Module::Containers => {
            let v: Value = serde_json::from_str(line).ok()?;
            let id = v["ID"].as_str()?.to_owned();
            Some(Row {
                name: v["Names"].as_str()?.into(),
                summary: v["Status"].as_str()?.into(),
                fields: vec![
                    ("image", v["Image"].as_str().unwrap_or_default().into()),
                    ("ports", v["Ports"].as_str().unwrap_or_default().into()),
                    ("id", id.clone()),
                ],
                id,
                ..Row::default()
            })
        }
        Module::Tmux => {
            let id = parts.next()?;
            id.strip_prefix('$')?.parse::<u64>().ok()?;
            let windows = parts.next()?.parse::<u32>().ok()?;
            let clients = parts.next()?.parse::<u32>().ok()?;
            Some(Row {
                id: id.into(),
                name: parts.collect::<Vec<_>>().join(" "),
                summary: id.into(),
                fields: vec![
                    ("windows", windows.to_string()),
                    ("clients", clients.to_string()),
                ],
                ..Row::default()
            })
        }
        Module::Processes => {
            let id = parts.next()?;
            id.parse::<u32>().ok()?;
            let parent = parts.next()?;
            let user = parts.next()?;
            let cpu = parts.next()?;
            let memory = parts.next()?;
            let elapsed = parts.next()?;
            let state = parts.next()?;
            // The backend returns ps arguments too. Only keep the executable
            // name so command-line secrets cannot reach the filter or UI.
            let name = parts
                .next()
                .and_then(|path| path.rsplit('/').next())
                .filter(|s| !s.is_empty() && !s.contains(['=', ':', '@']))
                .unwrap_or(id);
            Some(Row {
                id: id.into(),
                name: name.into(),
                summary: format!("PID {id} · {user} · CPU {cpu}% · {memory}% RAM"),
                cpu: cpu.parse().ok()?,
                memory: memory.parse().ok()?,
                fields: vec![
                    ("parent", parent.into()),
                    ("elapsed", elapsed.into()),
                    ("state", state.into()),
                ],
            })
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Failure {
    Timeout,
    Docker,
    Tmux,
    Permission,
    Query,
}

fn checked_output(value: &Value) -> Result<&str, Failure> {
    if value["timedOut"] == true {
        return Err(Failure::Timeout);
    }
    let output = value["output"].as_str().unwrap_or_default();
    match value["exitCode"].as_i64() {
        Some(0) => Ok(output),
        Some(127) if output.trim() == "HOST_TOOLS_DOCKER_UNAVAILABLE" => Err(Failure::Docker),
        Some(127) if output.trim() == "HOST_TOOLS_TMUX_UNAVAILABLE" => Err(Failure::Tmux),
        _ if output.contains("docker.sock")
            && output.to_lowercase().contains("permission denied") =>
        {
            Err(Failure::Permission)
        }
        // Never retain an untrusted command's raw error output.
        _ => Err(Failure::Query),
    }
}

#[derive(Default)]
pub(super) struct List {
    pub(super) rows: Vec<Row>,
    pub(super) truncated: bool,
    pub(super) error: Option<Failure>,
}

pub(super) async fn query(
    app: AppHandle,
    id: String,
    revision: String,
    module: Module,
) -> Result<List, Failure> {
    let result = commands::app_query_host_tool(
        app.clone(),
        id.clone(),
        revision.clone(),
        module.query(),
        false,
        None,
    )
    .await
    .map_err(|_| Failure::Query)?;
    let mut list = List {
        rows: checked_output(&result)?
            .lines()
            .filter_map(|line| parse_row(module, line))
            .collect(),
        truncated: result["truncated"] == true,
        error: None,
    };
    if module == Module::Containers && !list.rows.is_empty() {
        let stats = commands::app_query_host_tool(
            app,
            id,
            revision,
            HostToolQuery::ContainerStats,
            false,
            None,
        )
        .await;
        let Ok(stats) = stats
            .as_ref()
            .map_err(|_| Failure::Query)
            .and_then(checked_output)
        else {
            list.error = Some(Failure::Query);
            return Ok(list);
        };
        for record in stats
            .lines()
            .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        {
            if let (Some(id), Some(cpu), Some(memory)) = (
                record["ID"].as_str(),
                record["CPUPerc"].as_str(),
                record["MemUsage"].as_str(),
            ) && let Some(row) = list.rows.iter_mut().find(|row| row.id == id)
            {
                row.summary
                    .push_str(&format!(" · CPU {cpu} · RAM {memory}"));
                row.fields.push(("CPU", cpu.into()));
                row.fields.push(("RAM", memory.into()));
            }
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::{Failure, Module, checked_output, parse_row};
    use serde_json::json;

    #[test]
    fn parsed_rows_keep_only_display_fields() {
        let process = parse_row(
            Module::Processes,
            "  24  1 demo 6.5 2.1 03:15 S /usr/bin/example --option=not-for-display",
        )
        .unwrap();
        assert_eq!(process.name, "example");
        assert!(!process.matches("not-for-display"));
        assert!(!format!("{process:?}").contains("--option"));
        assert!(
            parse_row(
                Module::Processes,
                "PID PPID USER CPU MEM ELAPSED STAT COMMAND"
            )
            .is_none()
        );
        let service = parse_row(
            Module::Services,
            "demo.service loaded active running Sample daemon",
        )
        .unwrap();
        assert_eq!(service.summary, "active · running");
        assert!(service.matches("sample"));
        assert_eq!(
            parse_row(Module::Tmux, "$2 3 1 project one").unwrap().name,
            "project one"
        );
        assert_eq!(
            parse_row(
                Module::Containers,
                r#"{"ID":"1","Names":"web","Status":"Up"}"#
            )
            .unwrap()
            .name,
            "web"
        );
    }

    #[test]
    fn denied_tools_do_not_echo_host_output() {
        let denied = json!({"exitCode":1,"output":"permission denied docker.sock /ignored"});
        assert!(matches!(checked_output(&denied), Err(Failure::Permission)));
        let timeout = json!({"timedOut":true,"exitCode":0});
        assert!(matches!(checked_output(&timeout), Err(Failure::Timeout)));
    }
}
