use super::{Palette, unit};
use gpui_kit::{
    base::{Checkbox, CheckboxState, Transition, transition},
    prelude::*,
    *,
};
use std::time::Duration;

pub(crate) fn drag_handle(color: Hsla) -> Div {
    div()
        .size(unit(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(unit(2.))
        .children((0..2).map(|_| {
            div()
                .flex()
                .flex_col()
                .gap(unit(2.))
                .children((0..3).map(|_| div().size(unit(3.)).rounded_full().bg(color)))
        }))
}

/// FileTerm's circular checkbox. The base control owns keyboard and accessibility semantics.
pub struct SelectionControl {
    id: ElementId,
    label: SharedString,
    checked: bool,
    disabled: bool,
    target: bool,
    mixed: bool,
    sortable: bool,
    square: bool,
    small: bool,
    card_detail: Option<SharedString>,
}

impl SelectionControl {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: SharedString::default(),
            checked: false,
            disabled: false,
            target: false,
            mixed: false,
            sortable: false,
            square: false,
            small: false,
            card_detail: None,
        }
    }

    /// Overview cards use a square checkbox with an accessible name but no caption.
    pub(crate) fn square(mut self, name: impl Into<SharedString>) -> Self {
        self.square = true;
        self.label = name.into();
        self
    }

    pub(crate) fn small_square(mut self, name: impl Into<SharedString>) -> Self {
        self.small = true;
        self.square(name)
    }

    pub(crate) fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    pub(crate) fn card(mut self, detail: impl Into<SharedString>) -> Self {
        self.card_detail = Some(detail.into());
        self
    }

    pub(crate) fn target(mut self) -> Self {
        self.target = true;
        self
    }

    pub(crate) fn mixed(mut self, value: bool) -> Self {
        self.mixed = value;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn checked(mut self, value: bool) -> Self {
        self.checked = value;
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn on_change(
        self,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        Control(self, change)
    }
}

#[derive(IntoElement)]
struct Control<F: Fn(&bool, &mut Window, &mut App) + 'static>(SelectionControl, F);

impl<F: Fn(&bool, &mut Window, &mut App) + 'static> RenderOnce for Control<F> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Control(control, change) = self;
        let label = control.label.clone();
        let square = control.square;
        let target = control.target;
        let sortable = control.sortable;
        let detail = control.card_detail.clone();
        let checkbox = control.into_checkbox(w, cx, change);
        if square {
            return checkbox;
        }
        if let Some(detail) = detail {
            let p = *cx.global::<Palette>();
            return checkbox
                .w_full()
                .flex_row_reverse()
                .items_center()
                .gap(unit(16.))
                .px(unit(16.))
                .py(unit(14.))
                .rounded(unit(6.))
                .border_1()
                .border_color(p.border)
                .bg(p.card)
                .hover(|d| d.bg(p.hover))
                .child(
                    div()
                        .flex_1()
                        .when(sortable, |d| d.pr(unit(52.)))
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(4.))
                        .child(
                            div()
                                .text_size(super::text(13.))
                                .line_height(super::text(16.))
                                .font_weight(FontWeight::BOLD)
                                .child(label),
                        )
                        .when(!detail.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(super::text(12.))
                                    .line_height(super::text(18.))
                                    .text_color(p.faint)
                                    .child(detail),
                            )
                        }),
                )
                .when(sortable, |card| {
                    card.rounded(unit(8.))
                        .child(drag_handle(p.faint.opacity(0.8)))
                });
        }
        if target {
            return checkbox
                .items_center()
                .min_h(unit(14.))
                .gap(unit(8.))
                .child(
                    div()
                        .min_w_0()
                        .text_size(super::text(11.))
                        .truncate()
                        .child(label),
                );
        }
        checkbox
            .items_start()
            .gap(unit(8.))
            .child(div().min_w_0().whitespace_normal().child(label))
    }
}

