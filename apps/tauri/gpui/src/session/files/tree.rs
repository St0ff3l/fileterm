use super::{Entry, Panel, Side::Remote, icon, tr};
use crate::ui::unit;
use fileterm_lib::commands;
use gpui_kit::{
    Context, Div, Role, TestSupportExt, component::scroll::ScrollableElement, div, prelude::*,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Tree {
    folders: HashMap<String, Vec<String>>,
    expanded: HashSet<String>,
    loading: HashSet<String>,
    path: String,
}

impl Tree {
    pub(super) fn update(&mut self, path: &str, items: &[Entry]) {
        if path != self.path {
            self.path = path.into();
            self.locate();
        }
        self.folders.insert(
            path.into(),
            items
                .iter()
                .filter(|e| e.folder && e.regular())
                .map(|e| e.path.clone())
                .collect(),
        );
    }
    fn locate(&mut self) {
        let mut current = self.path.clone();
        self.expanded.insert(current.clone());
        while let Some((parent, _)) = current.rsplit_once('/') {
            let parent = if parent.is_empty() { "/" } else { parent };
            if current == parent {
                break;
            }
            let siblings = self.folders.entry(parent.into()).or_default();
            if !siblings.contains(&current) {
                siblings.push(current.clone());
            }
            self.expanded.insert(parent.into());
            current = parent.into();
        }
    }
    fn visible(&self) -> Vec<(String, usize)> {
        let start = if self.path.starts_with('/') {
            "/"
        } else {
            self.path.split('/').next().unwrap_or(".")
        };
        let mut stack = vec![(start.to_owned(), 0)];
        let mut seen = HashSet::new();
        let mut result = vec![];
        while let Some((path, level)) = stack.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            if self.expanded.contains(&path)
                && let Some(entries) = self.folders.get(&path)
            {
                stack.extend(entries.iter().rev().map(|p| (p.clone(), level + 1)));
            }
            result.push((path, level));
        }
        result
    }
}
impl Panel {
    fn expand_directory(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.tree.expanded.remove(path) {
            cx.notify();
            return;
        }
        self.tree.expanded.insert(path.into());
        cx.notify();
        if cfg!(test) || self.remote_state.is_some() || self.tree.loading.contains(path) {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) {
            return;
        }
        self.tree.loading.insert(path.into());
        let path = path.to_string();
        let connection = self.connection;
        let job = ws.store.runtime.spawn(commands::app_list_remote_directory(
            ws.store.app.clone(),
            self.id.clone(),
            path.clone(),
        ));
        cx.spawn(async move |panel, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = panel.update(cx, |panel, cx| {
                if connection != panel.connection
                    || panel
                        .owner
                        .upgrade()
                        .is_none_or(|ws| !panel.current(ws.read(cx)))
                {
                    return;
                }
                panel.tree.loading.remove(&path);
                match result {
                    Ok(rows) => {
                        let items = rows
                            .iter()
                            .filter_map(|e| Entry::parse(Remote, &path, e))
                            .filter(|e| e.folder && e.regular())
                            .map(|e| e.path)
                            .collect();
                        panel.tree.folders.insert(path, items);
                    }
                    Err(err) => {
                        panel.tree.expanded.remove(&path);
                        panel.feedback = Some(Err(err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn directory_tree(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let list = div()
            .flex_1()
            .min_h_0()
            .children(
                self.tree
                    .visible()
                    .into_iter()
                    .enumerate()
                    .map(|(i, (path, depth))| {
                        let selected = path == self.remote.path;
                        let expanded = self.tree.expanded.contains(&path);
                        let label = path
                            .rsplit('/')
                            .next()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("/")
                            .to_string();
                        let toggle = path.clone();
                        div()
                            .id(("tree-item", i))
                            .role(Role::TreeItem)
                            .aria_label(label.clone())
                            .aria_expanded(expanded)
                            .aria_selected(selected)
                            .tab_index(0)
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(unit(5.))
                            .h(unit(24.))
                            .pl(unit(6. + 14. * depth as f32))
                            .when(selected, |d| d.bg(p.active))
                            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
                            .child(
                                div()
                                    .id(("tree-toggle", i))
                                    .size(unit(16.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(p.hover))
                                    .on_click(cx.listener(move |panel, _, _, cx| {
                                        cx.stop_propagation();
                                        panel.expand_directory(&toggle, cx);
                                    }))
                                    .child(icon(
                                        if expanded {
                                            "app-chevron-down"
                                        } else {
                                            "app-chevron-right"
                                        },
                                        12.,
                                        p.faint,
                                    ))
                                    .test_support(),
                            )
                            .child(icon("app-folder", 14., p.folder).flex_shrink_0())
                            .child(div().min_w_0().truncate().child(label))
                            .when(self.tree.loading.contains(&path), |d| d.child("…"))
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                panel.open_path(Remote, path.clone(), w, cx)
                            }))
                            .test_support()
                    }),
            )
            .overflow_y_scrollbar();
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .h_full()
            .text_size(crate::ui::text(11.))
            .child(
                div()
                    .h(unit(24.))
                    .flex_shrink_0()
                    .px(unit(10.))
                    .bg(p.bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(tr(zh, "远程目录树", "Remote directory tree"))
                    .child(
                        div()
                            .id("locate-current-directory")
                            .cursor_pointer()
                            .text_color(p.muted)
                            .child(tr(zh, "定位", "Locate"))
                            .on_click(cx.listener(|panel, _, _, cx| {
                                panel.tree.locate();
                                cx.notify()
                            })),
                    ),
            )
            .child(list)
    }
}
