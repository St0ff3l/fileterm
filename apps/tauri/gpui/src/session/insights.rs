use crate::Workspace;
use fileterm_lib::{
    commands::{app_get_ui_state_item, app_set_ui_state_item},
    runtime::AppHandle,
};
use gpui_kit::{Context, Task};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

const CONFIG: &str = "server-management.insights.v1";
const HISTORY: &str = "server-management.connection-history.v1";
const MAX_METRIC_AGE_MS: i64 = 120_000;

// Overview and topology use a live sample only. Hardware facts have their own
// longer-lived cache and the sidebar can still explain why sampling stopped.
fn expires_at(session: &Value, now: i64) -> Option<i64> {
    let state = &session["monitoring"];
    if session["connected"] != true
        || !session["systemMetrics"].is_object()
        || !matches!(state["phase"].as_str(), Some("healthy" | "shared"))
    {
        return None;
    }
    let at = state["lastSampleAt"].as_i64()?;
    if at <= 0 || at > now.saturating_add(MAX_METRIC_AGE_MS) {
        return None;
    }
    at.checked_add(MAX_METRIC_AGE_MS + 1)
        .filter(|&end| now < end)
}

pub(crate) fn live_metrics<'a>(
    sessions: &'a Value,
    tab: &'a str,
    profile: &str,
    now: i64,
) -> &'a Value {
    let own = &sessions[tab];
    if own["connected"] != true || own["profileId"].as_str().is_some_and(|key| key != profile) {
        return &Value::Null;
    }
    let (_, source) = super::monitor_source(sessions, tab);
    if expires_at(source, now).is_some() {
        &source["systemMetrics"]
    } else {
        &Value::Null
    }
}

fn read(app: &AppHandle, key: &str) -> Result<Value, String> {
    match app_get_ui_state_item(app.clone(), key.into()).map_err(|e| e.to_string())? {
        None => Ok(json!({})),
        Some(raw) => serde_json::from_str::<Value>(&raw)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| format!("Invalid UI state ({key})")),
    }
}

const FIELDS: [&str; 13] = [
    "updatedAt",
    "diskPercent",
    "osName",
    "architecture",
    "hostname",
    "kernelVersion",
    "uptime",
    "uptimeSeconds",
    "cpuModel",
    "cpuCores",
    "memoryTotal",
    "diskUsed",
    "diskSize",
];
const INSIGHT_KEYS: [&str; 6] = [
    "osName",
    "uptime",
    "uptimeSeconds",
    "cpuModel",
    "memoryTotal",
    "diskSize",
];

fn valid_config(value: &Value) -> bool {
    value["updatedAt"].as_i64().is_some_and(|t| t > 0)
        && FIELDS.iter().all(|&key| {
            let item = &value[key];
            item.is_null()
                || match key {
                    "updatedAt" | "cpuCores" | "uptimeSeconds" | "diskPercent" => item.is_number(),
                    _ => item.is_string(),
                }
        })
}
fn valid_event(value: &Value) -> bool {
    value["at"].as_i64().is_some_and(|t| t > 0)
        && value["ok"].is_boolean()
        && (value["error"].is_null() || value["error"].is_string())
}

fn for_display(mut raw: Value, history: bool) -> Value {
    if let Some(entries) = raw.as_object_mut() {
        entries.retain(|id, entry| {
            if id.is_empty() {
                return false;
            }
            if history {
                let Some(rows) = entry.as_array_mut() else {
                    return false;
                };
                rows.retain(valid_event);
                rows.truncate(12);
                !rows.is_empty()
            } else {
                valid_config(entry)
                    && INSIGHT_KEYS.iter().any(|k| {
                        entry[*k].is_number()
                            || entry[*k].as_str().is_some_and(|s| !s.trim().is_empty())
                    })
            }
        });
    }
    raw
}

fn merge_config(old: &Value, new: &Value) -> Value {
    let mut entry = old.as_object().cloned().unwrap_or_default();
    for key in FIELDS {
        entry.remove(key);
    }
    if let Some(fields) = new.as_object() {
        for (key, value) in fields {
            if FIELDS.contains(&key.as_str()) {
                entry.insert(key.clone(), value.clone());
            }
        }
    }
    Value::Object(entry)
}

