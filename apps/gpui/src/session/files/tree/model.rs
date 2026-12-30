//! Expanded folders and keyboard focus are independent of the open directory.
//! Directory snapshots own the current row. Sibling reads cannot replace it.
use super::super::{Entry, Side::Remote, classification::compare_text};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(in crate::session::files) struct Tree {
    folders: HashMap<String, Vec<String>>,
    pub(super) expanded: HashSet<String>,
    pub(super) errors: HashMap<String, String>,
    pub(super) pending: Option<Read>,
    sequence: u64,
    pub(super) current: String,
    pub(super) focused: String,
    pub(super) reveal: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Read {
    pub(super) path: String,
    sequence: u64,
}

pub(super) struct Row {
    pub(super) path: String,
    pub(super) depth: usize,
}

pub(super) fn name(path: &str) -> &str {
    path.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("/")
}

fn normalized(path: &str) -> String {
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        "/".into()
    } else {
        path.into()
    }
}

fn ancestors(path: &str) -> Vec<String> {
    if !path.starts_with('/') {
        return vec![normalized(path)];
    }
    let mut chain = vec!["/".to_string()];
    let mut dir = String::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        dir.push('/');
        dir.push_str(part);
        chain.push(dir.clone());
    }
    chain
}

fn folders<'a>(rows: impl Iterator<Item = &'a Entry>) -> Vec<String> {
    let mut dirs = rows
        .filter(|e| e.folder && e.regular())
        .map(|e| normalized(&e.path))
        .collect::<Vec<_>>();
    dirs.sort_by(|a, b| order(a, b));
    dirs.dedup();
    dirs
}

fn order(a: &str, b: &str) -> std::cmp::Ordering {
    compare_text(name(a), name(b)).then_with(|| a.cmp(b))
}

impl Tree {
    pub(in crate::session::files) fn update(&mut self, path: &str, rows: &[Entry]) {
        let path = ancestors(path).pop().unwrap();
        if self.current != path {
            self.current = path.clone();
            self.locate();
        }
        if self.pending.as_ref().is_some_and(|r| r.path == path) {
            self.pending = None;
        }
        self.errors.remove(&path);
        self.folders.insert(path, folders(rows.iter()));
        self.repair_focus();
    }

    pub(super) fn locate(&mut self) {
        self.expanded.extend(ancestors(&self.current));
        self.focused = self.current.clone();
        self.reveal = true;
    }

    pub(in crate::session::files) fn refresh(&mut self) {
        self.pending = None;
        self.errors.clear();
        self.folders.retain(|path, _| path == &self.current);
        self.repair_focus();
    }

    pub(in crate::session::files) fn reset(&mut self) {
        *self = Self {
            sequence: self.sequence,
            ..Default::default()
        };
    }

    pub(super) fn visible(&self) -> Vec<Row> {
        if self.current.is_empty() {
            return Vec::new();
        }
        let chain = ancestors(&self.current);
        let mut stack = vec![(chain[0].clone(), 0)];
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        while let Some((path, depth)) = stack.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            if self.expanded.contains(&path) {
                let mut children = self.folders.get(&path).cloned().unwrap_or_default();
                // The open path remains reachable even when listing a parent is denied.
                if let Some(next) = chain.windows(2).find(|pair| pair[0] == path)
                    && let Err(index) = children.binary_search_by(|p| order(p, &next[1]))
                {
                    children.insert(index, next[1].clone());
                }
                stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
            }
            rows.push(Row { path, depth });
        }
        rows
    }

    fn repair_focus(&mut self) {
        let rows = self.visible();
        if !rows.iter().any(|r| r.path == self.focused)
            && let Some(row) = rows
                .iter()
                .find(|r| r.path == self.current)
                .or_else(|| rows.first())
        {
            self.focused = row.path.clone();
            self.reveal = true;
        }
    }

    pub(super) fn next(&mut self) -> Option<Read> {
        if self.pending.is_some()
            || self
                .expanded
                .iter()
                .all(|p| self.folders.contains_key(p) || self.errors.contains_key(p))
        {
            return None;
        }
        let row = self.visible().into_iter().find(|r| {
            self.expanded.contains(&r.path)
                && !self.folders.contains_key(&r.path)
                && !self.errors.contains_key(&r.path)
        })?;
        self.sequence += 1;
        let read = Read {
            path: row.path,
            sequence: self.sequence,
        };
        self.pending = Some(read.clone());
        Some(read)
    }

    pub(super) fn finish(&mut self, read: Read, result: Result<Vec<Value>, String>) -> bool {
        if self.pending.as_ref() != Some(&read) {
            return false;
        }
        self.pending = None;
        if read.path == self.current {
            return false;
        }
        match result {
            Ok(data) => {
                let entries: Vec<_> = data
                    .iter()
                    .filter_map(|file| Entry::parse(Remote, &read.path, file))
                    .collect();
                self.folders.insert(read.path, folders(entries.iter()));
                self.repair_focus();
            }
            Err(error) => {
                self.errors.insert(read.path, error);
            }
        }
        true
    }

    pub(super) fn toggle(&mut self, path: &str) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.into());
            self.errors.remove(path);
        }
        self.focused = path.into();
        self.reveal = true;
    }

    pub(super) fn key(&mut self, key: &str) -> Option<String> {
        let rows = self.visible();
        let index = rows.iter().position(|r| r.path == self.focused)?;
        let row = &rows[index];
        let target = match key {
            "up" => rows.get(index.saturating_sub(1)),
            "down" => rows.get(index + 1),
            "home" => rows.first(),
            "end" => rows.last(),
            "right" if self.expanded.contains(&row.path) => rows
                .get(index + 1)
                .filter(|child| child.depth == row.depth + 1),
            "left" if !self.expanded.contains(&row.path) => rows[..index]
                .iter()
                .rev()
                .find(|parent| parent.depth < row.depth),
            "right" | "left" => {
                self.toggle(&row.path);
                None
            }
            "enter" | "return" | "space" | " " => return Some(row.path.clone()),
            _ => return None,
        };
        if let Some(target) = target {
            self.focused = target.path.clone();
            self.reveal = true;
        }
        None
    }
}
