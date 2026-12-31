use super::{Value, list, string, unit};
use crate::Palette;
use gpui_kit::{prelude::*, *};
use std::collections::{HashMap, HashSet};

pub(super) fn branch_names(logs: &[Value]) -> Vec<&str> {
    let mut branches = std::collections::BTreeSet::new();
    let mut head = None;
    for r in logs.iter().flat_map(|r| list(&r["refs"])) {
        let name = string(&r["name"]);
        match string(&r["kind"]) {
            "head" if name != "HEAD" => head = Some(name),
            "branch" => {
                branches.insert(name);
            }
            _ => {}
        }
    }
    head.into_iter()
        .chain(branches.into_iter().filter(|s| Some(*s) != head))
        .collect()
}

pub(super) fn reference(r: &Value) -> String {
    let name = string(&r["name"]);
    if let Some(remote) = r["remote"].as_str().filter(|s| !s.is_empty()) {
        format!("{remote}/{name}")
    } else {
        name.to_owned()
    }
}

pub(super) fn key(log: &Value) -> &str {
    log["hash"]
        .as_str()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| string(&log["revision"]))
}

pub(super) fn filter<'a>(
    logs: &'a [Value],
    scope: &str,
    remotes: bool,
    query: &str,
) -> Vec<&'a Value> {
    let branch = scope.strip_prefix("branch:");
    let mut keep = HashSet::new();
    if scope != "all" || !remotes {
        let mut stack: Vec<_> = logs
            .iter()
            .filter(|log| {
                list(&log["refs"]).iter().any(|r| {
                    let kind = string(&r["kind"]);
                    if let Some(name) = branch {
                        matches!(kind, "head" | "branch") && r["name"] == name
                    } else if scope == "current" {
                        kind == "head"
                    } else {
                        matches!(kind, "head" | "branch" | "tag")
                    }
                })
            })
            .collect();
        if stack.is_empty() && branch.is_some() {
            return vec![];
        }
        let by_hash: HashMap<_, _> = logs.iter().map(|log| (key(log), log)).collect();
        while let Some(log) = stack.pop() {
            if keep.insert(key(log)) {
                stack.extend(
                    list(&log["parents"])
                        .iter()
                        .filter_map(|hash| by_hash.get(string(hash)).copied()),
                );
            }
        }
    }
    let query = query.trim().to_lowercase();
    logs.iter()
        .filter(|log| keep.is_empty() || keep.contains(key(log)))
        .filter(|log| {
            query.is_empty()
                || ["message", "author", "revision", "hash"]
                    .iter()
                    .any(|field| string(&log[*field]).to_lowercase().contains(&query))
                || list(&log["refs"])
                    .iter()
                    .any(|r| reference(r).to_lowercase().contains(&query))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Node {
    lane: usize,
    color: usize,
    head: bool,
    merge: bool,
    incoming: bool,
    passing: Vec<(usize, usize)>,
    outgoing: Vec<(usize, usize)>,
    dashed: Option<usize>,
}
impl Node {
    pub(super) fn color(&self, p: Palette) -> Hsla {
        colors(p)[self.color]
    }
    pub(super) fn rails(&self, p: Palette) -> Div {
        let colors = colors(p);
        div()
            .relative()
            .h_full()
            .children(
                self.passing
                    .iter()
                    .chain(
                        self.outgoing
                            .iter()
                            .filter(|(lane, _)| !self.passing.iter().any(|(pass, _)| pass == lane)),
                    )
                    .map(|(lane, c)| {
                        div()
                            .absolute()
                            .left(unit(16. + *lane as f32 * 14.))
                            .w(unit(1.75))
                            .h_full()
                            .bg(colors[*c])
                    }),
            )
            .when_some(self.dashed.filter(|_| !self.head), |d, col| {
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, w, _| {
                            let mut y = px(0.);
                            while y < bounds.size.height {
                                w.paint_quad(fill(
                                    Bounds::new(
                                        bounds.origin + point(unit(16.25 + col as f32 * 14.), y),
                                        size(unit(1.5), (bounds.size.height - y).min(unit(3.))),
                                    ),
                                    p.faint,
                                ));
                                y += unit(5.);
                            }
                        },
                    )
                    .size_full(),
                )
            })
    }
    pub(super) fn paint(self, p: Palette) -> Div {
        let colors = colors(p);
        let tint = colors[self.color];
        let lane = self.lane;
        let size = if self.head {
            11.
        } else if self.merge {
            9.
        } else {
            7.
        };
        let circle = div()
            .absolute()
            .rounded_full()
            .size(unit(size))
            .left(unit(17. + 14. * lane as f32 - size / 2.))
            .top(unit(13. - size / 2.))
            .bg(p.panel)
            .flex()
            .items_center()
            .justify_center()
            .when_else(
                self.head || self.merge,
                |d| d.border_2().border_color(tint),
                |d| d.bg(tint).border_1().border_color(p.panel),
            )
            .when(self.head, |d| {
                d.child(div().size(unit(3.)).rounded_full().bg(tint))
            });
        let lines = canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let at = |col: usize, y: f32| {
                    bounds.origin + point(unit(17. + 14. * col as f32), unit(y))
                };
                let mut stroke = |from: usize, to: usize, y1: f32, y2: f32, color: Hsla| {
                    let mut path =
                        PathBuilder::stroke(unit(if color == p.faint { 1.5 } else { 1.75 }));
                    path.move_to(at(from, y1));
                    if from == to {
                        path.line_to(at(to, y2));
                    } else {
                        path.cubic_bezier_to(at(to, y2), at(from, y2), at(to, y1));
                    }
                    if let Ok(line) = path.build() {
                        w.paint_path(line, color);
                    }
                };
                if self.incoming {
                    stroke(lane, lane, 0., 13., tint);
                }
                for &(col, id) in &self.passing {
                    stroke(col, col, 0., 26., colors[id])
                }
                for &(col, id) in &self.outgoing {
                    stroke(lane, col, 13., 26., colors[id])
                }
                if let Some(col) = self.dashed {
                    let end = if self.head { 13 } else { 26 };
                    for y in (0..end).step_by(5) {
                        stroke(
                            col,
                            if self.head && y + 5 >= end { lane } else { col },
                            y as f32,
                            (y + 3).min(end) as f32,
                            p.faint,
                        );
                    }
                }
            },
        )
        .size_full();
        div().h_full().relative().child(lines).child(circle)
    }
}
fn colors(p: Palette) -> [Hsla; 6] {
    [p.outline, p.success, p.purple, p.warning, p.info, p.danger]
}

