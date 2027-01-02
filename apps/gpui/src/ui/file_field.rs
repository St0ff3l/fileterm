use super::{Palette, icon, text, tr, unit};
use gpui_kit::{
    Div, Entity, Focusable, KeyDownEvent, Styled,
    component::input::{Input, InputEvent, InputState},
    div,
    prelude::*,
};

// Compact paths and filters share a single inset border, including the search icon.
#[derive(IntoElement)]
pub(crate) struct FileField {
    input: Entity<InputState>,
    disabled: bool,
    p: Palette,
    content: Div,
    path: Option<(String, &'static str)>,
    transfer: bool,
}

impl gpui_kit::RenderOnce for FileField {
    fn render(self, w: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let p = self.p;
        let focused = !self.disabled && self.input.read(cx).focus_handle(cx).is_focused(w);
        let active_bg = if self.transfer && !p.dark {
            p.hover
        } else {
            p.bg
        };
        let field = self
            .content
            .flex_1()
            .min_w_0()
            .h(unit(22.))
            .px(unit(6.))
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .rounded(unit(4.))
            .when(!self.disabled && !focused, |d| {
                d.hover(move |s| s.border_color(p.border).bg(active_bg).text_color(p.text))
            })
            .when(focused, |d| {
                d.border_color(p.input_focus_inset)
                    .bg(active_bg)
                    .text_color(p.text)
            });
        let Some((id, label)) = self.path else {
            return field.into_any_element();
        };
        let input = Self::input(id, &self.input, label, self.disabled)
            .px_0()
            .text_size(text(12.));
        if !self.transfer {
            return field.child(input).into_any_element();
        }
        // Input paints its own foreground, so the wrapper's hover color
        // alone cannot reproduce the transfer path's muted idle text.
        let key = ("transfer-path", self.input.entity_id());
        let hovered = w.use_keyed_state(key, cx, |_, _| false);
        let active = focused || (!self.disabled && *hovered.read(cx));
        field
            .id(key)
            .child(
                input
                    .font(super::mono(cx))
                    .text_color(if active { p.text } else { p.faint }),
            )
            .on_hover(move |inside, _, cx| {
                hovered.update(cx, |state, cx| {
                    *state = *inside;
                    cx.notify();
                });
            })
            .into_any_element()
    }
}

impl FileField {
    fn input(id: String, state: &Entity<InputState>, label: &'static str, disabled: bool) -> Input {
        Styled::h(Input::new(state), unit(20.))
            .id(id.clone())
            .accessibility_id(id)
            .aria_label(label)
            .appearance(false)
            .disabled(disabled)
    }

    pub(crate) fn path(
        id: &str,
        input: &Entity<InputState>,
        label: &'static str,
        p: Palette,
        disabled: bool,
        wrapper: Div,
    ) -> Self {
        Self {
            input: input.clone(),
            disabled,
            p,
            content: wrapper.text_color(p.faint),
            path: Some((format!("{id}-path"), label)),
            transfer: false,
        }
    }

    pub(crate) fn transfer_path(
        id: &str,
        input: &Entity<InputState>,
        label: &'static str,
        p: Palette,
        disabled: bool,
    ) -> Self {
        Self {
            transfer: true,
            ..Self::path(id, input, label, p, disabled, div())
        }
    }

    pub(crate) fn filter(
        id: &str,
        input: &Entity<InputState>,
        zh: bool,
        p: Palette,
        disabled: bool,
    ) -> Self {
        Self {
            input: input.clone(),
            disabled,
            p,
            path: None,
            transfer: false,
            content: div()
                .flex()
                .items_center()
                .gap(unit(6.))
                .child(icon("app-search", 13., p.faint).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .capture_key_down({
                            let field = input.clone();
                            move |event: &KeyDownEvent, w, cx| {
                                if !disabled && event.keystroke.key == "escape" {
                                    field.update(cx, |s, cx| {
                                        s.set_value("", w, cx);
                                        cx.emit(InputEvent::Change);
                                    });
                                    w.prevent_default();
                                    cx.stop_propagation();
                                }
                            }
                        })
                        .child(
                            Self::input(
                                format!("{id}-filter"),
                                input,
                                tr(zh, "筛选文件", "Filter files"),
                                disabled,
                            )
                            .cleanable(true)
                            .px(unit(2.))
                            .text_size(text(11.))
                            .line_height(text(13.)),
                        ),
                ),
        }
    }
}
