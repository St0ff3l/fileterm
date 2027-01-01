mod transfer;
use super::*;
use crate::ui::segmented::{SegmentShape, Segments};

impl Board {
    fn target(&self, checkout: bool) -> &str {
        if checkout || self.file.is_empty() {
            &self.directory
        } else {
            &self.file
        }
    }
    fn revision_label(&self, cx: &App) -> String {
        let rev = self.revision.read(cx).value();
        if rev.is_empty() {
            "HEAD".to_owned()
        } else {
            format!("r{rev}")
        }
    }
}

impl Panel<'_> {
    fn transfer(
        &self,
        mode: &'static str,
        cx: &Context<Workspace>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let id = self.key.to_owned();
        let owner = cx.weak_entity();
        move |_, w, cx| {
            let _ = owner.update(cx, |ws, cx| ws.open_svn_transfer(&id, mode, w, cx));
        }
    }

    pub(super) fn svn_header(&self, address: &str, cx: &Context<Workspace>) -> Div {
        let Self { p, b, zh, busy, .. } = *self;
        let key = self.key.to_owned();
        let copy_id = key.clone();
        let narrow = self.width <= 735.;
        let switch = Segments {
            key: "svn-source",
            selected: usize::from(!b.repo),
            neutral: true,
            palette: p,
            font: 12.,
            disabled: [busy; 2],
            titles: [
                tr(zh, "仓库", "Repository"),
                tr(zh, "工作副本", "Working copy"),
            ],
        }
        .layout_control(
            "SVN",
            ["svn-repository", "svn-copy"],
            (
                Some(if zh { 176. } else { 232. }),
                28.,
                3.,
                4.,
                SegmentShape::Control,
            ),
            Some(["app-svn", "app-hard-drive"]),
            cx,
            move |ws, i, cx| {
                if let Some(b) = ws.sessions.versions.get_mut(&key)
                    && !b.foreground_busy()
                    && b.repo != (i == 0)
                {
                    b.switch_view = true;
                    cx.notify();
                }
            },
        );
        let button = |id, label: &'static str, glyph| {
            p.action_button(id)
                .child(inherited_icon(glyph, 14.))
                .panel_label(label)
                .disabled(busy)
        };
        row()
            .relative()
            .flex_none()
            .px(unit(if narrow { 10. } else { 16. }))
            .py(unit(if narrow { 6. } else { 10. }))
            .gap(unit(if narrow { 6. } else { 10. }))
            .when(narrow, |d| d.flex_wrap())
            .border_b(unit(1.))
            .border_color(p.border)
            .bg(p.toolbar)
            .child(switch)
            .child(div().flex_1().min_w_0().when(!narrow, |d| {
                d.mx(unit(6.))
                    .font(mono(cx))
                    .text_size(text(12.))
                    .text_color(p.muted)
                    .truncate()
                    .child(address.to_owned())
            }))
            .when_else(
                b.repo,
                |d| {
                    d.child(
                        button("svn-export", tr(zh, "导出", "Export"), "app-download")
                            .on_click(self.transfer("export", cx)),
                    )
                    .child(
                        button("svn-checkout", tr(zh, "检出", "Check out"), "app-folder")
                            .primary()
                            .on_click(self.transfer("checkout", cx)),
                    )
                },
                |d| {
                    d.child(
                        button(
                            "svn-choose",
                            tr(zh, "打开工作副本", "Open working copy"),
                            "app-folder",
                        )
                        .on_click(
                            cx.listener(move |ws, _, w, cx| ws.pick_copy(copy_id.clone(), w, cx)),
                        ),
                    )
                },
            )
    }

    pub(super) fn no_copy(&self, w: &Window, cx: &Context<Workspace>) -> Div {
        let Self { p, zh, .. } = *self;
        empty(p)
            .flex_1()
            .gap(unit(8.))
            .child(icon("app-folder", 32., p.faint))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(text(14.))
                    .text_color(p.text)
                    .child(tr(zh, "还没有打开工作副本", "No working copy open")),
            )
            .child(div().text_size(text(12.)).line_height(text(18.)).child(tr(
                zh,
                "从仓库检出，或打开已检出的本地目录。",
                "Check out a folder or open an existing local working copy.",
            )))
            .child(
                p.panel_button("svn-copy-checkout", zh, w)
                    .primary()
                    .text_color(p.on_accent)
                    .panel_label(tr(zh, "检出工作副本", "Check out working copy"))
                    .on_click(self.transfer("checkout", cx)),
            )
    }

    fn request(
        &self,
        req: Value,
        cx: &Context<Workspace>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let id = self.key.to_owned();
        let owner = cx.weak_entity();
        move |event, w, cx| {
            let _ = owner.update(cx, |ws, cx| {
                let mut request = req.clone();
                if event.click_count() == 2 && req["action"] == "cat" {
                    let Some(board) = ws.sessions.versions.get_mut(&id) else {
                        return;
                    };
                    if let Some((path, queued)) = &mut board.pending_document
                        && req["path"] == *path
                        && board.busy
                    {
                        *queued = true;
                        return;
                    }
                    if req["path"] != board.file || board.preview["external"] != true {
                        return;
                    }
                    request["action"] = "open".into();
                }
                ws.run_version(&id, request, false, w, cx);
            });
        }
    }

    pub(super) fn repository(&self, name: &str, cx: &Context<Workspace>) -> Div {
        let Self {
            p,
            b,
            zh,
            busy,
            width,
            ..
        } = *self;
        let wide = width > 735.;
        let sidebar = (width * 0.32).clamp(310., 520.);
        let table = if wide { width - sidebar } else { width };
        let rev = b.revision.read(cx).value().parse::<u64>().ok();
        let toolbar = || {
            row()
                .flex_none()
                .min_h(unit(46.))
                .gap(unit(8.))
                .px(unit(14.))
                .py(unit(8.))
                .border_b(unit(1.))
                .border_color(p.border)
        };
        let path = b.target(false);
        let selected = path
            .rsplit('/')
            .next()
            .filter(|v| !v.is_empty())
            .unwrap_or(name);
        let mut crumbs = row().flex_1().overflow_hidden();
        let mut dir = String::new();
        for (i, part) in std::iter::once(name)
            .chain(b.directory.split('/').filter(|s| !s.is_empty()))
            .enumerate()
        {
            if i != 0 {
                crumbs = crumbs.child(icon("app-chevron-right", 12., p.muted));
                if !dir.is_empty() {
                    dir.push('/')
                }
                dir.push_str(part);
            }
            let req = json!({"action":"list","path":dir,"revision":rev});
            crumbs = crumbs.child(
                tool(p, ("svn-crumb", i))
                    .min_w_0()
                    .h(unit(28.))
                    .toolbar_label(part.to_owned())
                    .when(dir == b.directory, |d| {
                        d.font_weight(FontWeight::SEMIBOLD).text_color(p.text)
                    })
                    .disabled(busy)
                    .on_click(self.request(req, cx)),
            );
        }
        let top = toolbar()
            .child(
                glyph(
                    p,
                    "svn-up",
                    "app-arrow-up",
                    tr(zh, "上级目录", "Parent directory"),
                    false,
                )
                .size(unit(28.))
                .disabled(busy || b.directory.is_empty())
                .on_click(self.cmd("up", "", cx)),
            )
            .child(crumbs)
            .when(rev.is_some(), |d| {
                d.child(
                    p.action_button("svn-head")
                        .compact_label(tr(zh, "返回最新版本", "Return to HEAD"))
                        .disabled(busy)
                        .on_click(self.request(
                            json!({"action":"list","path":b.directory,"reopen":b.file}),
                            cx,
                        )),
                )
            })
            .child(
                div()
                    .font(mono(cx))
                    .text_size(text(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.info)
                    .child(b.revision_label(cx)),
            )
            .child(
                glyph(
                    p,
                    "svn-refresh",
                    "app-refresh",
                    tr(zh, "刷新", "Refresh"),
                    false,
                )
                .size(unit(28.))
                .disabled(busy)
                .on_click(self.cmd("list", "", cx)),
            );
        let widths = if table > 640. {
            [76., 108., 84., 132.]
        } else if table > 485. {
            [66., 86., 74., 0.]
        } else {
            [64., 0., 76., 0.]
        };
        let columns = |cell: Div, fields: [String; 4]| {
            row()
                .w_full()
                .flex_none()
                .gap(unit(10.))
                .px(unit(18.))
                .text_color(p.muted)
                .text_size(text(12.))
                .child(cell.flex_1())
                .children(
                    widths
                        .into_iter()
                        .zip(fields)
                        .filter(|(width, _)| *width > 0.)
                        .map(|(width, value)| ellipsis(value).w(unit(width)).flex_none()),
                )
        };
        let head = columns(
            div().child(tr(zh, "名称", "Name")),
            [
                tr(zh, "版本", "Revision"),
                tr(zh, "作者", "Author"),
                tr(zh, "大小", "Size"),
                tr(zh, "修改时间", "Modified"),
            ]
            .map(str::to_owned),
        )
        .h(unit(30.))
        .bg(p.chip)
        .font_weight(FontWeight::MEDIUM)
        .border_b(unit(1.))
        .border_color(p.border);
        let mut rows = column()
            .flex_1()
            .overflow_y_scrollbar()
            .id(format!("svn-files-{}", b.directory));
        for (i, r) in b.entries.iter().enumerate() {
            let filename = string(&r["name"]);
            let folder = r["kind"] == "dir";
            let path = if b.directory.is_empty() {
                filename.to_owned()
            } else {
                format!("{}/{filename}", b.directory)
            };
            let req = json!({"action":if folder{"list"}else{"cat"},"path":path,"revision":rev});
            let file = row()
                .gap(unit(9.))
                .text_color(p.text)
                .text_size(text(13.))
                .child(p.file_icon(filename, folder, false, 15.))
                .child(ellipsis(filename.to_owned()));
            rows = rows.child(
                columns(
                    file,
                    [
                        format!("r{}", r["revision"]),
                        author(r).to_owned(),
                        crate::library::transfer_bytes(&r["size"]).unwrap_or_else(|| "—".into()),
                        date(&r["date"]),
                    ],
                )
                .id(("svn-entry", i))
                .h(unit(36.))
                .cursor_pointer()
                .hover(move |s| s.bg(p.hover))
                .when(path == b.file, |d| d.bg(p.accent_muted))
                .on_click(self.request(req, cx)),
            )
        }
        let idle = !busy && b.error.is_none();
        if b.entries.is_empty() && idle {
            rows = rows.child(empty(p).child(tr(zh, "此目录为空", "This directory is empty")))
        }
        let external = b.preview["external"] == true;
        let preview = b.preview["output"].as_str().or(external.then_some(""));
        let history = tr(zh, "提交历史", "History");
        let show = tr(zh, "文件预览", "Preview");
        let side = toolbar()
            .child(icon(
                if preview.is_some() {
                    "app-eye"
                } else {
                    "app-history"
                },
                16.,
                p.text,
            ))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if preview.is_some() { show } else { history }),
            )
            .child(
                ellipsis(selected.to_owned())
                    .flex_1()
                    .text_size(text(12.))
                    .text_color(p.muted),
            )
            .when(!b.file.is_empty(), |d| {
                d.child(if preview.is_some() {
                    p.action_button("svn-show-history")
                        .compact_label(history)
                        .on_click(self.edit(cx, |b, _| b.preview = Value::Null))
                } else {
                    p.action_button("svn-show-file")
                        .compact_label(show)
                        .on_click(self.request(
                            json!({"action":"cat","path":b.file,"revision":rev,"previewOnly":true}),
                            cx,
                        ))
                })
            });
        let mut content = column()
            .flex_1()
            .overflow_y_scrollbar()
            .id(format!("svn-preview-{path}-{}", preview.is_some()));
        if external {
            content = content.child(empty(p).child(tr(
                zh,
                "双击文件，用默认应用打开只读副本。",
                "Double-click the file to open a read-only copy in the default app.",
            )));
        } else if let Some(output) = preview {
            content = content.child(
                div()
                    .font(mono(cx))
                    .text_size(text(12.))
                    .line_height(text(19.8))
                    .px(unit(16.))
                    .py(unit(14.))
                    .child(output.to_owned()),
            );
        } else {
            for (i, r) in b.logs.iter().enumerate() {
                let message = string(&r["message"]);
                let req = json!({"action":"list","path":b.directory,"revision":r["revision"],"reopen":b.file});
                content = content.child(
                    column()
                        .id(("svn-log", i))
                        .flex_none()
                        .gap(unit(3.))
                        .px(unit(12.))
                        .py(unit(8.))
                        .border_b(unit(1.))
                        .border_color(p.border)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover))
                        .on_click(self.request(req, cx))
                        .child(
                            row()
                                .text_color(p.muted)
                                .text_size(text(12.))
                                .line_height(text(16.8))
                                .gap(unit(10.))
                                .child(
                                    div()
                                        .font(mono(cx))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.info)
                                        .child(format!("r{}", r["revision"])),
                                )
                                .child(ellipsis(author(r).to_owned()).flex_1())
                                .child(date(&r["date"])),
                        )
                        .child(
                            div().line_height(text(18.2)).child(
                                if message.is_empty() {
                                    tr(zh, "无提交说明", "No commit message")
                                } else {
                                    message
                                }
                                .to_owned(),
                            ),
                        ),
                );
            }
            if b.logs.is_empty() && idle {
                content =
                    content.child(empty(p).child(tr(zh, "暂无提交记录", "No revision history")))
            }
            if b.more {
                content = content.child(
                    p.action_button("svn-older")
                        .panel_label(tr(zh, "更早的提交", "Older revisions"))
                        .disabled(busy)
                        .on_click(self.cmd("more", "", cx)),
                )
            }
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(!wide, |d| d.flex_col())
            .child(
                column()
                    .flex_1()
                    .overflow_hidden()
                    .child(top)
                    .child(head)
                    .child(rows),
            )
            .child(
                column()
                    .flex_none()
                    .when_else(
                        wide,
                        |d| d.w(unit(sidebar)).border_l(unit(1.)),
                        |d| d.h(relative(0.4)).border_t(unit(1.)),
                    )
                    .border_color(p.border)
                    .child(side)
                    .child(content),
            )
    }
}