// Each active lane awaits a parent. Merge lanes end when their parent is already pending.
#[derive(Default)]
struct Graph<'a> {
    lanes: Vec<Option<(&'a str, usize)>>,
    next: usize,
}
impl<'a> Graph<'a> {
    fn allocate(&mut self, hash: &'a str) -> usize {
        if let Some(i) = self
            .lanes
            .iter()
            .position(|v| v.is_some_and(|v| v.0 == hash))
        {
            return i;
        }
        let i = self
            .lanes
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.lanes.len());
        if i == self.lanes.len() {
            self.lanes.push(None)
        }
        self.lanes[i] = Some((hash, self.next % 6));
        self.next += 1;
        i
    }
    fn row(&mut self, log: &'a Value) -> Node {
        let hash = key(log);
        let incoming = self.lanes.iter().flatten().any(|(h, _)| *h == hash);
        let lane = self.allocate(hash);
        let color = self.lanes[lane].take().unwrap().1;
        let passing = self
            .lanes
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.map(|(_, id)| (i, id)))
            .collect();
        let mut outgoing = vec![];
        let parents = list(&log["parents"]);
        for (n, parent) in parents.iter().filter_map(Value::as_str).enumerate() {
            if n == 0 && !self.lanes.iter().any(|v| v.is_some_and(|v| v.0 == parent)) {
                self.lanes[lane] = Some((parent, color));
                outgoing.push((lane, color));
            } else {
                let target = self.allocate(parent);
                outgoing.push((
                    target,
                    if n == 0 {
                        color
                    } else {
                        self.lanes[target].unwrap().1
                    },
                ));
            }
        }
        while self.lanes.last() == Some(&None) {
            self.lanes.pop();
        }
        Node {
            lane,
            color,
            incoming,
            passing,
            outgoing,
            head: list(&log["refs"]).iter().any(|r| r["kind"] == "head"),
            merge: parents.len() > 1,
            dashed: None,
        }
    }
}

