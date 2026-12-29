use serde_json::Value;

pub(super) fn list<'a>(v: &'a Value, field: &str) -> &'a [Value] {
    v[field].as_array().map(Vec::as_slice).unwrap_or_default()
}

pub(super) fn text(v: &Value) -> &str {
    v.as_str().filter(|s| !s.is_empty()).unwrap_or("-")
}

pub(super) fn numeric(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.trim().trim_end_matches('%').parse().ok())
        .filter(|v| v.is_finite())
}

// Append only the final point of a sample. A reconnect owns a new time series.
fn append(previous: &mut Value, next: &mut Value) {
    let (Some(history), Some(points)) = (previous.as_array_mut(), next.as_array_mut()) else {
        return;
    };
    if let Some(last) = points.pop() {
        history.push(last);
    }
    history.drain(..history.len().saturating_sub(600));
    *points = std::mem::take(history);
}

pub(super) fn merge_event(snapshot: &mut Value, mut event: Value) -> bool {
    let Some(id) = event["tabId"].as_str() else {
        return false;
    };
    let Some(session) = snapshot
        .get_mut("sessions")
        .and_then(|s| s.get_mut(id))
        .filter(|s| s.is_object())
    else {
        return false;
    };
    let version = |v: &Value| (v["generation"].as_u64(), v["revision"].as_u64());
    let status = event["monitoring"].take();
    let old = version(&session["monitoring"]);
    if version(&status) <= old || status["generation"].as_u64().is_none() {
        return false;
    }
    let mut metrics = event["systemMetrics"].take();
    if old.0 != status["generation"].as_u64() {
        session["systemMetrics"] = Value::Null;
    } else if metrics.is_object() && event["mode"] == "append" {
        let prev = &mut session["systemMetrics"];
        append(&mut prev["networkSamples"], &mut metrics["networkSamples"]);
        if let Some(interfaces) = metrics["networkSamplesByInterface"].as_object_mut() {
            for (name, next) in interfaces {
                append(&mut prev["networkSamplesByInterface"][name], next);
            }
        }
    }
    if metrics.is_object() {
        session["systemMetrics"] = metrics;
    }
    if status["phase"] == "unsupported" {
        session["capabilities"]["resourceMonitoring"] = false.into();
        session["resourceMonitoringUnavailableReason"] = status["reason"].clone();
    }
    session["monitoring"] = status;
    true
}

pub(super) fn capable(session: &Value) -> bool {
    session["connected"] == true
        && session["capabilities"]["resourceMonitoring"] != false
        && session["monitoring"]["reason"] != "ssh-disconnected"
        && session["monitoring"]["phase"] != "unsupported"
        && session["monitoring"]["generation"].is_u64()
}

pub(super) fn show_meters(profile: &Value, session: &Value, prefs: &Value) -> bool {
    let enabled = [
        &profile["connectionOverrides"],
        profile,
        &prefs["connectionDefaults"],
    ]
    .into_iter()
    .find_map(|v| v["enableResourceMonitoring"].as_bool())
    .unwrap_or_else(|| session["monitoring"].is_object() || session["systemMetrics"].is_object());
    enabled
        && profile["type"].as_str().is_none_or(|kind| kind == "ssh")
        && profile["deviceMode"] != "network-device"
        && session["deviceMode"] != "network-device"
        && session["capabilities"]["resourceMonitoring"] != false
}

fn same_target(a: &Value, b: &Value) -> bool {
    a["monitoring"]["targetKey"]
        .as_str()
        .is_some_and(|s| !s.is_empty())
        && a["monitoring"]["targetKey"] == b["monitoring"]["targetKey"]
        && a["profileId"].is_string()
        && a["profileId"] == b["profileId"]
        && capable(b)
}

pub(super) fn monitor_source<'a>(sessions: &'a Value, id: &'a str) -> (&'a str, &'a Value) {
    let session = &sessions[id];
    if !capable(session) || session["monitoring"]["phase"] == "healthy" {
        return (id, session);
    }
    if let Some((key, source)) = sessions
        .as_object()
        .into_iter()
        .flatten()
        .find(|(_, s)| same_target(session, s) && s["monitoring"]["phase"] == "healthy")
    {
        return (key, source);
    }
    if session["monitoring"]["phase"] == "shared"
        && let Some(leader) = session["monitoring"]["sharedFromTabId"].as_str()
        && same_target(session, &sessions[leader])
    {
        return (leader, &sessions[leader]);
    }
    (id, session)
}

