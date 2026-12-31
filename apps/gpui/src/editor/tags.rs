use crate::ui::unit;
use crate::{icon, tr};
use gpui_kit::{
    Context, Div, Focusable, FontWeight, Styled,
    component::{
        Disableable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
};
use serde_json::Value;

use super::fields::{Form, field};

fn append_tags(current: &Value, raw: &str) -> Value {
    let mut tags = current.as_array().cloned().unwrap_or_default();
    for text in raw.split(['\n', '\r', ',', '，']).map(str::trim) {
        if !text.is_empty() && !tags.iter().any(|tag| tag == text) {
            tags.push(text.into());
        }
    }
    Value::Array(tags)
}

impl Form<'_, '_> {
    pub(super) fn tags(&mut self) -> Div {
        let p = self.palette;
        let label = tr(self.zh, "标签", "Tags");
        let hint = tr(
            self.zh,
            "输入标签后按回车添加",
            "Type a tag and press Enter",
        );
        let tags = self.editor.form["tags"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let view = self.cx.weak_entity();
        let revision = self.editor.revision.clone();
        let state = self.window.use_keyed_state(
            self.key("tags"),
            self.cx,
            |window, cx: &mut Context<InputState>| {
                cx.subscribe_in(
                    &cx.entity(),
                    window,
                    move |input, _, event: &InputEvent, window, cx| {
                        let value = input.value().to_string();
                        if value.is_empty()
                            || !(matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
                                || (matches!(event, InputEvent::Change)
                                    && value.contains([',', '，', '\n', '\r'])))
                        {
                            return;
                        }
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor
                                && !editor.testing
                                && editor.revision == revision
                            {
                                let next = append_tags(&editor.form["tags"], &value);
                                editor.change("tags", next);
                                cx.notify();
                            }
                        });
                        input.set_value("", window, cx);
                    },
                )
                .detach();
                InputState::new(window, cx)
            },
        );
        let placeholder = if tags.is_empty() { hint } else { "" };
        if state.read(self.cx).presentation().placeholder().as_ref() != placeholder {
            state.update(self.cx, |input, cx| {
                input.set_placeholder(placeholder, self.window, cx)
            });
        }
        let focused = state
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        let mut shell = div()
            .flex()
            .flex_wrap()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(unit(5.))
            .min_h(unit(36.))
            .py(unit(4.))
            .px(unit(8.))
            .rounded(unit(4.))
            .border_1()
            .border_color(if focused {
                p.text.opacity(0.38)
            } else {
                p.border
            })
            .bg(if focused { p.input_focus } else { p.input });
        for (index, tag) in tags.iter().enumerate() {
            let Some(text) = tag.as_str() else { continue };
            let remove = tr(self.zh, "移除标签", "Remove tag");
            shell = shell.child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(4.))
                    .max_w_full()
                    .h(unit(24.))
                    .pl(unit(8.))
                    .pr(unit(6.))
                    .rounded(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.chip)
                    .text_size(crate::ui::text(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().min_w_0().truncate().child(text.to_owned()))
                    .child(
                        Button::new(format!("editor-remove-tag-{index}"))
                            .custom(
                                ButtonCustomVariant::new(self.cx)
                                    .foreground(p.faint)
                                    .hover(p.hover),
                            )
                            .w(unit(16.))
                            .h(unit(16.))
                            .p_0()
                            .flex_shrink_0()
                            .accessibility_label(format!("{remove} {text}"))
                            .child(icon("material-close", 11., p.faint))
                            .disabled(self.editor.testing)
                            .on_click(self.cx.listener(move |view, _, _, cx| {
                                if let Some(editor) = &mut view.editor
                                    && let Some(tags) = editor.form["tags"].as_array_mut()
                                    && index < tags.len()
                                {
                                    tags.remove(index);
                                    cx.notify();
                                }
                            })),
                    ),
            );
        }
        field(label).child(
            shell.child(
                div().min_w(unit(64.)).flex_1().child(
                    Styled::h(Input::new(&state), unit(26.))
                        .id("editor-input-tags")
                        .aria_label(label)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .px(unit(2.))
                        .py_0()
                        .text_size(crate::ui::text(13.))
                        .disabled(self.editor.testing),
                ),
            ),
        )
    }
}
