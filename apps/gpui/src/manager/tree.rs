use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use serde_json::Value;

use crate::summary;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Sort {
    pub column: &'static str,
    pub descending: bool,
}

impl Sort {
    pub fn parse(value: &str, commands: bool) -> Self {
        let Some((key, direction @ ("asc" | "desc"))) = value.split_once('-') else {
            return Self::default();
        };
        let column = match key {
            "name" => "name",
            "type" => "type",
            "host" if !commands => "host",
            "command" if commands => "command",
            _ => return Self::default(),
        };
        Self {
            column,
            descending: direction == "desc",
        }
    }

    pub(crate) fn heading(self, (key, label): (&str, &str)) -> String {
        if self.column == key {
            format!("{label} {}", if self.descending { "↓" } else { "↑" })
        } else {
            label.to_owned()
        }
    }
    pub(crate) fn library(value: &str, page: crate::Page) -> Self {
        use crate::Page;
        if value == "custom" && page == Page::Proxies {
            return Self {
                column: "custom",
                descending: false,
            };
        }
        let Some((key, direction @ ("asc" | "desc"))) = value.split_once('-') else {
            return Self::default();
        };
        let column = match key {
            "name" => "name",
            "references" if matches!(page, Page::Keys | Page::Proxies) => "references",
            "updated" if page == Page::Proxies => "updated",
            "host" if page == Page::Background => "host",
            "status" if page == Page::Background => "status",
            "source" if page == Page::Background => "source",
            "type" => "type",
            "imported" if page == Page::Keys => "imported",
            _ => return Self::default(),
        };
        Self {
            column,
            descending: direction == "desc",
        }
    }

    pub fn preference(self) -> String {
        if self.column == "custom" {
            "custom".into()
        } else if self.manual() {
            "manual".into()
        } else {
            format!(
                "{}-{}",
                self.column,
                if self.descending { "desc" } else { "asc" }
            )
        }
    }

    pub fn manual(self) -> bool {
        self.column.is_empty()
    }

    fn compare(self, a: &Node, b: &Node) -> Ordering {
        if self.manual() {
            return a.order.total_cmp(&b.order);
        }
        if self.column != "type" && (a.folder() || b.folder()) {
            return b.folder().cmp(&a.folder());
        }
        let (a, b) = (a.text(self.column), b.text(self.column));
        if a.is_empty() || b.is_empty() {
            return a.is_empty().cmp(&b.is_empty());
        }
        let order = natural_order(&a.to_lowercase(), &b.to_lowercase());
        if self.descending {
            order.reverse()
        } else {
            order
        }
    }
}

// Compare digit runs as integers, including the components of an IP address.
pub(crate) fn natural_order(mut a: &str, mut b: &str) -> Ordering {
    while let (Some(l), Some(r)) = (a.chars().next(), b.chars().next()) {
        if l.is_ascii_digit() && r.is_ascii_digit() {
            let tail = |c: char| c.is_ascii_digit();
            let (x, y) = (a.trim_start_matches(tail), b.trim_start_matches(tail));
            let left = a[..a.len() - x.len()].trim_start_matches('0');
            let right = b[..b.len() - y.len()].trim_start_matches('0');
            let cmp = left.len().cmp(&right.len()).then_with(|| left.cmp(right));
            if !cmp.is_eq() {
                return cmp;
            }
            (a, b) = (x, y);
        } else if l == r {
            a = &a[l.len_utf8()..];
            b = &b[r.len_utf8()..];
        } else {
            return l.cmp(&r);
        }
    }
    a.len().cmp(&b.len())
}

#[derive(Clone, Copy)]
pub(super) struct Node<'a> {
    pub data: &'a Value,
    pub id: &'a str,
    pub parent: &'a str,
    order: f64,
}