impl SelectionControl {
    pub(crate) fn session_row(
        self,
        number: usize,
        title: String,
        is_current: bool,
        w: &mut Window,
        cx: &mut App,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Checkbox {
        let p = *cx.global::<Palette>();
        let checked = self.checked;
        self.into_checkbox(w, cx, change)
            .flex_none()
            .items_center()
            .text_size(super::text(11.))
            .line_height(super::text(14.))
            .gap(unit(8.))
            .px(unit(8.))
            .py(unit(6.))
            .rounded(unit(5.))
            .text_color(if checked { p.text } else { p.faint })
            .when(checked, |d| d.bg(p.accent_muted))
            .hover(move |d| {
                d.text_color(p.text)
                    .bg(if checked { p.focus_ring } else { p.hover })
            })
            .child(crate::icon(
                "app-terminal",
                12.,
                if checked {
                    p.info.opacity(0.9)
                } else {
                    p.faint.opacity(0.6)
                },
            ))
            .child(
                div()
                    .flex_none()
                    .font(crate::ui::mono(cx))
                    .text_size(crate::ui::text(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .rounded(unit(4.))
                    .px(unit(4.))
                    .py(unit(1.))
                    .bg(if checked { p.focus_ring } else { p.chip })
                    .text_color(if checked { p.info } else { p.faint })
                    .opacity(0.8)
                    .child(format!("#{number}")),
            )
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(is_current, |d| {
                d.child(
                    div()
                        .id("dock-current-badge")
                        .test_support()
                        .flex_none()
                        .text_size(crate::ui::text(9.))
                        .line_height(crate::ui::text(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .rounded(unit(4.))
                        .border_1()
                        .border_color(p.success)
                        .text_color(p.success)
                        .bg(p.success.opacity(if p.dark { 0.12 } else { 0.1 }))
                        .px(unit(4.))
                        .py(unit(1.))
                        .child(crate::tr(p.zh, "当前", "CURRENT")),
                )
            })
    }

    pub(crate) fn into_checkbox(
        self,
        w: &mut Window,
        cx: &mut App,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Checkbox {
        let Self {
            id,
            label,
            checked,
            disabled,
            target,
            mixed,
            square,
            small,
            ..
        } = self;
        let p = *cx.global::<Palette>();
        let amount = w.with_element_namespace(id.clone(), |w| {
            transition(
                "checked",
                if checked || mixed { 1f32 } else { 0. },
                Transition::new(Duration::from_millis(120)).ease(crate::motion::ease_out),
                w,
                cx,
            )
        });
        let group: SharedString = format!("selection-{id:?}").into();
        let focus = w
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let indicator = div()
            .id("selection-indicator")
            .test_support()
            .when(target, |d| {
                d.shadow(vec![
                    BoxShadow::new(unit(0.), unit(1.), black().opacity(0.05)).blur_radius(unit(2.)),
                ])
            })
            .when(
                !disabled && focus.is_focused(w) && w.last_input_was_keyboard(),
                |d| {
                    d.shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                            .spread_radius(unit(if target || small { 2. } else { 3. })),
                    ])
                },
            )
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(!target && !square, |d| d.mt(unit(1.)))
            .size(unit(if small {
                12.
            } else if square {
                16.
            } else {
                14.
            }))
            .when_else(
                square,
                |d| d.rounded(unit(if small { 3. } else { 4. })),
                |d| d.rounded_full(),
            )
            .bg(if square && (checked || mixed) {
                p.accent
            } else if small || target && (checked || mixed) {
                p.bg.opacity(0.)
            } else {
                p.bg
            })
            .border(unit(if target { 1.2 } else { 1. }))
            .border_color(if small {
                if checked || mixed {
                    p.accent
                } else {
                    p.border_default
                }
            } else if square && !checked {
                p.faint
            } else {
                super::theme::mix(p.border, p.outline, amount)
            })
            .when(!disabled && !checked && !mixed, |d| {
                d.group_hover(group.clone(), move |s| {
                    if target {
                        s.border_color(p.border_strong).bg(p.hover)
                    } else {
                        s.border_color(p.faint)
                    }
                })
            })
            .when(small && !disabled && (checked || mixed), |d| {
                d.group_hover(group.clone(), move |s| {
                    s.bg(p.accent_hover).border_color(p.accent_hover)
                })
            })
            .child(if square && mixed {
                div()
                    .id("selection-dash")
                    .test_support()
                    .w(unit(if small { 6. } else { 9. }))
                    .h(unit(1.5))
                    .rounded(unit(1.))
                    .bg(p.on_accent)
            } else if square {
                div()
                    .id("selection-square")
                    .test_support()
                    .when(checked, |d| {
                        d.child(crate::icon(
                            "app-check",
                            if small { 10. } else { 12. },
                            p.on_accent,
                        ))
                    })
            } else if mixed {
                div()
                    .id("selection-dash")
                    .test_support()
                    .w(unit(6.))
                    .h(unit(1.5))
                    .bg(p.info)
            } else {
                div()
                    .id("selection-dot")
                    .test_support()
                    .rounded_full()
                    .size(unit(7. * amount))
                    .bg(p.outline)
            });
        Checkbox::new(id)
            .group(group)
            .checked(checked)
            .indeterminate(mixed)
            .disabled(disabled)
            .accessibility_label(label)
            .flex()
            .when(disabled, |d| d.opacity(0.4).cursor_not_allowed())
            .when(!disabled, |d| d.cursor_pointer())
            .track_focus(&focus)
            .on_change(move |state, _, w, cx| {
                w.prevent_default();
                change(&(state == CheckboxState::Checked), w, cx)
            })
            .child(indicator)
    }
}

pub(crate) fn radio_mark(p: Palette, checked: bool) -> Div {
    div()
        .flex_none()
        .size(unit(14.))
        .rounded_full()
        .border_1()
        .border_color(if checked { p.highlight } else { p.border })
        .bg(p.bg)
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |d| {
            d.child(div().size(unit(7.)).rounded_full().bg(p.highlight))
        })
}

pub(crate) fn radio_card(
    id: impl Into<ElementId>,
    label: &'static str,
    index: usize,
    count: usize,
    checked: bool,
    disabled: bool,
) -> gpui_kit::base::Radio {
    gpui_kit::base::Radio::new(id)
        .set_position(index + 1, count)
        .accessibility_label(label)
        .checked(checked)
        .disabled(disabled)
        .flex()
        .min_w_0()
        .border_1()
        .when(!disabled, |card| card.cursor_pointer())
}

pub(crate) fn radio_option(
    id: impl Into<ElementId>,
    label: &'static str,
    p: Palette,
    checked: bool,
    disabled: bool,
) -> gpui_kit::base::Radio {
    gpui_kit::base::Radio::new(id)
        .accessibility_label(label)
        .checked(checked)
        .disabled(disabled)
        .flex()
        .items_center()
        .gap(unit(8.))
        .text_size(super::text(13.))
        .text_color(p.text)
        .when(disabled, |r| r.opacity(0.4).cursor_not_allowed())
        .when(!disabled, |r| {
            r.cursor_pointer()
                .focus_visible(move |s| s.bg(p.accent_muted))
        })
        .child(radio_mark(p, checked))
}

#[cfg(test)]
mod tests {
    use super::{Palette, SelectionControl, unit};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Window, div, prelude::*, size};

    struct Fixture(bool, bool);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().child(
                SelectionControl::new("target-test")
                    .target()
                    .checked(self.0)
                    .mixed(self.1)
                    .label("Remember")
                    .on_change(cx.listener(|view, value, _, cx| {
                        assert_ne!(view.0, *value);
                        view.0 = *value;
                        view.1 = false;
                        cx.notify();
                    })),
            )
        }
    }

    #[gpui_kit::test]
    fn target_pointer_and_keyboard(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_global(Palette::new("fileterm-dark")));
        let (view, cx) = cx.add_window_view(|_, _| Fixture(false, true));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.render_frame(cx);
            assert_eq!(
                w.find("selection-indicator").bounds().size,
                size(unit(14.), unit(14.))
            );
            assert_eq!(w.find("selection-dash").bounds().size.width, unit(6.));
            w.click("target-test", cx);
            w.render_frame(cx);
            assert!(view.read(cx).0);
            assert_eq!(w.find("selection-dot").bounds().size.width, unit(7.));
            w.press("space", cx);
            assert!(!view.read(cx).0);
        });
    }
}
