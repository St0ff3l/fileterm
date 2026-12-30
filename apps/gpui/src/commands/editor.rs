use super::parameters::{compare, indices};
use crate::ui::{select::select, text, unit};
use gpui_kit::{
    App, Context, Entity, TestSupportExt, Window,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        input::{Editor, EditorState, InputEvent, InputState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{icon, tr};

pub(super) struct CommandForm {
    name: Entity<InputState>,
    note: Entity<InputState>,
    text: Entity<EditorState>,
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
            EditorState::new(window, cx)
                .line_number(true)
                .soft_wrap(true)
                .default_value(field("command"))
        });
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
        let muted = p.muted;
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
        let detected = indices(&self.text.read(cx).value());
        let invalid = self.error.is_some();
        let field = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(6.))
                .text_size(text(12.))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .child(label)
        };
        let toolbar = div()
            .flex()
            .items_center()
            .gap(unit(6.))
            .min_h(unit(34.))
            .flex_wrap()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.border)
            .text_size(text(12.))
            .px(unit(10.))
            .py(unit(5.))
            .child(icon("app-terminal", 14., p.highlight))
            .child(
                div()
                    .flex_1()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(command),
            )
            .child(div().text_color(muted).child(tr(
                zh,
                "插入动态参数占位",
                "Insert dynamic placeholders",
            )))
            .children((1usize..=5).map(|n| {
                Button::new(("insert-param", n))
                    .xsmall()
                    .ghost()
                    .h(unit(24.))
                    .px(unit(7.))
                    .rounded(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .accessibility_label(format!("p#{n}"))
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(text(11.))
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
        div()
            .flex()
            .flex_col()
            .gap(unit(12.)).h_full().min_h(unit(422.))
            .text_size(crate::ui::text(13.))

            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap(unit(10.))
                    .child(
                        field(name).child(
                            crate::ui::form_input(&self.name,p,w,cx)
                                .aria_label(name)
                                .when(invalid && self.name.read(cx).value().trim().is_empty(),|field|field.border_color(p.danger))
                                .min_h(unit(36.))
                                .max_h(unit(36.)),
                        ),
                    )
                    .child(field(category).flex_none().w(gpui_kit::relative(0.272)).min_w(unit(160.)).child(picker)),
            )
            .child(
                field(note).flex_none().child(
                    crate::ui::form_input(&self.note,p,w,cx)
                        .aria_label(note)
                        .min_h(unit(36.))
                        .max_h(unit(36.)),
                ),
            )
            .child(div().flex().flex_col().flex_1().min_h(unit(220.)).overflow_hidden().rounded(unit(8.)).border_1().border_color(p.border).child(toolbar.flex_shrink_0())
            .child(
                Editor::new(&self.text)
                    .aria_label(command)
                    .text_size(text(13.)).line_height(text(20.))
                    .flex_1().min_h(unit(150.))
                    .when(invalid && self.text.read(cx).value().trim().is_empty(),|field|field.border_color(p.danger))
                    .flex_shrink_0()
                    .font_family(cx.theme().mono_font_family.clone()),
            )
            .child(div().flex().bg(p.sidebar).border_t_1().border_color(p.border).items_center().gap(unit(6.)).px(unit(10.)).py(unit(5.)).text_size(text(11.)).text_color(muted)
                .child(div().flex_1().min_w_0().flex().flex_wrap().items_center().gap(unit(4.))
                    .when(detected.is_empty(),|d|d.child(tr(zh,"插入参数会写入 [p#1] 这类占位符，发送时替换成你填写的值。","Inserts placeholders like [p#1], replaced with your values when sending.")))
                    .when(!detected.is_empty(),|d|d.child(tr(zh,"检测到的参数位","Detected Params"))
                        .children(detected.iter().map(|n|
                            div().id(("command-detected",*n)).px(unit(5.)).rounded(unit(4.)).bg(p.chip).text_color(p.accent).child(n.to_string()).test_support()))))
                .child(div().px(unit(6.)).rounded(unit(4.)).bg(p.chip).when(self.append_cr,|d|d.text_color(p.success)).child("↵ CR")),
            ))
            .when_some(self.error.clone(), |d, error| {
                d.child(div().text_color(cx.theme().danger).child(error))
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
