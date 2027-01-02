use super::{Operation, Panel, Side, Side::*, View, icon, model::Filter, tr};
use crate::ui::PanelButton as _;
use crate::ui::{file_field::FileField, unit};
use gpui_kit::{
    Context, Div, FontWeight, KeyDownEvent, Role, Styled, TestSupportExt,
    component::{Sizable, button::ButtonVariants},
    div,
    prelude::*,
};

impl Panel {
    pub(super) fn toolbar(&self, width: f32, left: f32, terminal: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let narrow = width < 720.;
        let mut tabs = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .pl(unit(if narrow { 4. } else { 14. }))
            .gap(unit(if narrow { 2. } else { 16. }))
            .when(!narrow, |d| d.w(unit(left + 6.)));
        for (tab, id, title) in [
            (View::Files, "file-tab-files", tr(zh, "文件", "Files")),
            (
                View::Commands,
                "file-tab-commands",
                tr(zh, "命令", "Commands"),
            ),
            (View::Tunnels, "file-tab-tunnels", tr(zh, "隧道", "Tunnels")),
        ] {
            if tab == View::Commands && !self.ssh || tab == View::Tunnels && !self.can_tunnel {
                continue;
            }
            let active = self.view == tab;
            tabs = tabs.child(
                div()
                    .id(id)
                    .role(Role::Tab)
                    .aria_label(title)
                    .tab_index(0)
                    .aria_selected(active)
                    .h(unit(22.))
                    .min_w(unit(if narrow { 32. } else { 44. }))
                    .px(unit(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(unit(5.))
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { p.text } else { p.muted })
                    .when(active, |d| d.bg(p.hover))
                    .hover(|s| s.bg(p.hover).text_color(p.text))
                    .focus_visible(|s| s.bg(p.active))
                    .cursor_pointer()
                    .child(title)
                    .on_click(cx.listener(move |panel, _, w, cx| panel.switch(tab, w, cx)))
                    .test_support(),
            );
        }
        let (hint, color) = if self.busy {
            (tr(zh, "正在处理…", "Working…").to_owned(), p.highlight)
        } else if let Some(feedback) = self.feedback.as_ref() {
            match feedback {
                Ok(ok) => (ok.clone(), p.success),
                Err(err) => (err.clone(), p.danger),
            }
        } else {
            (
                match self.view {
                    View::Commands => tr(zh, "命令预览", "Command preview").into(),
                    View::Tunnels => tr(
                        zh,
                        "当前 SSH 工作区的运行时隧道",
                        "Runtime tunnels for the current SSH workspace",
                    )
                    .into(),
                    _ => self.remote.path.clone(),
                },
                if self.view == View::Files {
                    p.text
                } else {
                    p.muted
                },
            )
        };
        let text = hint.clone();
        let mut bar = div()
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .bg(p.sidebar)
            .h(unit(25.))
            .border_b_1()
            .border_color(p.border)
            .when(terminal, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(unit(1.))
                        .bg(p.workspace_divider()),
                )
            })
            .gap(unit(if narrow { 3. } else { 16. }))
            .child(tabs)
            .child(
                div()
                    .id("file-current-path")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(22.))
                    .child(text)
                    .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx)),
            );
        if self.view != View::Files {
            if self.view == View::Commands {
                bar =
                    bar.child(
                        p.action_button("files-command-manager")
                            .xsmall()
                            .ghost()
                            .text_color(p.muted)
                            .mr(unit(12.))
                            .toolbar_label(tr(zh, "命令管理器", "Command manager"))
                            .on_click(cx.listener(|panel, _, _, cx| {
                                panel.navigate(crate::Page::Commands, cx)
                            })),
                    );
            }
            return bar;
        }
        let disabled = !self.available(Remote);
        let chosen = self.remote.picked();
        let tool = |id: &'static str, glyph: &'static str, title: &'static str, off: bool| {
            div()
                .id(id)
                .tab_index(0)
                .role(Role::Button)
                .aria_label(title)
                .h(unit(22.))
                .w(unit(24.))
                .flex_shrink_0()
                .rounded(unit(5.))
                .flex()
                .items_center()
                .justify_center()
                .when(off, |d| d.opacity(0.58))
                .when(!off, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.bg(p.hover))
                        .focus_visible(|s| s.bg(p.active))
                })
                .child(icon(glyph, 14., p.muted))
                .tooltip(move |w, cx| crate::ui::compact_tip(title, w, cx))
                .test_support()
        };
        let mut buttons = div()
            .flex()
            .items_center()
            .pr(unit(if narrow { 4. } else { 12. }))
            .gap(unit(2.))
            .flex_shrink_0()
            .text_color(p.muted)
            .text_size(crate::ui::text(11.))
            .font_weight(FontWeight::MEDIUM)
            .child(
                tool(
                    "remote-refresh",
                    "app-refresh",
                    tr(zh, "刷新", "Refresh"),
                    disabled,
                )
                .when(!disabled, |d| {
                    d.on_click(cx.listener(|panel, _, w, cx| {
                        panel.column_widths.values = None;
                        panel.commit_columns(cx);
                        panel.clipboard = None;
                        if !panel.tree_mode {
                            panel.open_path(Local, panel.local.path.clone(), w, cx);
                        }
                        panel.open_path(Remote, panel.remote.path.clone(), w, cx);
                        panel.refreshing = panel.local.loading || panel.opening_remote;
                    }))
                }),
            )
            .when_some(self.version_available, |tools, available| {
                let disabled = disabled || !available;
                tools.child(
                    tool(
                        "remote-version",
                        "app-svn",
                        tr(zh, "版本控制", "Version control"),
                        disabled,
                    )
                    .when(!disabled, |d| {
                        d.on_click(cx.listener(|panel, _, w, cx| {
                            let _ = panel.owner.update(cx, |ws, cx| {
                                ws.open_version(
                                    Some(panel.id.clone()),
                                    panel.remote.path.clone(),
                                    w,
                                    cx,
                                )
                            });
                        }))
                    }),
                )
            })
            .child(
                tool(
                    "remote-transfers",
                    "app-transfer",
                    tr(zh, "文件传输", "Transfers"),
                    false,
                )
                .when(!narrow, |d| {
                    d.w_auto()
                        .px(unit(7.))
                        .gap(unit(6.))
                        .child(tr(zh, "文件传输", "Transfers"))
                })
                .on_click(cx.listener(|panel, _, _, cx| {
                    let _ = panel
                        .owner
                        .update(cx, |ws, cx| ws.open_tool_tab(crate::Page::Transfers, cx));
                })),
            );
        let tree = self.tree_mode;
        let modes = [
            (false, tr(zh, "本地文件", "Local files")),
            (true, tr(zh, "远程目录树", "Remote directory tree")),
        ];
        buttons = buttons.child(
            div()
                .flex_none()
                .w(unit(if width >= 545. {
                    if zh {
                        if tree { 104. } else { 92. }
                    } else if tree {
                        158.
                    } else {
                        108.
                    }
                } else {
                    32.
                }))
                .child(
                    crate::ui::select::select(
                        "file-pane-mode",
                        tree.into(),
                        modes
                            .into_iter()
                            .map(|(value, label)| (value.into(), label.into()))
                            .collect(),
                        p,
                        cx,
                        |panel, value, w, cx| {
                            let Some(tree) = value.as_bool() else { return };
                            if panel.busy || panel.tree_mode == tree {
                                return;
                            }
                            panel.active = Remote;
                            if !panel.profile.is_empty() {
                                panel.run(Operation::TreeMode(tree), w, cx);
                            } else {
                                panel.tree_mode = tree;
                            }
                            cx.notify();
                        },
                    )
                    .pane(self.busy),
                ),
        );
        if self.ssh {
            let root = self.root;
            let title = if root {
                self.user.clone()
            } else {
                "user".to_string()
            };
            buttons = buttons.child(
                div()
                    .id("file-access")
                    .role(Role::Button)
                    .tab_index(0)
                    .aria_selected(root)
                    .aria_label(title.clone())
                    .px(unit(7.))
                    .min_w(unit(38.))
                    .h(unit(22.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .rounded(unit(5.))
                    .border_1()
                    .border_color(if root { p.highlight } else { p.border })
                    .bg(if root { p.active } else { p.input })
                    .child(title)
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(p.hover))
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                if root {
                                    panel.run(Operation::Access(false), w, cx);
                                } else {
                                    panel.request_root(w, cx);
                                }
                            }))
                    })
                    .test_support(),
            );
        }
        let preview = chosen.len() == 1 && !chosen[0].folder && !disabled;
        let download = !chosen.is_empty() && !disabled;
        buttons = buttons
            .child(
                tool(
                    "remote-preview",
                    "app-eye",
                    tr(zh, "预览 / 编辑远程文件", "Preview or edit file"),
                    !preview,
                )
                .when(preview, |d| {
                    d.on_click(cx.listener(|panel, _, w, cx| {
                        if let Some(row) = panel.remote.picked().into_iter().next() {
                            panel.run(Operation::Read(Remote, row), w, cx);
                        }
                    }))
                }),
            )
            .child(
                tool(
                    "remote-download",
                    "app-download",
                    tr(zh, "下载到…", "Download to…"),
                    !download,
                )
                .when(download, |d| {
                    d.on_click(cx.listener(|panel, _, w, cx| panel.pick(Remote, w, cx)))
                }),
            )
            .child(
                tool(
                    "remote-upload",
                    "app-upload",
                    tr(zh, "上传", "Upload"),
                    disabled,
                )
                .when(!disabled, |d| {
                    d.on_click(cx.listener(|panel, _, w, cx| panel.pick(Local, w, cx)))
                }),
            );
        bar.child(buttons)
    }
    pub(super) fn header(&self, side: Side, width: f32, cx: &Context<Self>) -> Div {
        let pane = &self[side];
        let p = self.palette;
        let zh = self.zh;
        let label = if side == Local {
            tr(zh, "本地", "Local")
        } else {
            tr(zh, "远程", "Remote")
        };
        let disabled = side == Remote && self.remote_state.is_some();
        let mut path = div()
            .flex()
            .min_w_0()
            .h(unit(24.))
            .items_center()
            .gap(unit(if side == Remote { 6. } else { 4. }))
            .pl(unit(8.))
            .pr(unit(if side == Remote { 8. } else { 7. }))
            .bg(p.card)
            .border_b_1()
            .border_color(p.border)
            .text_color(p.faint)
            .text_size(crate::ui::text(11.))
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(FileField::path(
                side.name(),
                &pane.path_input,
                label,
                p,
                disabled,
                div()
                    .font_family(if cfg!(windows) {
                        "Consolas"
                    } else {
                        "JetBrains Mono"
                    })
                    .capture_key_down(cx.listener(move |panel, event: &KeyDownEvent, w, cx| {
                        if event.keystroke.key == "escape" {
                            panel.reset_input(side, w, cx);
                            panel.focus.focus(w, cx);
                            cx.stop_propagation();
                        }
                    })),
            ))
            .child(self.bookmark_button(side, cx));
        if side == Remote {
            if self.ssh && width > 340. {
                let enabled = self.follow;
                let title = tr(zh, "跟随终端", "Follow shell");
                path = path.child(
                    div()
                        .id("remote-follow")
                        .aria_selected(enabled)
                        .role(Role::Button)
                        .tab_index(0)
                        .aria_label(title)
                        .h(unit(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(unit(66.))
                        .px(unit(8.))
                        .ml(unit(-3.))
                        .bg(p.input)
                        .text_color(if enabled { p.highlight } else { p.faint })
                        .border_1()
                        .border_color(if enabled { p.highlight } else { p.border })
                        .rounded(unit(4.))
                        .child(title)
                        .when(!disabled, |d| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(p.hover))
                                .on_click(cx.listener(move |panel, _, w, cx| {
                                    panel.run(Operation::Follow(!enabled), w, cx)
                                }))
                        })
                        .test_support(),
                );
            }
            if width > 430. && self.capabilities["protocol"].is_string() {
                path = path.child(super::capabilities::popover(
                    self.capabilities.clone(),
                    self.panel_height,
                    p,
                    zh,
                ));
            }
            if width > 640. {
                path = path.child(
                    div()
                        .max_w(unit(width * 0.34))
                        .truncate()
                        .text_size(crate::ui::text(12.))
                        .child(if disabled {
                            self.remote_state.clone().unwrap_or_default()
                        } else {
                            tr(
                                zh,
                                "拖拽本机文件到这里上传到远程目录",
                                "Drop local files here to upload",
                            )
                            .to_owned()
                        }),
                );
            }
        }
        let filter = FilterBar {
            id: side.name(),
            p,
            zh,
            disabled,
            transfer: false,
        }
        .render(pane, cx, move |panel| &mut panel[side]);
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_w_0()
            .child(path)
            .child(filter)
    }
}