impl<'a> Node<'a> {
    pub fn text(self, key: &str) -> &'a str {
        self.data[key].as_str().unwrap_or_default()
    }

    pub fn folder(self) -> bool {
        matches!(self.text("type"), "folder" | "command-folder")
    }

    fn matches(self, query: &str, masked: bool) -> bool {
        if self.folder() {
            return self.text("name").to_lowercase().contains(query);
        }
        if self.text("type") == "command-template" {
            return [
                self.text("name"),
                self.text("command"),
                self.text("description"),
            ]
            .join(" ")
            .to_lowercase()
            .contains(query);
        }
        let port = self.data["port"]
            .as_u64()
            .map(|p| p.to_string())
            .unwrap_or_default();
        // A single phrase can span the host, port and login, in renderer order.
        let mut fields = vec![self.text("name")];
        if masked {
            fields.push(port.as_str());
        } else {
            fields.extend([self.text("host"), port.as_str(), self.text("username")]);
        }
        fields.extend([self.text("type"), self.text("note")]);
        if let Some(tags) = self.data["tags"].as_array() {
            fields.extend(tags.iter().filter_map(Value::as_str));
        }
        let address = summary(self.data, masked);
        fields.push(&address);
        fields.join(" ").to_lowercase().contains(query)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Before,
    Inside,
    After,
}

pub(super) struct Tree<'a> {
    children: HashMap<&'a str, Vec<Node<'a>>>,
}

impl<'a> Tree<'a> {
    pub fn new(profiles: &'a [Value], folders: &'a [Value]) -> Self {
        Self::from_profiles(profiles.iter(), folders)
    }
    pub(super) fn from_profiles(
        profiles: impl Iterator<Item = &'a Value>,
        folders: &'a [Value],
    ) -> Self {
        let folder_ids: HashSet<_> = folders.iter().filter_map(|f| f["id"].as_str()).collect();
        let mut children: HashMap<_, Vec<_>> = HashMap::new();
        for (index, data) in profiles.chain(folders).enumerate() {
            let Some(id) = data["id"].as_str().filter(|id| !id.is_empty()) else {
                continue;
            };
            let parent = data["parentId"]
                .as_str()
                .filter(|p| folder_ids.contains(p))
                .unwrap_or_default();
            let order = data["order"].as_f64().unwrap_or(index as f64 * 1000.);
            children.entry(parent).or_default().push(Node {
                id,
                parent,
                order,
                data,
            });
        }
        for group in children.values_mut() {
            group.sort_by(|a, b| a.order.total_cmp(&b.order));
        }
        Self { children }
    }

    pub fn children(&self, parent: &str) -> &[Node<'a>] {
        self.children
            .get(parent)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(super) fn walk(
        &self,
        root: &str,
        expanded: Option<&HashSet<String>>,
        sort: Sort,
    ) -> Vec<(Node<'a>, usize)> {
        let mut result = Vec::new();
        let mut visited = HashSet::from([root]);
        let siblings = |parent: &str, depth: usize| {
            let mut nodes = self.children(parent).to_vec();
            if !sort.manual() {
                nodes.sort_by(|a, b| sort.compare(a, b));
            }
            nodes.into_iter().rev().map(move |n| (n, depth))
        };
        let mut todo: Vec<_> = siblings(root, 0).collect();
        while let Some((node, depth)) = todo.pop() {
            if !visited.insert(node.id) {
                continue;
            }
            result.push((node, depth));
            if node.folder() && expanded.is_none_or(|ids| ids.contains(node.id)) {
                todo.extend(siblings(node.id, depth + 1));
            }
        }
        result
    }

    pub fn folders(&self) -> Vec<(Node<'a>, usize, usize)> {
        let rows = self.walk("", None, Sort::default());
        let mut counts = HashMap::<&str, usize>::new();
        for (node, _) in rows.iter().rev() {
            let count = if node.folder() {
                counts.get(node.id).copied().unwrap_or_default()
            } else {
                1
            };
            *counts.entry(node.parent).or_default() += count;
        }
        rows.into_iter()
            .filter(|(node, _)| node.folder())
            .map(|(node, depth)| {
                (
                    node,
                    depth,
                    counts.get(node.id).copied().unwrap_or_default(),
                )
            })
            .collect()
    }

    pub fn visible(
        &self,
        root: &str,
        expanded: &HashSet<String>,
        query: &str,
        sort: Sort,
        masked: bool,
    ) -> Vec<(Node<'a>, usize)> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return self.walk(root, Some(expanded), sort);
        }
        let mut matches: Vec<_> = self
            .walk(root, None, Sort::default())
            .into_iter()
            .filter(|(node, _)| node.matches(&query, masked))
            .map(|(node, _)| (node, 0))
            .collect();
        if !sort.manual() {
            matches.sort_by(|(a, _), (b, _)| sort.compare(a, b));
        }
        matches
    }

