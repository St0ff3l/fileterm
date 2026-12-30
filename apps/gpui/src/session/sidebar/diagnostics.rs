//! Local, bounded monitoring diagnostics. Keep commands, addresses, identities,
//! terminal output and free-form error strings out of the log.
use super::model::{list, numeric};
use crate::Workspace;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Diagnostics {
    summary: String,
    last_render: Option<i64>,
    last_sample: Option<i64>,
    last_update: Option<(Option<u64>, Option<i64>, bool)>,
}

fn code(value: &Value) -> &str {
    match value.as_str() {
        None => "none",
        Some(
            s @ ("starting"
            | "healthy"
            | "paused"
            | "waiting"
            | "recovering"
            | "failed"
            | "stopped"
            | "disconnected"
            | "unsupported"
            | "shared"
            | "idle"
            | "connecting"
            | "connected"
            | "error"
            | "closed"
            | "interactive-gateway-target-route-required"
            | "collector-idle-timeout"
            | "target-identity-invalid"
            | "platform-probe-timeout"
            | "collector-failed"
            | "ssh-disconnected"
            | "manual-retry"
            | "stalled-channel"
            | "session-replaced"
            | "linux"
            | "busybox"
            | "darwin"
            | "freebsd"
            | "windows"),
        ) => s,
        _ => "unknown",
    }
}

fn number(value: &Value) -> String {
    value
        .as_u64()
        .map_or_else(|| "none".into(), |n| n.to_string())
}

fn due(last: &mut Option<i64>, now: i64, interval: i64) -> bool {
    if last.is_some_and(|v| v <= now && now.saturating_sub(v) < interval) {
        return false;
    }
    *last = Some(now);
    true
}

impl Diagnostics {
    // Selection is keyed by source, tab, terminal revision and both generations.
    pub(super) fn observe(
        &mut self,
        tab: &str,
        session: &Value,
        status: &Value,
        collapsed: bool,
        now: i64,
        mut write: impl FnMut(String),
    ) {
        let tab = if !tab.is_empty()
            && tab.len() <= 80
            && tab
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            tab
        } else {
            "unknown"
        };
        let state = &session["monitoring"];
        let metrics = &session["systemMetrics"];
        let generation = number(&state["generation"]);
        let capability = match session["capabilities"]["resourceMonitoring"].as_bool() {
            Some(true) => "true",
            Some(false) => "false",
            None => "unknown",
        };
        let summary = format!(
            "tab_id={tab} connected={} connection_status={} collapsed={collapsed} capability={capability} phase={} reason={} generation={generation} attempt={} has_metrics={}",
            session["connected"] == true,
            code(status),
            code(&state["phase"]),
            code(&state["reason"]),
            state["attempt"].as_u64().unwrap_or_default(),
            metrics.is_object()
        );
        if self.summary != summary {
            write(format!("sidebar rendered {summary}"));
            self.summary = summary;
        }
        if state["phase"] != "healthy" {
            self.last_update = None;
            return;
        }
        let at = state["lastSampleAt"].as_i64();
        let update = (state["revision"].as_u64(), at, metrics.is_object());
        if self.last_update.replace(update) == Some(update) {
            return;
        }
        let age = at.map_or_else(
            || "unknown".into(),
            |at| now.saturating_sub(at).max(0).to_string(),
        );
        let key = format!(
            "tab_id={tab} generation={generation} revision={} sample_age_ms={age}",
            number(&state["revision"])
        );
        if due(&mut self.last_render, now, 10_000) {
            write(format!("sidebar metrics rendered {key}"));
        }
        if !metrics.is_object() || !due(&mut self.last_sample, now, 60_000) {
            return;
        }
        let rows = list(metrics, "topProcesses");
        let (sum, max) = rows
            .iter()
            .filter_map(|row| numeric(&row["cpu"]))
            .fold((0., 0_f64), |(sum, max), cpu| (sum + cpu, max.max(cpu)));
        let cores = list(metrics, "cpuInfoRows")
            .iter()
            .filter_map(|row| row["cores"].as_u64())
            .fold(0, u64::saturating_add);
        let cpu =
            numeric(&metrics["cpuPercent"]).map_or_else(|| "unknown".into(), |n| n.to_string());
        write(format!(
            "sample summary {key} platform={} cpu_percent={cpu} logical_cores={cores} process_rows={} process_cpu_sum={sum:.2} process_cpu_max={max:.2} filesystem_rows={} network_rows={}",
            code(&metrics["platform"]),
            rows.len(),
            list(metrics, "fileSystemRows").len(),
            list(metrics, "networkInterfaceRows").len()
        ));
    }

    pub(super) fn toggle(&self, collapsed: bool) -> String {
        format!(
            "sidebar action action=toggle-sidebar requested_collapsed={} {}",
            !collapsed, self.summary
        )
    }
    pub(super) fn open(&self) -> String {
        format!("sidebar action action=open-system-info {}", self.summary)
    }
}

impl Workspace {
    pub(super) fn log_monitor(&self, message: String) {
        let _ = fileterm_lib::commands::app_write_diagnostic_log(
            self.store.app.clone(),
            "INFO".into(),
            "renderer:monitoring".into(),
            message,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Diagnostics;
    use serde_json::json;

    #[test]
    fn summaries_throttle_each_stream_and_exclude_commands_and_addresses() {
        let mut log = Vec::new();
        let mut d = Diagnostics::default();
        let mut session = json!({
            "connected":true, "terminalTranscript":"hidden", "accessHost":"192.0.2.5",
            "monitoring":{"generation":7, "phase":"healthy","lastSampleAt":1001, "reason":"hidden"},
            "systemMetrics":{"platform":"hidden","cpuPercent":21.5,"cpuInfoRows":[{"cores":2},{"cores":4}],
                "topProcesses":[{"cpu":"12.5%","command":"hidden"},{"cpu":"1.25"},{"cpu":"NaN"}],
                "networkInterfaceRows":[{"ip":"192.0.2.5"}]}
        });
        for (i, (time, count)) in [(1000, 3), (10999, 3), (11000, 4), (61000, 6), (61001, 6)]
            .into_iter()
            .enumerate()
        {
            session["monitoring"]["revision"] = json!(i);
            d.observe(
                "invalid\nhidden",
                &session,
                &json!("connected"),
                false,
                time,
                |s| log.push(s),
            );
            assert_eq!(log.len(), count);
        }
        // A redraw without a sampling event does not produce another summary.
        d.observe(
            "invalid\nhidden",
            &session,
            &json!("connected"),
            true,
            132000,
            |s| log.push(s),
        );
        assert_eq!(log.len(), 7);
        assert!(log[1].contains("sample_age_ms=0"));
        assert!(log[2].contains(
            "logical_cores=6 process_rows=3 process_cpu_sum=13.75 process_cpu_max=12.50"
        ));
        assert!(d.toggle(true).contains("requested_collapsed=false"));
        assert!(d.open().ends_with("has_metrics=true"));
        log.push(d.open());
        log.push(d.toggle(true));
        assert!(
            log.iter()
                .all(|s| !s.contains("hidden") && !s.contains("192.0.2.5") && !s.contains('\n'))
        );
    }
}
