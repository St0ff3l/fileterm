use super::*;
use gpui_kit::component::Sizable;

fn bar(p: Palette) -> Div {
    row()
        .flex_none()
        .h(unit(30.))
        .pl(unit(10.))
        .pr(unit(8.))
        .gap(unit(3.))
        .border_b(unit(1.))
        .border_color(p.border)
}
pub(super) fn search(
    field: &Entity<InputState>,
    p: Palette,
    height: f32,
    w: &Window,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    let focused = field.read(cx).focus_handle(cx).is_focused(w);
    let input = field.clone();
    p.input_surface(
        row()
            .border(unit(1.))
            .rounded(unit(4.))
            .pl(unit(6.))
            .gap(unit(4.))
            .h(unit(height)),
        focused,
    )
    .id(if height == 22. {
        "vc-search-logs"
    } else {
        "vc-search-files"
    })
    .child(icon("app-search", 13., p.muted))
    .child(
        div().flex_1().min_w_0().child(
            compact_input(field, p, w, cx, height - 2.)
                .border_0()
                .px(unit(2.))
                .text_size(text(height / 2.)),
        ),
    )
    .on_key_down(move |e, w, cx| {
        if e.keystroke.key == "escape" && !input.read(cx).is_composing() {
            input.update(cx, |s, cx| s.set_value("", w, cx));
            cx.stop_propagation()
        }
    })
}

