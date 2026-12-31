use super::*;

impl Panel<'_> {
    pub(super) fn source_header(
        &self,
        host: &str,
        profiles: &[Value],
        connected: bool,
        w: &Window,
        cx: &Context<Workspace>,
    ) -> Div {
        let Self {
            p, zh, b, editing, ..
        } = *self;
        let local = b.source == Source::Local;
        let git = b.kind == "git" && !b.root.is_empty();
        let mut header = row()
            .relative()
            .gap(unit(if self.width > 760. { 8. } else { 4. }))
            .flex_none()
            .min_h(unit(32.))
            .px(unit(10.))
            .py(unit(3.))
            .bg(p.toolbar)
            .border_b(unit(1.))
            .border_color(p.border)
            .when(self.width <= 760., |d| d.flex_wrap())
            .when(local, |d| {
                d.child(
                    tool(p, "vc-home")
                        .h(unit(24.))
                        .px(unit(7.))
                        .gap(unit(5.))
                        .text_size(text(12.))
                        .child(inherited_icon("app-home", 13.))
                        .sized_label(
                            crate::ui::button::Size::Panel,
                            tr(zh, "回到首页", "Back to Home"),
                        )
                        .on_click(cx.listener(|ws, _, _, cx| ws.navigate(Page::Overview, cx))),
                )
                .when(self.width > 470., |d| {
                    d.child(div().h(unit(14.)).w(unit(1.)).bg(p.border))
                })
            })
            .child(
                row()
                    .gap(unit(6.))
                    .text_size(text(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .when_else(
                        self.width <= 470.,
                        |d| d.flex_1(),
                        |d| d.max_w(relative(0.45)),
                    )
                    .child(icon(
                        if local {
                            "app-hard-drive"
                        } else {
                            "app-server"
                        },
                        15.,
                        p.text,
                    ))
                    .child(ellipsis(host.to_owned())),
            );
        let path_btn = |id: &'static str| {
            tool(p, id)
                .h(unit(20.))
                .px(unit(7.))
                .border(unit(1.))
                .border_color(transparent_black())
        };
        let id = self.key.to_owned();
        let actions = row()
            .flex_none()
            .gap(unit(2.))
            .h(unit(20.))
            .when(self.width > 470., |d| {
                d.pl(unit(4.)).border_l(unit(1.)).border_color(p.border)
            })
            .when(editing, |d| {
                d.child(
                    path_btn("vc-cancel")
                        .toolbar_label(tr(zh, "取消", "Cancel"))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if let Some(b) = ws.sessions.versions.get_mut(&id) {
                                b.path
                                    .update(cx, |s, cx| s.set_value(b.root.clone(), w, cx));
                                b.error = None;
                                cx.notify();
                            }
                        })),
                )
            })
            .when(local && !b.recent.is_empty(), |d| {
                let menu = b.recent_open.then(|| self.recent(true, cx));
                d.child(
                    gpui_kit::base::Popover::new("vc-recent-popup")
                        .anchor(Anchor::TopRight)
                        .offset(unit(4.))
                        .open(connected && b.recent_open)
                        .on_open_change(
                            self.edit(cx, move |b, open: &bool| b.recent_open = connected && *open),
                        )
                        .trigger_with(move |open, _, _| {
                            glyph(
                                p,
                                "vc-recent-open",
                                "app-history",
                                tr(zh, "常用路径", "Recent repositories"),
                                open,
                            )
                            .h(unit(20.))
                            .w(unit(28.))
                            .disabled(!connected)
                            .into_any_element()
                        })
                        .content(move |_, _, _| div().children(menu)),
                )
            })
            .when(local, |d| {
                d.child(
                    path_btn("vc-choose")
                        .child(inherited_icon("app-folder", 12.))
                        .toolbar_label(tr(zh, "选择目录", "Choose folder"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|ws, _, w, cx| ws.pick_copy("vc:0".into(), w, cx))),
                )
            })
            .child(
                path_btn("vc-open")
                    .bg(p.chip)
                    .border_color(p.border)
                    .text_color(p.text)
                    .when(editing, |btn| {
                        btn.primary().bg(p.accent).text_color(p.on_accent)
                    })
                    .toolbar_label(tr(zh, "打开", "Open"))
                    .disabled(!connected || self.busy || b.path.read(cx).value().is_empty())
                    .on_click(self.cmd("locate", "", cx)),
            );
        let focused = b.path.read(cx).focus_handle(cx).is_focused(w);
        let bar = p
            .input_surface(
                row()
                    .border(unit(1.))
                    .h(unit(26.))
                    .gap(unit(6.))
                    .pl(unit(8.))
                    .pr(unit(3.))
                    .rounded(unit(6.)),
                focused,
            )
            .when(self.width > 470., |d| d.flex_1())
            .when(self.width <= 470., |d| {
                d.w_full().px_0().border_0().bg(transparent_black())
            })
            .child(
                div()
                    .flex_none()
                    .text_color(p.faint)
                    .text_size(text(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(if git {
                        "Git"
                    } else if !b.root.is_empty() {
                        "SVN"
                    } else {
                        "Git / SVN"
                    }),
            )
            .child(
                div().flex_1().min_w_0().child(
                    compact_input(&b.path, p, w, cx, 22.)
                        .font(mono(cx))
                        .when(!focused, |d| d.text_color(p.muted))
                        .border_0()
                        .text_size(text(12.))
                        .disabled(!connected),
                ),
            )
            .child(actions);
        header = header.child(bar);
        if local && !git {
            let options = profiles
                .iter()
                .filter(|r| r["type"] == "svn")
                .map(|r| {
                    let name = string(&r["name"]);
                    let group = string(&r["group"]);
                    (
                        r["id"].clone(),
                        if group.is_empty() {
                            name.to_owned()
                        } else {
                            format!("{group} / {name}")
                        },
                    )
                })
                .collect::<Vec<_>>();
            header = header.child(
                row()
                    .gap(unit(6.))
                    .when(self.width <= 760., |d| d.w_full().justify_end())
                    .when(!options.is_empty(), |d| {
                        d.child(
                            div().w(unit(if zh { 104. } else { 145. })).child(
                                select(
                                    "vc-svn-profile",
                                    json!(tr(zh, "SVN 仓库", "SVN repository")),
                                    options,
                                    p,
                                    cx,
                                    |ws, id, w, cx| {
                                        if let Some(id) = id.as_str() {
                                            ws.open_profile(id.to_owned(), w, cx)
                                        }
                                    },
                                )
                                .pane(false),
                            ),
                        )
                    })
                    .child(
                        tool(p, "vc-new-svn")
                            .h(unit(28.))
                            .px(unit(12.))
                            .gap(unit(6.))
                            .child(inherited_icon("app-plus", 13.))
                            .toolbar_label(tr(zh, "新建 SVN 仓库连接", "New SVN connection"))
                            .on_click(cx.listener(|ws, _, w, cx| ws.create_svn(w, cx))),
                    ),
            );
        }
        header
    }

    pub(super) fn welcome(&self, w: &Window, cx: &Context<Workspace>) -> Div {
        let Self { p, zh, b, .. } = *self;
        let local = b.source == Source::Local;
        let hint = if local {
            tr(
                zh,
                "选择本机目录，或从 SSH 文件面板打开服务器上的仓库。",
                "Choose a local folder or open a server repository from the SSH file panel.",
            )
        } else {
            tr(
                zh,
                "输入当前 SSH 服务器上的绝对路径，按回车打开。",
                "Enter an absolute path on this SSH server and press Enter.",
            )
        };
        let title = tr(
            zh,
            "打开 Git 仓库或 SVN 工作副本",
            "Open a Git repository or SVN working copy",
        );
        let logo = row()
            .size(unit(48.))
            .justify_center()
            .bg(p.chip)
            .rounded(unit(12.))
            .border(unit(1.))
            .border_color(p.border)
            .child(icon("app-svn", 24., p.muted));
        empty(p)
            .flex_1()
            .gap(unit(8.))
            .child(logo)
            .child(
                div()
                    .text_color(p.text)
                    .text_size(text(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .max_w(unit(420.))
                    .text_size(text(12.))
                    .line_height(text(18.))
                    .child(hint),
            )
            .when(local, |d| {
                let button = p
                    .panel_button("vc-welcome-select", zh, w)
                    .primary()
                    .text_color(p.on_accent)
                    .panel_label(tr(zh, "选择目录", "Choose folder"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|ws, _, w, cx| ws.pick_copy("vc:0".into(), w, cx)));
                d.child(button)
                    .when(!b.recent.is_empty(), |d| d.child(self.recent(false, cx)))
            })
    }

    pub(super) fn recent(&self, popup: bool, cx: &Context<Workspace>) -> impl IntoElement + use<> {
        let Self { p, b, zh, .. } = *self;
        let mut list = column()
            .max_h(unit(if popup { 300. } else { 240. }))
            .overflow_y_scrollbar()
            .id(if popup {
                "vc-popover-list"
            } else {
                "vc-recent-list"
            })
            .p(unit(4.));
        for (i, r) in b.recent.iter().enumerate() {
            let path = string(&r["path"]).to_owned();
            let name = path
                .rsplit(['/', '\\'])
                .find(|s| !s.is_empty())
                .unwrap_or(&path)
                .to_owned();
            let pinned = r["pinned"] == true;
            let action = |pin: bool, label| {
                div()
                    .when(!pin || !pinned, |d| {
                        d.invisible().group_hover("vc-recent-row", |d| d.visible())
                    })
                    .child(
                        glyph(
                            p,
                            format!("vc-recent-{pin}-{i}"),
                            if pin { "app-star" } else { "app-close" },
                            label,
                            false,
                        )
                        .w(unit(22.))
                        .when(pin && pinned, |d| d.text_color(p.warning))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if let Some(b) = ws.sessions.versions.get_mut("vc:0")
                                && i < b.recent.len()
                            {
                                if pin {
                                    b.recent[i]["pinned"] = (!pinned).into()
                                } else {
                                    b.recent.remove(i);
                                }
                                b.recent_open = popup && !b.recent.is_empty();
                                b.save_recent(&ws.store.app);
                                cx.notify();
                            }
                        })),
                    )
            };
            list = list.child(
                row()
                    .group("vc-recent-row")
                    .flex_none()
                    .h(unit(40.))
                    .gap(unit(4.))
                    .rounded(unit(4.))
                    .pl(unit(6.))
                    .pr(unit(4.))
                    .hover(move |s| s.bg(p.hover))
                    .when(path == b.root, |d| d.bg(p.accent_muted))
                    .child(
                        row()
                            .id(("vc-recent-item", i))
                            .role(Role::Button)
                            .aria_label(path.clone())
                            .aria_selected(path == b.root)
                            .tab_index(0)
                            .flex_1()
                            .h_full()
                            .gap(unit(8.))
                            .cursor_pointer()
                            .child(
                                div()
                                    .text_size(text(10.))
                                    .font(mono(cx))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .min_w(unit(30.))
                                    .line_height(text(14.))
                                    .text_center()
                                    .py(unit(1.))
                                    .px(unit(5.))
                                    .rounded(unit(3.))
                                    .bg(p.chip)
                                    .text_color(if path == b.root { p.highlight } else { p.muted })
                                    .child(if r["kind"] == "git" { "Git" } else { "SVN" }),
                            )
                            .child(
                                column()
                                    .flex_1()
                                    .text_left()
                                    .text_size(text(12.))
                                    .text_color(p.text)
                                    .gap(unit(1.))
                                    .line_height(text(16.8))
                                    .child(ellipsis(name).font_weight(FontWeight::MEDIUM))
                                    .child(
                                        ellipsis(path.clone())
                                            .line_height(text(15.4))
                                            .font(mono(cx))
                                            .text_color(p.faint)
                                            .text_size(text(11.)),
                                    ),
                            )
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if let Some(b) = ws.sessions.versions.get_mut("vc:0") {
                                    b.recent_open = false;
                                }
                                ws.open_version(None, path.clone(), w, cx);
                            })),
                    )
                    .child(action(
                        true,
                        if pinned {
                            tr(zh, "取消置顶", "Unpin repository")
                        } else {
                            tr(zh, "置顶常用路径", "Pin repository")
                        },
                    ))
                    .child(action(false, tr(zh, "从记录中移除", "Remove from recent"))),
            );
        }
        column()
            .id(if popup { "vc-popover" } else { "vc-card" })
            .test_support()
            .max_w_full()
            .border(unit(1.))
            .border_color(p.border)
            .rounded(unit(6.))
            .overflow_hidden()
            .text_color(p.muted)
            .when(!popup, |d| d.bg(p.card).mt(unit(10.)).w(unit(520.)))
            .when(popup, |d| {
                d.w(unit((self.width - 16.).clamp(0., 360.)))
                    .bg(p.modal)
                    .border_color(p.border_default)
                    .shadow_lg()
            })
            .child(
                row()
                    .flex_none()
                    .h(unit(28.))
                    .gap(unit(6.))
                    .bg(p.panel)
                    .border_b(unit(1.))
                    .border_color(p.border)
                    .px(unit(10.))
                    .text_size(text(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon("app-history", 13., p.muted))
                    .child(div().flex_1().text_left().child(tr(
                        zh,
                        "常用路径",
                        "Recent repositories",
                    )))
                    .child(badge(p, b.recent.len(), false)),
            )
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn recent_repositories_open_from_the_path_bar_and_close_with_escape(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.navigate(crate::Page::VersionControl(0), cx);
                ws.init_version(0, String::new(), w, cx);
                let b = ws.sessions.versions.get_mut("vc:0").unwrap();
                b.recent = vec![serde_json::json!({"path":"/work","kind":"git"})];
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("vc-card").is_some());
            w.click("vc-recent-open", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("vc-popover").is_some());
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(w.try_find("vc-popover").is_none());
            assert!(w.try_find("vc-card").is_some());
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
