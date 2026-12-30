use super::*;
use crate::ui::PanelButton as _;
use crate::{
    scroll,
    ui::{design, text, unit},
};
use gpui_kit::{
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Role, TestSupportExt,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::ButtonVariants,
        checkbox::Checkbox,
        input::{Editor, Input},
        scroll::ScrollableElement,
    },
};

impl Center {
    fn resize(&mut self, x: f32, max: f32, cx: &mut Context<Self>) {
        let Some((from, width)) = self.drag else {
            return;
        };
        let next = (width + x - from).clamp(180., max);
        if self.split != next
            && self
                .owner
                .update(cx, |ws, _| {
                    self.current(ws) && ws.resize_session_panel(next)
                })
                .unwrap_or(false)
        {
            self.split = next;
            cx.notify();
        }
    }

    fn tabs(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let mut items = vec![
            (TEMPORARY, tr(zh, "临时编辑", "Temporary Editor")),
            ("all", tr(zh, "全部", "All")),
            ("ungrouped", tr(zh, "未分类", "Uncategorized")),
        ];
        items.extend(
            self.folders
                .iter()
                .filter_map(|v| Some((v["id"].as_str()?, v["name"].as_str()?))),
        );
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(unit(8.))
            .pl(unit(12.))
            .h(unit(24.));
        for (i, (id, label)) in items.into_iter().enumerate() {
            let active = self.folder == id;
            let title = if id == TEMPORARY {
                label.to_string()
            } else {
                format!(
                    "{label} {}",
                    self.templates.iter().filter(|v| belongs(v, id)).count()
                )
            };
            let id = id.to_owned();
            bar = bar.child(
                p.action_button(("cmd-folder", i))
                    .ghost()
                    .xsmall()
                    .h(unit(23.))
                    .flex_none()
                    .toolbar_label(title)
                    .disabled(self.busy.is_some())
                    .when(active, |b| b.text_color(p.accent).bg(p.active))
                    .on_click(cx.listener(move |s, _, w, cx| s.change_folder(id.clone(), w, cx))),
            );
        }
        div()
            .h(unit(25.))
            .flex_none()
            .min_w_0()
            .overflow_hidden()
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .id("command-folders")
                    .size_full()
                    .overflow_x_scroll()
                    .child(bar),
            )
    }
    fn library(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let busy = self.busy.is_some();
        let mut title = div()
            .flex()
            .items_center()
            .px(unit(8.))
            .h(unit(26.))
            .gap(unit(5.))
            .flex_none()
            .bg(p.sidebar)
            .text_color(p.muted);
        let mut rows = div().flex().flex_col().min_w_0();
        if self.temporary_mode() {
            title = title
                .child(div().flex_1().truncate().child(format!(
                    "{} {}",
                    tr(zh, "历史", "History"),
                    self.history.items.len()
                )))
                .child(
                    p.action_button("cmd-clear-history")
                        .ghost()
                        .xsmall()
                        .toolbar_label(tr(zh, "清空", "Clear"))
                        .disabled(busy || self.history.items.is_empty())
                        .on_click(cx.listener(|s, _, w, cx| s.confirm_clear(w, cx))),
                )
                .child(
                    p.action_button("cmd-new")
                        .ghost()
                        .xsmall()
                        .toolbar_label(tr(zh, "新增", "New"))
                        .disabled(busy)
                        .on_click(cx.listener(|s, _, w, cx| s.set_history(None, w, cx))),
                );
            for (i, item) in self.history.items.iter().enumerate() {
                rows =
                    rows.child(
                        div()
                            .flex()
                            .items_center()
                            .h(unit(32.))
                            .gap(unit(4.))
                            .px(unit(6.))
                            .when(self.history.index == Some(i), |d| d.bg(p.selected))
                            .child(
                                p.action_button(("cmd-hist", i))
                                    .flex_1()
                                    .min_w_0()
                                    .ghost()
                                    .xsmall()
                                    .disabled(busy)
                                    .child(div().flex_1().truncate().child(item.command.clone()))
                                    .child(div().text_color(p.faint).child(item.date()))
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.set_history(Some(i), w, cx)
                                    })),
                            )
                            .child(
                                p.icon_button(("cmd-remove", i))
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .accessibility_label(tr(zh, "删除", "Delete"))
                                    .disabled(busy)
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.remove_history(Some(i), w, cx)
                                    })),
                            ),
                    );
            }
            if self.history.items.is_empty() {
                rows = rows.child(div().p(unit(12.)).text_color(p.muted).child(tr(
                    zh,
                    "还没有临时命令历史",
                    "No temporary command history yet",
                )));
            }
        } else {
            title = title.child(tr(zh, "名称", "Name"));
            for (i, item) in self.visible().enumerate() {
                let Some(id) = item["id"].as_str().map(str::to_owned) else {
                    continue;
                };
                let name = item["name"].as_str().unwrap_or_default().to_owned();
                let selected = self.selected.as_ref() == Some(&id);
                rows = rows.child(
                    div()
                        .id(("cmd-item", i))
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .aria_selected(selected)
                        .tab_index(0)
                        .flex()
                        .items_center()
                        .h(unit(28.))
                        .px(unit(12.))
                        .cursor_pointer()
                        .when(selected, |d| d.bg(p.selected))
                        .hover(|d| d.bg(p.hover))
                        .focus_visible(|d| d.bg(p.active))
                        .child(div().truncate().child(name))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if !selected {
                                s.choose(Some(id.clone()), w, cx);
                            }
                        }))
                        .test_support(),
                );
            }
            if self.visible().next().is_none() {
                rows = rows.child(div().p(unit(12.)).text_color(p.muted).child(tr(
                    zh,
                    "暂无命令",
                    "No commands yet",
                )));
            }
        }
        div()
            .h_full()
            .flex()
            .flex_col()
            .min_w_0()
            .child(self.tabs(cx))
            .child(title)
            .child(div().flex_1().min_h_0().child(scroll::pane(
                format!("cmd-list:{}", self.source.id),
                rows,
                p,
            )))
    }

    fn preview(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let temporary = self.temporary_mode();
        let busy = self.busy.is_some();
        let editing = if temporary {
            self.history.editing
        } else {
            self.editing
        };
        let code = if temporary {
            &self.temporary
        } else {
            &self.template
        };
        let empty = code.read(cx).value().trim().is_empty();
        let title = if temporary {
            tr(zh, "临时命令编辑器", "Temporary Command Editor")
        } else {
            tr(zh, "命令预览", "Command Preview")
        };
        let mut panel = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden();
        if !temporary && self.row().is_none() {
            return panel
                .items_center()
                .justify_center()
                .text_color(p.muted)
                .child(tr(zh, "请选择命令", "Select a command"));
        }
        let mut tools = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(unit(6.))
            .px(unit(8.))
            .py(unit(4.))
            .flex_none()
            .child(div().text_size(text(13.)).child(title))
            .child(
                p.action_button("cmd-edit")
                    .xsmall()
                    .ghost()
                    .toolbar_label(tr(zh, "编辑", "Edit"))
                    .disabled(busy || editing)
                    .on_click(cx.listener(|s, _, w, cx| s.edit(w, cx))),
            )
            .child(
                p.action_button("cmd-save")
                    .xsmall()
                    .ghost()
                    .toolbar_label(tr(zh, "保存", "Save"))
                    .disabled(busy || empty || !temporary && !editing)
                    .on_click(cx.listener(|s, _, w, cx| s.save(w, cx))),
            );
        if temporary {
            tools = tools
                .child(
                    p.action_button("cmd-to-manager")
                        .xsmall()
                        .ghost()
                        .disabled(empty || busy)
                        .toolbar_label(tr(zh, "保存到命令管理器", "Save to Manager"))
                        .on_click(cx.listener(|s, _, w, cx| s.to_library(w, cx))),
                )
                .child(
                    p.action_button("cmd-clear")
                        .xsmall()
                        .ghost()
                        .disabled(empty || busy)
                        .toolbar_label(tr(zh, "清空", "Clear"))
                        .on_click(cx.listener(|s, _, w, cx| s.set_history(None, w, cx))),
                );
        } else {
            let description = self
                .row()
                .and_then(|v| v["description"].as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(tr(zh, "暂无描述", "No description"));
            tools = tools.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.muted)
                    .child(description.to_owned()),
            );
        }
        tools = tools
            .child(
                Checkbox::new("cmd-cr")
                    .checked(self.append)
                    .disabled(busy)
                    .label(tr(zh, "发送后附加回车 CR", "Append CR"))
                    .on_change(cx.listener(|s, on: &bool, _, cx| {
                        if s.busy.is_none() {
                            s.append = *on;
                            cx.notify();
                        }
                    })),
            )
            .child(
                p.action_button(if busy { "cmd-sending" } else { "cmd-send" })
                    .xsmall()
                    .primary()
                    .h(unit(24.))
                    .disabled(!self.ready(cx))
                    .toolbar_label(if busy {
                        tr(zh, "发送中…", "Sending…")
                    } else {
                        tr(zh, "发送", "Send")
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.send(w, cx))),
            );
        if !self.source.local {
            tools = tools.child(self.target_controls(cx));
        }
        panel = panel.child(tools);
        if let Some(message) = &self.message {
            let (tone, body) = match message {
                Ok(ok) => (p.success, ok),
                Err(error) => (p.danger, error),
            };
            panel = panel.child(div().px(unit(10.)).text_color(tone).child(body.clone()));
        }
        panel = panel.child(
            div()
                .flex_1()
                .min_h(unit(44.))
                .px(unit(8.))
                .pb(unit(4.))
                .when(temporary, |d| {
                    d.capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                        let k = &e.keystroke;
                        if k.key == "enter"
                            && (k.modifiers.control || k.modifiers.platform)
                            && !k.modifiers.shift
                            && !k.modifiers.alt
                        {
                            w.prevent_default();
                            cx.stop_propagation();
                            s.send(w, cx);
                        }
                    }))
                })
                .child(
                    Editor::new(code)
                        .aria_label(title)
                        .h_full()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(text(13.))
                        .readonly(!editing || busy),
                ),
        );
        if !temporary && !self.params.is_empty() {
            let mut fields = div().flex().items_center().gap(unit(8.)).px(unit(8.));
            for (&n, input) in &self.params {
                fields = fields.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(4.))
                        .flex_none()
                        .child(div().text_color(p.muted).child(format!("p#{n}")))
                        .child(
                            div().w(unit(116.)).child(
                                Input::new(input)
                                    .aria_label(format!("p#{n}"))
                                    .small()
                                    .cleanable(true)
                                    .readonly(busy || editing),
                            ),
                        ),
                );
            }
            panel = panel.child(
                div()
                    .flex_none()
                    .h(unit(40.))
                    .child(fields.overflow_x_scrollbar()),
            );
        }
        panel
    }
}

