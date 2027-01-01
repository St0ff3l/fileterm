//! Shared command-template tabs and rows used by terminal and batch pickers.
use crate::{
    Palette, icon,
    ui::{button::Size, text, unit},
};
use gpui_kit::{prelude::*, *};

pub(crate) fn folder_tab(
    id: impl Into<ElementId>,
    label: &str,
    count: Option<usize>,
    selected: bool,
    temporary: bool,
    p: Palette,
) -> Stateful<Div> {
    let color = if selected {
        p.info
    } else if temporary {
        p.accent
    } else {
        p.muted
    };
    let mut tab = div()
        .id(id)
        .role(Role::Tab)
        .aria_selected(selected)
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
        .when(selected, |d| {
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
    if let Some(count) = count {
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
    tab
}

pub(crate) fn template_row(
    id: impl Into<ElementId>,
    label: &str,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.to_owned())
        .aria_selected(selected)
        .tab_index(0)
        .flex()
        .items_center()
        .h(unit(26.))
        .text_size(text(11.))
        .font_weight(FontWeight::MEDIUM)
        .px(unit(12.))
        .when(selected, |d| d.bg(p.active))
        .when(!selected, |d| d.hover(|d| d.bg(p.hover)))
        .focus_visible(|d| d.bg(p.active))
        .child(div().truncate().child(label.to_owned()))
}
