use super::{Palette, unit};
use gpui_kit::base::A11yDisabledExt;
use gpui_kit::{
    base::{Transition, transition},
    prelude::*,
    *,
};
use std::time::Duration;

pub(crate) struct Toggle {
    pub id: SharedString,
    pub label: SharedString,
    pub checked: bool,
    pub disabled: bool,
    pub p: Palette,
}

impl Toggle {
    pub fn on_change(
        self,
        change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        Control(self, change)
    }
}

#[derive(IntoElement)]
struct Control<F: Fn(bool, &mut Window, &mut App) + 'static>(Toggle, F);

impl<F: Fn(bool, &mut Window, &mut App) + 'static> RenderOnce for Control<F> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Control(
            Toggle {
                id,
                label,
                checked,
                disabled,
                p,
            },
            change,
        ) = self;
        let amount = w.with_element_namespace(id.clone(), |w| {
            transition(
                "checked",
                if checked { 1f32 } else { 0. },
                Transition::new(Duration::from_millis(150)).ease(crate::motion::ease_out),
                w,
                cx,
            )
        });
        div()
            .id(id)
            .role(Role::Switch)
            .aria_label(label)
            .aria_toggled(checked.into())
            .flex()
            .items_center()
            .flex_none()
            .w(unit(32.))
            .h(unit(18.))
            .rounded_full()
            .border(unit(1.))
            .border_color(super::theme::mix(p.border, p.accent, amount))
            .bg(super::theme::mix(p.chip, p.accent, amount))
            .when(disabled, |d| d.opacity(0.45).cursor_not_allowed())
            .when(!disabled, |d| {
                d.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus_visible(move |s| {
                        s.shadow(vec![
                            BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                .spread_radius(unit(2.)),
                        ])
                    })
                    .hover(move |s| s.border_color(p.border_default))
                    .on_click(move |_, w, cx| change(!checked, w, cx))
            })
            .child(
                div()
                    .id("switch-thumb")
                    .test_support()
                    .ml(unit(2. + 14. * amount))
                    .size(unit(12.))
                    .rounded_full()
                    .bg(if checked { p.on_accent } else { p.text }),
            )
            .test_support()
            .a11y_disabled(disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::{Palette, Toggle};
    use gpui_kit::{Window, div, prelude::*, px, test::TestWindowExt};

    #[derive(Default)]
    struct Fixture {
        checked: bool,
        changes: u32,
        disabled: bool,
    }

    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = cx.weak_entity();
            div().child(
                Toggle {
                    id: "sample".into(),
                    label: "Toggle".into(),
                    checked: self.checked,
                    disabled: self.disabled,
                    p: Palette::new("fileterm-dark"),
                }
                .on_change(move |next, _, cx| {
                    view.update(cx, |owner, cx| {
                        owner.checked = next;
                        owner.changes += 1;
                        cx.notify()
                    })
                    .unwrap();
                }),
            )
        }
    }

    #[gpui_kit::test]
    fn pointer_keyboard_and_disabled(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, _| Fixture::default());
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.render_frame(cx);
            assert_eq!(
                w.find("sample").bounds().size,
                gpui_kit::size(px(32.), px(18.))
            );
            w.click("sample", cx);
            assert!(view.read(cx).checked);
            w.render_frame(cx);
            assert_eq!(
                w.find("switch-thumb").bounds().left() - w.find("sample").bounds().left(),
                px(17.)
            );
            w.press("space", cx);
            assert!(!view.read(cx).checked, "changes {}", view.read(cx).changes);
            assert_eq!(view.read(cx).changes, 2);
            view.update(cx, |v, cx| {
                v.disabled = true;
                cx.notify()
            });
            w.render_frame(cx);
            w.click("sample", cx);
            assert_eq!(view.read(cx).changes, 2);
        });
    }
}
