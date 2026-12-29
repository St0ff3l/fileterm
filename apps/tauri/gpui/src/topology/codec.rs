//! Read legacy and current boards into one editable shape. Unknown object
//! fields survive edits. An invalid record makes the entire source read-only.
use super::{
    metrics,
    model::{Board, METRICS, Rect},
};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) const SERVICE_LIMIT: usize = 16;
pub(super) const BOARD_LIMIT: usize = 64;
const ROLES: [&str; 10] = [
    "server",
    "vm",
    "workstation",
    "firewall",
    "router",
    "switch",
    "database",
    "storage",
    "proxy",
    "custom",
];

fn within(text: &str, limit: usize) -> bool {
    text.encode_utf16().count() <= limit
}
fn bounded(value: &Value, limit: usize) -> bool {
    value
        .as_str()
        .is_some_and(|text| !text.trim().is_empty() && within(text, limit))
}
fn integer(value: &Value) -> Option<f64> {
    value.as_f64().filter(|x| x.is_finite() && x.fract() == 0.)
}
pub(super) fn valid_service(service: &Value) -> bool {
    bounded(&service["id"], 128)
        && bounded(&service["name"], 64)
        && bounded(&service["host"], 253)
        && service["host"]
            .as_str()
            .is_some_and(|host| !host.chars().any(|c| c.is_whitespace() || c.is_control()))
        && integer(&service["port"]).is_some_and(|p| (1.0..=65535.).contains(&p))
}

fn tag(object: &mut Value, key: &str, allowed: &[&str]) -> Option<()> {
    if object[key].is_null() {
        object[key] = allowed[0].into();
    }
    allowed.contains(&object[key].as_str()?).then_some(())
}

fn metric_names(items: &Value) -> Option<Vec<&'static str>> {
    let mut names = Vec::new();
    for item in items.as_array()? {
        let key = item.as_str()?;
        let known = METRICS.iter().copied().find(|&k| k == key)?;
        if !names.contains(&known) {
            names.push(known);
        }
    }
    Some(names)
}

fn normalize_node(node: &mut Value, row_height: f64) -> Option<usize> {
    if node["id"].as_str()?.is_empty() {
        return None;
    }
    for (axis, cell, step) in [("x", "column", 194.), ("y", "row", row_height)] {
        if node[axis].is_null() {
            node[axis] = json!(20. + integer(&node[cell])? * step);
        }
        if !(0.0..=200000.).contains(&node[axis].as_f64()?) {
            return None;
        }
    }
    for (field, max) in [("label", 80), ("memo", 2000)] {
        if let Some(value) = node.get(field)
            && !within(value.as_str()?, max)
        {
            return None;
        }
    }
    if let Some(label) = node["label"].as_str() {
        node["label"] = label.trim().into();
    }
    tag(node, "role", &ROLES)?;
    tag(node, "size", &["compact", "standard", "expanded"])?;
    if node["services"].is_null() {
        node["services"] = json!([]);
    }
    let services = node["services"].as_array_mut()?;
    if services.len() > SERVICE_LIMIT {
        return None;
    }
    let count = services.len();
    let mut ids = HashSet::new();
    for service in services {
        if !valid_service(service) || !ids.insert(service["id"].as_str()?.to_owned()) {
            return None;
        }
        service["name"] = service["name"].as_str()?.trim().into();
        service["port"] = (integer(&service["port"])? as u16).into();
    }
    let enabled = if node["metrics"].is_null() {
        vec!["cpu", "memory"]
    } else {
        metric_names(&node["metrics"])?
    };
    let order = if node["metricOrder"].is_null() {
        // In a v1 board only selected metrics were ordered. Leave the other
        // metrics in their old slots when reconstructing the full ordering.
        let mut selected = enabled.iter();
        METRICS
            .into_iter()
            .map(|key| {
                if enabled.contains(&key) {
                    *selected.next().unwrap()
                } else {
                    key
                }
            })
            .collect::<Vec<_>>()
    } else {
        let mut order = metric_names(&node["metricOrder"])?;
        for key in METRICS {
            if !order.contains(&key) {
                order.push(key);
            }
        }
        order
    };
    node["metrics"] = json!(
        order
            .iter()
            .filter(|k| enabled.contains(k))
            .collect::<Vec<_>>()
    );
    node["metricOrder"] = json!(order);
    metrics::fit(node);
    Some(count)
}

