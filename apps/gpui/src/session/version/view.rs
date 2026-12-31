use super::*;
use crate::ui::{PanelButton as _, compact_input};
use gpui_kit::component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};

fn row() -> Div {
    div().flex().items_center().gap(unit(6.)).min_w_0()
}
fn column() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
fn field(input: &Entity<InputState>, p: crate::Palette, w: &Window, cx: &App) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(compact_input(input, p, w, cx, 28.))
}
fn button(p: crate::Palette, id: &str, label: &'static str) -> Button {
    p.action_button(format!("vc-{id}"))
        .ghost()
        .small()
        .compact_label(label)
}
fn detail(r: &Value) -> String {
    format!(
        "{}  {}   {}",
        r["revision"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| r["revision"].to_string()),
        string(&r["author"]),
        string(&r["date"])
    )
}
impl Workspace {
    pub(super) fn render_version(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let mut p = self.palette;
        p.jetbrains_icons = self.store.preferences["versionControlFileIconTheme"] != "fileterm";
        let Some(b) = self.sessions.versions.get(key) else {
            return div();
        };
        if !b.source.available(self) {
            return div().p(unit(18.)).child(tr(
                zh,
                "会话已断开或更改，请重新打开版本控制。",
                "Session ended or changed. Reopen version control.",
            ));
        }
        let b = self.sessions.versions.get_mut(key).unwrap();
        let busy = b.busy || b.confirming;
        let editing = b.editing(cx);
        let git = b.kind == "git";
        let remote = matches!(b.source, Source::Remote(..));
        let svn = matches!(b.source, Source::Repository(_));
        if !busy && !editing && !b.repo && !b.root.is_empty() && !b.timer {
            b.timer = true;
            let id = key.to_owned();
            let wait = b
                .next
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(250));
            cx.spawn_in(w, async move |ws, cx| {
                cx.background_executor().timer(wait).await;
                let _ = ws.update_in(cx, |ws, w, cx| {
                    let Some(b) = ws.sessions.versions.get_mut(&id) else {
                        return;
                    };
                    b.timer = false;
                    if !b.busy
                        && !b.confirming
                        && !b.repo
                        && !b.root.is_empty()
                        && Instant::now() >= b.next
                        && w.is_window_active()
                        && !w.has_active_dialog(cx)
                        && ws.vc_visible(&id)
                    {
                        ws.run_version(&id, json!({"action":"status"}), true, w, cx);
                    } else if ws.vc_visible(&id) {
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        let cmd = |action: &'static str, label: &'static str, disabled: bool| {
            let key = key.to_owned();
            button(p, action, label)
                .disabled(busy || disabled || (editing && !matches!(action, "locate" | "repo")))
                .on_click(
                    cx.listener(move |ws, _, w, cx| ws.version_action(&key, action, label, w, cx)),
                )
        };
        let mut header = row()
            .px(unit(12.))
            .py(unit(8.))
            .border_b_1()
            .border_color(p.border)
            .bg(p.panel)
            .child(crate::icon("app-svn", 16., p.text))
            .child(if git {
                "Git"
            } else if b.kind == "svn" {
                "SVN"
            } else {
                "Git / SVN"
            });
        if svn {
            header = header
                .child(
                    cmd("repo", tr(zh, "仓库", "Repository"), false)
                        .when(b.repo, |s| s.bg(p.active)),
                )
                .child(
                    cmd("copy", tr(zh, "工作副本", "Working copy"), false)
                        .when(!b.repo, |s| s.bg(p.active)),
                );
        } else {
            header = header.child(if remote {
                "SSH"
            } else {
                tr(zh, "本机", "Local")
            });
        }
        if b.repo {
            header = header
                .child(div().flex_1().truncate().child(format!("/{}", b.directory)))
                .child(cmd("up", tr(zh, "上级", "Up"), b.directory.is_empty()))
                .child(tr(zh, "版本", "Revision"))
                .child(
                    div()
                        .w(unit(86.))
                        .child(compact_input(&b.revision, p, w, cx, 28.)),
                )
                .child(cmd("list", tr(zh, "刷新", "Refresh"), false));
        } else {
            header = header.child(field(&b.path, p, w, cx)).child(cmd(
                "locate",
                tr(zh, "打开", "Open"),
                false,
            ));
            if !remote {
                let key = key.to_string();
                header = header.child(
                    button(p, "browse", tr(zh, "选择目录", "Browse"))
                        .disabled(busy)
                        .on_click(
                            cx.listener(move |ws, _, w, cx| ws.pick_copy(key.clone(), w, cx)),
                        ),
                );
            }
        }
        let mut page = column()
            .flex_1()
            .h_full()
            .bg(p.panel)
            .text_color(p.text)
            .text_size(text(13.))
            .child(header);
        if !remote && !svn {
            let mut recent = row()
                .id("vc-recent")
                .overflow_x_scroll()
                .px(unit(10.))
                .py(unit(4.));
            for (i, r) in b.recent.iter().enumerate() {
                let path = string(&r["path"]).to_string();
                let name = path
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let pin = r["pinned"] == true;
                recent = recent
                    .child(
                        button(p, &format!("pin-{i}"), if pin { "★" } else { "☆" })
                            .disabled(busy)
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if let Some(b) = ws.sessions.versions.get_mut("vc:0")
                                    && let Some(r) = b.recent.get_mut(i)
                                {
                                    r["pinned"] = (!pin).into();
                                    b.save_recent(&ws.store.app);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        p.action_button(("vc-repo", i))
                            .ghost()
                            .small()
                            .label(name)
                            .disabled(busy)
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                ws.open_version(None, path.clone(), w, cx)
                            })),
                    )
                    .child(
                        button(p, &format!("remove-{i}"), "×")
                            .disabled(busy)
                            .tooltip(tr(zh, "从最近仓库移除", "Remove from recent repositories"))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if let Some(b) = ws.sessions.versions.get_mut("vc:0")
                                    && i < b.recent.len()
                                {
                                    b.recent.remove(i);
                                    b.save_recent(&ws.store.app);
                                    cx.notify();
                                }
                            })),
                    );
            }
            for (i, r) in self
                .store
                .profiles
                .iter()
                .filter(|t| t["type"] == "svn")
                .enumerate()
            {
                let id = string(&r["id"]).to_string();
                recent = recent.child(
                    p.action_button(("vc-svn", i))
                        .ghost()
                        .small()
                        .label(format!("SVN · {}", string(&r["name"])))
                        .on_click(
                            cx.listener(move |ws, _, w, cx| ws.open_profile(id.clone(), w, cx)),
                        ),
                );
            }
            recent = recent.child(
                button(p, "create", tr(zh, "新建 SVN 连接", "New SVN connection"))
                    .on_click(cx.listener(|ws, _, w, cx| ws.create_svn(w, cx))),
            );
            page = page.child(recent);
        }
        let mut left = column()
            .w(relative(0.36))
            .min_w(unit(255.))
            .max_w(unit(540.))
            .h_full()
            .border_r_1()
            .border_color(p.border);
        let mut items = column().flex_1().overflow_y_scrollbar().id("vc-files");
        if b.repo {
            for (i, r) in b.entries.iter().enumerate() {
                let folder = r["kind"] == "dir";
                let name = string(&r["name"]);
                let path = if b.directory.is_empty() {
                    name.to_owned()
                } else {
                    format!("{}/{name}", b.directory)
                };
                let key = key.to_string();
                let action = if folder { "list" } else { "cat" };
                items = items.child(
                    row()
                        .id(("vc-entry", i))
                        .px(unit(10.))
                        .h(unit(27.))
                        .flex_none()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover))
                        .child(p.file_icon(name, folder, false, 15.))
                        .child(div().flex_1().truncate().child(name.to_owned()))
                        .child(format!("r{}", r["revision"]))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            let Some(b) = ws
                                .sessions
                                .versions
                                .get_mut(&key)
                                .filter(|b| !b.busy && !b.confirming)
                            else {
                                return;
                            };
                            let Ok(rev) = b.revision_number(ws.zh, cx) else {
                                return;
                            };
                            let request = json!({"action":action,"path":path,"revision":rev});
                            ws.run_version(&key, request, false, w, cx)
                        })),
                );
            }
            left = left.child(items).child(
                column()
                    .p(unit(10.))
                    .gap(unit(6.))
                    .child(tr(zh, "目标路径", "Destination"))
                    .child(compact_input(&b.destination, p, w, cx, 28.))
                    .child(
                        row()
                            .child(cmd("checkout", tr(zh, "检出", "Checkout"), false))
                            .child(cmd("export", tr(zh, "导出", "Export"), false)),
                    ),
            );
        } else {
            let empty = b.root.is_empty();
            let none = b.selected.is_empty();
            let changes = list(&b.status["changes"]);
            let selected = || {
                changes
                    .iter()
                    .filter(|r| b.selected.iter().any(|path| r["path"] == *path))
            };
            let can_add = !none
                && if git {
                    !b.staged
                } else {
                    selected().all(|r| r["status"] == "unversioned")
                };
            let can_delete = !none
                && selected().all(|r| {
                    r["conflicted"] != true
                        && matches!(string(&r["status"]), "modified" | "missing")
                        && r["path"] != "."
                });
            let can_revert = !none
                && !b.staged
                && selected().all(|r| {
                    !matches!(string(&r["status"]), "unversioned" | "ignored")
                        && !(git && r["conflicted"] == true)
                });
            let can_commit = !editing
                && !busy
                && !b.message.read(cx).value().trim().is_empty()
                && if git {
                    !b.staged_paths().is_empty() && !changes.iter().any(|r| r["conflicted"] == true)
                } else {
                    !none
                        && selected().all(|r| {
                            r["conflicted"] != true
                                && matches!(
                                    string(&r["status"]),
                                    "modified" | "added" | "deleted" | "replaced"
                                )
                        })
                };
            let tree_id = key.to_owned();
            let mut actions = row()
                .child(
                    button(
                        p,
                        "tree",
                        if b.tree {
                            tr(zh, "列表", "List")
                        } else {
                            tr(zh, "目录树", "Tree")
                        },
                    )
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if let Some(b) = ws.sessions.versions.get_mut(&tree_id) {
                            b.tree = !b.tree;
                            cx.notify()
                        }
                    })),
                )
                .flex_wrap()
                .p(unit(8.))
                .child(cmd("status", tr(zh, "更改", "Changes"), empty))
                .child(cmd("history", tr(zh, "历史", "History"), empty || svn))
                .child(cmd("select", tr(zh, "全选", "Select all"), empty));
            if git {
                actions = actions
                    .child(cmd(
                        "update",
                        tr(zh, "拉取", "Pull"),
                        b.status["upstream"].is_null(),
                    ))
                    .child(cmd(
                        "push",
                        tr(zh, "推送", "Push"),
                        b.status["upstream"].is_null(),
                    ));
            } else {
                actions = actions.child(cmd("update", tr(zh, "更新", "Update"), empty));
            }
            let filter = b.filter.read(cx).value().to_lowercase();
            left = left.child(actions).child(
                div()
                    .px(unit(8.))
                    .pb(unit(6.))
                    .child(compact_input(&b.filter, p, w, cx, 28.)),
            );
            for staged in [true, false] {
                let mut changes = list(&b.status["changes"])
                    .iter()
                    .filter(|r| string(&r["path"]).to_lowercase().contains(&filter))
                    .filter(|r| {
                        if git {
                            r[if staged { "staged" } else { "unstaged" }] == true
                        } else {
                            !staged
                        }
                    })
                    .collect::<Vec<_>>();
                if !git && staged {
                    continue;
                }
                let title = if staged {
                    tr(zh, "已暂存", "Staged")
                } else {
                    tr(zh, "更改", "Changes")
                };
                items = items.child(
                    div()
                        .bg(p.sidebar)
                        .px(unit(10.))
                        .py(unit(5.))
                        .child(format!("{title}  {}", changes.len())),
                );
                let mut seen = std::collections::HashSet::new();
                if b.tree {
                    changes.sort_by_key(|r| string(&r["path"]));
                }
                for (i, r) in changes.into_iter().enumerate() {
                    let path = string(&r["path"]).to_string();
                    let mut indent = 0;
                    let mut hidden = false;
                    if b.tree {
                        for (end, _) in path.match_indices('/') {
                            let folder = path[..end].to_string();
                            let closed = b.collapsed.contains(&(staged, folder.clone()));
                            if seen.insert(folder.clone()) {
                                let id = key.to_owned();
                                items = items.child(
                                    row()
                                        .id(format!("vc-folder-{staged}-{folder}"))
                                        .h(unit(26.))
                                        .flex_none()
                                        .pl(unit(10. + 14. * indent as f32))
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(p.hover))
                                        .child(p.file_icon(&folder, true, !closed, 14.))
                                        .child(
                                            folder
                                                .rsplit('/')
                                                .next()
                                                .unwrap_or_default()
                                                .to_owned(),
                                        )
                                        .on_click(cx.listener(move |ws, _, _, cx| {
                                            if let Some(b) = ws.sessions.versions.get_mut(&id) {
                                                let k = (staged, folder.clone());
                                                if !b.collapsed.remove(&k) {
                                                    b.collapsed.insert(k);
                                                }
                                                cx.notify();
                                            }
                                        })),
                                );
                            }
                            if closed {
                                hidden = true;
                                break;
                            }
                            indent += 1;
                        }
                    }
                    if hidden {
                        continue;
                    }
                    let label = if b.tree {
                        path.rsplit('/').next().unwrap_or(&path).to_owned()
                    } else {
                        path.clone()
                    };
                    let status =
                        string(&r[if staged { "stagedStatus" } else { "status" }]).to_owned();
                    let selected = b.staged == staged && b.selected.contains(&path);
                    let key = key.to_string();
                    items = items.child(
                        row()
                            .id((if staged { "vc-staged" } else { "vc-change" }, i))
                            .h(unit(26.))
                            .flex_none()
                            .px(unit(10.))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(p.active))
                            .hover(move |s| s.bg(p.hover))
                            .pl(unit(10. + 14. * indent as f32))
                            .child(p.file_icon(&path, false, false, 14.))
                            .child(div().flex_1().truncate().child(label))
                            .child(div().text_color(p.muted).child(status))
                            .on_click(cx.listener(move |ws, e: &ClickEvent, w, cx| {
                                let Some(b) = ws
                                    .sessions
                                    .versions
                                    .get_mut(&key)
                                    .filter(|b| !b.busy && !b.confirming)
                                else {
                                    return;
                                };
                                if b.staged != staged
                                    || !(e.modifiers().control || e.modifiers().platform)
                                {
                                    b.selected.clear();
                                }
                                b.staged = staged;
                                if b.selected.contains(&path) {
                                    b.selected.retain(|p| p != &path)
                                } else {
                                    b.selected.push(path.clone())
                                }
                                b.history = false;
                                cx.notify();
                                if b.selected.len() == 1 {
                                    ws.version_action(&key, "compare", "Diff", w, cx);
                                }
                            })),
                    );
                }
            }
            let commit_label = if git {
                tr(zh, "提交已暂存的更改", "Commit staged changes")
            } else {
                tr(zh, "提交", "Commit")
            };
            let commit_key = key.to_string();
            let mut tools = row()
                .flex_wrap()
                .child(cmd("diff", tr(zh, "差异", "Diff"), none));
            if git && b.staged {
                tools = tools.child(cmd("unstage", tr(zh, "取消暂存", "Unstage"), none))
            } else {
                tools = tools
                    .child(cmd(
                        "add",
                        if git {
                            tr(zh, "暂存", "Stage")
                        } else {
                            tr(zh, "添加", "Add")
                        },
                        !can_add,
                    ))
                    .child(cmd("revert", tr(zh, "还原", "Revert"), !can_revert))
                    .when(!git, |d| {
                        d.child(cmd("delete", tr(zh, "删除", "Delete"), !can_delete))
                    });
            }
            left = left.child(items).child(
                column()
                    .gap(unit(6.))
                    .p(unit(8.))
                    .child(tools)
                    .child(tr(zh, "提交说明", "Commit message"))
                    .child(
                        div()
                            .h(unit(66.))
                            .child(crate::ui::form_textarea(&b.message, p, w, cx).h_full())
                            .when(can_commit && !b.message.read(cx).is_composing(), |d| {
                                d.capture_key_down(cx.listener(
                                    move |ws, e: &KeyDownEvent, w, cx| {
                                        let k = &e.keystroke;
                                        if k.key == "enter"
                                            && (k.modifiers.platform || k.modifiers.control)
                                            && !k.modifiers.alt
                                            && !k.modifiers.shift
                                        {
                                            w.prevent_default();
                                            cx.stop_propagation();
                                            ws.version_action(
                                                &commit_key,
                                                "commit",
                                                commit_label,
                                                w,
                                                cx,
                                            );
                                        }
                                    },
                                ))
                            }),
                    )
                    .child(cmd("commit", commit_label, !can_commit)),
            );
        }
        let mut right = column().flex_1().h_full();
        if !b.history {
            if b.preview["action"] == "compare" {
                let split_key = key.to_owned();
                let wrap_key = key.to_owned();
                right = right
                    .child(
                        row()
                            .bg(p.sidebar)
                            .py(unit(6.))
                            .px(unit(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .child(string(&b.preview["path"]).to_owned()),
                            )
                            .child(
                                div()
                                    .text_color(p.success)
                                    .child(format!("+{}", b.comparison.2)),
                            )
                            .child(
                                div()
                                    .text_color(p.danger)
                                    .child(format!("−{}", b.comparison.1)),
                            )
                            .child(
                                button(
                                    p,
                                    "split",
                                    if b.split {
                                        tr(zh, "单栏", "Inline")
                                    } else {
                                        tr(zh, "双栏", "Split")
                                    },
                                )
                                .on_click(cx.listener(
                                    move |ws, _, _, cx| {
                                        if let Some(b) = ws.sessions.versions.get_mut(&split_key) {
                                            b.split = !b.split;
                                            b.review_scroll.reset(b.comparison.len());
                                            cx.notify()
                                        }
                                    },
                                )),
                            )
                            .child(
                                button(p, "wrap", tr(zh, "换行", "Wrap"))
                                    .when(b.wrap, |d| d.bg(p.active))
                                    .on_click(cx.listener(move |ws, _, _, cx| {
                                        if let Some(b) = ws.sessions.versions.get_mut(&wrap_key) {
                                            b.wrap = !b.wrap;
                                            b.review_scroll.reset(b.comparison.len());
                                            cx.notify()
                                        }
                                    })),
                            ),
                    )
                    .when(b.split, |d| {
                        d.child(
                            row().bg(p.sidebar).pb(unit(4.)).children(
                                [tr(zh, "原始", "Original"), tr(zh, "修改后", "Modified")]
                                    .map(|label| div().flex_1().px(unit(12.)).child(label)),
                            ),
                        )
                    })
                    .child(
                        b.comparison
                            .render(p, b.review_scroll.clone(), b.split, b.wrap, cx),
                    );
            } else {
                right = right.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .p(unit(10.))
                        .font(crate::ui::mono(cx))
                        .child(string(&b.preview["output"]).to_owned())
                        .overflow_y_scrollbar()
                        .id("vc-output"),
                );
            }
        }
        if b.history || b.repo {
            let mut logs = column()
                .when(b.repo, |d| d.h(relative(0.4)))
                .when(!b.repo, |d| d.flex_1())
                .overflow_y_scrollbar()
                .id("vc-logs");
            let mut graph = review::Graph::default();
            for log in &b.logs {
                let refs = list(&log["refs"])
                    .iter()
                    .map(|r| string(&r["name"]))
                    .collect::<Vec<_>>()
                    .join(", ");
                logs = logs.child(
                    row()
                        .h(unit(54.))
                        .when(git, |d| d.child(graph.row(log, p)))
                        .child(
                            column()
                                .flex_1()
                                .overflow_hidden()
                                .border_b_1()
                                .border_color(p.border)
                                .p(unit(8.))
                                .child(
                                    div()
                                        .text_color(p.muted)
                                        .child(format!("{}  {refs}", detail(log))),
                                )
                                .child(div().truncate().child(string(&log["message"]).to_owned())),
                        ),
                );
            }
            right = right.child(logs).when(b.more, |d| {
                d.child(cmd("more", tr(zh, "加载更多", "Load more"), false))
            });
        }
        let state = if editing {
            tr(
                zh,
                "打开新路径后可操作工作副本",
                "Open the new path before changing the working copy",
            )
            .to_string()
        } else if busy && !b.refreshing {
            tr(zh, "处理中…", "Working…").to_string()
        } else if let Some(e) = &b.error {
            e.clone()
        } else {
            format!(
                "{}  {}  {}",
                string(&b.status["branch"]),
                b.directory,
                b.notice
            )
        };
        page.child(row().flex_1().min_h_0().child(left).child(right))
            .child(
                div()
                    .border_t_1()
                    .border_color(p.border)
                    .px(unit(10.))
                    .py(unit(5.))
                    .truncate()
                    .text_color(if b.error.is_some() { p.danger } else { p.muted })
                    .child(state),
            )
    }
}
