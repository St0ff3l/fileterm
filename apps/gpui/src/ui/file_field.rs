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
}

impl gpui_kit::RenderOnce for FileField {
    fn render(self, w: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let p = self.p;
        let focused = !self.disabled && self.input.read(cx).focus_handle(cx).is_focused(w);
        self.content
            .flex_1()
            .min_w_0()
            .h(unit(22.))
            .px(unit(6.))
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .rounded(unit(4.))
            .when(!self.disabled && !focused, |d| {
                d.hover(move |s| s.border_color(p.border).bg(p.bg).text_color(p.text))
            })
            .when(focused, |d| {
                d.border_color(p.input_focus_inset)
                    .bg(p.bg)
                    .text_color(p.text)
            })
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
            content: wrapper.text_color(p.faint).child(
                Self::input(format!("{id}-path"), input, label, disabled)
                    .px_0()
                    .text_size(text(12.)),
            ),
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
