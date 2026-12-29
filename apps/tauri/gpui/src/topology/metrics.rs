use super::*;
use crate::ui::unit;
use gpui_kit::component::checkbox::Checkbox;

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
impl Workspace {
    pub(super) fn metric_choices(&self, node: &Value, cx: &Context<Self>) -> Div {
        let mut panel =
            div()
                .flex()
                .flex_col()
                .gap(unit(4.))
                .child(tr(self.zh, "显示内容", "Visible metrics"));
        let order = ordered(node);
        for (i, &key) in order.iter().enumerate() {
            let active = node["metrics"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == key));
            let mut row = line().child(
                div().flex_1().child(
                    Checkbox::new(("topology-metric", i))
                        .label(label(key, self.zh))
                        .checked(active)
                        .on_click(cx.listener(move |ws, v: &bool, _, cx| {
                            let id = ws.topology.selected.clone();
                            ws.update_node(&id, |n| change(n, &ordered(n), Some((key, *v))), cx);
                        })),
                ),
            );
            for (step, icon_name, title) in [
                (-1, "app-arrow-up", tr(self.zh, "上移", "Move up")),
                (1, "app-arrow-down", tr(self.zh, "下移", "Move down")),
            ] {
                let Some(other) = i.checked_add_signed(step).filter(|&v| v < order.len()) else {
                    continue;
                };
                let mut next = order.clone();
                next.swap(i, other);
                row = row.child(
                    self.palette
                        .icon_button((icon_name, i))
                        .ghost()
                        .size(unit(22.))
                        .p_0()
                        .accessibility_label(title)
                        .child(icon(icon_name, 13., self.palette.muted))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            let id = ws.topology.selected.clone();
                            ws.update_node(&id, |n| change(n, &next, None), cx);
                        })),
                );
            }
            panel = panel.child(row);
        }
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
        "ip" => m["ip"].as_str().map(|v| {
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
                let mut v = gpu["model"].as_str().unwrap_or("GPU").to_owned();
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
                    .or_else(|| text(&r["cpu"]).parse().ok())
                    .unwrap_or_default()
            };
            procs.sort_by(|a, b| cpu(b).total_cmp(&cpu(a)));
            for r in procs.into_iter().take([1, 2, 4][size]) {
                let command = text(&r["command"])
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or_default();
                rows.push((
                    command.to_owned(),
                    format!("{}% · {}", cpu(r), text(&r["memory"])),
                ));
            }
            None
        }
        _ => None,
    };
    if rows.is_empty() {
        rows.push((label(key, zh).into(), value.unwrap_or_else(|| "—".into())));
    }
    rows
}
#[cfg(test)]
mod tests {
    use super::{change, ordered, values};
    use serde_json::json;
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