impl Board {
    pub(super) fn decode(raw: &str, scale: f32) -> Option<Self> {
        let mut data: Value = serde_json::from_str(raw).ok()?;
        let mut nodes = std::mem::take(data.get_mut("nodes")?.as_array_mut()?);
        let mut links = std::mem::take(data.get_mut("links")?.as_array_mut()?);
        let height = f64::from(Rect::new(&Value::Null, scale).h) + 4.;
        let mut ids = HashSet::new();
        let mut total = 0;
        for n in &mut nodes {
            total += normalize_node(n, height)?;
            if total > BOARD_LIMIT || !ids.insert(n["id"].as_str()?.to_owned()) {
                return None;
            }
        }
        let mut edges = HashSet::new();
        for link in &mut links {
            if let Some(tuple) = link.as_array() {
                // There is no defined representation for a fourth tuple field.
                if !(2..=3).contains(&tuple.len()) {
                    return None;
                }
                let mut mapped = json!({"from":tuple[0],"to":tuple[1]});
                if let Some(name) = tuple.get(2) {
                    mapped["name"] = name.clone();
                }
                *link = mapped;
            }
            let a = link["from"].as_str()?;
            let b = link["to"].as_str()?;
            if a == b
                || !ids.contains(a)
                || !ids.contains(b)
                || !edges.insert((a.min(b).to_owned(), a.max(b).to_owned()))
            {
                return None;
            }
            tag(link, "kind", &["relation", "dependency", "traffic"])?;
            tag(link, "direction", &["none", "forward", "reverse", "both"])?;
            if let Some(s) = link.get("name") {
                let text = s.as_str()?.trim();
                let mut units = 0;
                link["name"] = text
                    .chars()
                    .take_while(|c| {
                        units += c.len_utf16();
                        units <= 64
                    })
                    .collect::<String>()
                    .into();
            }
        }
        let mut extra = data.as_object()?.clone();
        extra.remove("nodes");
        extra.remove("links");
        Some(Self {
            nodes,
            links,
            extra,
        })
    }
    pub(super) fn encode(&self) -> String {
        let mut doc = Value::Object(self.extra.clone());
        doc["nodes"] = Value::Array(self.nodes.clone());
        doc["links"] = Value::Array(self.links.clone());
        doc.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_grid_tuple_metric_slots_and_extension_data_round_trip() {
        let raw=json!({"schema":{"future":17},"nodes":[
            {"id":"a","column":2,"row":2,"extra":{"color":"red"},"metrics":["disk","cpu","disk"],
             "services":[{"id":"web","host":"service.test","port":443,"name":"  web ","future":true}]},
            {"id":"b","x":22,"y":44,"metricOrder":["memory","memory","cpu"]}
        ],"links":[["a","b","  label  "]]}).to_string();
        let mut board = Board::decode(&raw, 1.5).unwrap();
        assert_eq!(board.nodes[0]["x"], 408.);
        assert_eq!(board.nodes[0]["y"], 304.);
        assert_eq!(
            board.nodes[0]["metricOrder"],
            json!(["ip", "disk", "memory", "cpu", "gpu", "network", "processes"])
        );
        assert_eq!(board.nodes[0]["metrics"], json!(["disk", "cpu"]));
        assert_eq!(board.nodes[0]["size"], "standard");
        assert_eq!(board.nodes[1]["metrics"], json!(["memory", "cpu"]));
        assert_eq!(
            board.links[0],
            json!({"from":"a","to":"b","name":"label","kind":"relation","direction":"none"})
        );
        board.nodes[1]["memo"] = "edited".into();
        let data: Value = serde_json::from_str(&board.encode()).unwrap();
        assert_eq!(data["schema"]["future"], 17);
        assert_eq!(data["nodes"][0]["extra"]["color"], "red");
        assert_eq!(data["nodes"][0]["services"][0]["future"], true);
        assert_eq!(data["nodes"][0]["services"][0]["name"], "web");
        assert_eq!(
            Board::decode(&data.to_string(), 1.).unwrap().encode(),
            board.encode()
        );
    }

    #[test]
    fn malformed_identity_coordinates_links_metrics_and_service_limits_are_rejected() {
        let base =
            json!({"nodes":[{"id":"a","column":0,"row":0},{"id":"b","x":0,"y":0}],"links":[]});
        for (key, value) in [
            ("row", json!(1.2)),
            ("x", json!(200001)),
            ("id", json!("b")),
            ("role", json!("future")),
            ("memo", json!("😀".repeat(1001))),
            ("label", json!("😀".repeat(41))),
            ("size", json!("other")),
            ("metrics", json!(["unknown"])),
            ("metricOrder", json!("cpu")),
            ("services", json!({})),
            (
                "services",
                json!([{"id":"a","host":"no spaces","name":"A","port":1}]),
            ),
        ] {
            let mut data = base.clone();
            data["nodes"][0][key] = value;
            assert!(Board::decode(&data.to_string(), 1.).is_none(), "{key}");
        }
        for links in [
            json!([["a", "a"]]),
            json!([["b", "missing"]]),
            json!([["a", "b"], ["b", "a"]]),
            json!([{"from":"a","to":"b","direction":"bad"}]),
            json!([["a", "b", "x", 42]]),
        ] {
            let mut data = base.clone();
            data["links"] = links;
            assert!(Board::decode(&data.to_string(), 1.).is_none());
        }
        let services = (0..16)
            .map(|i| json!({"id":i.to_string(),"host":"a.test","name":"web","port":80}))
            .collect::<Vec<_>>();
        let nodes = (0..4)
            .map(|i| json!({"id":i.to_string(),"x":i,"y":1,"services":services}))
            .collect::<Vec<_>>();
        let mut data = json!({"nodes":nodes,"links":[]});
        assert!(Board::decode(&data.to_string(), 1.).is_some());
        data["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"more","x":1,"y":1,"services":[services[0]]}));
        assert!(Board::decode(&data.to_string(), 1.).is_none());
        data["nodes"].as_array_mut().unwrap().pop();
        data["nodes"][0]["services"][1] = services[0].clone();
        assert!(Board::decode(&data.to_string(), 1.).is_none());
    }
}
