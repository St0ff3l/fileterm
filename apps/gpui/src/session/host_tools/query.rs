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

#[derive(Clone, Default, Debug)]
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
    match module {
        Module::Services => {
            let mut rest = line.trim();
            let mut field = || {
                let (value, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                rest = tail.trim_start();
                (!value.is_empty()).then_some(value)
            };
            let id = field()?.to_owned();
            if id == ".service" || !id.ends_with(".service") {
                return None;
            }
            let load = field()?;
            let active = field()?;
            let sub = field()?;
            Some(Row {
                name: id.clone(),
                id,
                summary: format!("{active} · {sub}"),
                fields: vec![("load", load.into()), ("description", rest.into())],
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
            let mut parts = line.splitn(4, ' ');
            let id = parts.next()?;
            if !valid_tmux(id) {
                return None;
            }
            let windows = parts.next()?.parse::<u32>().ok()?;
            let clients = parts.next()?.parse::<u32>().ok()?;
            Some(Row {
                id: id.into(),
                name: parts.next()?.into(),
                summary: id.into(),
                fields: vec![
                    ("windows", windows.to_string()),
                    ("clients", clients.to_string()),
                ],
                ..Row::default()
            })
        }
        Module::Processes => {
            let mut parts = line.split_whitespace();
            let id = parts.next()?;
            if !id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let parent = parts.next()?;
            if !parent.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let user = parts.next()?;
            let cpu = parts.next()?;
            let memory = parts.next()?;
            let elapsed = parts.next()?;
            let state = parts.next()?;
            // The backend returns ps arguments too. Only keep the executable
            // path so command-line secrets cannot reach the filter or UI.
            let name = parts
                .next()
                .filter(|s| !s.is_empty() && !s.contains(['=', ':', '@']))
                .unwrap_or(id);
            let cpu_value = cpu.parse::<f32>().ok().filter(|n| n.is_finite())?;
            let memory_value = memory.parse::<f32>().ok().filter(|n| n.is_finite())?;
            Some(Row {
                id: id.into(),
                name: name.into(),
                summary: format!("PID {id} · {user} · CPU {cpu}% · {memory}% RAM"),
                cpu: cpu_value,
                memory: memory_value,
                fields: vec![
                    ("parent", parent.into()),
                    ("elapsed", elapsed.into()),
                    ("state", state.into()),
                    ("command", name.to_owned()),
                ],
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Timeout,
    Docker,
    Tmux,
    Permission,
    RootDenied,
    Truncated,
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
        _ if (output.to_lowercase().contains("docker.sock")
            || output.to_lowercase().contains("docker daemon socket"))
            && output.to_lowercase().contains("permission denied") =>
        {
            Err(Failure::Permission)
        }
        // Never retain an untrusted command's raw error output.
        _ => Err(Failure::Query),
    }
}

pub(super) fn valid_tmux(id: &str) -> bool {
    id.strip_prefix('$')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) type Samples = std::collections::HashMap<String, Vec<(&'static str, String)>>;

#[derive(Clone, Default)]
pub(super) struct List {
    pub samples: Samples,
    pub rows: Vec<Row>,
    pub truncated: bool,
    pub error: Option<Failure>,
    pub stats_error: Option<Failure>,
}

pub(super) fn parse_list(module: Module, result: &Value) -> Result<List, Failure> {
    let mut text = checked_output(result)?;
    let truncated = result["outputTruncated"] == true || result["truncated"] == true;
    if truncated {
        text = text
            .rsplit_once('\n')
            .map(|(complete, _)| complete)
            .unwrap_or_default();
    }
    let mut rows = vec![];
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        if let Some(row) = parse_row(module, line) {
            rows.push(row);
        } else if module == Module::Containers {
            return Err(Failure::Query);
        }
    }
    Ok(List {
        rows,
        truncated,
        ..Default::default()
    })
}

fn parse_stats(value: &Value) -> Result<Samples, Failure> {
    let stats = checked_output(value)?;
    if value["outputTruncated"] == true || value["truncated"] == true {
        return Err(Failure::Truncated);
    }
    let mut entries = Samples::new();
    for line in stats.lines().filter(|s| !s.trim().is_empty()) {
        let record = serde_json::from_str::<Value>(line).map_err(|_| Failure::Query)?;
        let id = record["ID"].as_str().ok_or(Failure::Query)?;
        let fields = [
            ("CPU", "CPUPerc"),
            ("RAM", "MemUsage"),
            ("net", "NetIO"),
            ("disk", "BlockIO"),
            ("pids", "PIDs"),
        ]
        .into_iter()
        .filter_map(|(field, key)| {
            record[key]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(|v| (field, v.to_owned()))
        })
        .collect();
        entries.insert(id.into(), fields);
    }
    Ok(entries)
}

impl List {
    pub fn summary(&self, row: &Row) -> String {
        let mut summary = row.summary.clone();
        if let Some(fields) = self.samples.get(&row.id) {
            for (label, value) in fields {
                if matches!(*label, "CPU" | "RAM") {
                    summary.push_str(&format!(" · {label} {value}"));
                }
            }
        }
        summary
    }
}

// A saved password is requested explicitly. An empty entered password means
// passwordless sudo and must never trigger a saved-password lookup.
#[derive(Clone, Default)]
pub(super) enum Access {
    #[default]
    User,
    Saved,
    Entered(String),
}
impl Access {
    pub fn elevated(&self) -> bool {
        !matches!(self, Self::User)
    }
    fn password(&self) -> Option<String> {
        if let Self::Entered(password) = self {
            Some(password.clone())
        } else {
            None
        }
    }
    pub fn failure(&self, error: Failure) -> Failure {
        if self.elevated() && error == Failure::Permission {
            Failure::RootDenied
        } else {
            error
        }
    }
}

pub(super) struct Endpoint {
    pub app: AppHandle,
    pub id: String,
    pub revision: String,
    pub access: Access,
}
impl Endpoint {
    async fn call(&self, kind: HostToolQuery) -> Result<Value, Failure> {
        commands::app_query_host_tool(
            self.app.clone(),
            self.id.clone(),
            self.revision.clone(),
            kind,
            self.access.elevated(),
            self.access.password(),
        )
        .await
        .map_err(|_| Failure::Query)
    }
    pub async fn query(self, module: Module) -> Result<List, Failure> {
        let raw = self.call(module.query()).await?;
        parse_list(module, &raw).map_err(|e| self.access.failure(e))
    }
    pub async fn stats(self) -> Result<Samples, Failure> {
        let raw = self.call(HostToolQuery::ContainerStats).await?;
        parse_stats(&raw).map_err(|e| self.access.failure(e))
    }
    pub async fn detail(self, id: String, action: DetailAction) -> Result<DetailOutput, Failure> {
        if action == DetailAction::Attach {
            if !valid_tmux(&id) {
                return Err(Failure::Query);
            }
            commands::app_write_terminal(
                self.app,
                self.id,
                format!("tmux attach-session -t '{id}'\r"),
                None,
                Some(self.revision),
            )
            .await
            .map_err(|_| Failure::Query)?;
            return Ok(DetailOutput::default());
        }
        if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(Failure::Query);
        }
        let kind = if action == DetailAction::Logs {
            HostToolQuery::ContainerLogs { id }
        } else {
            HostToolQuery::ContainerDetails { id }
        };
        let result = self.call(kind).await?;
        let output = checked_output(&result).map_err(|e| self.access.failure(e))?;
        Ok(DetailOutput {
            text: output.to_owned(),
            truncated: result["outputTruncated"] == true || result["truncated"] == true,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DetailAction {
    Details,
    Logs,
    Attach,
}
#[derive(Default)]
pub(super) struct DetailOutput {
    pub text: String,
    pub truncated: bool,
}

#[cfg(test)]
pub(super) fn preview_output(key: &str) -> String {
    let data: Value =
        serde_json::from_str(include_str!("../../visual/workspace_regions.json")).unwrap();
    data["tools"][key].as_str().unwrap().to_owned()
}

#[cfg(test)]
pub(super) fn preview_list(module: Module) -> List {
    let result = |key| serde_json::json!({"exitCode": 0, "output": preview_output(key)});
    let key = match module {
        Module::Services => "services",
        Module::Containers => "containers",
        Module::Processes => "processes",
        Module::Tmux => "tmux",
    };
    let mut list = parse_list(module, &result(key)).unwrap();
    if module == Module::Containers {
        list.samples = parse_stats(&result("containerStats")).unwrap();
    }
    assert!(list.rows.len() >= 2);
    list
}

#[cfg(test)]
mod tests {
    use super::{Failure, Module, checked_output, parse_list, parse_row};
    use serde_json::json;

    #[test]
    fn parsed_rows_keep_only_display_fields() {
        let process = parse_row(
            Module::Processes,
            "  24  1 demo 6.5 2.1 03:15 S /usr/bin/example --option=not-for-display",
        )
        .unwrap();
        assert_eq!(process.name, "/usr/bin/example");
        assert!(process.matches("/usr/bin/"));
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
    fn host_filters_preserve_display_spacing_without_changing_attach_targets() {
        let services = parse_list(Module::Services, &json!({
            "exitCode":0, "output":"  demo.service   loaded active  running  OpenSSH  server daemon  \r\n"
        })).unwrap();
        assert!(services.rows[0].matches("openssh  server"));
        assert_eq!(services.rows[0].fields[1].1, "OpenSSH  server daemon");
        let sessions = parse_list(
            Module::Tmux,
            &json!({
                "exitCode":0, "output":"$12 2 1 build  worker\n$13 2 1 build worker\n$14 1 0\n"
            }),
        )
        .unwrap();
        assert_eq!(sessions.rows.len(), 2);
        let matches: Vec<_> = sessions
            .rows
            .iter()
            .filter(|row| row.matches("build  worker"))
            .collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "$12");
    }

    #[test]
    fn denied_tools_do_not_echo_host_output() {
        let denied = json!({"exitCode":1,"output":"permission denied docker.sock /ignored"});
        assert!(matches!(checked_output(&denied), Err(Failure::Permission)));
        let timeout = json!({"timedOut":true,"exitCode":0});
        assert!(matches!(checked_output(&timeout), Err(Failure::Timeout)));
    }
}

#[cfg(test)]
mod result_tests {
    use super::{Access, Failure, Module, parse_list, parse_stats};
    use serde_json::json;
    #[test]
    fn truncated_json_lines_and_broken_statistics_do_not_replace_the_list() {
        let valid = json!({"ID":"box","Names":"demo","Status":"up","Image":"sample"});
        let mut list = parse_list(
            Module::Containers,
            &json!({"exitCode":0,"outputTruncated":true,"output":format!("{valid}\r\npartial")}),
        )
        .unwrap();
        assert_eq!(list.rows.len(), 1);
        assert!(list.truncated);
        assert!(
            parse_list(
                Module::Containers,
                &json!({"exitCode":0,"output":"invalid"})
            )
            .is_err()
        );
        let partial = json!({"exitCode":0,"output":"partial","outputTruncated":true});
        assert_eq!(parse_stats(&partial), Err(Failure::Truncated));
        assert_eq!(list.rows[0].summary, "up");
        let stats = json!({"ID":"box","CPUPerc":"5%","MemUsage":"117M","NetIO":"2k/1k","BlockIO":"3k/2k","PIDs":"7"});
        list.samples = parse_stats(&json!({"exitCode":0,"output":stats.to_string()})).unwrap();
        assert_eq!(list.summary(&list.rows[0]), "up · CPU 5% · RAM 117M");
        assert_eq!(list.rows[0].summary, "up");
        assert!(list.samples["box"].contains(&("net", "2k/1k".into())));
        assert!(list.samples["box"].contains(&("pids", "7".into())));
        assert_eq!(
            Access::Entered(String::new()).password(),
            Some(String::new())
        );
        assert_eq!(Access::Saved.password(), None);
        assert_eq!(
            Access::Saved.failure(Failure::Permission),
            Failure::RootDenied
        );
    }
}
