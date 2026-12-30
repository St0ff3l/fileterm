use super::parameters::{compare, indices};
use crate::ui::{select::select, text, unit};
use gpui_kit::{
    App, Context, Entity, Focusable, FontWeight, TestSupportExt, Window,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState, Textarea, TextareaState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{icon, tr};

pub(super) struct CommandForm {
    name: Entity<InputState>,
    note: Entity<InputState>,
    text: Entity<TextareaState>,
    folders: Vec<(String, String)>,
    parent: String,
    append_cr: bool,
    zh: bool,
    pub error: Option<String>,
}

pub(super) fn footer(form: &Entity<CommandForm>, cx: &App) -> gpui_kit::AnyElement {
    let draft = form.read(cx);
    let target = form.clone();
    crate::ui::selection::SelectionControl::new("command-cr")
        .label(tr(
            draft.zh,
            "发送后附加回车 CR",
            "Append carriage return after send",
        ))
        .checked(draft.append_cr)
        .on_change(move |checked, w, cx| {
            target.update(cx, |draft, cx| {
                draft.append_cr = *checked;
                cx.notify();
            });
            w.refresh();
        })
        .into_any_element()
}

fn payload(
    name: &str,
    note: &str,
    command: &str,
    parent: &str,
    append_cr: bool,
    zh: bool,
) -> Result<Value, String> {
    let name = name.trim();
    let command = command.trim();
    if name.is_empty() || command.is_empty() {
        return Err(tr(
            zh,
            "请填写命令名称和命令内容。",
            "Enter a name and command.",
        )
        .to_owned());
    }
    Ok(json!({
        "name":name,
        "command":command,
        "description":note.trim(),
        "parentId":(!parent.is_empty()).then_some(parent),
        "appendCarriageReturn":append_cr
    }))
}

pub(super) fn code_area(
    input: &Entity<TextareaState>,
    command: &'static str,
    inline: bool,
    readonly: bool,
    w: &Window,
    cx: &App,
) -> gpui_kit::Div {
    let p = *cx.global::<crate::Palette>();
    let state = input.read(cx);
    let value = state.value();
    let mono = crate::ui::mono(cx);
    let padding = unit(if inline { 4. } else { 8. });
    let line_height = text(20.).to_pixels(w.rem_size());
    let scroll = state.scroll_offset().y;
    let first = (-f32::from(scroll) / f32::from(line_height)).floor() as usize;
    let count = (1 + value.matches('\n').count()).max(if inline { 14 } else { 12 });
    let limit = (f32::from(w.viewport_size().height) / f32::from(line_height)).ceil() as usize + 1;
    let gutter = div()
        .id(if inline {
            "command-preview-lines"
        } else {
            "command-lines"
        })
        .test_support()
        .relative()
        .flex_none()
        .w(unit(if inline { 40. } else { 36. }))
        .overflow_hidden()
        .border_r_1()
        .border_color(p.border.opacity(0.7))
        .bg(if inline {
            p.bg
        } else {
            p.terminal_surface.blend(p.sidebar.opacity(0.28))
        })
        .child(
            div()
                .absolute()
                .top(padding + scroll + line_height * first as f32)
                .right(unit(if inline { 10. } else { 8. }))
                .font(mono.clone())
                .text_size(text(11.))
                .text_color(if inline {
                    p.muted
                } else {
                    p.faint.opacity(0.65)
                })
                .line_height(line_height)
                .text_right()
                .children(
                    (first..count.min(first + limit))
                        .map(|i| div().h(line_height).child((i + 1).to_string())),
                ),
        );
    // Textarea already applies its kit padding inside the scrolling text layer.
    let size = if inline {
        gpui_kit::component::Size::Small
    } else {
        gpui_kit::component::Size::Medium
    };
    div()
        .flex()
        .flex_1()
        .min_h(unit(if inline { 44. } else { 150. }))
        .overflow_hidden()
        .bg(if inline { p.input } else { p.terminal_surface })
        .child(gutter)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .py((padding - size.input_py()).max(gpui_kit::px(0.)))
                .px((unit(12.) - size.input_px()).max(gpui_kit::px(0.)))
                .child(
                    Textarea::new(input)
                        .readonly(readonly)
                        .with_size(size)
                        .aria_label(command)
                        .appearance(false)
                        .bordered(false)
                        .h(gpui_kit::relative(1.))
                        .font(mono.clone())
                        .text_size(text(if inline { 13. } else { 12. }))
                        .line_height(line_height)
                        .text_color(p.text),
                ),
        )
}