pub(super) fn peers(sessions: &Value, id: &str, enable: bool) -> Vec<(String, u64)> {
    let session = &sessions[id];
    if !capable(session) {
        return vec![];
    }
    let mut peers: Vec<_> = sessions
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, s)| {
            (*k == id || same_target(session, s))
                && (s["monitoring"]["phase"] == "stopped") == enable
        })
        .filter_map(|(k, s)| Some((k.to_string(), s["monitoring"]["generation"].as_u64()?)))
        .collect();
    // A leader may release its lease during stop, so stop followers first.
    peers.sort_by_key(|(k, _)| k == id || sessions[k]["monitoring"]["phase"] == "healthy");
    peers
}

const DEFAULT: &[&str] = &[
    "load",
    "cpu",
    "memory",
    "swap",
    "disk",
    "processes",
    "network",
];

pub(super) fn visible<'a>(profile: &'a Value, prefs: &'a Value) -> Vec<&'a str> {
    let names = |field: &str| {
        [profile, &prefs["connectionDefaults"], prefs]
            .into_iter()
            .find_map(|source| source[field].as_array())
            .map(|l| l.iter().filter_map(Value::as_str).collect::<Vec<_>>())
    };
    let enabled = names("resourceMonitoringMetrics").unwrap_or_else(|| DEFAULT.to_vec());
    let order = names("resourceMonitoringMetricOrder").unwrap_or_else(|| DEFAULT.to_vec());
    let mut result = Vec::new();
    for key in order.iter().chain(enabled.iter()) {
        if enabled.contains(key) && !result.contains(key) {
            result.push(*key);
        }
    }
    result
}

pub(super) fn uptime(metrics: &Value, zh: bool) -> String {
    let Some(seconds) = metrics["uptimeSeconds"].as_u64().filter(|n| *n > 0) else {
        return text(&metrics["uptime"]).into();
    };
    let (d, h, m) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (zh, d > 0, h > 0) {
        (true, true, true) => format!("{d}天 {h}小时"),
        (true, true, false) => format!("{d}天"),
        (true, false, true) => format!("{h}小时"),
        (true, false, false) if m == 0 => "刚刚".into(),
        (true, false, false) => format!("{m}分钟"),
        (false, true, true) => format!("{d}d {h}h"),
        (false, true, false) => format!("{d}d"),
        (false, false, true) => format!("{h}h"),
        (false, false, false) if m == 0 => "just now".into(),
        (false, false, false) => format!("{m}m"),
    }
}

pub(super) fn load(metrics: &Value, zh: bool) -> String {
    let value = text(&metrics["load"]);
    if metrics["loadUnit"] == "busy-logical-processors" && value != "-" {
        format!("{value}{}", crate::tr(zh, "核", " cores"))
    } else {
        value.to_owned()
    }
}

pub(super) fn cpu_text(process: &Value) -> String {
    let value = &process["cpu"];
    match numeric(value) {
        Some(number) => format!("{number}%"),
        None => text(value).to_owned(),
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sort {
    Memory,
    #[default]
    Cpu,
    Command,
}

pub(super) fn bytes(value: &str) -> f64 {
    let v = value.trim().to_ascii_uppercase();
    let n = v
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(v.len());
    let factor = match v[n..].trim().chars().next() {
        Some('K') => 1024.,
        Some('M') => 1024. * 1024.,
        Some('G') => 1024_f64.powi(3),
        Some('T') => 1024_f64.powi(4),
        _ => 1.,
    };
    v[..n].parse::<f64>().unwrap_or(0.) * factor
}

pub(super) fn processes(metrics: &Value, sort: Sort) -> Vec<&Value> {
    let mut rows: Vec<_> = list(metrics, "topProcesses").iter().collect();
    let cpu = |row: &Value| numeric(&row["cpu"]).unwrap_or_default();
    let memory =
        |row: &Value| numeric(&row["memoryBytes"]).unwrap_or_else(|| bytes(text(&row["memory"])));
    rows.sort_by(|a, b| match sort {
        Sort::Cpu => cpu(b).total_cmp(&cpu(a)),
        Sort::Memory => memory(b).total_cmp(&memory(a)),
        Sort::Command => match (a["commandOrder"].as_u64(), b["commandOrder"].as_u64()) {
            (Some(a), Some(b)) => a.cmp(&b),
            _ => text(&a["command"])
                .cmp(text(&b["command"]))
                .then_with(|| cpu(b).total_cmp(&cpu(a))),
        },
    });
    rows.truncate(40);
    rows
}

pub(super) fn disks(metrics: &Value) -> Vec<(&str, String)> {
    let rows: Vec<_> = list(metrics, "fileSystemRows")
        .iter()
        .filter_map(|row| {
            let path = row["mountPoint"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| row["name"].as_str())?;
            Some((
                path,
                format!("{}/{}", text(&row["available"]), text(&row["size"])),
            ))
        })
        .collect();
    if !rows.is_empty() {
        return rows;
    }
    list(metrics, "diskRows")
        .iter()
        .filter_map(|r| Some((r["path"].as_str()?, r["usage"].as_str()?.to_string())))
        .collect()
}