pub(super) fn layout(logs: &[&Value], dirty: bool) -> (Vec<Node>, f32, Option<usize>) {
    let mut graph = Graph::default();
    let mut lanes = 1;
    let mut nodes = Vec::with_capacity(logs.len());
    let topology = logs
        .iter()
        .any(|log| log["hash"].is_string() && log["parents"].is_array());
    for (i, log) in logs.iter().enumerate() {
        let node = if topology {
            graph.row(log)
        } else {
            Node {
                incoming: i > 0,
                outgoing: if i + 1 < logs.len() {
                    vec![(0, 0)]
                } else {
                    vec![]
                },
                ..Default::default()
            }
        };
        lanes = lanes.max(graph.lanes.len()).max(node.lane + 1);
        nodes.push(node);
    }
    let mut changes = None;
    if dirty && let Some(head) = nodes.iter().position(|node| node.head) {
        let mut lane = nodes[head].lane;
        if nodes[..head]
            .iter()
            .any(|n| n.lane == lane || n.passing.iter().chain(&n.outgoing).any(|&(i, _)| i == lane))
        {
            lane = nodes[..head]
                .iter()
                .flat_map(|n| {
                    std::iter::once(n.lane)
                        .chain(n.passing.iter().chain(&n.outgoing).map(|(i, _)| *i))
                })
                .max()
                .unwrap_or_default()
                + 1;
            lanes = lanes.max(lane + 1);
        }
        changes = Some(lane);
        for node in &mut nodes[..=head] {
            node.dashed = Some(lane)
        }
    }
    (nodes, (lanes as f32 * 14. + 20.).max(44.), changes)
}

#[cfg(test)]
mod tests {
    use super::{Graph, branch_names, filter, layout, list};
    use serde_json::json;
    #[test]
    fn merge_joins_pending_parent_before_reusing_lane() {
        let logs = json!([{"hash":"m","parents":["a","b"]},{"hash":"a","parents":["b"]},{"hash":"b","parents":[]}]);
        let mut g = Graph::default();
        for (log, expected) in list(&logs).iter().zip([2, 1, 0]) {
            g.row(log);
            assert_eq!(g.lanes.iter().flatten().count(), expected);
        }
    }
    #[test]
    fn uncommitted_lane_avoids_commits_above_head_only() {
        let logs = json!([
            {"hash":"other","parents":["head"]},
            {"hash":"head","parents":["left","middle","right"],"refs":[{"kind":"head","name":"main"}]},
            {"hash":"left","parents":[]}
        ]);
        let shown = filter(list(&logs), "all", true, "");
        let (nodes, width, lane) = layout(&shown, true);
        assert_eq!(lane, Some(1));
        assert_eq!(width, 62.);
        assert_eq!(nodes[0].dashed, lane);
        assert_eq!(nodes[1].dashed, lane);
        assert!(nodes[2].dashed.is_none());
        assert!(layout(&shown, false).2.is_none());
    }

    #[test]
    fn branch_scope_keeps_ancestors_and_hides_remote_only_commits() {
        let logs = json!([
            {"hash":"a","parents":["base"],"refs":[{"kind":"head","name":"main"}]},
            {"hash":"b","parents":["base"],"refs":[{"kind":"branch","name":"dev"}]},
            {"hash":"c","parents":[],"refs":[{"kind":"remote","name":"other","remote":"upstream"}]},
            {"hash":"base","parents":[],"author":"Lin"}]);
        let logs = list(&logs);
        assert_eq!(branch_names(logs), ["main", "dev"]);
        assert_eq!(filter(logs, "current", true, ""), [&logs[0], &logs[3]]);
        assert_eq!(filter(logs, "branch:dev", true, "lin"), [&logs[3]]);
        assert!(filter(logs, "branch:none", true, "").is_empty());
        assert_eq!(filter(logs, "all", true, "UPSTREAM/other"), [&logs[2]]);
        let shown = filter(logs, "all", false, "");
        assert_eq!(shown.len(), 3);
        assert_eq!(layout(&shown, true).2, Some(0));
    }
}
