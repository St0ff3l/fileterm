use crate::ui::unit;
use gpui_kit::{
    App, Context, Entity, Window,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        input::{Input, InputState, Textarea, TextareaState},
        menu::{DropdownMenu, PopupMenuItem},
        scroll::ScrollableElement,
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
        sorted.sort_by(|a, b| {
            a["order"]
                .as_f64()
                .unwrap_or_default()
                .total_cmp(&b["order"].as_f64().unwrap_or_default())
        });
        options.extend(sorted.into_iter().filter_map(|folder| {
            Some((
                folder["id"].as_str()?.to_owned(),
                folder["name"].as_str()?.to_owned(),
            ))
        }));
        Self {
            name: cx.new(|cx| InputState::new(window, cx).default_value(field("name"))),
            note: cx.new(|cx| InputState::new(window, cx).default_value(field("description"))),
            text: cx.new(|cx| TextareaState::new(window, cx).default_value(field("command"))),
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let name = tr(zh, "名称", "Name");
        let category = tr(zh, "命令分类", "Category");
        let note = tr(zh, "备注", "Note");
        let command = tr(zh, "命令内容", "Command");
        let view = cx.weak_entity();
        let values = self.folders.clone();
        let current = self.parent.clone();
        let selected = values
            .iter()
            .find(|(id, _)| id == &current)
            .unwrap_or(&values[0])
            .1
            .clone();
        let muted = cx.theme().muted_foreground;
        let picker = Button::new("command-category")
            .w_full()
            .h(unit(36.))
            .justify_between()
            .accessibility_label(category)
            .child(div().flex_1().truncate().child(selected))
            .child(icon("app-chevron-down", 14., muted))
            .dropdown_menu(move |mut menu, _, _| {
                for (id, label) in values.iter().cloned() {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(label).checked(id == current).on_click(
                        move |_, _, cx| {
                            let _ = view.update(cx, |form, cx| {
                                form.parent = id.clone();
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            });
        let field = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(label)
        };
        let toolbar = div()
            .flex()
            .items_center()
            .gap_1()
            .child(icon("app-terminal", 14., muted))
            .child(div().flex_1().child(command))
            .child(div().text_color(muted).child(tr(
                zh,
                "插入动态参数占位",
                "Insert dynamic placeholders",
            )))
            .children((1usize..=5).map(|n| {
                Button::new(("insert-param", n))
                    .xsmall()
                    .ghost()
                    .label(format!("p#{n}"))
                    .on_click(cx.listener(move |form, _, window, cx| {
                        form.text.update(cx, |input, cx| {
                            input.replace(format!("[p#{n}]"), window, cx);
                            input.focus(window, cx);
                        });
                    }))
            }));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(crate::ui::text(13.))
            .max_h((window.viewport_size().height - unit(220.)).max(unit(200.)))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_3()
                    .child(
                        field(name).child(
                            Input::new(&self.name)
                                .aria_label(name)
                                .min_h(unit(36.))
                                .max_h(unit(36.)),
                        ),
                    )
                    .child(field(category).child(picker)),
            )
            .child(
                field(note).flex_none().child(
                    Input::new(&self.note)
                        .aria_label(note)
                        .min_h(unit(36.))
                        .max_h(unit(36.)),
                ),
            )
            .child(toolbar.flex_shrink_0())
            .child(
                Textarea::new(&self.text)
                    .aria_label(command)
                    .h(unit(156.))
                    .flex_shrink_0()
                    .font_family("JetBrains Mono"),
            )
            .child(
                Checkbox::new("command-cr")
                    .label(tr(
                        zh,
                        "发送后附加回车 CR",
                        "Append carriage return after send",
                    ))
                    .checked(self.append_cr)
                    .on_change(cx.listener(|form, checked: &bool, _, cx| {
                        form.append_cr = *checked;
                        cx.notify();
                    })),
            )
            .when_some(self.error.clone(), |d, error| {
                d.child(div().text_color(cx.theme().danger).child(error))
            })
            .overflow_y_scrollbar()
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
