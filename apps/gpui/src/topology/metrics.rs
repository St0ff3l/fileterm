use super::*;
use crate::ui::unit;

pub(super) fn fit(node: &mut Value) {
    let count = node["metrics"].as_array().map_or(0, Vec::len);
    let checks = node["services"].as_array().map_or(0, Vec::len);
    if node["size"] == "compact" && count + checks.min(1) > 2 {
        node["size"] = json!("standard");
    }
    if node["size"] == "standard" && count + checks.min(2) > 4 {
        node["size"] = json!("expanded");
    }
}

fn ordered(node: &Value) -> Vec<&'static str> {
    let mut result = vec![];
    for key in node["metricOrder"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .chain(model::METRICS)
    {
        if let Some(&name) = model::METRICS.iter().find(|&&n| n == key)
            && !result.contains(&name)
        {
            result.push(name);
        }
    }
    result
}
fn change(node: &mut Value, order: &[&str], toggle: Option<(&str, bool)>) {
    let enabled = order
        .iter()
        .copied()
        .filter(|key| {
            if let Some((k, v)) = toggle
                && k == *key
            {
                return v;
            }
            node["metrics"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == *key))
        })
        .collect::<Vec<_>>();
    node["metricOrder"] = json!(order);
    node["metrics"] = json!(enabled);
    fit(node)
}

fn label(key: &str, zh: bool) -> &'static str {
    match key {
        "ip" => "IP",
        "cpu" => "CPU",
        "memory" => tr(zh, "内存", "Memory"),
        "gpu" => "GPU",
        "disk" => tr(zh, "磁盘", "Disk"),
        "network" => tr(zh, "网络", "Network"),
        _ => tr(zh, "进程", "Processes"),
    }
}
struct MetricDrag {
    id: String,
    key: &'static str,
    order: Vec<&'static str>,
    after: std::cell::Cell<bool>,
}

impl MetricDrag {
    fn dropped(&self, node: &Value, target: &str) -> Option<Vec<&'static str>> {
        if self.id != node["id"] || self.key == target || ordered(node) != self.order {
            return None;
        }
        let mut next = self.order.clone();
        next.remove(next.iter().position(|&key| key == self.key)?);
        let to = next.iter().position(|&key| key == target)? + usize::from(self.after.get());
        next.insert(to, self.key);
        (next != self.order).then_some(next)
    }
}