fn author(r: &Value) -> &str {
    r["author"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("—")
}

impl Workspace {
    pub(in crate::session) fn svn_disconnected(&self, id: &str, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tab = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .unwrap_or(&Value::Null);
        let name = self
            .store
            .profiles
            .iter()
            .find(|r| r["id"] == tab["profileId"])
            .map(|profile| string(&profile["name"]))
            .unwrap_or("SVN");
        let summary = string(&self.sessions.snapshot["sessions"][id]["summary"]);
        let missing = crate::editor::svn_cli::is_missing(summary);
        let key = id.to_owned();
        empty(p)
            .flex_1()
            .bg(p.panel)
            .child(icon("app-svn", 28., p.faint))
            .child(
                div()
                    .text_color(p.text)
                    .text_size(text(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.to_owned()),
            )
            .when_else(
                tab["status"] == "connecting",
                |d| d.child(tr(zh, "连接中", "Connecting")),
                |d| {
                    d.when_else(
                        missing,
                        |d| {
                            d.child(crate::editor::svn_cli::Installer {
                                runtime: self.store.runtime.handle().clone(),
                                palette: p,
                                zh,
                                missing: true,
                            })
                        },
                        |d| {
                            d.child(
                                div()
                                    .id("svn-connection-failure")
                                    .role(Role::Alert)
                                    .child(crate::editor::localize_connection_error(summary, zh)),
                            )
                        },
                    )
                    .child(
                        p.action_button("svn-reconnect")
                            .border_color(p.secondary_border())
                            .panel_label(tr(zh, "重连", "Reconnect"))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if ws.sessions.active.as_deref() == Some(key.as_str())
                                    && ws.sessions.tabs.iter().any(|t| {
                                        t["id"] == key
                                            && t["sessionType"] == "svn"
                                            && t["status"] != "connected"
                                            && t["status"] != "connecting"
                                    })
                                {
                                    ws.snapshot_task(
                                        commands::app_reconnect_tab(
                                            ws.store.app.clone(),
                                            key.clone(),
                                        ),
                                        false,
                                        w,
                                        cx,
                                    )
                                }
                            })),
                    )
                },
            )
    }
}
