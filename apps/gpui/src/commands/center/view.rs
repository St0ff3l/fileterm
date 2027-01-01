use super::*;
use crate::ui::{PanelButton as _, button::Size, icon};
use crate::{
    scroll,
    ui::{design, text, unit},
};
use gpui_kit::{Focusable, FontWeight};
use gpui_kit::{
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Role, TestSupportExt,
    component::{Disableable, Sizable, button::ButtonVariants},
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
        ];
        items.extend(
            self.folders
                .iter()
                .filter_map(|v| Some((v["id"].as_str()?, v["name"].as_str()?))),
        );
        if self.templates.iter().any(|v| belongs(v, "ungrouped")) {
            items.push(("ungrouped", tr(zh, "未分类", "Uncategorized")));
        }
        let mut bar = div()
            .id("command-folders")
            .w_full()
            .flex()
            .flex_none()
            .items_end()
            .gap(unit(4.))
            .h(unit(24.));
        for (i, (id, label)) in items.into_iter().enumerate() {
            let active = self.folder == id;
            let temporary = id == TEMPORARY;
            let color = if active {
                p.info
            } else if temporary {
                p.accent
            } else {
                p.muted
            };
            let mut tab = div()
                .id(("cmd-folder", i))
                .role(Role::Tab)
                .aria_selected(active)
                .aria_label(label.to_owned())
                .tab_index(0)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(unit(6.))
                .min_w(unit(if temporary { 106. } else { 80. }))
                .max_w(unit(160.))
                .h(unit(22.))
                .px(unit(10.))
                .rounded_t(unit(6.))
                .border_1()
                .border_b_0()
                .border_color(p.border)
                .text_color(color)
                .when(active, |d| {
                    if temporary {
                        d.bg(p.info.opacity(0.14))
                            .border_color(p.info.opacity(0.55))
                    } else {
                        d.bg(p.hover)
                    }
                })
                .focus_visible(|d| d.border_color(p.outline));
            if temporary {
                tab = tab.child(icon("material-edit_note", 15., color));
            }
            tab = tab.child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(Size::Small.label(label.to_owned())),
            );
            if !temporary {
                let count = self.templates.iter().filter(|v| belongs(v, id)).count();
                tab = tab.child(
                    div()
                        .flex_none()
                        .bg(p.chip)
                        .text_color(p.muted)
                        .rounded_full()
                        .text_size(text(9.))
                        .line_height(text(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .px(unit(5.))
                        .py(unit(1.))
                        .opacity(0.8)
                        .child(count.to_string()),
                );
            }
            let id = id.to_owned();
            bar = bar.child(
                tab.when(self.busy.is_none(), |b| {
                    b.cursor_pointer()
                        .hover(|d| {
                            d.bg(p.hover)
                                .text_color(if active { color } else { p.text })
                        })
                        .on_click(
                            cx.listener(move |s, _, w, cx| s.change_folder(id.clone(), w, cx)),
                        )
                })
                .test_support(),
            );
        }
        div()
            .h(unit(24.))
            .pl(unit(12.))
            .flex_none()
            .min_w_0()
            .overflow_hidden()
            .border_b_1()
            .border_color(p.border)
            .child(scroll::horizontal(bar, &self.folder_scroll, cx).test_support())
    }

    fn empty(&self) -> Div {
        div()
            .m(unit(12.))
            .min_h(unit(180.))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_dashed()
            .border_color(self.p.border_default)
            .rounded(unit(6.))
            .text_size(text(11.))
            .text_color(self.p.muted)
            .child(tr(
                self.zh,
                "当前分类下还没有命令",
                "No commands in this category yet.",
            ))
    }

    fn library(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let busy = self.busy.is_some();
        let mut title = div()
            .flex()
            .items_center()
            .pl(unit(12.))
            .pr(unit(8.))
            .h(unit(24.))
            .gap(unit(5.))
            .flex_none()
            .bg(p.bg)
            .border_b_1()
            .border_color(p.border)
            .text_size(text(10.))
            .text_color(p.muted);
        let mut rows = div().flex().flex_col().min_w_0();
        if self.temporary_mode() {
            title = title
                .child(icon("app-history", 16., p.accent))
                .child(div().text_color(p.text).child(tr(zh, "历史", "History")))
                .child(
                    div()
                        .rounded_full()
                        .bg(p.chip)
                        .text_size(text(9.))
                        .px(unit(5.))
                        .child(self.history.items.len().to_string()),
                )
                .child(div().flex_1());
            for (id, glyph, label, clear) in [
                (
                    "cmd-clear-history",
                    "app-trash",
                    tr(zh, "清空", "Clear"),
                    true,
                ),
                ("cmd-new", "app-plus", tr(zh, "新增", "New"), false),
            ] {
                title = title.child(
                    p.action_button(id)
                        .ghost()
                        .xsmall()
                        .h(unit(18.))
                        .px(unit(6.))
                        .map(crate::ui::button_tip(label))
                        .child(icon(glyph, 14., p.muted))
                        .when(self.split > 220., |b| b.toolbar_label(label))
                        .disabled(busy || clear && self.history.items.is_empty())
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if clear {
                                s.confirm_clear(w, cx)
                            } else {
                                s.set_history(None, w, cx)
                            }
                        })),
                );
            }
            for (i, item) in self.history.items.iter().enumerate() {
                rows =
                    rows.child(
                        div()
                            .flex()
                            .items_center()
                            .h(unit(24.))
                            .border_b_1()
                            .border_color(p.border)
                            .when(i % 2 == 1, |d| d.bg(p.sidebar))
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
                                    .child(
                                        div()
                                            .w(unit(76.))
                                            .text_size(text(10.))
                                            .text_color(p.muted)
                                            .child(item.date()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .text_size(text(11.))
                                            .child(item.command.clone()),
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.set_history(Some(i), w, cx)
                                    })),
                            )
                            .child(
                                p.close_button(("cmd-remove", i), true)
                                    .size(unit(18.))
                                    .accessibility_label(tr(zh, "删除", "Delete"))
                                    .disabled(busy)
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.remove_history(Some(i), w, cx)
                                    })),
                            ),
                    );
            }
            if self.history.items.is_empty() {
                rows = rows.min_h_full().child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .flex_1()
                        .min_h(unit(180.))
                        .gap(unit(8.))
                        .text_size(text(10.))
                        .text_color(p.muted)
                        .child(icon("app-history", 24., p.accent))
                        .child(tr(
                            zh,
                            "还没有临时命令历史",
                            "No temporary command history yet",
                        )),
                );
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
                        .h(unit(26.))
                        .text_size(text(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(i % 2 == 1, |d| d.bg(p.sidebar))
                        .px(unit(12.))
                        .cursor_pointer()
                        .when(selected, |d| d.bg(p.active))
                        .when(!selected, |d| d.hover(|d| d.bg(p.hover)))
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
                rows = rows.child(self.empty());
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

    pub(super) fn clear_param(&mut self, n: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if let Some(field) = self.params.get(&n) {
            field.update(cx, |f, cx| f.set_value("", w, cx));
            w.blur(cx);
            if self.editing {
                cx.notify();
            } else {
                self.update_preview(w, cx);
            }
        }
    }

    fn preview(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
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
        let mut tools = div()
            .flex()
            .items_center()
            .min_h(unit(24.))
            .flex_none()
            .gap(unit(8.))
            .px(unit(8.))
            .border_b_1()
            .border_color(p.border)
            .text_size(text(11.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_none()
                    .child(title),
            );
        if !temporary && self.row().is_none() {
            return panel.child(tools).child(self.empty());
        }
        let edit_button = |id, glyph, label: &'static str| {
            p.action_button(id)
                .xsmall()
                .ghost()
                .h(unit(18.))
                .px(unit(7.))
                .rounded(unit(5.))
                .gap(unit(3.))
                .border_1()
                .border_color(p.border)
                .child(icon(glyph, 13., p.muted))
                .toolbar_label(label)
        };
        tools = tools
            .gap(unit(5.))
            .when(self.width - self.split <= 490., |d| d.flex_wrap())
            .child(
                edit_button("cmd-edit", "app-edit", tr(zh, "编辑", "Edit"))
                    .disabled(busy || editing)
                    .on_click(cx.listener(|s, _, w, cx| s.edit(w, cx))),
            )
            .child(
                edit_button("cmd-save", "app-save", tr(zh, "保存", "Save"))
                    .disabled(busy || empty || !temporary && !editing)
                    .on_click(cx.listener(|s, _, w, cx| s.save(w, cx))),
            );
        if temporary {
            tools = tools
                .child(
                    edit_button(
                        "cmd-to-manager",
                        "app-save",
                        tr(zh, "保存到命令管理器", "Save to Manager"),
                    )
                    .disabled(empty || busy)
                    .on_click(cx.listener(|s, _, w, cx| s.to_library(w, cx))),
                )
                .child(div().flex_1());
        } else {
            let description = self
                .row()
                .and_then(|v| v["description"].as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(tr(zh, "暂无说明", "No description yet."));
            tools = tools.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(div().text_size(text(10.)).text_color(p.muted).child(tr(
                        zh,
                        "说明",
                        "Description",
                    )))
                    .child(div().min_w_0().truncate().child(description.to_owned())),
            );
        }
        tools = tools
            .child(
                div()
                    .min_w_0()
                    .when(
                        !self.source.local && self.preferences.send_scope == "selected-ssh",
                        |d| d.max_w(unit(84.)),
                    )
                    .child(
                        crate::ui::selection::SelectionControl::new("cmd-cr")
                            .target()
                            .checked(self.append)
                            .disabled(busy)
                            .label(tr(zh, "发送后附加回车 CR", "Append CR"))
                            .on_change(cx.listener(|s, on: &bool, _, cx| {
                                if s.busy.is_none() {
                                    s.append = *on;
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .when(temporary, |d| {
                d.child(
                    p.action_button("cmd-clear")
                        .xsmall()
                        .ghost()
                        .h(unit(18.))
                        .px(unit(7.))
                        .disabled(empty || busy)
                        .toolbar_label(tr(zh, "清空", "Clear"))
                        .on_click(cx.listener(|s, _, w, cx| s.set_history(None, w, cx))),
                )
            })
            .child(
                p.action_button(if busy { "cmd-sending" } else { "cmd-send" })
                    .xsmall()
                    .primary()
                    .h(unit(18.))
                    .px(unit(7.))
                    .disabled(!self.ready(cx))
                    .toolbar_label(if busy {
                        tr(zh, "发送中…", "Sending…")
                    } else {
                        tr(zh, "发送", "Send")
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.send(w, cx))),
            );
        if !self.source.local {
            tools = tools.child(self.target_controls(w, cx));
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
            super::super::editor::code_area(code, title, true, !editing || busy, w, cx)
                .rounded(unit(4.))
                .border_1()
                .border_color(if code.read(cx).focus_handle(cx).is_focused(w) {
                    p.input_focus_inset
                } else {
                    p.border
                })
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
                }),
        );
        if !temporary && !self.params.is_empty() {
            let label = tr(zh, "参数", "Param");
            let hint = format!("{label} ({})", self.params.len());
            let mut fields = div()
                .id("cmd-params")
                .flex()
                .items_center()
                .gap(unit(6.))
                .min_w_0()
                .flex_1();
            for (&n, input) in &self.params {
                let focused = input.read(cx).focus_handle(cx).is_focused(w);
                let value = input.read(cx).value();
                let title = if value.is_empty() {
                    format!("[p#{n}]")
                } else {
                    format!("{label} {n}: {value}")
                };

                fields = fields.child(
                    div()
                        .id(("cmd-param", n))
                        .flex()
                        .flex_auto()
                        .items_center()
                        .h(unit(20.))
                        .min_w(unit(if focused { 180. } else { 120. }))
                        .max_w(unit(if focused { 520. } else { 420. }))
                        .relative()
                        .rounded(unit(4.))
                        .overflow_hidden()
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .hover(|d| d.border_color(p.border_strong))
                        .when(focused, |d| p.focused_field(d, "param-ring").bg(p.inset))
                        .test_support()
                        .tooltip(move |w, cx| crate::ui::compact_tip(title.clone(), w, cx))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .h_full()
                                .items_center()
                                .px(unit(5.))
                                .bg(p.chip)
                                .border_r_1()
                                .border_color(p.border)
                                .text_size(text(10.))
                                .text_color(p.muted)
                                .child(format!("p#{n}")),
                        )
                        .child(
                            div().flex_1().min_w_0().child(
                                gpui_kit::Styled::h(
                                    gpui_kit::component::input::Input::new(input),
                                    unit(18.),
                                )
                                .appearance(false)
                                .bordered(false)
                                .py_0()
                                .px(unit(5.))
                                .text_size(text(9.))
                                .line_height(text(9.))
                                .aria_label(format!("{label} {n}"))
                                .readonly(busy),
                            ),
                        )
                        .when(!value.is_empty(), |d| {
                            d.child(
                                p.action_button(("param-clear", n))
                                    .size(unit(14.))
                                    .mr(unit(2.))
                                    .p_0()
                                    .rounded_full()
                                    .tab_index(-1)
                                    .disabled(busy)
                                    .map(crate::ui::button_tip(tr(zh, "清空", "Clear")))
                                    .child(icon("window-app-close", 9., p.muted))
                                    .on_click(
                                        cx.listener(move |s, _, w, cx| s.clear_param(n, w, cx)),
                                    ),
                            )
                        }),
                );
            }
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .flex_none()
                    .h(unit(26.))
                    .px(unit(8.))
                    .bg(p.bg)
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .id("cmd-param-label")
                            .flex()
                            .items_center()
                            .h(unit(14.))
                            .pr(unit(6.))
                            .border_r_1()
                            .border_color(p.border)
                            .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx))
                            .child(icon("app-code", 11., p.muted)),
                    )
                    .child(scroll::horizontal(fields, &self.param_scroll, cx).test_support()),
            );
        }
        panel
    }
}

impl Render for Center {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(self.preview(w, cx))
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
