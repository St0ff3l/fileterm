use super::*;

#[derive(Default)]
struct Tree<'a> {
    folders: Vec<(&'a str, Tree<'a>)>,
    files: Vec<&'a Value>,
}

impl<'a> Tree<'a> {
    fn insert(&mut self, item: &'a Value) {
        let mut current = self;
        let mut parts = string(&item["path"]).split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                break;
            }
            let index = match current.folders.iter().position(|(s, _)| *s == part) {
                Some(i) => i,
                None => {
                    current.folders.push((part, Tree::default()));
                    current.folders.len() - 1
                }
            };
            current = &mut current.folders[index].1;
        }
        current.files.push(item);
    }
}

fn status_code(s: &str) -> &str {
    match s {
        "modified" => "M",
        "added" => "A",
        "deleted" => "D",
        "unversioned" => "?",
        "conflicted" => "C",
        "replaced" => "R",
        "missing" => "!",
        _ => s.get(..1).unwrap_or("?"),
    }
}

// Keep controls mounted while focus moves between the checkbox, path and quick actions.
fn controls(id: String, w: &mut Window, cx: &mut App) -> (Stateful<Div>, bool) {
    let state = w.use_keyed_state(id.clone(), cx, |_, cx| (cx.focus_handle(), false));
    let (focus, hovered) = state.read(cx);
    let visible = *hovered || focus.contains_focused(w, cx);
    let row = row()
        .id(id)
        .track_focus(focus)
        .on_hover(move |inside, _, cx| {
            state.update(cx, |state, cx| {
                state.1 = *inside;
                cx.notify();
            });
        });
    (row, visible)
}

