use super::classification::{compare_text, modified};
use super::{
    Context, Entity, InputEvent, InputState, Panel, UniformListScrollHandle, Value, Window,
    is_folder, item_path, parent_path, tr,
};
use fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH;
use gpui_kit::{Modifiers, prelude::*};
use regex::{Regex, RegexBuilder};
use std::{cmp::Ordering, collections::HashSet, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Local,
    Remote,
}
use Side::*;

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Local => "local",
            Remote => "remote",
        }
    }
    pub fn join(self, dir: &str, name: &str) -> String {
        match self {
            Local => Path::new(dir).join(name).to_string_lossy().into_owned(),
            Remote => format!("{}/{name}", dir.trim_end_matches('/')),
        }
    }
    pub fn parent(self, path: &str) -> String {
        match self {
            Remote => parent_path(path),
            Local if path.is_empty() || path == WINDOWS_DRIVES_PATH => path.into(),
            Local => Path::new(path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| {
                    if cfg!(windows) {
                        WINDOWS_DRIVES_PATH.into()
                    } else {
                        path.into()
                    }
                }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub path: String,
    pub name: String,
    pub folder: bool,
    pub symlink: bool,
    pub size: String,
    pub modified: String,
    timestamp: i64,
    pub permission: String,
    pub owner: String,
}

impl Entry {
    pub(super) fn parse(side: Side, path: &str, file: &Value) -> Option<Self> {
        let name = file["name"].as_str()?;
        let path = match side {
            Remote => item_path(file, path)?,
            Local => file["path"].as_str()?.to_string(),
        };
        if path.is_empty() || name.is_empty() || name == "." {
            return None;
        }
        let text = |key: &str| file[key].as_str().unwrap_or_default().to_string();
        let (modified, timestamp) = modified(&text("modified"));
        Some(Self {
            path,
            name: name.into(),
            folder: is_folder(file),
            symlink: file["isSymlink"] == true || file["symlink"] == true,
            size: file["size"]
                .as_u64()
                .map_or_else(|| text("size"), |s| s.to_string()),
            modified,
            timestamp,
            permission: text("permission"),
            owner: text("ownerGroup"),
        })
    }
    pub fn target_type(&self) -> String {
        if self.folder { "folder" } else { "file" }.into()
    }
    pub fn regular(&self) -> bool {
        self.name != ".." && self.name != "."
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Filter {
    Text,
    Glob,
    Regex,
}
impl Filter {
    pub fn placeholder(self, zh: bool) -> &'static str {
        match self {
            Self::Text => tr(zh, "筛选文件 (如: nginx)", "Filter files (e.g. nginx)"),
            Self::Glob => tr(
                zh,
                "通配符筛选 (如: *.log, test_*.py)",
                "Glob filter (e.g. *.log, test_*.py)",
            ),
            Self::Regex => tr(
                zh,
                r"正则筛选 (如: ^lib.*\.so)",
                r"Regex filter (e.g. ^lib.*\.so)",
            ),
        }
    }
    pub fn matcher(self, query: &str) -> Option<Regex> {
        let query = query.trim();
        if query.is_empty() {
            return None;
        }
        let pattern = match self {
            Self::Text => regex::escape(query),
            Self::Glob => format!(
                "^{}$",
                regex::escape(query)
                    .replace(r"\*", ".*")
                    .replace(r"\?", ".")
            ),
            Self::Regex => query.to_owned(),
        };
        let compile = |s: &str| {
            RegexBuilder::new(s)
                .case_insensitive(true)
                .size_limit(2 << 20)
                .build()
                .ok()
        };
        compile(&pattern).or_else(|| compile(&regex::escape(query)))
    }
}

pub(super) fn bytes(s: &str) -> u64 {
    let s = s.trim();
    let pos = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let unit = match s[pos..].trim().to_ascii_uppercase().as_str() {
        "K" | "KB" | "KIB" => 1,
        "M" | "MB" | "MIB" => 2,
        "G" | "GB" | "GIB" => 3,
        "T" | "TB" | "TIB" => 4,
        _ => 0,
    };
    (s[..pos].parse::<f64>().unwrap_or(0.) * 1024_f64.powi(unit)).round() as u64
}

pub(super) struct Pane {
    pub side: Side,
    pub path: String,
    pub path_input: Entity<InputState>,
    pub filter_input: Entity<InputState>,
    pub filter: Filter,
    pub query: String,
    pub sort: Option<(usize, bool)>,
    pub items: Vec<Entry>,
    pub visible: Vec<usize>,
    pub selected: HashSet<String>,
    pub anchor: Option<String>,
    pub cursor: Option<String>,
    pub scroll: UniformListScrollHandle,
    pub loading: bool,
    pub listing: u64,
    pub bookmarks: Vec<Value>,
}

impl Pane {
    pub fn new(
        side: Side,
        path: String,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Panel>,
    ) -> Self {
        let path_input =
            cx.new(|cx| InputState::new(w, cx).default_value(Self::display(&path, zh)));
        let filter_input =
            cx.new(|cx| InputState::new(w, cx).placeholder(Filter::Text.placeholder(zh)));
        cx.subscribe_in(
            &path_input,
            w,
            move |panel, field, event: &InputEvent, w, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let target = field.read(cx).value().to_string();
                    if target.trim().is_empty()
                        || (side == Local && target == tr(panel.zh, "本地", "Local"))
                    {
                        panel.reset_input(side, w, cx);
                    } else {
                        panel.open_path(side, target, w, cx)
                    }
                }
                InputEvent::Blur | InputEvent::Focus => cx.notify(),
                _ => {}
            },
        )
        .detach();
        cx.subscribe(
            &filter_input,
            move |panel, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let pane = &mut panel[side];
                    pane.query = field.read(cx).value().to_string();
                    pane.rebuild();
                    pane.scroll
                        .0
                        .borrow()
                        .base_handle
                        .set_offset(Default::default());
                }
                cx.notify();
            },
        )
        .detach();
        Self::from_inputs(side, path, path_input, filter_input)
    }
    pub(super) fn from_inputs(
        side: Side,
        path: String,
        path_input: Entity<InputState>,
        filter_input: Entity<InputState>,
    ) -> Self {
        Self {
            side,
            path,
            path_input,
            filter_input,
            filter: Filter::Text,
            query: String::new(),
            sort: (side == Remote).then_some((0, false)),
            items: vec![],
            visible: vec![],
            selected: Default::default(),
            anchor: None,
            cursor: None,
            scroll: UniformListScrollHandle::default(),
            loading: false,
            listing: 0,
            bookmarks: vec![],
        }
    }
    pub fn display(path: &str, zh: bool) -> String {
        if path == WINDOWS_DRIVES_PATH {
            tr(zh, "本地", "Local").to_owned()
        } else {
            path.into()
        }
    }
    pub fn replace(
        &mut self,
        path: String,
        rows: &[Value],
        zh: bool,
        w: &mut Window,
        cx: &mut gpui_kit::App,
    ) {
        if self.path != path {
            self.listing += 1;
            self.query.clear();
            self.clear();
            self.scroll = UniformListScrollHandle::default();
            self.filter_input.update(cx, |s, cx| s.set_value("", w, cx));
            self.path = path;
            self.path_input.update(cx, |s, cx| {
                s.set_value(Self::display(&self.path, zh), w, cx)
            });
        }
        self.update_rows(rows);
    }
    pub(super) fn update_rows(&mut self, rows: &[Value]) {
        let old = std::mem::take(&mut self.items);
        self.items = rows
            .iter()
            .filter_map(|file| Entry::parse(self.side, &self.path, file))
            .collect();
        if self.side == Local && !self.items.iter().any(|e| e.name == "..") {
            let parent = self.side.parent(&self.path);
            if parent != self.path {
                self.items.insert(
                    0,
                    Entry {
                        path: parent,
                        name: "..".into(),
                        folder: true,
                        symlink: false,
                        size: String::new(),
                        modified: String::new(),
                        timestamp: 0,
                        permission: String::new(),
                        owner: String::new(),
                    },
                );
            }
        }
        if old != self.items {
            self.listing += 1;
        }
        self.rebuild();
    }
    pub fn rebuild(&mut self) {
        let matcher = self.filter.matcher(&self.query);
        let items = &self.items;
        self.visible = (0..items.len())
            .filter(|&i| {
                !items[i].regular() || matcher.as_ref().is_none_or(|m| m.is_match(&items[i].name))
            })
            .collect();
        if let Some((col, desc)) = self.sort {
            self.visible.sort_by(|&i, &j| {
                let a = &items[i];
                let b = &items[j];
                let parent = a.regular().cmp(&b.regular());
                if parent != Ordering::Equal {
                    return parent;
                }
                let folders = b.folder.cmp(&a.folder);
                if col != 2 && folders != Ordering::Equal {
                    return folders;
                }
                let cmp = match col {
                    1 => bytes(&a.size).cmp(&bytes(&b.size)),
                    2 => a.kind_key().cmp(&b.kind_key()),
                    3 => a.timestamp.cmp(&b.timestamp),
                    4 => compare_text(&a.permission, &b.permission),
                    5 => compare_text(&a.owner, &b.owner),
                    _ => compare_text(&a.name, &b.name),
                };
                (if desc { cmp.reverse() } else { cmp })
                    .then(folders)
                    .then_with(|| compare_text(&a.name, &b.name))
            });
        }
        if !self.selected.is_empty() || self.cursor.is_some() || self.anchor.is_some() {
            let available: HashSet<_> = self
                .visible
                .iter()
                .map(|i| items[*i].path.as_str())
                .collect();
            self.selected
                .retain(|path| available.contains(path.as_str()));
            for target in [&mut self.cursor, &mut self.anchor] {
                if target
                    .as_ref()
                    .is_some_and(|path| !available.contains(path.as_str()))
                {
                    *target = None;
                }
            }
        }
    }
    pub fn visible_entries(&self) -> impl Iterator<Item = &Entry> {
        self.visible.iter().map(|i| &self.items[*i])
    }
    pub fn picked(&self) -> Vec<Entry> {
        self.visible_entries()
            .filter(|row| row.regular() && self.selected.contains(&row.path))
            .cloned()
            .collect()
    }
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.cursor = None;
    }
    pub fn select(&mut self, at: usize, mods: Modifiers) {
        let Some(&index) = self.visible.get(at) else {
            return;
        };
        let path = &self.items[index].path;
        let many = mods.control || mods.platform;
        if !many {
            self.selected.clear();
        }
        if mods.shift
            && let Some(first) = self
                .anchor
                .as_ref()
                .and_then(|a| self.visible.iter().position(|&i| &self.items[i].path == a))
        {
            for &i in &self.visible[first.min(at)..=first.max(at)] {
                let e = &self.items[i];
                if e.regular() {
                    self.selected.insert(e.path.clone());
                }
            }
        } else {
            if !many || !self.selected.remove(path) {
                self.selected.insert(path.clone());
            }
            self.anchor = Some(path.clone());
        }
        self.cursor = Some(path.clone());
    }
}
