use crate::Workspace;
use fileterm_lib::{
    commands::{app_get_ui_state_item, app_set_ui_state_item},
    runtime::AppHandle,
};
use gpui_kit::Context;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

const CONFIG: &str = "server-management.insights.v1";
const HISTORY: &str = "server-management.connection-history.v1";

fn read(app: &AppHandle, key: &str) -> Result<Value, String> {
    match app_get_ui_state_item(app.clone(), key.into()).map_err(|e| e.to_string())? {
        None => Ok(json!({})),
        Some(raw) => serde_json::from_str::<Value>(&raw)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| format!("Invalid UI state ({key})")),
    }
}

pub(crate) struct Insights {
    app: AppHandle,
    pub config: Value,
    pub history: Value,
    pending: HashSet<String>,
    scheduled: bool,
}
pub(crate) fn project(metrics: &Value, at: i64) -> Value {
    let identity = &metrics["identity"];
    let cpu = &metrics["cpuInfoRows"][0];
    let disks = metrics["fileSystemRows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let disk = disks
        .iter()
        .find(|d| d["mountPoint"] == "/")
        .or_else(|| disks.first())
        .unwrap_or(&Value::Null);
    let percent = disk["usagePercent"]
        .as_str()
        .and_then(|v| v.trim_end_matches('%').parse::<f64>().ok())
        .map(|v| v.clamp(0., 100.));
    let mut config = json!({"updatedAt":at,"diskPercent":percent});
    for (key, v) in [
        ("osName", &identity["osName"]),
        ("architecture", &identity["architecture"]),
        ("hostname", &identity["hostname"]),
        ("kernelVersion", &identity["kernelVersion"]),
        ("uptime", &metrics["uptime"]),
        ("cpuModel", &cpu["model"]),
        ("memoryTotal", &metrics["memoryBreakdown"]["total"]),
        ("diskUsed", &disk["used"]),
        ("diskSize", &disk["size"]),
    ] {
        if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            config[key] = json!(s);
        }
    }
    if metrics["uptimeSeconds"].is_number() {
        config["uptimeSeconds"] = metrics["uptimeSeconds"].clone();
    }
    if cpu["cores"].as_u64().is_some_and(|n| n > 0) {
        config["cpuCores"] = cpu["cores"].clone();
    }
    config
}

