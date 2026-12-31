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

// A partial collector refresh carries only the latest point. Keep the
// existing file-system view when the collector skips this section.
fn append(previous: Option<&mut Value>, next: &mut Value) {
    let mut history = previous
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let last = next
        .as_array_mut()
        .and_then(Vec::pop)
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({"rx":0,"tx":0}));
    history.push(last);
    history.drain(..history.len().saturating_sub(600));
    *next = Value::Array(history);
}

fn merge_history(previous: &mut Value, next: &mut Value) {
    append(
        previous.get_mut("networkSamples"),
        &mut next["networkSamples"],
    );
    let mut interfaces = next["networkSamplesByInterface"]
        .take()
        .as_object()
        .cloned()
        .unwrap_or_default();
    for (name, samples) in &mut interfaces {
        append(
            previous
                .get_mut("networkSamplesByInterface")
                .and_then(|old| old.get_mut(name)),
            samples,
        );
    }
    next["networkSamplesByInterface"] = Value::Object(interfaces);
    for key in ["diskRows", "fileSystemRows"] {
        if list(next, key).is_empty() {
            next[key] = previous
                .get_mut(key)
                .filter(|v| v.is_array())
                .map(Value::take)
                .unwrap_or_else(|| Value::Array(vec![]));
        }
    }
}
fn version(state: &Value) -> Option<(u64, u64)> {
    Some((state["generation"].as_u64()?, state["revision"].as_u64()?))
}
fn set_status(session: &mut Value, status: Value) {
    if status["phase"] == "unsupported" {
        if let Some(capabilities) = session
            .get_mut("capabilities")
            .and_then(Value::as_object_mut)
        {
            capabilities.insert("resourceMonitoring".into(), false.into());
        }
        session["resourceMonitoringUnavailableReason"] = status["reason"].clone();
    }
    session["monitoring"] = status;
}

pub(super) fn merge_event(snapshot: &mut Value, mut event: Value) -> bool {
    let Some(id) = event["tabId"].as_str().filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(session) = snapshot
        .get_mut("sessions")
        .and_then(|s| s.get_mut(id))
        .filter(|s| s.is_object())
    else {
        return false;
    };
    let old = &session["monitoring"];
    let status = event["monitoring"].take();
    let same_generation = match (version(old), version(&status)) {
        (Some(previous), Some(next)) if session["connected"] == true && next > previous => {
            previous.0 == next.0
                && (old["targetKey"].is_null()
                    || status["targetKey"].is_null()
                    || old["targetKey"] == status["targetKey"])
        }
        (None, None) if status.is_null() && old.is_null() && session["connected"] != false => true,
        _ => return false,
    };
    let has_metrics = event.get("systemMetrics").is_some();
    let mut metrics = event["systemMetrics"].take();
    if !(metrics.is_null() || metrics.is_object()) || !has_metrics && status.is_null() {
        return false;
    }
    if !same_generation {
        session["systemMetrics"] = Value::Null;
    }
    if has_metrics {
        if metrics.is_object() && event["mode"] == "append" {
            merge_history(&mut session["systemMetrics"], &mut metrics);
        }
        session["systemMetrics"] = metrics;
    }
    if !status.is_null() {
        set_status(session, status);
    }
    true
}

// Full workspace snapshots and sample events use independent revisions.
impl super::super::Sessions {
    pub(crate) fn merge_monitoring_snapshot(&self, incoming: &mut Value) {
        let Some(rows) = incoming.get_mut("sessions").and_then(Value::as_object_mut) else {
            return;
        };
        for (id, session) in rows {
            let old = &self.snapshot["sessions"][id];
            if session["connected"] != true
                || old["connected"] != true
                || old["profileId"] != session["profileId"]
                || old["aiSessionRevision"] != session["aiSessionRevision"]
            {
                continue;
            }
            let (Some(a), Some(b)) = (version(&old["monitoring"]), version(&session["monitoring"]))
            else {
                continue;
            };
            if a > b {
                set_status(session, old["monitoring"].clone());
                session["systemMetrics"] = old["systemMetrics"].clone();
            } else if a == b
                && old["systemMetrics"].is_object()
                && session["systemMetrics"].is_object()
            {
                session["systemMetrics"] = old["systemMetrics"].clone();
            }
        }
    }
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

pub(crate) fn monitor_source<'a>(sessions: &'a Value, id: &'a str) -> (&'a str, &'a Value) {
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
        [profile, prefs]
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

pub(crate) fn uptime(metrics: &Value, zh: bool) -> String {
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

/// Older collectors return "2 days, 03:17" or "03:17". The sidebar and
/// system page localize these values, while the dashboard keeps its cached text.
pub(super) fn display_uptime(metrics: &Value, zh: bool) -> String {
    use std::sync::LazyLock;
    static DAYS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)^([0-9]+)\s+days?(?:,\s+([0-9]+):([0-9]+))?$").unwrap()
    });
    static HOURS: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^([0-9]+):([0-9]+)$").unwrap());
    if metrics["uptimeSeconds"].as_u64().is_some_and(|v| v > 0) {
        return uptime(metrics, zh);
    }
    let raw = text(&metrics["uptime"]).trim();
    if raw.is_empty() {
        return "-".into();
    }
    let mut parts = Vec::new();
    let (values, start) = if let Some(values) = DAYS.captures(raw) {
        parts.push(format!("{}{}", &values[1], crate::tr(zh, "天", "d")));
        (values, 2)
    } else if let Some(values) = HOURS.captures(raw) {
        (values, 1)
    } else {
        return raw.to_owned();
    };
    for (index, unit) in [
        (start, crate::tr(zh, "小时", "h")),
        (start + 1, crate::tr(zh, "分钟", "m")),
    ] {
        if let Some(n) = values
            .get(index)
            .and_then(|s| s.as_str().parse::<u64>().ok())
            .filter(|v| *v > 0)
        {
            parts.push(format!("{n}{unit}"));
        }
    }
    if parts.is_empty() {
        crate::tr(zh, "刚刚", "just now").into()
    } else {
        parts.join(" ")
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