pub(crate) struct Insights {
    app: AppHandle,
    pub config: Value,
    pub history: Value,
    pending: HashSet<String>,
    scheduled: bool,
    expiry: Option<(i64, Task<()>)>,
}
pub(crate) fn primary_disk(metrics: &Value) -> &Value {
    let disks = metrics["fileSystemRows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    disks
        .iter()
        .find(|d| d["mountPoint"] == "/")
        .or_else(|| disks.first())
        .unwrap_or(&Value::Null)
}

pub(crate) fn disk_percent(disk: &Value) -> Option<f64> {
    disk["usagePercent"]
        .as_str()
        .and_then(|v| {
            v.trim()
                .trim_end_matches('%')
                .trim_end()
                .parse::<f64>()
                .ok()
        })
        .filter(|n| n.is_finite())
        .map(|v| v.clamp(0., 100.))
}

pub(crate) fn project(metrics: &Value, at: i64) -> Value {
    let identity = &metrics["identity"];
    let cpu = &metrics["cpuInfoRows"][0];
    let disk = primary_disk(metrics);
    let percent = disk_percent(disk);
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
            config: for_display(read(app, CONFIG).unwrap_or_else(|_| json!({})), false),
            history: for_display(read(app, HISTORY).unwrap_or_else(|_| json!({})), true),
            pending: Default::default(),
            scheduled: false,
            expiry: None,
        }
    }
    pub fn observe(&mut self, prev: &Value, next: &Value, cx: &mut Context<Workspace>) {
        let mut previous = prev["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tab| {
                Some((
                    tab["id"].as_str()?,
                    (tab["status"].as_str()?, tab["profileId"].as_str()?),
                ))
            })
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
            let prior = previous.remove(id);
            if next["sessions"][id]["profileId"]
                .as_str()
                .is_some_and(|key| key != profile)
                || prior.is_some_and(|(_, p)| p != profile)
            {
                disconnected |= prior.is_some_and(|(s, _)| s == "connected");
                continue;
            }
            match prior.map(|(s, _)| s) {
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
                                    .or_else(|| s.strip_prefix("Connection failed:"))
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
        disconnected |= previous.values().any(|(status, _)| *status == "connected");
        if disconnected && let Err(e) = self.flush() {
            report(e, cx);
        }
    }
    fn record(&mut self, profile: &str, entry: Value) -> Result<(), String> {
        let mut history = read(&self.app, HISTORY)?;
        let mut rows = match history.get(profile) {
            None => Vec::new(),
            Some(Value::Array(rows)) if rows.iter().all(valid_event) => rows.clone(),
            _ => {
                return Err(format!(
                    "Invalid UI state ({HISTORY}). Existing entries were kept."
                ));
            }
        };
        rows.insert(0, entry);
        rows.truncate(12);
        history[profile] = Value::Array(rows);
        app_set_ui_state_item(self.app.clone(), HISTORY.into(), history.to_string())
            .map_err(|e| e.to_string())?;
        self.history = for_display(history, true);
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
    // One redraw at the earliest expiry, even if sampling goes completely silent.
    // A newer sample may postpone it, in which case we recompute at wake-up.
    fn redraw_at(&mut self, end: i64, now: i64, cx: &mut Context<Workspace>) {
        if self
            .expiry
            .as_ref()
            .is_some_and(|(pending, _)| *pending <= end)
        {
            return;
        }
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis((end - now) as u64))
                .await;
            let _ = view.update(cx, |ws, cx| {
                let now = chrono::Utc::now().timestamp_millis().max(end);
                let next = ws.sessions.snapshot["sessions"]
                    .as_object()
                    .into_iter()
                    .flat_map(|s| s.values())
                    .filter_map(|s| expires_at(s, now))
                    .min();
                let insights = &mut ws.sessions.insights;
                insights.expiry = None;
                if let Some(next) = next {
                    insights.redraw_at(next, now, cx);
                }
                cx.notify();
            });
        });
        self.expiry = Some((end, task));
    }

    fn collect(&mut self, profile: &str, session: &Value, cx: &mut Context<Workspace>) {
        if session["profileId"].as_str().is_some_and(|p| p != profile)
            || session["connected"] != true
            || !session["systemMetrics"].is_object()
        {
            return;
        }
        let now = chrono::Utc::now().timestamp_millis();
        if let Some(end) = expires_at(session, now) {
            self.redraw_at(end, now, cx);
        }
        let at = session["monitoring"]["lastSampleAt"]
            .as_i64()
            .filter(|n| *n > 0)
            .unwrap_or(now);
        let config = project(&session["systemMetrics"], at);
        if INSIGHT_KEYS.iter().all(|key| config[*key].is_null()) {
            return;
        }
        let old = &self.config[profile];
        if old["updatedAt"].as_i64().is_some_and(|n| n > at) {
            return;
        }
        let changed = FIELDS
            .iter()
            .any(|&key| key != "updatedAt" && config[key] != old[key]);
        self.config[profile] = merge_config(old, &config);
        if changed {
            self.pending.insert(profile.into());
        }
        if self.pending.is_empty() {
            return;
        }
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
        let mut invalid = HashSet::new();
        let mut changed = false;
        for id in &self.pending {
            if current.get(id).is_some_and(|old| !valid_config(old)) {
                invalid.insert(id.clone());
                continue;
            }
            if current[id]["updatedAt"].as_i64() <= self.config[id]["updatedAt"].as_i64() {
                current[id] = merge_config(&current[id], &self.config[id]);
                changed = true;
            } else {
                self.config[id] = current[id].clone();
            }
        }
        if changed {
            app_set_ui_state_item(self.app.clone(), CONFIG.into(), current.to_string())
                .map_err(|e| e.to_string())?;
        }
        self.pending = invalid;
        if self.pending.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Invalid UI state ({CONFIG}). Existing entries were kept."
            ))
        }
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
    use super::{live_metrics, project};
    use serde_json::json;
    #[test]
    fn resource_ring_and_cache_use_the_same_bounded_disk_reading() {
        for (raw, expected) in [
            ("  76.5 % ", Some(76.5)),
            ("101%", Some(100.)),
            ("-1", Some(0.)),
            ("NaN", None),
            ("", None),
        ] {
            let metrics = json!({"fileSystemRows":[{"mountPoint":"/boot","usagePercent":"4%"},{"mountPoint":"/","usagePercent":raw}]});
            assert_eq!(super::disk_percent(super::primary_disk(&metrics)), expected);
            assert_eq!(project(&metrics, 1)["diskPercent"].as_f64(), expected);
        }
    }

    #[test]
    fn live_metrics_expire_after_two_minutes_and_reject_wrong_owners() {
        let mut sessions = json!({
            "follower":{"profileId":"a","connected":true,"monitoring":{
                "phase":"shared","sharedFromTabId":"leader","generation":1,"targetKey":"host"}},
            "leader":{"profileId":"a","connected":true,"monitoring":{
                "phase":"healthy","generation":2,"targetKey":"host","lastSampleAt":1000},
                "systemMetrics":{"cpuPercent":73}}
        });
        assert_eq!(
            live_metrics(&sessions, "follower", "a", 121000)["cpuPercent"],
            73
        );
        assert!(live_metrics(&sessions, "follower", "a", 121001).is_null());
        assert!(live_metrics(&sessions, "follower", "b", 1000).is_null());
        assert!(live_metrics(&sessions, "closed", "a", 1000).is_null());
        for path in [
            "/follower/connected",
            "/leader/connected",
            "/leader/profileId",
            "/leader/monitoring/targetKey",
            "/leader/systemMetrics",
            "/leader/monitoring/lastSampleAt",
        ] {
            let mut invalid = sessions.clone();
            *invalid.pointer_mut(path).unwrap() = json!(null);
            assert!(
                live_metrics(&invalid, "follower", "a", 1000).is_null(),
                "{path}"
            );
        }
        for phase in [
            "starting",
            "recovering",
            "unsupported",
            "paused",
            "failed",
            "",
        ] {
            sessions["leader"]["monitoring"]["phase"] = json!(phase);
            assert!(
                live_metrics(&sessions, "leader", "a", 1000).is_null(),
                "{phase}"
            );
        }
        sessions["leader"]["monitoring"]["phase"] = json!("shared");
        assert_eq!(
            live_metrics(&sessions, "leader", "a", 1000)["cpuPercent"],
            73
        );
        for stamp in [json!(0), json!(-1), json!("1000"), json!(i64::MAX)] {
            sessions["leader"]["monitoring"]["lastSampleAt"] = stamp;
            assert!(live_metrics(&sessions, "leader", "a", 1000).is_null());
        }
    }

    #[gpui_kit::test]
    fn silent_samples_schedule_one_redraw_and_renew_on_new_data(cx: &mut gpui_kit::TestAppContext) {
        use std::time::Duration;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let now = chrono::Utc::now().timestamp_millis();
        cx.update(|_, cx| view.update(cx, |ws, cx| {
            let s = &mut ws.sessions;
            s.snapshot["sessions"]["sample"] = json!({"connected":true, "profileId":"a",
                 "monitoring":{"phase":"healthy","lastSampleAt":now},"systemMetrics":{"cpuPercent":32}});
            let latest = &s.snapshot["sessions"]["sample"];
            s.insights.collect("a", latest, cx);
            let mut older = latest.clone();
            older["monitoring"]["lastSampleAt"] = json!(now-100_000);
            s.insights.collect("a", &older, cx);
            s.insights.collect("a", latest, cx);
            assert_eq!(s.insights.expiry.as_ref().unwrap().0, now + 20_001);
        }));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(21));
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                assert_eq!(
                    ws.sessions.insights.expiry.as_ref().unwrap().0,
                    now + 120_001
                );
            })
        });
        cx.executor().advance_clock(Duration::from_secs(101));
        cx.run_until_parked();
        cx.update(|_, cx| view.update(cx, |ws, _| assert!(ws.sessions.insights.expiry.is_none())));
        std::fs::remove_dir_all(root).unwrap();
    }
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