    pub fn target(
        &self,
        dragged: &str,
        target: &str,
        placement: Placement,
    ) -> Option<(&'a str, f64)> {
        self.drop_target(dragged, target, placement, false)
    }

    pub(super) fn manager_target(
        &self,
        dragged: &str,
        target: &str,
        placement: Placement,
    ) -> Option<(&'a str, f64)> {
        // Both managers use the original siblings. Only "All" and the server
        // dashboard remove the source before calculating the insertion order.
        self.drop_target(dragged, target, placement, !target.is_empty())
    }

    fn drop_target(
        &self,
        dragged: &str,
        target: &str,
        placement: Placement,
        keep_source: bool,
    ) -> Option<(&'a str, f64)> {
        let lookup = |id: &str| {
            self.children
                .values()
                .flatten()
                .find(|n| n.id == id)
                .copied()
        };
        if dragged == target || lookup(dragged).is_none() {
            return None;
        }
        let node = lookup(target);
        if placement == Placement::Inside && node.is_some_and(|n| !n.folder()) {
            return None;
        }
        let mut ancestor = node;
        let mut visited = HashSet::new();
        while let Some(current) = ancestor {
            if current.id == dragged || !visited.insert(current.id) {
                return None;
            }
            ancestor = lookup(current.parent);
        }
        let parent = if target.is_empty() {
            ""
        } else if placement == Placement::Inside && node?.folder() {
            node?.id
        } else {
            node?.parent
        };
        let siblings: Vec<_> = self
            .children(parent)
            .iter()
            .filter(|n| keep_source || n.id != dragged)
            .collect();
        let index = match placement {
            Placement::Inside => siblings.len(),
            Placement::Before | Placement::After => {
                siblings.iter().position(|n| n.id == target)?
                    + usize::from(placement == Placement::After)
            }
        };
        let order = match (siblings[..index].last(), siblings.get(index)) {
            (Some(a), Some(b)) => a.order.midpoint(b.order),
            (Some(a), None) => a.order + 1000.,
            (None, Some(b)) => b.order - 1000.,
            (None, None) => 1000.,
        };
        if !order.is_finite() {
            return None;
        }
        // The manager permits equal orders and uses stable insertion order for ties.
        if !keep_source
            && (siblings[..index].last().is_some_and(|n| order <= n.order)
                || siblings.get(index).is_some_and(|n| order >= n.order))
        {
            return None;
        }
        Some((parent, order))
    }
}

