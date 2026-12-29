use super::{Operation, Panel, Side, Side::*, View, icon, model::Filter, tr};
use gpui_kit::{
    Context, Div, FontWeight, KeyDownEvent, Role, Styled, TestSupportExt, Window,
    component::{
        Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::Input,
        menu::{DropdownMenu, PopupMenuItem},
        tooltip::Tooltip,
    },
    div,
    prelude::*,
    px,
};
use serde_json::Value;

impl Panel {
    pub(super) fn toolbar(&self, width: f32, left: f32, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let narrow = width < 720.;
        let mut tabs = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .pl(px(if narrow { 4. } else { 14. }))
            .gap(px(if narrow { 2. } else { 16. }))
            .when(!narrow, |d| d.w(px(left + 6.)));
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
                    .h(px(22.))
                    .min_w(px(if narrow { 32. } else { 44. }))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .text_size(px(12.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { p.text } else { p.muted })
                    .when(active, |d| d.bg(p.hover))
                    .hover(|s| s.bg(p.hover).text_color(p.text))
                    .focus_visible(|s| s.bg(p.active))
                    .cursor_pointer()
                    .child(title)
                    .on_click(cx.listener(move |panel, _, _, cx| panel.switch(tab, cx)))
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
                    View::Tunnels => tr(zh, "会话隧道", "Session tunnels").into(),
                    _ => self.remote.path.clone(),
                },
                p.text,
            )
        };
        let text = hint.clone();
        let mut bar = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .bg(p.sidebar)
            .h(px(25.))
            .gap(px(if narrow { 3. } else { 16. }))
            .child(tabs)
            .child(
                div()
                    .id("file-current-path")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .text_size(px(12.))
                    .line_height(px(22.))
                    .child(text)
                    .tooltip(move |w, cx| Tooltip::new(hint.clone()).build(w, cx)),
            );
        if self.view != View::Files {
            if self.view == View::Commands {
                bar =
                    bar.child(
                        Button::new("files-command-manager")
                            .xsmall()
                            .ghost()
                            .label(tr(zh, "命令管理器", "Command manager"))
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
                .h(px(22.))
                .w(px(24.))
                .flex_shrink_0()
                .rounded(px(5.))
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
                .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
                .test_support()
        };
        let mut buttons = div()
            .flex()
            .items_center()
            .pr(px(if narrow { 4. } else { 12. }))
            .gap(px(2.))
            .flex_shrink_0()
            .text_color(p.muted)
            .text_size(px(11.))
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
                        panel.column_widths = None;
                        if !panel.tree_mode {
                            panel.open_path(Local, panel.local.path.clone(), w, cx);
                        }
                        panel.open_path(Remote, panel.remote.path.clone(), w, cx);
                    }))
                }),
            )
            .child(
                tool(
                    "remote-transfers",
                    "app-transfer",
                    tr(zh, "文件传输", "Transfers"),
                    false,
                )
                .when(!narrow, |d| {
                    d.w_auto()
                        .px(px(7.))
                        .gap(px(6.))
                        .child(tr(zh, "文件传输", "Transfers"))
                })
                .on_click(
                    cx.listener(|panel, _, _, cx| panel.navigate(crate::Page::Transfers, cx)),
                ),
            );
        let tree = self.tree_mode;
        let view = cx.weak_entity();
        let modes = [
            tr(zh, "本地文件", "Local files"),
            tr(zh, "远程目录树", "Remote directory tree"),
        ];
        buttons = buttons.child(
            Button::new("file-pane-mode")
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(p.faint)
                        .hover(p.hover),
                )
                .h(px(22.))
                .px(px(8.))
                .gap(px(2.))
                .rounded(px(4.))
                .border_1()
                .border_color(p.border)
                .bg(p.input)
                .accessibility_label(tr(zh, "文件区域左侧显示", "File panel left side"))
                .when(width >= 545., |b| {
                    b.child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .child(modes[usize::from(tree)]),
                    )
                })
                .child(icon("app-chevron-down", 12., p.muted))
                .dropdown_menu(move |mut menu, _, _| {
                    for (i, label) in modes.iter().enumerate() {
                        let view = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(*label)
                                .checked(tree == (i == 1))
                                .on_click(move |_, w, cx| {
                                    let _ = view.update(cx, |panel, cx| {
                                        panel.tree_mode = i == 1;
                                        panel.active = Remote;
                                        if !panel.profile.is_empty() {
                                            panel.run(Operation::TreeMode(panel.tree_mode), w, cx);
                                        }
                                        cx.notify()
                                    });
                                }),
                        );
                    }
                    menu
                }),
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
                    .px(px(7.))
                    .min_w(px(38.))
                    .h(px(22.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .rounded(px(5.))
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
                                    panel.confirm(
                                        tr(zh, "切换文件访问模式", "Change file access"),
                                        tr(
                                            zh,
                                            "以 root 身份浏览此会话的远程文件？",
                                            "Browse remote files as root for this session?",
                                        )
                                        .into(),
                                        Operation::Access(true),
                                        false,
                                        w,
                                        cx,
                                    );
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
            .h(px(24.))
            .items_center()
            .gap(px(if side == Remote { 6. } else { 4. }))
            .pl(px(8.))
            .pr(px(if side == Remote { 8. } else { 7. }))
            .bg(p.card)
            .border_b_1()
            .border_color(p.border)
            .text_color(p.faint)
            .text_size(px(11.))
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(cx.listener(move |panel, event: &KeyDownEvent, w, cx| {
                        if event.keystroke.key == "escape" {
                            panel.reset_input(side, w, cx);
                            panel.focus.focus(w, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        Styled::h(Input::new(&pane.path_input), px(22.))
                            .id(format!("{}-path", side.name()))
                            .aria_label(label)
                            .accessibility_id(format!("{}-path", side.name()))
                            .appearance(false)
                            .px(px(6.))
                            .disabled(disabled)
                            .text_size(px(12.))
                            .font_family(if cfg!(windows) {
                                "Consolas"
                            } else {
                                "JetBrains Mono"
                            })
                            .text_color(p.faint)
                            .rounded(px(4.)),
                    ),
            )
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
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(px(66.))
                        .px(px(8.))
                        .ml(px(-3.))
                        .bg(p.input)
                        .text_color(if enabled { p.highlight } else { p.faint })
                        .border_1()
                        .border_color(if enabled { p.highlight } else { p.border })
                        .rounded(px(4.))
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
            if width > 430.
                && let Some(proto) = self.capabilities["protocol"].as_str()
            {
                let version = &self.capabilities["protocolVersion"];
                let mut protocol = proto.to_ascii_uppercase();
                if !version.is_null() {
                    protocol.push(' ');
                    protocol.push_str(version.as_str().unwrap_or(&version.to_string()));
                }
                let details = self.capabilities.clone();
                path = path.child(
                    div()
                        .id("remote-capabilities")
                        .role(Role::Button)
                        .tab_index(0)
                        .aria_label(protocol.clone())
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(7.))
                        .ml(px(-3.))
                        .cursor_pointer()
                        .border_1()
                        .border_color(p.border)
                        .rounded(px(4.))
                        .bg(p.input)
                        .hover(|s| s.bg(p.hover))
                        .child(icon("app-server", 13., p.faint))
                        .child(protocol)
                        .child(icon("app-chevron-down", 11., p.faint))
                        .on_click(move |_, w, cx| capabilities(&details, zh, w, cx)),
                );
            }
            if width > 760. {
                path = path.child(
                    div()
                        .max_w(px(width * 0.32))
                        .truncate()
                        .text_size(px(12.))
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
        let mut filter = div()
            .flex()
            .items_center()
            .h(px(24.))
            .min_w_0()
            .px(px(8.))
            .gap(px(6.))
            .bg(p.bg)
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(7.))
                    .flex_1()
                    .min_w_0()
                    .child(icon("app-search", 13., p.faint).flex_shrink_0())
                    .child(
                        div().flex_1().min_w_0().child(
                            Styled::h(Input::new(&pane.filter_input), px(20.))
                                .id(format!("{}-filter", side.name()))
                                .accessibility_id(format!("{}-filter", side.name()))
                                .aria_label(tr(zh, "筛选文件", "Filter files"))
                                .appearance(false)
                                .cleanable(true)
                                .disabled(disabled)
                                .px(px(2.))
                                .text_size(px(11.))
                                .line_height(px(13.)),
                        ),
                    ),
            );
        if !pane.query.trim().is_empty() {
            let count = pane.visible_entries().filter(|e| e.regular()).count();
            let total = pane.items.iter().filter(|e| e.regular()).count();
            filter = filter.child(
                div()
                    .text_color(p.faint)
                    .text_size(px(10.))
                    .child(format!("{count}/{total}")),
            );
        }
        let mut modes = div()
            .flex()
            .flex_shrink_0()
            .p(px(1.))
            .gap(px(2.))
            .rounded(px(4.))
            .bg(p.hover);
        for (mode, label) in [
            (Filter::Text, "Aa"),
            (Filter::Glob, "*?"),
            (Filter::Regex, ".*"),
        ] {
            let active = pane.filter == mode;
            modes = modes.child(
                div()
                    .id(format!("{}-filter-{label}", side.name()))
                    .role(Role::Button)
                    .tab_index(0)
                    .aria_label(label)
                    .aria_selected(active)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.))
                    .w(px(21.))
                    .h(px(16.))
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(active, |d| d.bg(p.card))
                    .text_color(if active { p.text } else { p.faint })
                    .child(label)
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.text_color(p.text))
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                panel[side].filter = mode;
                                panel[side].rebuild();
                                panel.update_filter_hint(side, w, cx);
                                cx.notify()
                            }))
                    })
                    .test_support(),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_w_0()
            .child(path)
            .child(filter.child(modes))
    }
}

