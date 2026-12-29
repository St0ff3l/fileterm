use super::{Palette, text};
use crate::ui::unit;
use gpui_kit::{component::dialog::AlertDialog, prelude::*, *};

// Keep the native alert footer so Escape, focus trapping and initial Cancel
// focus for destructive actions stay under the same dialog host.
pub fn action(
    dialog: AlertDialog,
    cx: &App,
    title: impl IntoElement,
    description: Option<impl IntoElement>,
) -> AlertDialog {
    let p = cx.global::<Palette>();
    let header = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(unit(10.))
        .whitespace_normal()
        .child(
            div()
                .text_color(p.text)
                .text_size(text(18.))
                .line_height(text(21.6))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(description.map(|body| {
            div()
                .min_w_0()
                .text_color(p.muted)
                .text_size(text(14.))
                .line_height(text(23.1))
                .child(body)
        }));
    dialog
        .confirm()
        .centered()
        .width(unit(540.))
        .max_w_full()
        .close_button(false)
        .bg(p.modal)
        .rounded(unit(18.))
        .border_1()
        .border_color(p.border)
        .px(unit(24.))
        .pt(unit(24.))
        .pb(unit(12.))
        .gap(unit(12.))
        .title(header)
}
