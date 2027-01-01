use crate::ui::PanelButton as _;
use crate::{
    Workspace, icon, tr,
    ui::{text, unit},
};
use gpui_kit::{
    component::{Disableable, WindowExt, button::ButtonVariants, input::Input},
    prelude::*,
    *,
};
use std::time::Instant;

#[derive(Default)]
pub(super) struct LockUi {
    busy: bool,
    error: Option<&'static str>,
    shake: Option<Instant>,
}

impl LockUi {
    pub(super) fn clear_error(&mut self) {
        self.error = None;
        self.shake = None;
    }
    fn offset(&self, w: &mut Window, cx: &App) -> f32 {
        let Some(start) = self.shake else { return 0. };
        let phase = start.elapsed().as_secs_f32() / 0.38;
        if phase >= 1. || cx.reduce_motion() {
            return 0.;
        }
        w.request_animation_frame();
        let frames = [0., -5., 5., -5., 5., 0.];
        let i = (phase * 5.).floor() as usize;
        frames[i] + (frames[i + 1] - frames[i]) * crate::motion::ease_in_out((phase * 5.).fract())
    }
}

impl Workspace {
    fn unlock_error(&mut self, empty: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.lock_ui.error = Some(if empty {
            tr(self.zh, "请输入密码。", "Please enter your password.")
        } else {
            tr(
                self.zh,
                "密码不正确，请重试。",
                "Incorrect password. Try again.",
            )
        });
        self.lock_ui.shake = Some(Instant::now());
        cx.focus_view(&self.password, w);
        cx.notify();
    }

