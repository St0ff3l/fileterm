//! Mirrors the connection form's FeedbackBubbleItem and inline success message.
use crate::{
    Palette, Workspace, icon, tr,
    ui::{text, unit},
};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Context, Entity, FontWeight, Role, Task, TestSupportExt,
    WeakEntity, Window, base::SelectableText, div, prelude::*, relative,
};
use std::time::Duration;

const ENTER: Duration = Duration::from_millis(240);
const EXIT: Duration = Duration::from_millis(180);
const DISPLAY: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Bubble {
    message: Option<String>,
    exiting: bool,
    sync_ticket: Option<u64>,
    timer: Option<Task<()>>,
}

impl Bubble {
    fn dismiss_after(
        &mut self,
        delay: Duration,
        owner: WeakEntity<Workspace>,
        cx: &mut Context<Self>,
    ) {
        if self.exiting {
            return;
        }
        let ticket = self.sync_ticket;
        self.timer = Some(cx.spawn(async move |state, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let Ok(Some(message)) = state.update(cx, |s, cx| {
                s.exiting = true;
                cx.notify();
                s.message.clone()
            }) else {
                return;
            };
            cx.background_executor().timer(EXIT).await;
            let _ = owner.update(cx, |ws, cx| {
                if let Some(ticket) = ticket {
                    if ws.dismiss_sync_error(ticket) {
                        cx.notify();
                    }
                } else if let Some(editor) = &mut ws.editor
                    && matches!(&editor.feedback, Some(Err(active)) if active == &message)
                {
                    editor.feedback = None;
                    cx.notify();
                }
            });
        }));
    }
}

pub(super) fn error(
    message: &str,
    p: Palette,
    zh: bool,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    error_notice(message, p, zh, w, cx, None)
}

pub(crate) fn error_notice(
    message: &str,
    p: Palette,
    zh: bool,
    w: &mut Window,
    cx: &mut Context<Workspace>,
    sync_ticket: Option<u64>,
) -> AnyElement {
    let sync = sync_ticket.is_some();
    let state: Entity<Bubble> = w.use_keyed_state(
        if sync {
            "sync-error-state"
        } else {
            "editor-error-state"
        },
        cx,
        |_, _| Bubble::default(),
    );
    if state.read(cx).message.as_deref() != Some(message)
        || state.read(cx).sync_ticket != sync_ticket
    {
        let owner = cx.weak_entity();
        state.update(cx, |s, cx| {
            s.message = Some(message.to_owned());
            s.sync_ticket = sync_ticket;
            s.exiting = false;
            s.dismiss_after(DISPLAY, owner, cx);
        });
    }
    let exiting = state.read(cx).exiting;
    let hover = state.clone();
    let owner = cx.weak_entity();
    let close_owner = owner.clone();
    let title = tr(zh, "操作失败", "Operation failed");
    let height = unit(220.).min(w.viewport_size().height * 0.4);
    let bubble = div()
        .absolute()
        .left(unit(28.))
        .right(unit(if sync { 40. } else { 20. }))
        .flex()
        .justify_end()
        .when(sync, |d| d.bottom(unit(44.)))
        .when(!sync, |d| d.bottom(relative(1.)))
        .mb(unit(12.))
        .child(
            div()
                .id(if sync {
                    "sync-error-bubble"
                } else {
                    "editor-error-bubble"
                })
                .test_support()
                .role(Role::Alert)
                .aria_label(title)
                .occlude()
                .w_full()
                .max_w(unit(400.))
                .min_h(unit(48.))
                .flex()
                .items_start()
                .gap(unit(12.))
                .p(unit(12.))
                .rounded(unit(8.))
                .border_1()
                .border_color(p.text.opacity(0.12))
                .bg(p.context_menu)
                .shadow_lg()
                .on_hover(move |inside, _, cx| {
                    hover.update(cx, |s, cx| {
                        if !s.exiting {
                            if *inside {
                                s.timer = None;
                            } else {
                                s.dismiss_after(DISPLAY, owner.clone(), cx);
                            }
                        }
                    })
                })
                .child(
                    div()
                        .flex_none()
                        .w(unit(16.))
                        .h(unit(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("material-close", 15., p.danger)),
                )
                .child(
                    div()
                        .id("editor-error-body")
                        .flex_1()
                        .min_w_0()
                        .max_h(height)
                        .overflow_y_scroll()
                        .child(
                            div()
                                .text_color(p.text)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(text(13.))
                                .line_height(text(20.))
                                .child(title),
                        )
                        .child(
                            div()
                                .mt(unit(5.))
                                .text_size(text(12.))
                                .line_height(text(17.4))
                                .text_color(p.muted)
                                .cursor_text()
                                .child(SelectableText::new(
                                    "editor-error-message",
                                    message.to_owned(),
                                )),
                        ),
                )
                .child(
                    p.close_button(
                        if sync {
                            "sync-dismiss-error"
                        } else {
                            "editor-dismiss-error"
                        },
                        true,
                    )
                    .size(unit(20.))
                    .p_0()
                    .ml(unit(4.))
                    .accessibility_label(tr(zh, "关闭", "Close"))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| {
                            s.dismiss_after(Duration::ZERO, close_owner.clone(), cx);
                        })
                    }),
                ),
        );
    if cx.reduce_motion() {
        return bubble
            .opacity(if exiting { 0. } else { 1. })
            .into_any_element();
    }
    bubble
        .with_animation(
            ("editor-feedback-motion", usize::from(exiting)),
            Animation::new(if exiting { EXIT } else { ENTER }),
            move |d, t| {
                let progress = if exiting {
                    crate::motion::ease_out(1. - t)
                } else {
                    crate::motion::ease_out(t)
                };
                let offset = if exiting { 4. } else { 8. };
                d.opacity(progress).mb(unit(12. - offset * (1. - progress)))
            },
        )
        .into_any_element()
}

#[cfg(all(test, any(windows, target_os = "macos")))]
pub(crate) fn capture(
    view: &Entity<Workspace>,
    w: &mut Window,
    cx: &mut gpui_kit::App,
    mut shot: impl FnMut(&str, &mut Window, &mut gpui_kit::App),
) {
    use gpui_kit::test::TestWindowExt;
    let reduced = cx.reduce_motion();
    cx.set_reduce_motion(true);
    view.update(cx, |ws, _| {
        let editor = ws.editor.as_mut().unwrap();
        editor.revision = fileterm_lib::storage::new_id("draft");
        editor.form["name"] = "Production".into();
        editor.form["host"] = "server.example".into();
        editor.form["username"] = "deploy".into();
        editor.form["group"] = "Default".into();
    });
    for (name, result) in [
        ("connection-saved", Ok("连接已保存".into())),
        (
            "connection-confirmation-timeout",
            Err("连接确认未能及时完成，请重试。".into()),
        ),
        (
            "connection-test-error",
            Err(super::diagnostics::test_failure(
                "command error: SSH hop 1 (Production): SSH connect failed: Connection refused",
                true,
                false,
            )),
        ),
    ] {
        view.update(cx, |ws, cx| {
            ws.editor.as_mut().unwrap().feedback = Some(result);
            cx.notify();
        });
        w.render_frame(cx);
        w.render_frame(cx);
        shot(name, w, cx);
    }
    view.update(cx, |ws, cx| {
        ws.editor.as_mut().unwrap().feedback = None;
        cx.notify();
    });
    cx.set_reduce_motion(reduced);
}