pub(crate) fn ordered_profiles<'a>(profiles: &'a [Value], folders: &'a [Value]) -> Vec<&'a Value> {
    Tree::new(profiles, folders)
        .walk("", None, Sort::default())
        .into_iter()
        .filter(|(node, _)| !node.folder())
        .map(|(node, _)| node.data)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sort_preference_matches_the_renderer_and_stays_in_its_library() {
        assert_eq!(Sort::parse("host-asc", false).preference(), "host-asc");
        assert_eq!(
            Sort::parse("command-desc", true).preference(),
            "command-desc"
        );
        assert!(Sort::parse("host-asc", true).manual());
        assert!(Sort::parse("name-invalid", false).manual());
        assert!(Sort::parse("manual", false).manual());
    }

    #[test]
    fn command_search_includes_notes_and_contents_inside_collapsed_folders() {
        let folders = [json!({"id":"ops", "name":"Ops", "type":"command-folder"})];
        let templates = [
            json!({"id":"a", "name":"First", "type":"command-template", "parentId":"ops", "command":"echo 10"}),
            json!({"id":"b", "name":"Second", "type":"command-template", "command":"echo 2", "description":"测试"}),
        ];
        let tree = Tree::new(&templates, &folders);
        let matches = |root: &str, query: &str| {
            tree.visible(
                root,
                &HashSet::new(),
                query,
                Sort::parse("command-asc", true),
                true,
            )
            .into_iter()
            .map(|(node, _)| node.id)
            .collect::<Vec<_>>()
        };
        assert_eq!(matches("", "ECHO"), ["b", "a"]);
        assert_eq!(matches("ops", "echo"), ["a"]);
        assert_eq!(matches("", "测试"), ["b"]);
        let roots = |sort| {
            tree.visible("", &HashSet::new(), "", Sort::parse(sort, true), true)
                .into_iter()
                .map(|(node, _)| node.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(roots("type-asc"), ["ops", "b"]);
        assert_eq!(roots("type-desc"), ["b", "ops"]);
        assert_eq!(roots("command-desc"), ["ops", "b"]);
        assert_eq!(roots("manual"), ["b", "ops"]);
    }

    #[test]
    fn connection_search_follows_field_order_without_revealing_masked_addresses() {
        let folders = [json!({"id":"ops","name":"Operations","type":"folder"})];
        let profiles = [
            json!({
                "id":"prod","parentId":"ops","type":"ssh","name":"Production",
                "host":"server.example","port":22,"username":"deploy","note":"Primary",
                "tags":["alpha","linux"]
            }),
            json!({"id":"serial","type":"serial","devicePath":"tty01","parity":"even"}),
            json!({"id":"repo","type":"svn","remotePath":"https://svn.example/tools%20team"}),
        ];
        let tree = Tree::new(&profiles, &folders);
        let hits = |query: &str, masked| {
            tree.visible("", &HashSet::new(), query, Sort::default(), masked)
                .into_iter()
                .map(|(node, depth)| (node.id, depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            hits(
                "  PRODUCTION server.example 22 deploy ssh Primary alpha linux deploy@server.example ",
                false
            ),
            [("prod", 0)]
        );
        assert_eq!(hits("primary alpha linux", true), [("prod", 0)]);
        assert_eq!(hits("tty01 · 115200 baud · 8e1", false), [("serial", 0)]);
        assert_eq!(hits("tools team", false), [("repo", 0)]);
        for query in ["server.example", "deploy", "tools team"] {
            assert!(hits(query, true).is_empty());
        }
        assert!(hits("Production ssh", false).is_empty());
    }

    #[test]
    fn sorting_keeps_manual_folder_order_and_sorts_search_results_across_groups() {
        let folders = [
            json!({"id":"z","name":"Z","type":"folder","order":1}),
            json!({"id":"a","name":"A","type":"folder","order":2}),
        ];
        let profiles = [
            json!({"id":"ten","type":"ssh","name":"Host 10","host":"192.168.1.10","parentId":"z"}),
            json!({"id":"one","type":"ssh","name":"host 1","host":"192.168.1.1","parentId":"a"}),
            json!({"id":"serial","type":"serial","name":"host","host":"","parentId":"z"}),
            json!({"id":"two","type":"ftp","name":"host 2","host":"192.168.1.2","parentId":"z"}),
        ];
        let tree = Tree::new(&profiles, &folders);
        let expanded = HashSet::from(["z".into(), "a".into()]);
        let ids = |query, sort| {
            tree.visible("", &expanded, query, Sort::parse(sort, false), false)
                .into_iter()
                .map(|(node, _)| node.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids("", "host-asc"),
            ["z", "two", "ten", "serial", "a", "one"]
        );
        assert_eq!(ids("host", "host-desc"), ["ten", "two", "one", "serial"]);
        assert_eq!(ids("host", "name-asc"), ["serial", "one", "two", "ten"]);
        assert_eq!(ids("host", "manual"), ["ten", "serial", "two", "one"]);
    }

    #[test]
    fn manager_drag_uses_the_original_neighbors_except_when_moving_to_all() {
        let groups = [json!({"id":"g","type":"folder","order":1000})];
        let profiles = [
            json!({"id":"a","order":1000,"parentId":"g"}),
            json!({"id":"b","order":2000,"parentId":"g"}),
            json!({"id":"c","order":3000}),
        ];
        let tree = Tree::new(&profiles, &groups);
        assert_eq!(
            tree.manager_target("a", "b", Placement::Before),
            Some(("g", 1500.))
        );
        assert_eq!(
            tree.manager_target("b", "a", Placement::After),
            Some(("g", 1500.))
        );
        assert_eq!(
            tree.manager_target("b", "g", Placement::Inside),
            Some(("g", 3000.))
        );
        assert_eq!(
            tree.manager_target("c", "", Placement::Inside),
            Some(("", 2000.))
        );
        assert_eq!(tree.manager_target("g", "a", Placement::Before), None);
        assert_eq!(tree.target("a", "b", Placement::Before), Some(("g", 1000.)));
        assert_eq!(tree.target("b", "a", Placement::After), Some(("g", 2000.)));
        let folders = [json!({"id":"g","type":"command-folder","order":0})];
        let commands = [
            json!({"id":"first","type":"command-template","order":0}),
            json!({"id":"from-group","type":"command-template","parentId":"g"}),
        ];
        let commands = Tree::new(&commands, &folders);
        assert_eq!(
            commands.manager_target("from-group", "g", Placement::Before),
            Some(("", 0.))
        );
        assert_eq!(commands.target("from-group", "g", Placement::Before), None);
    }

    #[test]
    fn navigation_matches_cards_and_filters_collapsed_subtrees() {
        let folders = [
            json!({"id":"a","name":"A","type":"folder","order":-1}),
            json!({"id":"b","name":"B","type":"folder","parentId":"a"}),
        ];
        let profiles = [
            json!({"id":"x","name":"host10","parentId":"b","tags":["生产"]}),
            json!({"id":"y","name":"host2","parentId":"b","host":"private.test"}),
            json!({"id":"z","name":"host3","parentId":"missing"}),
        ];
        let tree = Tree::new(&profiles, &folders);
        let collapsed = HashSet::new();
        let by_name = Sort {
            column: "name",
            descending: false,
        };
        assert_eq!(
            ordered_profiles(&profiles, &folders),
            profiles.iter().collect::<Vec<_>>()
        );
        assert_eq!(
            tree.folders()
                .iter()
                .map(|(_, d, n)| (*d, *n))
                .collect::<Vec<_>>(),
            [(0, 2), (1, 2)]
        );
        let ids = |root: &str, query: &str, masked| {
            tree.visible(root, &collapsed, query, by_name, masked)
                .into_iter()
                .map(|(n, _)| n.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("", "", false), ["a", "z"]);
        assert_eq!(ids("a", "host", false), ["y", "x"]);
        assert_eq!(ids("", "生产", false), ["x"]);
        assert!(ids("a", "private", true).is_empty());
        assert_eq!(tree.target("z", "x", Placement::After), Some(("b", 500.)));
        assert_eq!(tree.target("z", "b", Placement::Inside), Some(("b", 2000.)));
        assert_eq!(tree.target("x", "", Placement::Inside), Some(("", 3000.)));
        for (from, to, place) in [
            ("a", "b", Placement::Inside),
            ("a", "x", Placement::Before),
            ("x", "z", Placement::Inside),
            ("missing", "z", Placement::After),
            ("x", "gone", Placement::Before),
        ] {
            assert_eq!(tree.target(from, to, place), None);
        }
        assert_eq!(
            tree.target("z", "x", Placement::Before),
            Some(("b", -1000.))
        );
    }
}