impl CommandForm {
    pub fn new(
        source: Option<&Value>,
        folders: &[Value],
        zh: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = |key: &str| {
            source
                .and_then(|item| item[key].as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let mut options = vec![(String::new(), tr(zh, "未分类", "Uncategorized").to_owned())];
        let mut sorted: Vec<_> = folders.iter().collect();
        sorted.sort_by(|a, b| compare(a, b));
        options.extend(sorted.into_iter().filter_map(|folder| {
            Some((
                folder["id"].as_str()?.to_owned(),
                folder["name"].as_str()?.to_owned(),
            ))
        }));
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(8)
                .soft_wrap(true)
                .default_value(field("command"))
        });
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        let note = cx.new(|cx| InputState::new(window, cx).default_value(field("description")));
        let name = cx.new(|cx| InputState::new(window, cx).default_value(field("name")));
        cx.subscribe(&text, |form: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                form.error = None;
                cx.notify();
            }
        })
        .detach();
        for field in [&name, &note] {
            cx.subscribe(field, |form: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && form.error.take().is_some() {
                    cx.notify();
                }
            })
            .detach();
        }
        Self {
            name,
            note,
            text,
            folders: options,
            parent: field("parentId"),
            append_cr: source.is_none_or(|item| item["appendCarriageReturn"] != false),
            zh,
            error: None,
        }
    }

    pub fn input(&self, cx: &App) -> Result<Value, String> {
        payload(
            &self.name.read(cx).value(),
            &self.note.read(cx).value(),
            &self.text.read(cx).value(),
            &self.parent,
            self.append_cr,
            self.zh,
        )
    }
}