impl Insights {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            app: app.clone(),
            config: read(app, CONFIG).unwrap_or_else(|_| json!({})),
            history: read(app, HISTORY).unwrap_or_else(|_| json!({})),
            pending: Default::default(),
            scheduled: false,
        }
    }
    pub fn observe(&mut self, prev: &Value, next: &Value, cx: &mut Context<Workspace>) {
        let previous = prev["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tab| Some((tab["id"].as_str()?, tab["status"].as_str()?)))
            .collect::<HashMap<_, _>>();
        let mut disconnected = false;
        for tab in next["tabs"].as_array().into_iter().flatten() {
            let (Some(id), Some(profile)) = (
                tab["id"].as_str(),
                tab["profileId"].as_str().filter(|s| !s.is_empty()),
            ) else {
                continue;
            };
            let status = tab["status"].as_str().unwrap_or_default();
            match previous.get(id).copied() {
                Some("connecting") if matches!(status, "connected" | "error") => {
                    let ok = status == "connected";
                    let mut entry = json!({"id":format!("{}-{id}",chrono::Utc::now().timestamp_micros()),"at":chrono::Utc::now().timestamp_millis(),"ok":ok});
                    // Only persist an explicit failure message, never arbitrary terminal output.
                    if !ok
                        && let Some(detail) = next["sessions"][id]["terminalTranscript"]
                            .as_str()
                            .and_then(|s| s.lines().rev().map(str::trim).find(|s| !s.is_empty()))
                            .and_then(|s| {
                                s.strip_prefix("连接失败：")
                                    .or_else(|| s.strip_prefix("连接失败:"))
                            })
                    {
                        entry["error"] = json!(detail.trim());
                    }
                    if let Err(err) = self.record(profile, entry) {
                        report(err, cx);
                    }
                }
                Some("connected") if status != "connected" => disconnected = true,
                _ => {}
            }
            self.collect(profile, &next["sessions"][id], cx);
        }
        if disconnected && let Err(e) = self.flush() {
            report(e, cx);
        }
    }
    fn record(&mut self, profile: &str, entry: Value) -> Result<(), String> {
        let mut history = read(&self.app, HISTORY)?;
        let mut rows = history[profile].as_array().cloned().unwrap_or_default();
        rows.insert(0, entry);
        rows.truncate(12);
        history[profile] = Value::Array(rows);
        app_set_ui_state_item(self.app.clone(), HISTORY.into(), history.to_string())
            .map_err(|e| e.to_string())?;
        self.history = history;
        Ok(())
    }
    pub fn sample(&mut self, snapshot: &Value, id: &str, cx: &mut Context<Workspace>) {
        if let Some(profile) = snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| t["id"] == id)
            .and_then(|t| t["profileId"].as_str())
            .filter(|s| !s.is_empty())
        {
            self.collect(profile, &snapshot["sessions"][id], cx);
        }
    }
    fn collect(&mut self, profile: &str, session: &Value, cx: &mut Context<Workspace>) {
        if session["connected"] != true || !session["systemMetrics"].is_object() {
            return;
        }
        let at = session["monitoring"]["lastSampleAt"]
            .as_i64()
            .filter(|n| *n > 0)
            .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
        let config = project(&session["systemMetrics"], at);
        if [
            "osName",
            "uptime",
            "uptimeSeconds",
            "cpuModel",
            "memoryTotal",
            "diskSize",
        ]
        .iter()
        .all(|key| config[*key].is_null())
        {
            return;
        }
        let old = &self.config[profile];
        if old["updatedAt"].as_i64().is_some_and(|n| n > at) {
            return;
        }
        let changed = old.as_object().is_none_or(|o| {
            o.len() != config.as_object().unwrap().len()
                || o.iter()
                    .any(|(key, v)| key != "updatedAt" && config[key] != *v)
        });
        self.config[profile] = config;
        if !changed {
            return;
        }
        self.pending.insert(profile.into());
        if self.scheduled {
            return;
        }
        self.scheduled = true;
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = view.update(cx, |ws, cx| {
                ws.sessions.insights.scheduled = false;
                if let Err(e) = ws.sessions.insights.flush() {
                    ws.show_error(e, cx);
                }
            });
        })
        .detach();
    }
    fn flush(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut current = read(&self.app, CONFIG)?;
        for id in &self.pending {
            if current[id]["updatedAt"].as_i64() <= self.config[id]["updatedAt"].as_i64() {
                current[id] = self.config[id].clone();
            }
        }
        app_set_ui_state_item(self.app.clone(), CONFIG.into(), current.to_string())
            .map_err(|e| e.to_string())?;
        self.pending.clear();
        Ok(())
    }
}
fn report(error: String, cx: &mut Context<Workspace>) {
    let view = cx.weak_entity();
    cx.defer(move |cx| {
        let _ = view.update(cx, |ws, cx| ws.show_error(error, cx));
    });
}

impl Drop for Insights {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::project;
    use serde_json::json;
    #[test]
    fn cache_projects_only_hardware_fields_and_prefers_root() {
        let c = project(
            &json!({"identity":{"osName":" Linux "},"topProcesses":[{"command":"private"}],"fileSystemRows":[{"mountPoint":"/boot","used":"a"},{"mountPoint":"/","used":"b","usagePercent":"45%"}]}),
            42,
        );
        assert_eq!(c["osName"], "Linux");
        assert_eq!(c["diskUsed"], "b");
        assert_eq!(c["diskPercent"], 45.);
        assert!(!c.to_string().contains("private"));
    }
}

#[gpui_kit::test]
fn history_limits_and_cache_roundtrip(cx: &mut gpui_kit::TestAppContext) {
    use crate::visual::open_workspace;
    use serde_json::json;
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_,cx|{
        view.update(cx,|ws,cx|{
            let mut snapshot=json!({"tabs":[{"id":"tab","profileId":"server","status":"connecting"}]});
            let prior=snapshot.clone();
            snapshot["tabs"][0]["status"]=json!("connected");
            snapshot["sessions"]["tab"]=json!({"connected":true,"systemMetrics":{"identity":{"osName":"Linux"},"topProcesses":[{"command":"private"}]}});
            let cache=&mut ws.sessions.insights;
            for _ in 0..13{cache.observe(&prior,&snapshot,cx);}
            cache.observe(&snapshot,&snapshot,cx);
            cache.flush().unwrap();
            let loaded=Insights::new(&ws.store.app);
            assert_eq!(loaded.history["server"].as_array().unwrap().len(),12);
            assert_eq!(loaded.config["server"]["osName"],"Linux");
            assert!(!loaded.config.to_string().contains("private"));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}
