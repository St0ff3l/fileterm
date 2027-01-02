//! Input and reveal button shared by ConnectionSecretField's two callers.
use super::{Palette, compact_tip, form_input, inherited_icon, unit};
use crate::tr;
use gpui_kit::{
    App, BoxShadow, ClickEvent, Context, Div, ElementId, Entity, Focusable, MouseButton, Role,
    TestSupportExt, Window,
    component::input::{InputContentType, InputState},
    div,
    prelude::*,
};

pub(crate) fn remask(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    if !input.read(cx).presentation().is_masked() {
        input.update(cx, |s, cx| s.set_masked(true, window, cx));
    }
}

pub(crate) fn mask_empty(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    if input.read(cx).value().is_empty() {
        remask(input, window, cx);
    }
}

pub(crate) struct SecretInput {
    pub input_id: ElementId,
    pub eye_id: ElementId,
    pub accessibility_id: &'static str,
    pub label: &'static str,
    pub zh: bool,
    pub disabled: bool,
}

impl SecretInput {
    pub(crate) fn render<T: 'static>(
        self,
        input: &Entity<InputState>,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<T>,
        can_toggle: impl Fn(&T, &App) -> bool + 'static,
    ) -> Div {
        if self.disabled {
            remask(input, w, cx);
        }
        let wrap = div().relative().flex().items_center().min_w_0().child(
            form_input(input, p, w, cx)
                .id(self.input_id)
                // Match autoComplete="new-password" and keep the secret out
                // of accessibility values even during an explicit reveal.
                .content_type(InputContentType::NewPassword)
                .aria_label(self.label)
                .accessibility_id(self.accessibility_id)
                .w_full()
                .pr(unit(36.))
                .disabled(self.disabled),
        );
        if self.disabled {
            return wrap;
        }
        let owner = cx.weak_entity();
        // A tracked handle owns its tab stop. Scoping it to the input entity
        // prevents a new request or a cleared draft from inheriting focus.
        let eye = w
            .use_keyed_state(("secret-eye", input.entity_id()), cx, |w, cx| {
                let eye = cx.focus_handle().tab_stop(true);
                cx.on_blur(&eye, w, move |_, _, cx| {
                    let _ = owner.update(cx, |_, cx| cx.notify());
                })
                .detach();
                eye
            })
            .read(cx)
            .clone();
        // Like :focus-within, blur only hides the control. It does not undo a
        // deliberate reveal. Emptying the input or disabling it resets masking.
        if !input.read(cx).focus_handle(cx).is_focused(w) && !eye.is_focused(w) {
            return wrap;
        }
        let visible = !input.read(cx).presentation().is_masked();
        let title = if visible {
            tr(self.zh, "隐藏{label}", "Hide {label}")
        } else {
            tr(self.zh, "显示{label}", "Show {label}")
        }
        .replace("{label}", self.label);
        let input = input.clone();
        wrap.child(
            div()
                .id(self.eye_id)
                .role(Role::Button)
                .track_focus(&eye)
                .focus_visible(move |s| {
                    s.shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), p.outline).spread_radius(unit(3.)),
                        BoxShadow::new(unit(0.), unit(0.), p.input).spread_radius(unit(1.)),
                    ])
                })
                .aria_toggled(visible.into())
                .aria_label(title.clone())
                .test_support()
                .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
                .absolute()
                .right(unit(6.))
                .top(unit(6.))
                .size(unit(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(p.button_radius(true))
                .cursor_pointer()
                .text_color(p.faint)
                .hover(move |s| s.text_color(p.text))
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |owner, _: &ClickEvent, w, cx| {
                    cx.stop_propagation();
                    if can_toggle(owner, cx) {
                        input.update(cx, |s, cx| {
                            s.set_masked(!s.presentation().is_masked(), w, cx);
                        });
                        cx.notify();
                    }
                }))
                .child(inherited_icon(
                    if visible { "app-eye-off" } else { "app-eye" },
                    15.,
                )),
        )
    }
}