pub(super) struct FilterBar {
    pub id: &'static str,
    pub p: crate::Palette,
    pub zh: bool,
    pub disabled: bool,
    pub transfer: bool,
}
impl FilterBar {
    pub fn render<T: 'static>(
        self,
        pane: &super::Pane,
        cx: &Context<T>,
        target: impl Fn(&mut T) -> &mut super::Pane + Copy + 'static,
    ) -> Div {
        let Self {
            id,
            p,
            zh,
            disabled,
            transfer,
        } = self;
        let mut filter = div()
            .flex()
            .items_center()
            .h(unit(if transfer { 28. } else { 24. }))
            .flex_shrink_0()
            .min_w_0()
            .px(unit(8.))
            .gap(unit(6.))
            .bg(if transfer { p.card } else { p.bg })
            .border_b_1()
            .border_color(p.border)
            .child(FileField::filter(id, &pane.filter_input, zh, p, disabled));
        if !pane.query.trim().is_empty() {
            let count = pane.visible_entries().filter(|e| e.regular()).count();
            let total = pane.items.iter().filter(|e| e.regular()).count();
            filter = filter.child(
                div()
                    .text_color(p.faint)
                    .text_size(crate::ui::text(10.))
                    .child(format!("{count}/{total}")),
            );
        }
        let mut modes = div()
            .flex()
            .flex_shrink_0()
            .p(unit(1.))
            .gap(unit(2.))
            .rounded(unit(4.))
            .bg(p.hover);
        for (mode, label) in [
            (Filter::Text, "Aa"),
            (Filter::Glob, "*?"),
            (Filter::Regex, ".*"),
        ] {
            let active = pane.filter == mode;
            modes = modes.child(
                div()
                    .id(format!("{}-filter-{label}", id))
                    .role(Role::Button)
                    .tab_index(0)
                    .aria_label(label)
                    .aria_selected(active)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(unit(3.))
                    .w(unit(21.))
                    .h(unit(16.))
                    .text_size(crate::ui::text(10.))
                    .line_height(crate::ui::text(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(active, |d| d.bg(p.card))
                    .text_color(if active { p.text } else { p.faint })
                    .child(label)
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.text_color(p.text))
                            .on_click(cx.listener(move |view, _, w, cx| {
                                let pane = target(view);
                                pane.filter = mode;
                                pane.rebuild();
                                pane.scroll
                                    .0
                                    .borrow()
                                    .base_handle
                                    .set_offset(Default::default());
                                pane.filter_input.update(cx, |input, cx| {
                                    input.set_placeholder(mode.placeholder(zh), w, cx)
                                });
                                cx.notify();
                            }))
                    })
                    .test_support(),
            );
        }
        filter.child(modes)
    }
}