    pub(super) fn unlock(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.lock_ui.busy || !self.store.locked || w.has_active_dialog(cx) {
            return;
        }
        let password = self.password.read(cx).value().to_string();
        if password.is_empty() {
            return self.unlock_error(true, w, cx);
        }
        self.lock_ui.clear_error();
        self.lock_ui.busy = true;
        let job = self.store.verify_unlock(password);
        self.password
            .update(cx, |input, cx| input.set_value("", w, cx));
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await;
            let _ = view.update_in(cx, |ws, w, cx| {
                ws.lock_ui.busy = false;
                let unlocked = match result {
                    Ok(Ok(Some(library))) => ws.store.unlock(library).is_ok(),
                    Ok(Ok(None)) => return ws.unlock_error(false, w, cx),
                    _ => false,
                };
                if !unlocked {
                    ws.lock_ui.error = Some(tr(
                        ws.zh,
                        "加载工作区失败，请重试。",
                        "Unable to load the workspace. Try again.",
                    ));
                    cx.focus_view(&ws.password, w);
                    cx.notify();
                    return;
                }
                ws.ui_preferences_changed(None, w, cx);
                ws.resume_library(cx);
                ws.load_fonts(cx);
                ws.last_input = Instant::now();
                if let Some(child) = ws.editor_window
                    && child != w.window_handle()
                    && let Some(i) = ws.active_prompt(child)
                {
                    let _ = child.update(cx, |_, w, cx| i.focus(w, cx));
                }
                if let Some(i) = ws.active_prompt(w.window_handle()) {
                    i.focus(w, cx);
                } else if ws.sessions.active.is_some() {
                    ws.sessions.focus.focus(w, cx);
                } else {
                    ws.focus.focus(w, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn return_to_unlock(&self, cx: &mut Context<Self>) {
        if !self.store.locked {
            return;
        }
        let main = self.main_window;
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            let Some(view) = owner.upgrade() else { return };
            if !view.read(cx).store.locked {
                return;
            }
            let _ = main.update(cx, |_, w, cx| {
                #[cfg(any(windows, target_os = "linux"))]
                crate::tray::restore(w, cx);
                #[cfg(not(any(windows, target_os = "linux")))]
                w.activate_window();
                if !w.has_active_dialog(cx) {
                    view.read(cx)
                        .password
                        .read(cx)
                        .focus_handle(cx)
                        .focus(w, cx);
                }
            });
        });
    }

    pub(super) fn locked_child(&self, w: &Window, cx: &Context<Self>) -> Div {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                self.palette
                    .panel_button("return-to-unlock", self.zh, w)
                    .primary()
                    .panel_label(tr(
                        self.zh,
                        "返回主窗口解锁",
                        "Return to main window to unlock",
                    ))
                    .on_click(cx.listener(|ws, _, _, cx| ws.return_to_unlock(cx))),
            )
    }

    pub(super) fn lock_screen(&self, w: &mut Window, cx: &Context<Self>) -> Div {
        self.lock_ui.surface(
            &self.password,
            self.zh,
            w,
            cx,
            false,
            cx.listener(|ws, _, w, cx| ws.unlock(w, cx)),
        )
    }
}

impl LockUi {
    pub(crate) fn surface(
        &self,
        password: &Entity<gpui_kit::component::input::InputState>,
        zh: bool,
        w: &mut Window,
        cx: &App,
        preview: bool,
        on_unlock: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let p = *cx.global::<crate::Palette>();
        let busy = self.busy;
        let active = !busy && (preview || !password.read(cx).value().is_empty());
        let focused = password.read(cx).focus_handle(cx).is_focused(w);
        let action = tr(zh, "解锁会话", "Unlock session");
        let button = p
            .icon_button(if preview { "preview-unlock" } else { "unlock" })
            .size(unit(32.))
            .p_0()
            .when(active, |b| b.primary())
            .when(!active, |b| b.ghost())
            .map(crate::ui::button_tip(action))
            .when(active, |b| {
                b.shadow(vec![
                    BoxShadow::new(unit(0.), unit(2.), p.accent.opacity(0.35))
                        .blur_radius(unit(8.)),
                ])
            })
            .loading(busy)
            .disabled(!active)
            .child(icon(
                "app-arrow-right",
                14.,
                if active { p.on_accent } else { p.muted },
            ))
            .on_click(on_unlock);
        let field = div()
            .id(if preview {
                "preview-field"
            } else {
                "lock-field"
            })
            .w_full()
            .h(unit(42.))
            .flex()
            .items_center()
            .pl(unit(12.))
            .pr(unit(4.))
            .gap(unit(6.))
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .bg(p.input)
            .when(!focused, |d| {
                d.hover(move |s| s.border_color(p.field_hover_border()))
            })
            .when(focused, |d| p.focused_field(d, "lock-focus-inset"))
            .child(
                div()
                    .flex()
                    .mr(unit(4.))
                    .child(icon("app-lock", 14., p.faint.opacity(0.65))),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Styled::h(Input::new(password), unit(40.))
                        .aria_label(tr(zh, "密码", "Password"))
                        .text_size(text(14.))
                        .appearance(false)
                        .bordered(false)
                        .p_0()
                        .w_full()
                        .disabled(busy),
                ),
            )
            .child(button)
            .test_support();
        let mark = div()
            .size(unit(56.))
            .mb(unit(16.))
            .rounded(unit(16.))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(p.border.blend(p.highlight.opacity(0.38)))
            .bg(linear_gradient(
                145.,
                linear_color_stop(p.card.blend(p.highlight.opacity(0.18)), 0.),
                linear_color_stop(p.card.blend(p.highlight.opacity(0.06)), 1.),
            ))
            .shadow(vec![
                BoxShadow::new(unit(0.), unit(8.), p.highlight.opacity(0.14))
                    .blur_radius(unit(20.)),
            ])
            .child(icon("app-shield-check", 28., p.highlight));
        let title = tr(zh, "FileTerm 已锁定", "FileTerm is locked");
        let compact = w.viewport_size().width <= unit(480.);
        let card = div()
            .id("session-lock-card")
            .relative()
            .left(unit(self.offset(w, cx)))
            .flex()
            .flex_col()
            .items_center()
            .w(unit(340.))
            .max_w_full()
            .px(unit(if compact { 20. } else { 28. }))
            .pt(unit(if compact { 26. } else { 36. }))
            .pb(unit(if compact { 24. } else { 32. }))
            .bg(p.card.blend(p.bg.opacity(0.04)))
            .border_1()
            .border_color(p.border.blend(p.highlight.opacity(0.24)))
            .rounded(unit(20.))
            .shadow(vec![
                BoxShadow::new(unit(0.), unit(24.), p.bg.opacity(0.8)).blur_radius(unit(64.)),
                BoxShadow::new(unit(0.), unit(2.), p.highlight.opacity(0.08)).blur_radius(unit(8.)),
            ])
            .child(mark)
            .child(
                div()
                    .text_size(text(18.))
                    .line_height(text(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(unit(6.))
                    .child(title),
            )
            .child(
                div()
                    .text_size(text(12.5))
                    .line_height(text(18.75))
                    .text_color(p.muted)
                    .text_center()
                    .max_w(unit(270.))
                    .mb(unit(22.))
                    .child(tr(
                        zh,
                        "为了保护当前工作区，请输入密码解锁。",
                        "Enter password to unlock the workspace.",
                    )),
            )
            .child(field)
            .children(self.error.map(|error| {
                crate::ui::inline_notice(div())
                    .id("unlock-error")
                    .flex()
                    .items_center()
                    .justify_center()
                    .role(Role::Alert)
                    .w_full()
                    .mt(unit(10.))
                    .px(unit(12.))
                    .py(unit(6.))
                    .text_size(text(12.))
                    .line_height(text(16.8))
                    .border_color(p.danger.opacity(0.25))
                    .bg(p.danger.opacity(0.1))
                    .text_color(p.danger)
                    .child(error)
                    .test_support()
            }))
            .test_support();
        div()
            .relative()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .px(unit(16.))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, _| {
                        let step = unit(42.);
                        let radius = bounds.size.width.min(bounds.size.height) * 0.25;
                        for (x, y, opacity) in [(0.5, 0.29, 0.16), (0.92, 1.06, 0.08)] {
                            let center = bounds.origin
                                + point(bounds.size.width * x, bounds.size.height * y);
                            let rect = Bounds::new(
                                center - point(radius, radius),
                                size(radius * 2., radius * 2.),
                            );
                            w.paint_drop_shadows(
                                rect,
                                radius.into(),
                                &[
                                    BoxShadow::new(
                                        unit(0.),
                                        unit(0.),
                                        p.highlight.opacity(opacity),
                                    )
                                    .blur_radius(radius * 1.5),
                                ],
                            );
                        }
                        let mut x = bounds.left();
                        let mut y = bounds.top();
                        let color = p.border_default.opacity(0.46 * 0.28);
                        let fade = bounds.size.height * 0.18;
                        while x < bounds.right() {
                            let clear = color.opacity(0.);
                            for (top, from, to) in [
                                (bounds.top(), clear, color),
                                (bounds.bottom() - fade, color, clear),
                            ] {
                                w.paint_quad(fill(
                                    Bounds::new(point(x, top), size(unit(1.), fade)),
                                    linear_gradient(
                                        180.,
                                        linear_color_stop(from, 0.),
                                        linear_color_stop(to, 1.),
                                    ),
                                ));
                            }
                            w.paint_quad(fill(
                                Bounds::new(
                                    point(x, bounds.top() + fade),
                                    size(unit(1.), bounds.size.height - fade * 2.),
                                ),
                                color,
                            ));
                            x += step;
                        }
                        while y < bounds.bottom() {
                            w.paint_quad(fill(
                                Bounds::new(
                                    point(bounds.left(), y),
                                    size(bounds.size.width, unit(1.)),
                                ),
                                color.opacity(
                                    ((y - bounds.top()).min(bounds.bottom() - y) / fade).min(1.),
                                ),
                            ));
                            y += step;
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .w_full()
                    .h(unit(48.))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(card)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{FocusHandle, Focusable, test::TestWindowExt};
    #[gpui_kit::test]
    fn locked_child_returns_focus_without_unlocking(cx: &mut gpui_kit::TestAppContext) {
        let (view, main, root) = crate::visual::open_workspace(cx);
        let handle = main.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.focus.focus(w, cx);
            });
            w.window_handle()
        });
        let (_, child) = cx.add_window_view(|w, cx| {
            view.update(cx, |ws, _| ws.editor_window = Some(w.window_handle()));
            gpui_kit::base::Root::new(view.clone(), w, cx)
        });
        child.update(|w, cx| {
            w.render_frame(cx);
            w.click("return-to-unlock", cx);
        });
        child.run_until_parked();
        child.update(|_, cx| {
            handle
                .update(cx, |_, w, cx| {
                    let ws = view.read(cx);
                    assert!(ws.store.locked);
                    assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                })
                .unwrap()
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn empty_submission_stays_locked_and_typing_clears_warning(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.find("session-lock-card").bounds().size.width,
                super::unit(340.)
            );
            assert_eq!(w.find("lock-field").bounds().size.height, super::unit(42.));
            let field = w.find("lock-field").bounds();
            let inset = w.find("lock-focus-inset").bounds();
            let input = w
                .find(("input", view.read(cx).password.entity_id()))
                .bounds();
            assert_eq!(inset.size.height, super::unit(40.));
            assert_eq!(input.size.height, super::unit(40.));
            assert_eq!(input.left() - field.left(), super::unit(37.));
            assert_eq!(field.right() - input.right(), super::unit(43.));
            let focus: FocusHandle = view.read(cx).password.read(cx).focus_handle(cx);
            assert!(focus.is_focused(w));
            w.press("enter", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let ws = view.read(cx);
            assert!(ws.store.locked && !ws.lock_ui.busy);
            assert_eq!(ws.lock_ui.error, Some("请输入密码。"));
            w.render_frame(cx);
            assert!(w.find("unlock-error").bounds().size.height > super::unit(0.));
        });
        cx.simulate_keystrokes("ctrl-shift-t x");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.store.locked && ws.lock_ui.error.is_none());
            assert_eq!(ws.sessions.order.len(), 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui_kit::test]
    fn incorrect_password_refocuses_and_retry_restores_home(cx: &mut gpui_kit::TestAppContext) {
        // Password verification wakes the UI from a real Tokio blocking worker.
        cx.executor().allow_parking();
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let settings = serde_json::json!({
                    "lockPassword": "fixture",
                    "lockEnabled": true,
                    "idleLockMinutes": 3
                });
                let flags = fileterm_lib::commands::app_set_security_settings(
                    ws.store.app.clone(),
                    serde_json::from_value(settings).unwrap(),
                )
                .unwrap();
                ws.store.has_lock_password = flags.has_lock_password;
                ws.lock(w, cx);
            });
        });
        for (password, valid) in [("wrong", false), ("fixture", true)] {
            cx.update(|w, cx| {
                w.render_frame(cx);
                view.update(cx, |ws, cx| {
                    ws.password
                        .update(cx, |input, cx| input.set_value(password, w, cx));
                    ws.unlock(w, cx);
                    ws.unlock(w, cx);
                    assert!(ws.lock_ui.busy && ws.store.locked);
                    assert!(ws.password.read(cx).value().is_empty());
                });
            });
            crate::visual::run_until(&view, cx, std::time::Duration::from_secs(10), |_, cx| {
                !view.read(cx).lock_ui.busy
            });
            cx.update(|w, cx| {
                w.render_frame(cx);
                let ws = view.read(cx);
                assert_eq!(ws.store.locked, !valid);
                if valid {
                    assert!(ws.focus.is_focused(w));
                    assert!(w.try_find("session-lock-card").is_none());
                } else {
                    assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                    assert!(w.try_find("unlock-error").is_some());
                }
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders lock states with Metal"]
    fn mac_region_previews_lock() {
        use crate::visual::region_previews::{capture, park_mouse, render_regions};
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            app.update_window(main, |_, w, cx| {
                cx.set_reduce_motion(true);
                view.update(cx, |ws, cx| {
                    ws.store.has_lock_password = true;
                    ws.lock(w, cx);
                });
                park_mouse(w, cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                assert!(
                    view.read(cx)
                        .password
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w)
                );
                capture(dir, "security-lock-focused", w, cx);
                view.update(cx, |ws, cx| ws.unlock_error(false, w, cx));
                w.render_frame(cx);
                w.find("unlock-error");
                capture(dir, "security-lock-invalid", w, cx);
            })
            .unwrap();
        }));
    }
}