impl Render for CommandForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let name = tr(zh, "名称", "Name");
        let category = tr(zh, "命令分类", "Category");
        let note = tr(zh, "备注", "Note");
        let command = tr(zh, "命令内容", "Command");
        let p = *cx.global::<crate::Palette>();
        let picker = select(
            "command-category",
            json!(self.parent),
            self.folders
                .iter()
                .map(|(id, name)| (json!(id), name.clone()))
                .collect(),
            p,
            cx,
            |form, value, _, cx| {
                if let Some(parent) = value.as_str() {
                    form.parent = parent.to_owned();
                    form.error = None;
                    cx.notify();
                }
            },
        );
        let state = self.text.read(cx);
        let value = state.value();
        let detected = indices(&value);
        let invalid = self.error.is_some();
        let field = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(5.))
                .child(
                    div()
                        .text_size(text(11.))
                        .line_height(text(15.4))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
        };
        let mono = crate::ui::mono(cx);
        let chip = |active: bool| {
            div()
                .flex()
                .items_center()
                .flex_none()
                .h(unit(20.))
                .font(mono.clone())
                .text_size(text(11.))
                .line_height(text(12.))
                .px(unit(6.))
                .border_1()
                .border_color(p.border)
                .rounded(unit(4.))
                .text_color(p.faint)
                .when(active, |d| {
                    d.bg(p.card.blend(p.highlight.opacity(0.12)))
                        .border_color(p.border.blend(p.highlight.opacity(0.38)))
                        .text_color(p.highlight)
                })
        };
        let params = div()
            .flex()
            .items_center()
            .gap(unit(4.))
            .flex_wrap()
            .children((1usize..=5).map(|n| {
                Button::new(("insert-param", n))
                    .xsmall()
                    .custom(
                        gpui_kit::component::button::ButtonCustomVariant::new(cx)
                            .foreground(p.muted)
                            .hover(p.card.blend(p.highlight.opacity(0.12)))
                            .hover_foreground(p.highlight)
                            .active(p.card.blend(p.highlight.opacity(0.2))),
                    )
                    .h(unit(24.))
                    .px(unit(7.))
                    .rounded(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .text_color(p.muted)
                    .accessibility_label(format!("p#{n}"))
                    .child(
                        div()
                            .font(mono.clone())
                            .text_size(text(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("p#{n}")),
                    )
                    .on_click(cx.listener(move |form, _, window, cx| {
                        form.text.update(cx, |input, cx| {
                            input.replace(format!("[p#{n}]"), window, cx);
                            input.focus(window, cx);
                        });
                        form.error = None;
                        cx.notify();
                    }))
            }));
        let bar = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(unit(8.))
                .flex_wrap()
                .px(unit(10.))
                .py(unit(5.))
                .border_color(p.border)
                .text_size(text(11.))
                .line_height(text(15.4))
        };
        let toolbar = bar()
            .min_h(unit(34.))
            .bg(p.card.blend(p.sidebar.opacity(0.76)))
            .border_b_1()
            .child(icon("app-terminal", 14., p.highlight))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(command),
            )
            .child(div().text_color(p.faint).child(tr(
                zh,
                "插入动态参数占位",
                "Insert dynamic placeholders",
            )))
            .child(params);
        let status = bar()
            .min_h(unit(30.))
            .bg(p.card.blend(p.sidebar.opacity(0.62)))
            .border_t_1()
            .text_color(p.faint)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(unit(5.))
                    .when(detected.is_empty(), |d| {
                        d.child(icon("app-info",12.,p.faint)).child(tr(zh,
                    "插入参数会写入 [p#1] 这类占位符，发送时替换成你填写的值。",
                    "Inserts placeholders like [p#1], replaced with your values when sending."))
                    })
                    .when(!detected.is_empty(), |d| {
                        d.child(tr(zh, "检测到的参数位", "Detected Params"))
                            .children(detected.iter().map(|n| {
                                chip(true)
                                    .id(("command-detected", *n))
                                    .child(n.to_string())
                                    .test_support()
                            }))
                    }),
            )
            .child(
                chip(self.append_cr)
                    .text_size(text(10.))
                    .when(!self.append_cr, |d| d.opacity(0.5))
                    .child("↵ CR"),
            );
        let focused = state.focus_handle(cx).is_focused(w);
        let area = code_area(&self.text, command, false, false, w, cx);
        let workbench = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(unit(220.))
            .overflow_hidden()
            .rounded(unit(8.))
            .border_1()
            .border_color(p.border)
            .when(!focused, |d| {
                d.hover(move |h| h.border_color(p.border_default))
            })
            .when(focused, |d| d.border_color(p.input_focus_inset))
            .when(invalid && value.trim().is_empty(), |d| {
                d.border_color(p.danger)
            })
            .child(toolbar)
            .child(area)
            .child(status);
        div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .h_full()
            .min_h(unit(378.))
            .text_size(text(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(unit(10.))
                    .child(
                        div()
                            .flex()
                            .gap(unit(10.))
                            .child(
                                field(name).child(
                                    crate::ui::form_input(&self.name, p, w, cx)
                                        .aria_label(name)
                                        .text_size(text(12.))
                                        .when(
                                            invalid && self.name.read(cx).value().trim().is_empty(),
                                            |field| field.border_color(p.danger),
                                        ),
                                ),
                            )
                            .child(
                                field(category)
                                    .flex_none()
                                    .w(gpui_kit::relative(0.27))
                                    .min_w(unit(160.))
                                    .child(picker),
                            ),
                    )
                    .child(
                        field(note).flex_none().child(
                            crate::ui::form_input(&self.note, p, w, cx)
                                .aria_label(note)
                                .text_size(text(12.)),
                        ),
                    ),
            )
            .child(workbench)
            .when_some(self.error.clone(), |d, error| {
                d.child(div().text_color(p.danger).child(error))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_payload_trims_and_preserves_multiline_and_parameters() {
        assert!(payload(" ", "", "echo", "", true, true).is_err());
        assert!(payload("cmd", "", " ", "", true, true).is_err());
        let value = payload(
            " hello ",
            "hi",
            "echo [p#2]\necho [p#1]  ",
            "folder-1",
            false,
            false,
        )
        .unwrap();
        assert_eq!(value["command"], "echo [p#2]\necho [p#1]");
        assert_eq!(value["parentId"], "folder-1");
        assert_eq!(value["appendCarriageReturn"], false);
    }
}