#[gpui_kit::test]
fn merge_preserves_unknown_fields_invalid_records_and_newer_concurrent_samples(
    cx: &mut gpui_kit::TestAppContext,
) {
    use crate::visual::open_workspace;
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|_,cx|owner.update(cx,|ws,cx|{
        let app=ws.store.app.clone();
        let bad=json!({"updatedAt":"corrupt","opaque":[1,2]});
        let mut raw=json!({"good":{"updatedAt":10,"osName":"old","kernelVersion":"stale","extra":{"version":4}},
           "bad":bad,"other":{"updatedAt":48,"osName":"other"}});
        app_set_ui_state_item(app.clone(),CONFIG.into(),raw.to_string()).unwrap();
        let mut cache=Insights::new(&app);
        assert!(cache.config.get("bad").is_none());
        let next=json!({"connected":true,"monitoring":{"lastSampleAt":30},"systemMetrics":{"identity":{"osName":"new"},"topProcesses":[{"command":"private"}]}});
        for id in ["good","bad","other"]{cache.collect(id,&next,cx);}
        let mut stale=next.clone();
        stale["monitoring"]["lastSampleAt"]=json!(20);
        stale["systemMetrics"]["identity"]["osName"]=json!("stale");
        cache.collect("good",&stale,cx);
        raw["good"]["extra"]["new"]=json!("external");
        app_set_ui_state_item(app.clone(),CONFIG.into(),raw.to_string()).unwrap();
        assert!(cache.flush().is_err());
        let latest=read(&app,CONFIG).unwrap();
        assert_eq!(latest["bad"],bad);
        assert_eq!(latest["other"],raw["other"]);
        assert_eq!(latest["good"]["osName"],"new");
        assert!(latest["good"].get("kernelVersion").is_none());
        assert_eq!(latest["good"]["extra"],raw["good"]["extra"]);
        assert!(!latest.to_string().contains("private"));
        assert!(cache.pending.contains("bad"));
        let mut repaired=latest;
        repaired["bad"]=json!({"updatedAt":60,"osName":"later","addon":true});
        app_set_ui_state_item(app.clone(),CONFIG.into(),repaired.to_string()).unwrap();
        cache.flush().unwrap();
        assert_eq!(cache.config["bad"]["osName"],"later");
        assert_eq!(read(&app,CONFIG).unwrap(),repaired);
    }));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn corrupt_history_is_kept_and_recycled_tab_cannot_claim_another_profiles_attempt(
    cx: &mut gpui_kit::TestAppContext,
) {
    use crate::visual::open_workspace;
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|_,cx|owner.update(cx,|ws,cx|{
        let app=ws.store.app.clone();
        let raw=json!({"invalid":[{"at":1,"ok":true,"custom":"kept"},{"unexpected":7}],"other":"future"});
        app_set_ui_state_item(app.clone(),HISTORY.into(),raw.to_string()).unwrap();
        let mut cache=Insights::new(&app);
        assert_eq!(cache.history["invalid"].as_array().unwrap().len(),1);
        assert!(cache.record("invalid",json!({"at":4,"ok":false})).is_err());
        assert_eq!(read(&app,HISTORY).unwrap(),raw);
        let prior=json!({"tabs":[{"id":"tab","profileId":"first","status":"connecting"}]});
        let mut next=json!({"tabs":[{"id":"tab","profileId":"second","status":"error"}],
            "sessions":{"tab":{"profileId":"second","terminalTranscript":"private"}}});
        cache.observe(&prior,&next,cx);
        assert!(cache.history.get("second").is_none());
        next["tabs"][0]["profileId"]=json!("first");
        next["sessions"]["tab"]["profileId"]=json!("first");
        cache.observe(&prior,&next,cx);
        assert!(cache.history["first"][0].get("error").is_none());
        next["sessions"]["tab"]["terminalTranscript"]=json!("private\nConnection failed: timeout\n");
        cache.observe(&prior,&next,cx);
        assert_eq!(cache.history["first"][0]["error"],"timeout");
        let latest=read(&app,HISTORY).unwrap();
        assert_eq!(latest["invalid"],raw["invalid"]);
        assert_eq!(latest["other"],raw["other"]);
        assert!(!latest.to_string().contains("private"));
    }));
    std::fs::remove_dir_all(root).unwrap();
}