fn capabilities(value: &Value, zh: bool, w: &mut Window, cx: &mut gpui_kit::App) {
    use gpui_kit::component::WindowExt;
    let value = value.clone();
    w.open_alert_dialog(cx, move |dialog, _, _| {
        let mut panel = div().flex().flex_col().gap(px(6.)).text_size(px(12.));
        for (key, label) in [
            ("protocol", tr(zh, "协议", "Protocol")),
            ("protocolVersion", tr(zh, "版本", "Version")),
            ("diskSpace", tr(zh, "磁盘空间", "Disk space")),
            ("checksumAlgorithms", tr(zh, "校验和", "Checksums")),
            ("extensions", tr(zh, "扩展", "Extensions")),
            ("serverCopy", tr(zh, "服务器复制", "Server copy")),
            ("symlink", tr(zh, "符号链接", "Symlink")),
            ("hardlink", tr(zh, "硬链接", "Hardlink")),
        ] {
            let v = &value[key];
            let label_value = match v {
                Value::Bool(true) => tr(zh, "支持", "Yes").to_owned(),
                Value::Bool(false) => tr(zh, "不支持", "No").to_owned(),
                Value::Object(_) if key == "diskSpace" => format!(
                    "{:.1} GB / {:.1} GB",
                    v["availableBytes"].as_f64().unwrap_or_default() / 1073741824.,
                    v["totalBytes"].as_f64().unwrap_or_default() / 1073741824.
                ),
                Value::Array(a) if !a.is_empty() => a
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                Value::String(s) => s.to_owned(),
                Value::Number(n) => n.to_string(),
                _ => tr(zh, "无", "None").to_owned(),
            };
            panel = panel.child(format!("{label}  {label_value}"));
        }
        dialog
            .title(tr(zh, "远端能力", "Remote capabilities"))
            .child(panel)
            .ok_text(tr(zh, "关闭", "Close"))
    });
}
