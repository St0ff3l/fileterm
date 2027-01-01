use super::{Interaction, layout};
use crate::{
    Palette, Workspace, tr,
    ui::{secret_input::SecretInput, unit},
};
use gpui_kit::{
    Context, Div, Entity, Focusable, MouseButton, TestSupportExt, Window,
    component::input::InputState, div, prelude::*,
};

impl Interaction {
    pub(super) fn password_field(
        &self,
        input: &Entity<InputState>,
        p: Palette,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Div {
        let label = tr(zh, "密码", "Password");
        let focus = input.read(cx).focus_handle(cx);
        let input_id = input.entity_id();
        let owner = self.owner;
        let control = SecretInput {
            input_id: "ssh-login-password".into(),
            eye_id: "ssh-login-eye".into(),
            accessibility_id: "ssh-login-password",
            label,
            zh,
            disabled: self.busy,
        }
        .render(input, p, w, cx, move |ws, cx| {
            !ws.store.locked
                && ws.active_prompt(owner).is_some_and(|item| {
                    !item.busy
                        && !item.wants_key(cx)
                        && item
                            .fields
                            .last()
                            .is_some_and(|(_, current)| current.entity_id() == input_id)
                })
        });
        let heading = layout::field(label, true, p).when(!self.busy, |heading| {
            heading.on_mouse_down(MouseButton::Left, move |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation();
                focus.focus(w, cx);
            })
        });
        div().min_w_0().flex_none().child(
            div()
                .flex()
                .flex_col()
                .gap(unit(6.))
                .min_w_0()
                .id("ssh-login-password-field")
                .test_support()
                .child(heading)
                .child(control.w_full()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visual::open_workspace;
    use gpui_kit::{App, TestAppContext, px, size, test::TestWindowExt};
    use serde_json::json;

    fn password(ws: &Workspace) -> Entity<InputState> {
        ws.interactions
            .front()
            .unwrap()
            .fields
            .last()
            .unwrap()
            .1
            .clone()
    }

    fn assert_input(input: &Entity<InputState>, cx: &App, masked: bool, value: &str) {
        assert_eq!(input.read(cx).presentation().is_masked(), masked);
        assert_eq!(input.read(cx).value().as_str(), value);
    }

    #[gpui_kit::test]
    fn login_password_keeps_focus_on_mouse_reveal_and_remasks_on_empty(cx: &mut TestAppContext) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let (user, input) = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.request_interaction(
                    json!({
                        "requestId":"login-reveal", "kind":"credentials",
                        "username":"example", "authType":"kubernetes"
                    }),
                    w,
                    cx,
                );
            });
            w.render_frame(cx);
            let ws = view.read(cx);
            let item = ws.interactions.front().unwrap();
            assert!(item.method.is_none());
            let user = item.fields[0].1.clone();
            let input = password(ws);
            assert!(user.read(cx).focus_handle(cx).is_focused(w));
            assert!(w.try_find("ssh-login-eye").is_none());
            assert!(w.try_find("clear-password").is_none());
            assert_input(&input, cx, true, "");
            let field = w.find("ssh-login-password").bounds();
            let row = w.find("ssh-login-password-field").bounds();
            assert_eq!(field.size.height, px(36.));
            assert_eq!(field.top() - row.top(), px(28.));
            w.click_at(
                "ssh-login-password-field",
                gpui_kit::point(px(12.), px(11.)),
                cx,
            );
            (user, input)
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let field = w.find("ssh-login-password").bounds();
            assert!(
                input.read(cx).focus_handle(cx).is_focused(w),
                "label must focus the password"
            );
            let eye = w.find("ssh-login-eye");
            assert_eq!(eye.label(), Some("显示密码"));
            assert_eq!(eye.role(), Some(gpui_kit::Role::Button));
            assert_eq!(eye.checked(), Some(false));
            assert_eq!(eye.bounds().size, size(px(24.), px(24.)));
            assert_eq!(eye.bounds().center().y, field.center().y);
            assert_eq!(field.right() - eye.bounds().right(), px(6.));
            w.input("example-only", cx);
            w.click("ssh-login-eye", cx);
            w.render_frame(cx);
            assert!(input.read(cx).focus_handle(cx).is_focused(w));
            assert_input(&input, cx, false, "example-only");
            assert_eq!(w.find("ssh-login-eye").label(), Some("隐藏密码"));
            assert_eq!(w.find("ssh-login-eye").checked(), Some(true));
            assert!(
                w.find("ssh-login-password")
                    .value()
                    .is_none_or(str::is_empty)
            );
            user.read(cx).focus_handle(cx).focus(w, cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("ssh-login-eye").is_none());
            assert_input(&input, cx, false, "example-only");
            w.click("ssh-login-password", cx);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                cx,
            );
            w.press("backspace", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_input(&input, cx, true, "");
            assert_eq!(w.find("ssh-login-eye").label(), Some("显示密码"));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn password_only_eye_supports_keyboard_activation_without_submitting(cx: &mut TestAppContext) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let input = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.request_interaction(
                    json!({
                        "requestId":"password-only", "kind":"credentials", "passwordOnly":true,
                        "username":"example"
                    }),
                    w,
                    cx,
                );
            });
            w.render_frame(cx);
            let input = password(view.read(cx));
            assert_eq!(view.read(cx).interactions.front().unwrap().fields.len(), 1);
            assert!(input.read(cx).focus_handle(cx).is_focused(w));
            assert_eq!(w.find("ssh-login-eye").label(), Some("Show Password"));
            w.input("example-only", cx);
            input
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.press("tab", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!input.read(cx).focus_handle(cx).is_focused(w));
            w.find("ssh-login-eye");
            for (key, masked) in [("space", false), ("enter", true), ("enter", false)] {
                w.press(key, cx);
                assert_input(&input, cx, masked, "example-only");
                let title = if masked {
                    "Show Password"
                } else {
                    "Hide Password"
                };
                assert_eq!(w.find("ssh-login-eye").label(), Some(title));
                let item = view.read(cx).interactions.front().unwrap();
                assert!(!item.busy && item.error.is_none());
            }
            view.update(cx, |ws, cx| {
                ws.interactions.front_mut().unwrap().busy = true;
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("ssh-login-eye").is_none());
            assert_input(&input, cx, true, "example-only");
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn switching_to_a_key_remasks_the_draft_and_new_requests_start_blank(cx: &mut TestAppContext) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let (input, method) =
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.request_interaction(json!({
                    "requestId":"login-switch", "kind":"credentials", "flowId":"login-first",
                    "username":"example"
                }), w, cx);
                    ws.request_interaction(
                        json!({
                            "requestId":"login-next", "kind":"credentials", "passwordOnly":true,
                            "username":"example"
                        }),
                        w,
                        cx,
                    );
                });
                w.render_frame(cx);
                let ws = view.read(cx);
                let item = ws.interactions.front().unwrap();
                let method = format!("form-select-{}", item.method.as_ref().unwrap().entity_id());
                let input = password(ws);
                w.click("ssh-login-password", cx);
                (input, method)
            });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.input("example-only", cx);
            w.click("ssh-login-eye", cx);
            assert_input(&input, cx, false, "example-only");
            w.click(method.clone(), cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.click(("dropdown-option", 1usize), cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(view.read(cx).interactions.front().unwrap().wants_key(cx));
            assert!(w.try_find("ssh-login-password").is_none());
            assert!(w.try_find("ssh-login-eye").is_none());
            assert_input(&input, cx, true, "example-only");
            w.click(method, cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.click(("dropdown-option", 0usize), cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!view.read(cx).interactions.front().unwrap().wants_key(cx));
            w.find("ssh-login-password");
            assert_input(&input, cx, true, "example-only");
            view.update(cx, |ws, cx| ws.end_interaction_flow("login-first", w, cx));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let next = password(view.read(cx));
            assert_ne!(input.entity_id(), next.entity_id());
            assert_input(&next, cx, true, "");
            assert!(next.read(cx).focus_handle(cx).is_focused(w));
            assert_eq!(w.find("ssh-login-eye").label(), Some("显示密码"));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
