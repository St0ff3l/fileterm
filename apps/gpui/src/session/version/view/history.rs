use super::*;

#[derive(IntoElement)]
struct HashCopy {
    hash: String,
    p: Palette,
    zh: bool,
}

impl RenderOnce for HashCopy {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { hash, p, zh } = self;
        let state = w.use_keyed_state(format!("vc-feedback-{hash}"), cx, |_, _| None::<Task<()>>);
        let copied = state.read(cx).is_some();
        let label = tr(zh, "复制提交哈希", "Copy commit hash");
        tool(p, format!("vc-copy-{hash}"))
            .size(unit(20.))
            .p_0()
            .tooltip(if copied {
                tr(zh, "已复制", "Copied")
            } else {
                label
            })
            .accessibility_label(label)
            .child(inherited_icon(
                if copied { "app-check" } else { "app-copy" },
                12.,
            ))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(hash.clone()));
                state.update(cx, |pending, cx| {
                    let delay = cx.background_executor().timer(Duration::from_millis(1500));
                    *pending = Some(cx.spawn(async move |state, cx| {
                        delay.await;
                        let _ = state.update(cx, |pending, cx| {
                            *pending = None;
                            cx.notify()
                        });
                    }));
                    cx.notify()
                });
            })
    }
}

impl Panel<'_> {
    fn log_toolbar(&self, room: f32, w: &Window, cx: &Context<Workspace>) -> Div {
        let Self { b, p, zh, .. } = *self;
        let mut options = vec![
            (json!("all"), tr(zh, "全部分支", "Show All").to_owned()),
            (
                json!("current"),
                tr(zh, "当前分支", "Current branch").to_owned(),
            ),
        ];
        options.extend(
            graph::branch_names(&b.logs)
                .into_iter()
                .map(|name| (json!(format!("branch:{name}")), name.to_owned())),
        );
        let key = self.key.to_owned();
        let remotes = tr(zh, "显示远程分支", "Show Remote Branches");
        row()
            .flex_none()
            .gap(unit(8.))
            .min_h(unit(30.))
            .px(unit(10.))
            .py(unit(3.))
            .text_size(text(11.))
            .text_color(p.muted)
            .border_b(unit(1.))
            .border_color(p.border)
            .when(room <= 560., |d| d.flex_wrap())
            .when(b.kind == "git", |d| {
                d.child(div().text_color(p.faint).child(tr(zh, "分支", "Branches")))
                    .child(
                        div()
                            .w(unit(if b.branch == "all" && zh { 96. } else { 144. }))
                            .child(
                                select(
                                    "vc-branch",
                                    json!(b.branch),
                                    options,
                                    p,
                                    cx,
                                    move |ws, v, _, cx| {
                                        if let Some(b) = ws.sessions.versions.get_mut(&key) {
                                            b.branch = string(&v).to_owned();
                                            b.log_scroll.set_offset(Default::default());
                                            cx.notify()
                                        }
                                    },
                                )
                                .pane(false),
                            ),
                    )
                    .child(
                        row()
                            .gap(unit(5.))
                            .child(
                                SelectionControl::new("vc-remotes")
                                    .small_square(remotes)
                                    .checked(b.remotes)
                                    .on_change(self.edit(cx, |b, v: &bool| {
                                        b.remotes = *v;
                                        b.log_scroll.set_offset(Default::default());
                                    })),
                            )
                            .child(
                                div()
                                    .id("vc-remotes-label")
                                    .cursor_pointer()
                                    .child(remotes)
                                    .on_click(self.edit(cx, |b, _| {
                                        b.remotes = !b.remotes;
                                        b.log_scroll.set_offset(Default::default());
                                    })),
                            ),
                    )
            })
            .child(div().flex_1())
            .child(
                div()
                    .w(unit(if room > 560. { 180. } else { 120. }))
                    .child(copy::search(&b.log_filter, p, 22., w, cx)),
            )
    }

    pub(super) fn history(&self, w: &Window, cx: &Context<Workspace>) -> Div {
        let Self { b, p, zh, .. } = *self;
        let git = b.kind == "git";
        let room = if self.width <= 570. {
            self.width
        } else {
            self.width - self.pane_width() - 1.
        };
        let query = b.log_filter.read(cx).value();
        let logs = graph::filter(&b.logs, &b.branch, b.remotes, &query);
        let has_rows = !logs.is_empty();
        let filtered = b.branch != "all" || !query.trim().is_empty();
        let count = list(&b.status["changes"]).len();
        let (nodes, width, dirty) = graph::layout(&logs, git && count > 0 && !filtered);
        let columns =
            |row: Div, graph: Div, description: Div, date: Div, author: String, hash: Div| {
                row.gap(unit(8.))
                    .pr(unit(10.))
                    .text_size(text(11.))
                    .flex_none()
                    .child(graph.w(unit(width)).flex_none())
                    .child(description.flex_1())
                    .when(room > 420., |d| {
                        d.child(
                            date.text_color(p.faint)
                                .w(unit(if room > 560. { 114. } else { 108. }))
                                .flex_none(),
                        )
                    })
                    .when(room > 560., |d| {
                        d.child(ellipsis(author).w(unit(92.)).flex_none())
                    })
                    .child(
                        hash.w(unit(if room > 560. { 68. } else { 64. }))
                            .flex_none()
                            .text_right(),
                    )
            };
        let head = columns(
            row()
                .h(unit(24.))
                .border_b(unit(1.))
                .border_color(p.border)
                .bg(p.chip)
                .text_color(p.faint)
                .font_weight(FontWeight::MEDIUM),
            div().pl(unit(10.)).child(tr(zh, "图谱", "Graph")),
            div().child(tr(zh, "描述", "Description")),
            ellipsis(tr(zh, "修改时间", "Modified")),
            tr(zh, "作者", "Author").into(),
            div().child(tr(zh, "提交", "Commit")),
        );
        let mut rows = column()
            .id("vc-log-list")
            .size_full()
            .track_scroll(&b.log_scroll)
            .overflow_y_scroll();
        let item = || {
            row()
                .relative()
                .h(unit(26.))
                .line_height(text(15.4))
                .text_color(p.muted)
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(unit(1.))
                        .bg(p.border.opacity(0.5)),
                )
        };
        if let Some(lane) = dirty {
            let title = if zh {
                format!("未提交的更改 ({count})")
            } else {
                format!("Uncommitted Changes ({count})")
            };
            let desc = ellipsis(title.clone())
                .line_height(text(16.8))
                .text_size(text(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text);
            rows = rows.child(
                columns(
                    item().text_color(p.faint),
                    graph::uncommitted(p, lane),
                    desc,
                    ellipsis("—"),
                    "—".into(),
                    div().child("*"),
                )
                .id("vc-uncommitted")
                .test_support()
                .role(Role::Button)
                .aria_label(title)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| s.bg(p.hover))
                .on_click(self.cmd("comparison", "", cx)),
            );
        }
        if logs.is_empty() {
            rows = rows.child(
                empty(p)
                    .child(icon(
                        if b.logs.is_empty() {
                            "app-history"
                        } else {
                            "app-search"
                        },
                        24.,
                        p.faint,
                    ))
                    .child(if b.logs.is_empty() {
                        tr(zh, "暂无提交记录", "No revision history")
                    } else {
                        tr(zh, "没有匹配的更改", "No matching changes")
                    }),
            );
        }
        // Match commit-graph.tsx's 12-row overscan and measure wrapped commit details.
        let mut y = if dirty.is_some() { unit(26.) } else { px(0.) };
        let viewport = b.log_scroll.bounds().size.height;
        let viewport = if viewport > px(0.) {
            viewport
        } else {
            w.viewport_size().height
        };
        // A filter can shrink the list before GPUI updates the previous scroll offset.
        let mut total = y + unit(logs.len() as f32 * 26.);
        if !b.expanded.is_empty() {
            total += unit(
                logs.iter()
                    .filter_map(|log| b.expanded.get(graph::key(log)))
                    .map(|h| h.get())
                    .sum(),
            );
        }
        if b.more && has_rows {
            total += unit(34.);
        }
        let top = (-b.log_scroll.offset().y).min((total - viewport).max(px(0.)));
        let bottom = top + viewport;
        let overscan = unit(12. * 26.);
        let mut skipped = px(0.);
        let trailing = nodes
            .last()
            .filter(|_| b.more)
            .map(|node| node.rails(p).w(unit(width)));
        for (log, node) in logs.into_iter().zip(nodes) {
            let detail_height = b.expanded.get(graph::key(log));
            let height = unit(26. + detail_height.map_or(0., |v| v.get()));
            let start = y;
            y += height;
            if y < top - overscan || start > bottom + overscan {
                skipped += height;
                continue;
            }
            if skipped > px(0.) {
                rows = rows.child(div().flex_none().h(skipped));
                skipped = px(0.);
            }
            let revision = string(&log["revision"]);
            let short = if git {
                revision.to_owned()
            } else {
                format!("r{revision}")
            };
            let id = graph::key(log).to_owned();
            let expanded = detail_height.is_some();
            let author = log["author"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("—");
            let raw = string(&log["message"]).trim();
            let mut lines = raw.lines();
            let subject = lines
                .next()
                .unwrap_or(tr(zh, "无提交说明", "No commit message"));
            let mut desc = row().gap(unit(5.)).overflow_hidden().text_color(p.text);
            let refs = list(&log["refs"]);
            for kind in ["head", "branch", "remote", "tag"] {
                for tag in refs.iter().filter(|r| r["kind"] == kind) {
                    let name = string(&tag["name"]);
                    if kind == "remote"
                        && (!b.remotes
                            || refs.iter().any(|r| {
                                r["name"] == name && matches!(string(&r["kind"]), "branch" | "head")
                            }))
                    {
                        continue;
                    }
                    let glyph = match kind {
                        "remote" => "app-cloud",
                        "tag" => "app-tag",
                        _ => "app-svn",
                    };
                    let color = node.color(p);
                    let mut badge = row()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(text(17.))
                        .overflow_hidden()
                        .max_w(unit(210.))
                        .h(unit(19.))
                        .rounded(unit(3.))
                        .border(unit(1.))
                        .border_color(color.opacity(0.45))
                        .bg(p.panel.blend(color.opacity(0.16)))
                        .child(
                            row()
                                .gap(unit(3.))
                                .px(unit(5.))
                                .child(icon(glyph, 11., p.text))
                                .child(ellipsis(graph::reference(tag))),
                        );
                    if b.remotes && matches!(kind, "head" | "branch") && name != "HEAD" {
                        let remotes = refs
                            .iter()
                            .filter(|r| r["kind"] == "remote" && r["name"] == name)
                            .filter_map(|r| r["remote"].as_str().filter(|s| !s.is_empty()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        if !remotes.is_empty() {
                            badge = badge.child(
                                ellipsis(remotes)
                                    .px(unit(5.))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(p.muted)
                                    .border_l(unit(1.))
                                    .border_color(color.opacity(0.35)),
                            )
                        }
                    }
                    desc = desc.child(badge);
                }
            }
            desc = desc
                .child(
                    ellipsis(subject.to_owned())
                        .text_size(text(12.))
                        .line_height(text(16.8))
                        .flex_1(),
                )
                .when(!expanded && lines.any(|s| !s.trim().is_empty()), |d| {
                    d.child(
                        div()
                            .px(unit(4.))
                            .rounded(unit(3.))
                            .bg(p.chip)
                            .text_size(text(10.))
                            .line_height(text(15.))
                            .text_color(p.faint)
                            .child("…"),
                    )
                });
            let detail = detail_height.map(|measured| {
                let measured = measured.clone();
                let hash = log["hash"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&short);
                let timestamp = chrono::DateTime::parse_from_rfc3339(string(&log["date"]))
                    .ok()
                    .map(|dt| {
                        dt.with_timezone(&chrono::Local)
                            .format("%Y-%m-%d %H:%M:%S")
                            .to_string()
                    });
                let parents = list(&log["parents"])
                    .iter()
                    .map(|p| string(p).chars().take(7).collect::<String>())
                    .collect::<Vec<_>>()
                    .join(", ");
                // Tauri's rail SVG has a 100px intrinsic height from its viewBox.
                let content = row()
                    .items_start()
                    .relative()
                    .flex_none()
                    .gap(unit(8.))
                    .bg(p.hover.opacity(0.45))
                    .children([true, false].map(|top| {
                        div()
                            .absolute()
                            .when_else(top, |d| d.top_0(), |d| d.bottom_0())
                            .left_0()
                            .right_0()
                            .h(unit(1.))
                            .bg(p.border.opacity(0.65))
                    }))
                    .child(node.rails(p).min_h(unit(100.)).w(unit(width)))
                    .child(
                        column()
                            .flex_1()
                            .gap(unit(6.))
                            .pt(unit(8.))
                            .pr(unit(12.))
                            .pb(unit(10.))
                            .text_size(text(11.))
                            .text_color(p.muted)
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap_x(unit(6.))
                                    .gap_y(unit(4.))
                                    .child(
                                        div()
                                            .text_color(p.text)
                                            .font(mono(cx))
                                            .child(hash.to_owned()),
                                    )
                                    .child(HashCopy {
                                        hash: hash.to_owned(),
                                        p,
                                        zh,
                                    })
                                    .child(author.to_owned())
                                    .children(timestamp)
                                    .when(!parents.is_empty(), |d| {
                                        d.child(tr(zh, "父提交:", "Parents:")).child(
                                            div().font(mono(cx)).text_color(p.info).child(parents),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_color(p.text)
                                    .text_size(text(12.))
                                    .line_height(text(18.))
                                    .child(if raw.is_empty() { subject } else { raw }.to_owned()),
                            ),
                    );
                column()
                    .flex_none()
                    .child(content)
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(card) = bounds.first() {
                            measured.set(design(card.size.height));
                        }
                    })
            });
            let hash = ellipsis(short)
                .font(mono(cx))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.info);
            let commit = columns(
                item(),
                node.paint(p),
                desc,
                ellipsis(date(&log["date"])).text_right(),
                author.to_owned(),
                hash,
            );
            rows = rows
                .child(
                    commit
                        .id(format!("vc-log-{id}"))
                        .test_support()
                        .role(Role::Button)
                        .aria_label(subject.to_owned())
                        .aria_expanded(expanded)
                        .tab_index(0)
                        .cursor_pointer()
                        .when_else(
                            expanded,
                            |d| d.bg(p.accent_muted),
                            |d| d.hover(move |s| s.bg(p.hover)),
                        )
                        .on_click(self.edit(cx, move |b, _| {
                            if b.expanded.remove(&id).is_none() {
                                b.expanded.insert(
                                    id.clone(),
                                    std::rc::Rc::new(std::cell::Cell::new(100.)),
                                );
                            }
                        })),
                )
                .children(detail);
        }
        if skipped > px(0.) {
            rows = rows.child(div().flex_none().h(skipped));
        }
        if b.more && has_rows {
            let key = self.key.to_owned();
            rows = rows
                .child(
                    row()
                        .flex_none()
                        .h(unit(34.))
                        .gap(unit(8.))
                        .children(trailing)
                        .child(
                            tool(p, "vc-more")
                                .toolbar_label(if self.busy {
                                    tr(zh, "正在加载更多提交…", "Loading more commits…")
                                } else {
                                    tr(zh, "加载更多提交", "Load more commits")
                                })
                                .disabled(self.busy || self.editing)
                                .on_click(self.cmd("more", "", cx)),
                        ),
                )
                .on_scroll(cx.listener(move |ws, e: &ScrollEvent, w, cx| {
                    if !filtered
                        && e.delta.pixel_delta(unit(16.)).y < px(0.)
                        && let Some(b) = ws.sessions.versions.get(&key)
                        && b.log_scroll.max_offset().y + b.log_scroll.offset().y < unit(260.)
                    {
                        ws.version_action(&key, "more", "", w, cx);
                    }
                }));
        }
        column()
            .flex_1()
            .when(!b.logs.is_empty(), |d| {
                d.child(self.log_toolbar(room, w, cx))
            })
            .when(has_rows, |d| d.child(head))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(crate::scroll::vertical(rows, &b.log_scroll, p)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[gpui_kit::test]
    fn expand_commit_and_return_to_the_reviewed_working_tree(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.navigate(crate::Page::VersionControl(0), cx);
                ws.init_version(0, String::new(), w, cx);
                let b = ws.sessions.versions.get_mut("vc:0").unwrap();
                b.timer = true;
                b.root = "/work".into();
                b.path.update(cx, |s, cx| s.set_value("/work", w, cx));
                b.kind = "git".into();
                b.status = json!({"branch":"main","changes":[{"path":"src/main.rs","status":"modified","unstaged":true}]});
                b.preview = json!({"action":"compare","path":"src/main.rs","staged":false});
                b.logs = vec![json!({"revision":"abc","hash":"abc","parents":[],"refs":[{"kind":"head","name":"main"}],"message":"Subject\n\nDetails"})];
                b.logs.extend((0..240).map(|n| json!({"revision":format!("test-{n}"),"message":"Row"})));
                b.history = true;
                cx.notify();
            });
            w.render_frame(cx);
            w.click("vc-log-abc", cx);
            w.render_frame(cx);
            assert!(view.read(cx).sessions.versions["vc:0"].expanded.contains_key("abc"));
            w.click("vc-copy-abc", cx);
            w.render_frame(cx);
            assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("abc"));
            let history = &view.read(cx).sessions.versions["vc:0"];
            let scroll = history.log_scroll.clone();
            assert!(history.expanded["abc"].get() >= 100.);
            assert!(w.try_find("vc-log-test-239").is_none());
            let height = scroll.max_offset().y;
            assert!(height > gpui_kit::px(4000.));
            scroll.set_offset(gpui_kit::point(gpui_kit::px(0.), -height));
            w.render_frame(cx);
            assert!(w.try_find("vc-log-abc").is_none());
            assert!(w.try_find("vc-log-test-239").is_some());
            assert!((scroll.max_offset().y - height).abs() <= gpui_kit::px(1.));
            let filter = view.read(cx).sessions.versions["vc:0"].log_filter.clone();
            filter.update(cx, |s, cx| s.set_value("Subject", w, cx));
            w.render_frame(cx);
            assert!(w.try_find("vc-log-abc").is_some());
            assert!(w.try_find("vc-log-test-239").is_none());
            filter.update(cx, |s, cx| s.set_value("", w, cx));
            w.render_frame(cx);
            w.click("vc-uncommitted", cx);
            w.render_frame(cx);
            let b = &view.read(cx).sessions.versions["vc:0"];
            assert!(!b.history);
            assert_eq!(b.preview["path"], "src/main.rs");
            assert!(w.try_find("vc-file-false-src/main.rs").is_some());
            w.click("vc-folder-false-", cx);
            w.render_frame(cx);
            assert!(w.try_find("vc-file-false-src/main.rs").is_none());
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
