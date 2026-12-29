use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) const KEY: &str = "fileterm:server-topology:v2";
pub(super) const LEGACY: &str = "fileterm:server-topology:v1";
pub(super) const METRICS: [&str; 7] =
    ["ip", "cpu", "memory", "disk", "gpu", "network", "processes"];

#[derive(Clone, Default)]
pub(super) struct Board {
    pub nodes: Vec<Value>,
    pub links: Vec<Value>,
}

#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(node: &Value, scale: f32) -> Self {
        let (w, h) = match node["size"].as_str() {
            Some("standard") => (256., 184.),
            Some("expanded") => (344., 344.),
            _ => (184., 104.),
        };
        Self {
            x: node["x"].as_f64().unwrap_or_default() as f32,
            y: node["y"].as_f64().unwrap_or_default() as f32,
            w,
            h: (h * (1. + (scale.max(1.) - 1.) * 0.65)).ceil(),
        }
    }
    fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
    pub fn endpoints(self, other: Self, directed: bool) -> [(f32, f32); 2] {
        let (x, y) = (self.x + self.w * 0.5, self.y + self.h * 0.5);
        let (u, v) = (other.x + other.w * 0.5, other.y + other.h * 0.5);
        let (dx, dy) = (u - x, v - y);
        let edge = |w: f32, h: f32| {
            if directed {
                (w / dx.abs()).min(h / dy.abs()).min(1.) * 0.5
            } else {
                0.
            }
        };
        let a = edge(self.w, self.h);
        let b = edge(other.w + 8., other.h + 8.);
        [(x + dx * a, y + dy * a), (u - dx * b, v - dy * b)]
    }
}

impl Board {
    pub fn decode(raw: &str) -> Option<Self> {
        let mut data: Value = serde_json::from_str(raw).ok()?;
        let nodes = data["nodes"].as_array_mut()?;
        let mut ids = HashSet::new();
        for n in nodes.iter() {
            let id = n["id"].as_str()?;
            if id.is_empty()
                || !ids.insert(id)
                || ["x", "y"]
                    .iter()
                    .any(|k| !n[*k].as_f64().is_some_and(|v| (0.0..=200000.).contains(&v)))
            {
                return None;
            }
        }
        let nodes = std::mem::take(nodes);
        let links = std::mem::take(data["links"].as_array_mut()?);
        if links
            .iter()
            .any(|l| !l["from"].is_string() || !l["to"].is_string())
        {
            return None;
        }
        Some(Self { nodes, links })
    }
    pub fn encode(&self) -> String {
        json!({"nodes":self.nodes,"links":self.links}).to_string()
    }
    pub fn add(&mut self, id: &str, scale: f32) -> bool {
        if id.is_empty() || self.nodes.iter().any(|n| n["id"] == id) {
            return false;
        }
        let mut node = json!({"id":id,"role":"server","size":"compact","metrics":["cpu","memory"],"metricOrder":METRICS,"services":[]});
        let mut rect = Rect::new(&node, scale);
        let others = self
            .nodes
            .iter()
            .map(|n| Rect::new(n, scale))
            .collect::<Vec<_>>();
        for i in 0.. {
            rect.x = 20. + (i % 5) as f32 * (rect.w + 10.);
            rect.y = 20. + (i / 5) as f32 * (rect.h + 4.);
            if rect.y > 200000. {
                return false;
            }
            if !others.iter().any(|r| r.overlaps(rect)) {
                break;
            }
        }
        node["x"] = json!(rect.x);
        node["y"] = json!(rect.y);
        self.nodes.push(node);
        true
    }
    pub fn remove(&mut self, id: &str) {
        self.nodes.retain(|n| n["id"] != id);
        self.links.retain(|l| l["from"] != id && l["to"] != id);
    }
    pub fn link(&self, a: &str, b: &str) -> Option<usize> {
        self.links
            .iter()
            .position(|l| (l["from"] == a && l["to"] == b) || (l["from"] == b && l["to"] == a))
    }
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Value> {
        self.nodes.iter_mut().find(|n| n["id"] == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topology_preserves_extra_fields_and_avoids_overlap() {
        let mut b = Board::default();
        assert!(b.add("a", 1.));
        assert!(!b.add("a", 1.));
        b.nodes[0]["size"] = json!("expanded");
        b.nodes[0]["memo"] = json!("test");
        b.add("b", 1.);
        let a = Rect::new(&b.nodes[0], 1.);
        let c = Rect::new(&b.nodes[1], 1.);
        assert_eq!(c.x, 408.);
        // The renderer caps the inset at half the distance between centers.
        assert_eq!(a.endpoints(c, true)[0].0, 346.);
        b.links.push(json!({"from":"a","to":"b"}));
        let mut board = Board::decode(&b.encode()).unwrap();
        assert_eq!(board.nodes[0]["memo"], "test");
        assert_eq!(board.link("b", "a"), Some(0));
        board.remove("a");
        assert!(board.links.is_empty());
        assert!(Board::decode("{}").is_none());
    }
}
