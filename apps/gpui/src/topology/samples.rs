//! Sampling is scoped to the complete ordered target set, not the node label
//! or layout revision. A moved card does not discard a good service result.
use super::model::Board;
use crate::{Page, Workspace};
use fileterm_lib::commands;
use gpui_kit::Context;
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

pub(super) const MAX_AGE_MS: i64 = 45_000;

pub(super) fn probe_id(node: &Value, item: &Value) -> String {
    json!([node["id"], item["id"]]).to_string()
}
fn targets(board: &Board, profiles: &[Value]) -> Vec<Value> {
    board
        .nodes
        .iter()
        .filter(|node| {
            profiles
                .iter()
                .any(|p| p["id"] == node["id"] && p["type"] != "serial")
        })
        .flat_map(|node| {
            node["services"].as_array().into_iter().flatten().map(move|item|
            json!({"id":probe_id(node,item),"host":item["host"],"port":item["port"]}))
        })
        .take(super::codec::BOARD_LIMIT)
        .collect()
}

#[derive(Default)]
pub(super) struct Samples {
    targets: Vec<Value>,
    results: HashMap<String, Value>,
    epoch: u64,
    busy: bool,
    timer: Option<gpui_kit::Task<()>>,
}

impl Samples {
    fn configure(&mut self, next: Vec<Value>, reenter: bool) -> bool {
        if !reenter && next == self.targets {
            return false;
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.busy = false;
        self.results.retain(|id, _| {
            next.iter()
                .any(|target| target["id"] == *id && self.targets.contains(target))
        });
        self.targets = next;
        true
    }

    fn begin(&mut self, epoch: u64) -> Option<Vec<Value>> {
        if self.epoch != epoch || self.targets.is_empty() || self.busy {
            return None;
        }
        self.busy = true;
        Some(self.targets.clone())
    }

    fn complete(&mut self, epoch: u64, results: Result<Vec<Value>, String>) -> bool {
        if self.epoch != epoch || !self.busy {
            return false;
        }
        self.busy = false;
        if let Ok(samples) = results {
            self.results = samples
                .into_iter()
                .filter_map(|sample| {
                    let id = sample["id"].as_str()?.to_owned();
                    self.targets
                        .iter()
                        .any(|t| t["id"] == id)
                        .then_some((id, sample))
                })
                .collect();
        }
        true
    }

    pub(super) fn reading(&self, id: &str, now: i64) -> (&'static str, Option<u64>, Option<i64>) {
        let sample = self.results.get(id).unwrap_or(&Value::Null);
        let time = sample["checkedAt"].as_i64().filter(|v| *v > 0);
        let recent = time.is_some_and(|t| (0..=MAX_AGE_MS).contains(&now.saturating_sub(t)));
        match (recent, sample["status"].as_str()) {
            (true, Some("reachable")) => ("connected", sample["latencyMs"].as_u64(), time),
            (true, Some("unreachable")) => ("disconnected", None, time),
            _ => ("idle", None, time),
        }
    }
}

fn interval(preferences: &Value) -> Duration {
    let seconds = preferences["topologyServiceProbeIntervalSeconds"]
        .as_u64()
        .filter(|v| matches!(v, 20 | 30 | 60 | 120 | 300))
        .unwrap_or(60);
    Duration::from_secs(seconds)
}

impl Workspace {
    pub(super) fn sync_topology_samples(&mut self, reenter: bool, cx: &mut Context<Self>) {
        let next = targets(&self.topology.board, &self.store.profiles);
        let samples = &mut self.topology.samples;
        if !samples.configure(next, reenter) {
            return;
        }
        self.reset_topology_interval(cx);
        self.probe_topology(cx);
    }

    pub(crate) fn reset_topology_interval(&mut self, cx: &mut Context<Self>) {
        let period = interval(&self.store.preferences);
        let samples = &mut self.topology.samples;
        samples.timer = None;
        if samples.targets.is_empty() || self.page != Page::Topology || self.store.locked {
            return;
        }
        samples.timer = Some(cx.spawn(async move |ws, cx| {
            loop {
                cx.background_executor().timer(period).await;
                if ws
                    .update(cx, |ws, cx| {
                        if ws.page != Page::Topology || ws.store.locked || !ws.topology.loaded {
                            return false;
                        }
                        ws.probe_topology(cx);
                        true
                    })
                    .ok()
                    != Some(true)
                {
                    break;
                }
            }
        }));
    }