impl Render for Center {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let max = (self.width - 326.).max(180.);
        let left = self.split.clamp(180., max);
        let split = div()
            .id("cmd-resize")
            .test_support()
            .w(unit(6.))
            .h_full()
            .flex_none()
            .cursor_col_resize()
            .flex()
            .justify_center()
            .child(div().w(unit(1.)).h_full().bg(p.border))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.drag = Some((design(e.position.x), left));
                    cx.stop_propagation();
                }),
            );
        div()
            .id("command-center")
            .size_full()
            .bg(p.card)
            .text_color(p.text)
            .child(
                div()
                    .h_full()
                    .min_w(unit(506.))
                    .flex()
                    .child(self.library(cx).w(unit(left)).flex_none())
                    .child(split)
                    .child(self.preview(cx))
                    .on_mouse_move(cx.listener(move |s, event: &MouseMoveEvent, _, cx| {
                        if !event.dragging() {
                            s.drag = None;
                            return;
                        }
                        s.resize(design(event.position.x), max, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |s, e: &gpui_kit::MouseUpEvent, _, cx| {
                            s.resize(design(e.position.x), max, cx);
                            s.drag = None;
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |s, e: &gpui_kit::MouseUpEvent, _, cx| {
                            s.resize(design(e.position.x), max, cx);
                            s.drag = None;
                        }),
                    ),
            )
            .overflow_x_scroll()
            .test_support()
    }
}