impl Panel<'_> {
    pub(super) fn pane_width(&self) -> f32 {
        if self.width <= 570. {
            self.width
        } else if self.width <= 735. {
            (self.width * 0.40).min(235.)
        } else {
            self.b.width.min(self.width * 0.48)
        }
    }
    pub(super) fn working_copy(&self, w: &mut Window, cx: &mut Context<Workspace>) -> Div {
        let Self {
            b,
            p,
            zh,
            editing,
            busy,
            ..
        } = *self;
        let git = b.kind == "git";
        let changes = list(&b.status["changes"]);
        let conflict = changes.iter().any(|r| r["conflicted"] == true);
        let selected = || {
            changes
                .iter()
                .filter(|r| b.selected.iter().any(|s| r["path"] == *s))
        };
        let can_commit = !busy
            && !editing
            && !b.message.read(cx).value().trim().is_empty()
            && if git {
                !conflict && !b.staged_paths().is_empty()
            } else {
                !b.selected.is_empty()
                    && selected().all(|r| {
                        r["conflicted"] != true
                            && matches!(
                                string(&r["status"]),
                                "modified" | "added" | "deleted" | "replaced"
                            )
                    })
            };
        let commit = if git {
            tr(zh, "提交暂存区", "Commit staged")
        } else {
            tr(zh, "提交", "Commit")
        };
        let key = self.key.to_owned();
        let label = if git {
            string(&b.status["branch"])
        } else if matches!(b.source, Source::Repository(_)) {
            &b.root
        } else {
            b.root
                .rsplit(['/', '\\'])
                .find(|s| !s.is_empty())
                .unwrap_or(&b.root)
        };
        let no_upstream = string(&b.status["upstream"]).is_empty();
        let pull = if git {
            tr(zh, "拉取", "Pull")
        } else {
            tr(zh, "更新", "Update")
        };
        let push = tr(zh, "推送", "Push");
        let top = bar(p)
            .child(if git {
                icon("app-svn", 14., p.text).into_any_element()
            } else {
                p.file_icon(&b.root, true, true, 14.)
            })
            .child(
                ellipsis(label.to_owned())
                    .ml(unit(2.))
                    .flex_1()
                    .text_size(text(12.))
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(
                glyph(
                    p,
                    "vc-tree",
                    "app-list-tree",
                    if b.tree {
                        tr(zh, "列表视图", "List view")
                    } else {
                        tr(zh, "树形视图", "Tree view")
                    },
                    b.tree,
                )
                .on_click(self.edit(cx, |b, _| b.tree = !b.tree)),
            )
            .child(
                glyph(
                    p,
                    "vc-refresh",
                    "app-refresh",
                    tr(zh, "刷新", "Refresh"),
                    false,
                )
                .disabled(editing || busy)
                .on_click(self.cmd("status", "", cx)),
            )
            .child(
                glyph(
                    p,
                    "vc-update",
                    "app-download",
                    if git {
                        tr(zh, "拉取 · 仅允许快进合并", "Pull · Fast-forward only")
                    } else {
                        pull
                    },
                    false,
                )
                .disabled(busy || editing || b.status.is_null() || (git && no_upstream))
                .on_click(self.cmd("update", pull, cx)),
            )
            .when(git, |d| {
                d.child(
                    glyph(p, "vc-push", "app-upload", push, false)
                        .disabled(busy || editing || no_upstream)
                        .on_click(self.cmd("push", push, cx)),
                )
            });
        let height =
            (b.message.read(cx).value().split('\n').count() as f32 * 18. + 8.).clamp(26., 112.);
        let composer = column()
            .id("vc-composer")
            .flex_none()
            .pt(unit(6.))
            .px(unit(8.))
            .pb(unit(5.))
            .gap(unit(5.))
            .child(
                crate::ui::form_textarea(&b.message, p, w, cx)
                    .xsmall()
                    .appearance(false)
                    .h(unit(height))
                    .px(unit(8.))
                    .py(unit(3.))
                    .text_size(text(12.))
                    .line_height(text(18.))
                    .disabled(editing),
            )
            .child(
                p.action_button("vc-commit")
                    .primary()
                    .w_full()
                    .h(unit(26.))
                    .rounded(unit(4.))
                    .gap(unit(6.))
                    .text_size(text(12.))
                    .child(inherited_icon(
                        if git { "app-check" } else { "app-upload" },
                        13.,
                    ))
                    .accessibility_label(commit)
                    .child(div().text_size(text(12.)).child(commit))
                    .disabled(!can_commit)
                    .on_click(self.cmd("commit", commit, cx)),
            )
            .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                let mods = &e.keystroke.modifiers;
                if can_commit
                    && (mods.platform || mods.control)
                    && e.keystroke.key == "enter"
                    && ws.sessions.versions.get(&key).is_some_and(|b| {
                        b.message.read(cx).focus_handle(cx).is_focused(w)
                            && !b.message.read(cx).is_composing()
                    })
                {
                    cx.stop_propagation();
                    w.prevent_default();
                    ws.version_action(&key, "commit", commit, w, cx)
                }
            }));
        let can_add =
            !b.selected.is_empty() && (git || selected().all(|r| r["status"] == "unversioned"));
        let can_delete = !b.status.is_null()
            && selected().all(|r| {
                r["conflicted"] != true
                    && matches!(string(&r["status"]), "modified" | "missing")
                    && r["path"] != "."
            });
        let can_revert = !b.selected.is_empty()
            && !b.staged
            && selected().all(|r| {
                !matches!(string(&r["status"]), "unversioned" | "ignored")
                    && !(git && r["conflicted"] == true)
            });
        let action = |id: &'static str, label, enabled: bool| {
            tool(p, id)
                .h(unit(20.))
                .px(unit(5.))
                .toolbar_label(label)
                .disabled(busy || editing || !enabled)
                .on_click(self.cmd(id, label, cx))
        };
        let n = b.selected.len();
        let actions = row()
            .flex_none()
            .flex_wrap()
            .gap(unit(2.))
            .py(unit(2.))
            .px(unit(8.))
            .min_h(unit(27.))
            .border_t(unit(1.))
            .border_color(p.border)
            .child(
                div()
                    .flex_1()
                    .text_size(text(11.))
                    .text_color(p.faint)
                    .child(if zh {
                        format!("已选 {n} 项")
                    } else {
                        format!("{n} selected")
                    }),
            )
            .child(if git && b.staged {
                action("unstage", tr(zh, "取消暂存", "Unstage"), n > 0)
            } else {
                action(
                    "add",
                    if git {
                        tr(zh, "暂存", "Stage")
                    } else {
                        tr(zh, "加入版本控制", "Add")
                    },
                    can_add,
                )
            })
            .when(!git, |d| {
                d.child(action(
                    "delete",
                    tr(zh, "计划删除", "Schedule deletion"),
                    can_delete,
                ))
            })
            .child(action("revert", tr(zh, "还原", "Revert"), can_revert));
        let stacked = self.width <= 570.;
        let left = column()
            .overflow_hidden()
            .flex_none()
            .w(unit(self.pane_width()))
            .when(!stacked, |d| d.h_full())
            .when(stacked, |d| d.h(relative(0.57)).min_h(unit(268.)))
            .child(top)
            .child(composer)
            .child(
                div()
                    .flex_none()
                    .px(unit(8.))
                    .pb(unit(5.))
                    .border_b(unit(1.))
                    .border_color(p.border)
                    .child(search(&b.filter, p, 24., w, cx)),
            )
            .when(conflict, |d| {
                d.child(
                    crate::ui::inline_notice(div())
                        .border(unit(0.))
                        .id("vc-conflict")
                        .test_support()
                        .role(Role::Alert)
                        .flex_none()
                        .px(unit(14.))
                        .py(unit(10.))
                        .text_color(p.danger)
                        .bg(p.danger_surface)
                        .child(tr(
                            zh,
                            "存在冲突，请先在工作目录中处理后刷新。",
                            "Resolve conflicts in the working directory, then refresh.",
                        )),
                )
            })
            .child(self.changes(w, cx))
            .child(actions);
        let locked_patch = !b.staged && selected().any(|r| r["status"] == "unversioned");
        let mut split = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(stacked, |d| d.flex_col())
            .child(left);
        if !stacked {
            let key = self.key.to_owned();
            let width = self.pane_width();
            split = split.child(
                div()
                    .id("vc-resize")
                    .tab_index(0)
                    .relative()
                    .flex_none()
                    .w(unit(1.))
                    .h_full()
                    .bg(p.border)
                    .focus_visible(move |s| s.bg(p.outline))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(-unit(3.))
                            .w(unit(7.))
                            .cursor_col_resize()
                            .group("vc-grip")
                            .child(
                                div()
                                    .absolute()
                                    .left(unit(3.))
                                    .h_full()
                                    .w(unit(1.))
                                    .group_hover("vc-grip", move |s| s.bg(p.outline)),
                            ),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, e: &MouseDownEvent, _, cx| {
                            if let Some(b) = ws.sessions.versions.get_mut(&key) {
                                if e.click_count >= 2 {
                                    b.width = 304.;
                                    b.resizing = None
                                } else {
                                    b.resizing = Some((e.position.x, width))
                                };
                                cx.notify()
                            }
                        }),
                    )
                    .on_key_down(self.edit(cx, |b, e: &KeyDownEvent| {
                        b.width = (b.width
                            + match e.keystroke.key.as_str() {
                                "left" => -12.,
                                "right" => 12.,
                                _ => 0.,
                            })
                        .clamp(255., 540.)
                    })),
            );
        }
        split
            .child(self.inspector(locked_patch, w, cx))
            .when(b.resizing.is_some(), |d| {
                d.on_mouse_move(self.edit(cx, |b, e: &MouseMoveEvent| {
                    if let Some((x, width)) = b.resizing {
                        b.width = (width + design(e.position.x - x)).clamp(255., 540.)
                    }
                }))
                .on_mouse_up(MouseButton::Left, self.edit(cx, |b, _| b.resizing = None))
                .on_mouse_up_out(MouseButton::Left, self.edit(cx, |b, _| b.resizing = None))
            })
    }
    fn inspector(&self, locked_patch: bool, w: &Window, cx: &Context<Workspace>) -> Div {
        let Self {
            p,
            b,
            zh,
            busy,
            editing,
            ..
        } = *self;
        let tab = |id: &'static str, label: &'static str, selected| {
            tool(p, id)
                .h_full()
                .px(unit(8.))
                .rounded_none()
                .accessibility_label(label)
                .child(
                    div()
                        .text_size(text(12.))
                        .font_weight(if selected {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .child(label),
                )
                .when(selected, |s| {
                    s.text_color(p.text).child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(unit(2.))
                            .bg(p.outline),
                    )
                })
                .disabled(id == "history" && (busy || editing))
                .on_click(self.cmd(id, label, cx))
        };
        let comparison = b.preview["action"] == "compare";
        let patch = tr(zh, "查看补丁", "View patch");
        let disabled = busy || editing || locked_patch || list(&b.status["changes"]).is_empty();
        let top = bar(p)
            .child(tab("comparison", tr(zh, "文件差异", "Diff"), !b.history))
            .when(!matches!(b.source, Source::Repository(_)), |d| {
                d.child(tab("history", tr(zh, "提交历史", "History"), b.history))
            })
            .child(div().flex_1())
            .when(!b.history, |d| {
                d.child(
                    tool(p, "vc-patch")
                        .px(unit(7.))
                        .child(inherited_icon("app-code", 12.))
                        .toolbar_label(patch)
                        .when(!disabled && b.preview["action"] == "diff", |d| {
                            d.bg(p.accent_muted)
                                .border(unit(1.))
                                .border_color(p.outline.opacity(0.35))
                                .text_color(p.highlight)
                        })
                        .disabled(disabled)
                        .on_click(self.cmd("diff", patch, cx)),
                )
                .child(div().mx(unit(2.)).w(unit(1.)).h(unit(14.)).bg(p.border))
                .child(
                    glyph(
                        p,
                        "vc-split",
                        "app-compare-split",
                        tr(zh, "并排对比", "Side by side"),
                        comparison && b.split,
                    )
                    .disabled(!comparison)
                    .on_click(self.edit(cx, |b, _| {
                        b.split = !b.split;
                        b.review_scroll.reset(b.comparison.len(b.split));
                    })),
                )
                .child(
                    glyph(
                        p,
                        "vc-wrap",
                        "app-word-wrap",
                        tr(zh, "自动换行", "Word wrap"),
                        comparison && b.wrap,
                    )
                    .disabled(!comparison)
                    .on_click(self.edit(cx, |b, _| b.wrap = !b.wrap)),
                )
            });
        let mut panel = column().flex_1().overflow_hidden().child(top);
        if b.history {
            return panel.child(self.history(w, cx));
        }
        if !b.preview.is_null() {
            let path = match list(&b.preview["paths"]) {
                [file] => string(file),
                _ if comparison => string(&b.preview["path"]),
                _ => tr(zh, "变更", "Changes"),
            };
            panel = panel.child(
                row()
                    .flex_none()
                    .min_h(unit(26.))
                    .px(unit(12.))
                    .gap(unit(6.))
                    .border_b(unit(1.))
                    .border_color(p.border)
                    .child(p.file_icon(path, false, false, 15.))
                    .child(
                        ellipsis(path.to_owned())
                            .font(mono(cx))
                            .text_size(text(12.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .when(b.kind == "git", |d| {
                        d.child(
                            div()
                                .rounded_full()
                                .px(unit(6.))
                                .py(unit(1.))
                                .bg(p.chip)
                                .text_size(text(10.))
                                .line_height(text(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.muted)
                                .child(if b.preview["staged"] == true {
                                    tr(zh, "已暂存", "Staged")
                                } else {
                                    tr(zh, "未暂存", "Unstaged")
                                }),
                        )
                    })
                    .child(div().flex_1())
                    .when(comparison, |d| {
                        d.font(mono(cx))
                            .text_size(text(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                div()
                                    .text_color(p.success)
                                    .child(format!("+{}", b.comparison.added)),
                            )
                            .child(
                                div()
                                    .text_color(p.danger)
                                    .child(format!("−{}", b.comparison.removed)),
                            )
                    }),
            );
        }
        if comparison {
            return panel.child(b.comparison.render(
                p,
                b.review_scroll.clone(),
                b.split,
                b.wrap,
                w,
                cx,
            ));
        }
        let output = string(&b.preview["output"]);
        if output.is_empty() {
            return panel.child(
                empty(p)
                    .flex_1()
                    .child(icon("app-code", 26., p.faint))
                    .child(if busy && !b.refreshing {
                        tr(
                            zh,
                            "正在执行版本控制操作…",
                            "Running version control operation…",
                        )
                    } else if b.preview.is_null() {
                        tr(zh, "选择文件查看差异", "Select a file to view its changes")
                    } else {
                        tr(zh, "没有可显示的文本差异", "No text differences to display")
                    }),
            );
        }
        let mut patch = column()
            .flex_1()
            .py(unit(14.))
            .font(mono(cx))
            .text_size(text(12.))
            .line_height(text(19.8))
            .overflow_y_scrollbar()
            .id("vc-patch-output");
        if output.len() > 256 * 1024 {
            return panel.child(patch.child(output.to_owned()));
        }
        for line in output.lines() {
            let added = line.starts_with('+') && !line.starts_with("+++ ");
            let removed = line.starts_with('-') && !line.starts_with("--- ");
            patch = patch.child(
                div()
                    .min_h(unit(20.))
                    .flex_none()
                    .px(unit(14.))
                    .when(added, |d| d.text_color(p.success).bg(p.success_surface))
                    .when(removed, |d| d.text_color(p.danger).bg(p.danger_surface))
                    .when(line.starts_with("@@"), |d| {
                        d.text_color(p.info).bg(p.accent_muted)
                    })
                    .child(line.to_owned()),
            );
        }
        panel.child(patch)
    }
}