    fn probe_topology(&mut self, cx: &mut Context<Self>) {
        if self.store.locked || self.page != Page::Topology || !self.topology.loaded {
            return;
        }
        if targets(&self.topology.board, &self.store.profiles) != self.topology.samples.targets {
            self.sync_topology_samples(false, cx);
            return;
        }
        let samples = &mut self.topology.samples;
        let epoch = samples.epoch;
        let Some(batch) = samples.begin(epoch) else {
            return;
        };
        if cfg!(test) {
            return;
        }
        let job = self.store.runtime.spawn(async move {
            let targets = serde_json::from_value(Value::Array(batch)).map_err(|e| e.to_string())?;
            commands::app_probe_topology_services(targets)
                .await
                .map(|items| {
                    items
                        .into_iter()
                        .map(|item| json!(item))
                        .collect::<Vec<_>>()
                })
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |ws, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let fresh = result.is_ok();
            if ws
                .update(cx, |ws, cx| {
                    if ws.store.locked
                        || ws.page != Page::Topology
                        || ws.topology.samples.epoch != epoch
                    {
                        return false;
                    }
                    if targets(&ws.topology.board, &ws.store.profiles)
                        != ws.topology.samples.targets
                    {
                        ws.sync_topology_samples(false, cx);
                        return false;
                    }
                    if !ws.topology.samples.complete(epoch, result) {
                        return false;
                    }
                    cx.notify();
                    fresh
                })
                .ok()
                != Some(true)
            {
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(MAX_AGE_MS as u64 + 1))
                .await;
            let _ = ws.update(cx, |ws, cx| {
                if ws.page == Page::Topology
                    && !ws.store.locked
                    && ws.topology.samples.epoch == epoch
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Board, Samples, interval, targets};
    use serde_json::json;
    #[test]
    fn unavailable_serial_and_proxy_nodes_are_not_sampled_and_failed_refresh_ages_out() {
        let mut board = Board::default();
        for id in ["a", "b", "missing", "topology-proxy:x"] {
            board.add(id, 1.);
            board.node_mut(id).unwrap()["services"] =
                json!([{"id":"svc","host":"mock.test","name":"Test","port":22}]);
        }
        let profiles = [
            json!({"id":"a","type":"ssh"}),
            json!({"id":"b","type":"serial"}),
        ];
        let list = targets(&board, &profiles);
        assert_eq!(list.len(), 1);
        let id = list[0]["id"].as_str().unwrap();
        assert_eq!(id, r#"["a","svc"]"#);
        let mut s = Samples::default();
        assert!(s.configure(list.clone(), true));
        let first = s.epoch;
        assert!(s.begin(first).is_some());
        assert!(s.begin(first).is_none());
        assert!(s.complete(
            first,
            Ok(vec![
                json!({"id":id,"status":"reachable","latencyMs":7,"checkedAt":100})
            ])
        ));
        assert!(!s.configure(list.clone(), false));
        assert!(s.begin(first).is_some());
        assert!(s.complete(first, Err("temporary".into())));
        assert_eq!(s.reading(id, 45_100), ("connected", Some(7), Some(100)));
        assert_eq!(s.reading(id, 45_101), ("idle", None, Some(100)));
        assert!(s.begin(first).is_some());
        board.node_mut("a").unwrap()["services"][0]["port"] = 23.into();
        assert!(s.configure(targets(&board, &profiles), false));
        assert_eq!(s.reading(id, 100), ("idle", None, None));
        assert!(s.begin(s.epoch).is_some());
        assert!(!s.complete(first, Ok(vec![])));
        assert!(s.busy);
        assert!(s.complete(
            s.epoch,
            Ok(vec![
                json!({"id":id,"status":"unreachable","checkedAt":200})
            ])
        ));
        assert_eq!(s.reading(id, 200).0, "disconnected");
        assert!(s.configure(vec![], false));
        assert!(s.begin(s.epoch).is_none());
        assert_eq!(
            interval(&json!({"topologyServiceProbeIntervalSeconds":0})).as_secs(),
            60
        );
        assert_eq!(
            interval(&json!({"topologyServiceProbeIntervalSeconds":120})).as_secs(),
            120
        );
    }
}

#[gpui_kit::test]
fn interval_change_reschedules_without_restarting_a_running_probe(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Topology;
            ws.topology.loaded = true;
            ws.store.profiles = vec![json!({"id":"a","type":"ssh"})];
            ws.topology.board.add("a", 1.);
            ws.topology.board.node_mut("a").unwrap()["services"] =
                json!([{"id":"s","host":"example.invalid","port":22}]);
            ws.store.preferences["topologyServiceProbeIntervalSeconds"] = 300.into();
            ws.sync_topology_samples(true, cx);
            let epoch = ws.topology.samples.epoch;
            assert!(ws.topology.samples.busy);
            ws.set_preference(json!({"topologyServiceProbeIntervalSeconds":20}), w, cx);
            assert_eq!(epoch, ws.topology.samples.epoch);
            assert!(ws.topology.samples.complete(epoch, Ok(vec![])));
        });
    });
    cx.run_until_parked();
    for (seconds, busy) in [(19, false), (1, true)] {
        cx.executor().advance_clock(Duration::from_secs(seconds));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).topology.samples.busy, busy));
    }
    let _ = std::fs::remove_dir_all(root);
}