impl Workspace {
    pub(super) fn metric_choices(&self, node: &Value, cx: &Context<Self>) -> Div {
        let mut panel =
            div()
                .flex()
                .flex_col()
                .gap(unit(4.))
                .child(tr(self.zh, "显示内容", "Visible metrics"));
        let order = ordered(node);
        let p = self.palette;
        let mut options = div().flex().flex_wrap().gap(unit(5.));
        for (i, &key) in order.iter().enumerate() {
            let active = node["metrics"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == key));
            let id = self.topology.selected.clone();
            let source = MetricDrag {
                id: id.clone(),
                key,
                order: order.clone(),
                after: Default::default(),
            };
            let title = label(key, self.zh);
            let row = line()
                .id(SharedString::from(format!("topology-metric-{key}")))
                .test_support()
                .cursor_grab()
                .px(unit(4.))
                .py(unit(3.))
                .rounded(unit(5.))
                .border_1()
                .border_color(if active {
                    p.highlight
                } else {
                    p.border_default
                })
                .on_drag(source, move |_, _, _, cx| {
                    cx.new(|_| crate::manager::Preview(title.into(), p))
                })
                .on_drag_move(move |e: &DragMoveEvent<MetricDrag>, _, cx| {
                    if e.bounds.contains(&e.event.position) {
                        e.drag(cx)
                            .after
                            .set(e.event.position.x >= e.bounds.center().x);
                    }
                })
                .drag_over::<MetricDrag>(move |s, drag, _, _| {
                    if drag.key == key {
                        return s;
                    }
                    if drag.after.get() {
                        s.border_r_2().border_color(p.highlight)
                    } else {
                        s.border_l_2().border_color(p.highlight)
                    }
                })
                .on_drop(cx.listener(move |ws, drag: &MetricDrag, _, cx| {
                    let t = &ws.topology;
                    if t.selected != drag.id
                        || t.link_draft.is_some()
                        || !t.display_expanded
                        || ws.page != crate::Page::Topology
                    {
                        return;
                    }
                    if let Some(next) = t
                        .board
                        .nodes
                        .iter()
                        .find(|n| n["id"] == drag.id)
                        .and_then(|n| drag.dropped(n, key))
                    {
                        ws.update_node(&drag.id, |n| change(n, &next, None), cx);
                    }
                }))
                .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    let step = match e.keystroke.key.as_str() {
                        "left" => -1,
                        "right" => 1,
                        _ => return,
                    };
                    if e.keystroke.modifiers != Modifiers::default() {
                        return;
                    }
                    let Some(other) = i
                        .checked_add_signed(step)
                        .filter(|&n| n < model::METRICS.len())
                    else {
                        return;
                    };
                    if ws.topology.selected != id {
                        return;
                    }
                    ws.update_node(
                        &id,
                        |n| {
                            let mut order = ordered(n);
                            order.swap(i, other);
                            change(n, &order, None)
                        },
                        cx,
                    );
                    w.prevent_default();
                    cx.stop_propagation();
                }))
                .child(
                    crate::ui::selection::SelectionControl::new(SharedString::from(format!(
                        "toggle-metric-{key}"
                    )))
                    .label(title)
                    .checked(active)
                    .on_change(cx.listener(move |ws, v: &bool, _, cx| {
                        let id = ws.topology.selected.clone();
                        ws.update_node(&id, |n| change(n, &ordered(n), Some((key, *v))), cx);
                    })),
                );
            options = options.child(row);
        }
        panel = panel.child(options);
        panel
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn percent(v: &Value) -> Option<String> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .map(|n| format!("{}%", n.clamp(0., 100.).round()))
}
pub(super) fn values(
    key: &str,
    m: &Value,
    node: &Value,
    masked: bool,
    zh: bool,
) -> Vec<(String, String)> {
    let size = match node["size"].as_str() {
        Some("expanded") => 2,
        Some("standard") => 1,
        _ => 0,
    };
    let mut rows = vec![];
    let value = match key {
        "ip" => m["ip"].as_str().filter(|v| !v.is_empty()).map(|v| {
            if masked {
                "••••".into()
            } else {
                v.into()
            }
        }),
        "cpu" => percent(&m["cpuPercent"]),
        "memory" => percent(&m["memoryPercent"]).map(|v| match text(&m["memoryUsage"]) {
            "" => v,
            detail => format!("{v} · {detail}"),
        }),
        "disk" => m["fileSystemRows"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|r| r["mountPoint"] == "/")
                    .or_else(|| a.first())
            })
            .map(|disk| {
                format!(
                    "{} · {} / {}",
                    text(&disk["usagePercent"]),
                    text(&disk["used"]),
                    text(&disk["size"])
                )
            }),
        "gpu" => m["gpuInfoRows"].as_array().and_then(|g| {
            g.first().map(|gpu| {
                let mut v = gpu["model"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .unwrap_or("GPU")
                    .to_owned();
                if let Some(usage) = percent(&gpu["usagePercent"]) {
                    v.push_str(&format!(" · {usage}"));
                }
                if g.len() > 1 {
                    v.push_str(&format!(" · +{}", g.len() - 1));
                }
                v
            })
        }),
        "network" => {
            for r in m["networkInterfaceRows"]
                .as_array()
                .into_iter()
                .flatten()
                .take([1, 4, 8][size])
            {
                rows.push((
                    text(&r["name"]).to_owned(),
                    format!("↓ {} · ↑ {}", text(&r["rxRate"]), text(&r["txRate"])),
                ));
            }
            if let Some(rows_left) = m["networkInterfaceRows"]
                .as_array()
                .map(|a| a.len().saturating_sub(rows.len()))
                .filter(|n| *n > 0)
            {
                let more = if zh {
                    format!("另有 {rows_left} 个网口")
                } else {
                    format!("{rows_left} more interfaces")
                };
                rows.push((more, String::new()));
            }
            None
        }
        "processes" => {
            let mut procs = m["topProcesses"]
                .as_array()
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            let cpu = |r: &Value| {
                r["cpu"]
                    .as_f64()
                    .or_else(|| {
                        text(&r["cpu"])
                            .trim()
                            .trim_end_matches('%')
                            .trim_end()
                            .parse()
                            .ok()
                    })
                    .filter(|v| v.is_finite())
            };
            procs.sort_by(|a, b| {
                cpu(b)
                    .partial_cmp(&cpu(a))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for r in procs.into_iter().take([1, 2, 4][size]) {
                let command = text(&r["command"])
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or_default();
                let name = if command.is_empty() {
                    let pid = r["pid"]
                        .as_u64()
                        .map(|pid| pid.to_string())
                        .unwrap_or_else(|| text(&r["pid"]).to_owned());
                    format!("{} {pid}", label("processes", zh))
                        .trim_end()
                        .to_owned()
                } else {
                    command.to_owned()
                };
                let usage = match (cpu(r), r["cpu"].as_str()) {
                    (Some(_), Some(v)) => format!("{}%", v.trim().trim_end_matches('%').trim_end()),
                    (Some(n), _) => format!("{n}%"),
                    _ => "—".into(),
                };
                rows.push((name, format!("{usage} · {}", text(&r["memory"]))));
            }
            None
        }
        _ => None,
    };
    if rows.is_empty() {
        rows.push((
            label(key, zh).into(),
            value.unwrap_or_else(|| tr(zh, "没有实时监控数据", "No live monitoring data").into()),
        ));
    }
    rows
}
#[cfg(test)]
mod tests {
    use super::{change, ordered, values};
    use serde_json::json;
    #[test]
    fn process_names_sorting_precision_and_missing_samples_follow_cards() {
        let node = json!({"size":"standard"});
        let metrics = json!({"ip":"","gpuInfoRows":[{"model":"","usagePercent":101}],
        "topProcesses":[
            {"pid":10,"command":"hidden","cpu":"NaN"},
            {"pid":"11","command":"C:\\dir\\worker -x","cpu":"1.00","memory":"5 MiB"},
            {"pid":12,"command":"","cpu":"2.0%","memory":"1 MiB"}
        ]});
        let get = |metric| values(metric, &metrics, &node, true, false);
        assert_eq!(
            get("processes"),
            [
                ("Processes 12".into(), "2.0% · 1 MiB".into()),
                ("worker".into(), "1.00% · 5 MiB".into())
            ]
        );
        assert_eq!(get("ip")[0].1, "No live monitoring data");
        assert_eq!(get("network")[0].1, "No live monitoring data");
        assert_eq!(get("gpu")[0].1, "GPU · 100%");
    }
    #[test]
    fn metric_drag_respects_side_node_and_stale_order() {
        let mut n = json!({"id":"n","metrics":["cpu","memory"]});
        let drag = super::MetricDrag {
            id: "n".into(),
            key: "cpu",
            order: ordered(&n),
            after: Default::default(),
        };
        assert!(drag.dropped(&n, "memory").is_none());
        drag.after.set(true);
        let next = drag.dropped(&n, "memory").unwrap();
        change(&mut n, &next, None);
        assert_eq!(n["metrics"], json!(["memory", "cpu"]));
        assert!(drag.dropped(&n, "gpu").is_none());
        assert!(drag.dropped(&json!({"id":"other"}), "memory").is_none());
    }
    #[test]
    fn metric_order_expands_cards_and_masks_ip() {
        let mut n = json!({"size":"compact","metrics":["cpu","memory"],"metricOrder":["memory","cpu","cpu"]});
        let order = ordered(&n);
        change(&mut n, &order, Some(("ip", true)));
        assert_eq!(n["size"], "standard");
        assert_eq!(n["metrics"], json!(["memory", "cpu", "ip"]));
        assert_eq!(
            values("ip", &json!({"ip":"::1"}), &n, true, false)[0].1,
            "••••"
        );
    }
}