impl Panel<'_> {
    fn group_title(&self, staged: bool) -> &'static str {
        let git = self.b.kind == "git";
        if !git {
            tr(self.zh, "变更", "Changes")
        } else if staged {
            tr(self.zh, "已暂存", "Staged")
        } else {
            tr(self.zh, "未暂存", "Unstaged")
        }
    }

    pub(super) fn changes(
        &self,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let Self { b, p, zh, .. } = *self;
        let git = b.kind == "git";
        let filter = b.filter.read(cx).value().to_lowercase();
        let all = list(&b.status["changes"]);
        let mut list = column().flex_1().overflow_y_scrollbar().id("vc-files");
        let mut any = false;
        for staged in [true, false] {
            if !git && staged {
                continue;
            }
            let side = if staged { "staged" } else { "unstaged" };
            let items = all
                .iter()
                .filter(|r| {
                    (!git || r[side] == true) && string(&r["path"]).to_lowercase().contains(&filter)
                })
                .collect::<Vec<_>>();
            if items.is_empty() {
                continue;
            }
            any = true;
            let title = self.group_title(staged);
            let (group_row, visible) = controls(format!("vc-group-{staged}"), w, cx);
            let header = self.folder(staged, String::new(), title.to_owned(), cx);
            let closed = b.collapsed.contains(&(staged, String::new()));
            let paths = items
                .iter()
                .map(|r| string(&r["path"]).to_owned())
                .collect::<Vec<_>>();
            let targets = items
                .iter()
                .filter(|r| git || r["status"] == "unversioned")
                .map(|r| string(&r["path"]).to_owned())
                .collect::<Vec<_>>();
            let mut group = column()
                .flex_none()
                .pt(unit(2.))
                .px(unit(4.))
                .pb(unit(4.))
                .child(
                    group_row
                        .h(unit(22.))
                        .px(unit(4.))
                        .gap(unit(4.))
                        .text_size(text(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(header)
                        .when(visible && !targets.is_empty(), |d| {
                            d.child(self.quick(staged, targets, false, Some(title), cx))
                        })
                        .child(self.check(staged, paths, true, visible, cx))
                        .child(badge(p, items.len(), staged)),
                );
            if !closed {
                if b.tree {
                    let mut tree = Tree::default();
                    for item in items {
                        tree.insert(item)
                    }
                    group = self.tree(group, staged, &tree, ("", 0), w, cx);
                } else {
                    for item in items {
                        group = group.child(self.file(staged, item, 0, w, cx))
                    }
                }
            }
            list = list.child(group)
        }
        if !any && !b.status.is_null() {
            list = list.child(
                empty(p)
                    .child(icon(
                        if all.is_empty() {
                            "app-check"
                        } else {
                            "app-search"
                        },
                        24.,
                        p.faint,
                    ))
                    .child(if all.is_empty() {
                        tr(
                            zh,
                            "工作目录没有更改",
                            "No changes in the working directory",
                        )
                    } else {
                        tr(zh, "没有匹配的更改", "No matching changes")
                    }),
            );
        }
        list
    }

    fn tree(
        &self,
        mut group: Div,
        staged: bool,
        tree: &Tree,
        (prefix, level): (&str, usize),
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Div {
        for (name, start) in &tree.folders {
            let mut folder = start;
            let mut display = (*name).to_owned();
            while folder.files.is_empty() && folder.folders.len() == 1 {
                display.push('/');
                display.push_str(folder.folders[0].0);
                folder = &folder.folders[0].1;
            }
            let key = format!("{prefix}{display}/");
            let closed = self.b.collapsed.contains(&(staged, key.clone()));
            group = group.child(
                row()
                    .h(unit(22.))
                    .pl(unit(6. + 8. * level as f32))
                    .text_size(text(12.))
                    .child(self.folder(staged, key.clone(), display, cx)),
            );
            if !closed {
                group = self.tree(group, staged, folder, (&key, level + 1), w, cx)
            }
        }
        for item in &tree.files {
            group = group.child(self.file(staged, item, level, w, cx))
        }
        group
    }

    fn folder(
        &self,
        staged: bool,
        key: String,
        name: String,
        cx: &Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let p = self.p;
        let closed = self.b.collapsed.contains(&(staged, key.clone()));
        row()
            .id(format!("vc-folder-{staged}-{key}"))
            .test_support()
            .role(Role::Button)
            .aria_label(name.clone())
            .aria_expanded(!closed)
            .tab_index(0)
            .h_full()
            .flex_1()
            .cursor_pointer()
            .gap(unit(4.))
            .rounded(unit(4.))
            .child(icon(
                if closed {
                    "app-chevron-right"
                } else {
                    "app-chevron-down"
                },
                11.,
                p.muted,
            ))
            .when(!key.is_empty(), |d| {
                d.child(p.file_icon(&name, true, !closed, 14.))
                    .hover(move |s| s.bg(p.hover))
            })
            .child(ellipsis(name).line_height(text(if key.is_empty() { 15.4 } else { 16.8 })))
            .on_click(self.edit(cx, move |b, _| {
                let k = (staged, key.clone());
                if !b.collapsed.remove(&k) {
                    b.collapsed.insert(k);
                }
            }))
    }

    fn check(
        &self,
        staged: bool,
        paths: Vec<String>,
        all: bool,
        visible: bool,
        cx: &Context<Workspace>,
    ) -> Div {
        let b = self.b;
        let selected = if b.staged == staged {
            paths.iter().filter(|s| b.selected.contains(*s)).count()
        } else {
            0
        };
        let name = if all {
            tr(self.zh, "全选", "Select All")
        } else {
            &paths[0]
        };
        div()
            .flex_none()
            .w(unit(12.))
            .when(selected == 0 && !visible, |d| d.opacity(0.))
            .child(
                SelectionControl::new(format!("vc-check-{staged}-{all}-{name}"))
                    .small_square(if all || b.kind == "git" {
                        format!("{} · {name}", self.group_title(staged))
                    } else {
                        name.to_owned()
                    })
                    .disabled(self.editing || self.busy)
                    .checked(selected == paths.len())
                    .mixed(selected > 0 && selected < paths.len())
                    .on_change(self.edit(cx, move |b, on: &bool| {
                        if all || b.staged != staged {
                            b.selected.clear()
                        }
                        if *on {
                            b.selected.extend(paths.iter().cloned())
                        } else {
                            b.selected.retain(|s| !paths.contains(s))
                        }
                        b.staged = staged && !b.selected.is_empty();
                    })),
            )
    }

    fn quick(
        &self,
        staged: bool,
        paths: Vec<String>,
        revert: bool,
        group: Option<&str>,
        cx: &Context<Workspace>,
    ) -> Div {
        let Self { p, zh, b, .. } = *self;
        let key = self.key.to_owned();
        let (action, label, glyph_name) = if revert {
            ("revert", tr(zh, "还原", "Revert"), "app-rotate-ccw")
        } else if staged {
            ("unstage", tr(zh, "取消暂存", "Unstage"), "app-minus")
        } else {
            (
                "add",
                if b.kind == "git" {
                    tr(zh, "暂存", "Stage")
                } else {
                    tr(zh, "加入版本控制", "Add")
                },
                "app-plus",
            )
        };
        let (id, description) = match group {
            Some(title) => (format!("vc-all-{action}"), format!("{label} · {title}")),
            None => (
                format!("vc-quick-{action}-{}", paths[0]),
                format!("{label} {}", paths[0]),
            ),
        };
        div().flex_none().child(
            tool(p, id)
                .px_0()
                .tooltip(label)
                .accessibility_label(description)
                .child(inherited_icon(glyph_name, 11.))
                .w(unit(18.))
                .h(unit(18.))
                .disabled(self.busy || self.editing)
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if revert {
                        if let Some(b) = ws.sessions.versions.get_mut(&key) {
                            let saved = std::mem::replace(&mut b.selected, paths.clone());
                            ws.version_action(&key, action, label, w, cx);
                            if let Some(b) = ws.sessions.versions.get_mut(&key) {
                                b.selected = saved
                            }
                        }
                    } else {
                        ws.run_version(&key, json!({"action":action,"paths":paths}), false, w, cx);
                    }
                })),
        )
    }

    fn file(
        &self,
        staged: bool,
        r: &Value,
        level: usize,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let Self { p, b, .. } = *self;
        let path = string(&r["path"]);
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        let reviewing = b.preview["path"] == path && (b.preview["staged"] == true) == staged;
        let git = b.kind == "git";
        let status = if r["conflicted"] == true {
            "conflicted"
        } else if staged && r["stagedStatus"].is_string() {
            string(&r["stagedStatus"])
        } else {
            string(&r["status"])
        };
        let color = match status {
            "modified" => p.warning_text,
            "unversioned" | "added" => p.success,
            "deleted" | "missing" | "conflicted" => p.danger,
            _ => p.faint,
        };
        let mut req = json!({"action":"compare","path":path});
        if !matches!(b.source, Source::Repository(_)) {
            req["staged"] = staged.into()
        }
        let id = self.key.to_owned();
        let (file_row, visible) = controls(format!("vc-row-{staged}-{path}"), w, cx);
        file_row
            .h(unit(22.))
            .gap(unit(4.))
            .pl(unit(if b.tree { 6. + 8. * level as f32 } else { 4. }))
            .pr(unit(6.))
            .rounded(unit(4.))
            .when_else(
                reviewing,
                |d| d.bg(p.accent_muted),
                |d| d.hover(move |s| s.bg(p.hover)),
            )
            .child(self.check(staged, vec![path.to_owned()], false, visible, cx))
            .child(
                row()
                    .id(format!("vc-file-{staged}-{path}"))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(path.to_owned())
                    .aria_selected(reviewing)
                    .h_full()
                    .flex_1()
                    .text_size(text(12.))
                    .gap(unit(5.))
                    .overflow_hidden()
                    .child(p.file_icon(path, false, false, 14.))
                    .child(ellipsis(name.to_owned()).line_height(text(16.8)))
                    .when(!b.tree && !dir.is_empty(), |d| {
                        d.child(
                            ellipsis(dir.to_owned())
                                .line_height(text(15.4))
                                .flex_1()
                                .text_size(text(11.))
                                .text_color(p.faint),
                        )
                    })
                    .when(!self.editing && !self.busy, |d| {
                        d.cursor_pointer().tab_index(0).on_click(cx.listener(
                            move |ws, _, w, cx| ws.run_version(&id, req.clone(), false, w, cx),
                        ))
                    }),
            )
            .when(visible, |d| {
                d.child(
                    row()
                        .flex_none()
                        .gap(unit(1.))
                        .when(
                            !staged
                                && !matches!(status, "unversioned" | "ignored")
                                && !(git && r["conflicted"] == true),
                            |d| d.child(self.quick(staged, vec![path.into()], true, None, cx)),
                        )
                        .when(git || status == "unversioned", |d| {
                            d.child(self.quick(staged, vec![path.into()], false, None, cx))
                        }),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(unit(14.))
                    .font(mono(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(text(11.))
                    .line_height(text(11.))
                    .text_center()
                    .text_color(color)
                    .child(status_code(status).to_owned()),
            )
    }
}
