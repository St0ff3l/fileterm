use crate::ui::selection::SelectionControl;
use crate::{
    Workspace, icon, tr,
    ui::{text, unit},
};
use fileterm_lib::{commands, services::action_review::ACTION_APPROVAL_TIMEOUT};
use gpui_kit::{
    base::FocusTrapElement,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariant, ButtonVariants},
        scroll::ScrollableElement,
    },
    prelude::*,
    *,
};
use serde_json::Value;

pub(crate) struct Pending {
    id: String,
    request: Value,
    focus: FocusHandle,
    pub(super) acknowledged: bool,
    busy: bool,
    error: Option<String>,
}

impl Pending {
    fn allowed(&self) -> bool {
        !self.busy && (self.request["requiresRiskAcknowledgement"] == false || self.acknowledged)
    }
}

impl Workspace {
    pub(crate) fn queue_approval(
        &mut self,
        request: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = request["requestId"].as_str() else {
            return;
        };
        if !matches!(request["source"].as_str(), Some("cli" | "mcp"))
            || id.trim().is_empty()
            || id.len() > 200
            || id.trim() != id
            || id.chars().any(char::is_control)
            || self.approvals.iter().any(|p| p.id == id)
        {
            return;
        }
        let id = id.to_owned();
        self.approvals.push_back(Pending {
            id: id.clone(),
            request,
            focus: cx.focus_handle(),
            acknowledged: false,
            busy: false,
            error: None,
        });
        #[cfg(any(windows, target_os = "linux"))]
        if !cfg!(test) {
            crate::tray::restore(w, cx);
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        w.activate_window();
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            cx.background_executor()
                .timer(ACTION_APPROVAL_TIMEOUT)
                .await;
            let _ = view.update_in(cx, |ws, w, cx| ws.finish_approval(&id, w, cx));
        })
        .detach();
    }

    fn finish_approval(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.approvals.iter().position(|p| p.id == id) else {
            return;
        };
        let item = self.approvals.remove(index).unwrap();
        if item.focus.contains_focused(w, cx) && !self.store.locked && self.approvals.is_empty() {
            if self.sessions.active.is_some() {
                self.sessions.focus.focus(w, cx)
            } else {
                self.focus.focus(w, cx)
            }
        }
        cx.notify();
    }

    fn resolve_approval(
        &mut self,
        id: &str,
        approve: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.approvals.front_mut() else {
            return;
        };
        if self.store.locked || item.id != id || item.busy || (approve && !item.allowed()) {
            return;
        }
        item.busy = true;
        let id = id.to_owned();
        let app = self.store.app.clone();
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = commands::app_resolve_action_approval(app, id.clone(), approve).await;
            let _ = view.update_in(cx, |ws, w, cx| match result {
                Ok(()) => ws.finish_approval(&id, w, cx),
                Err(e) => {
                    if let Some(item) = ws.approvals.front_mut().filter(|p| p.id == id) {
                        item.busy = false;
                        item.error = Some(e.to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn approval(
        &self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let item = &self.approvals[0];
        let p = self.palette;
        let zh = self.zh;
        if !item.focus.contains_focused(w, cx) {
            item.focus.focus(w, cx);
        }
        let req = &item.request;
        let field = |key: &str| req[key].as_str().unwrap_or_default().to_owned();
        let title = field("title");
        let cancel = tr(zh, "取消", "Cancel");
        let respond = |approved| {
            let id = item.id.clone();
            cx.listener(move |ws, _: &ClickEvent, w, cx| ws.resolve_approval(&id, approved, w, cx))
        };
        let group = |label| crate::ui::confirm::group(p, label);
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .px(unit(16.))
            .pt(unit(16.))
            .pb(unit(16.))
            .child(
                group(tr(zh, "常规", "General"))
                    .child(div().text_color(p.muted).child(field("summary")))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(tr(zh, "来源", "Source"))
                            .child(
                                div()
                                    .font(crate::ui::mono(cx))
                                    .text_size(text(11.))
                                    .text_color(p.success)
                                    .border_1()
                                    .border_color(p.success)
                                    .rounded_full()
                                    .px(unit(10.))
                                    .child(field("source").to_uppercase()),
                            ),
                    )
                    .when(!field("target").is_empty(), |d| {
                        d.child(tr(zh, "执行目标", "Target")).child(field("target"))
                    }),
            );
        if let Some(details) = req["details"].as_str().filter(|s| !s.is_empty()) {
            body = body.child(
                group(tr(zh, "命令", "Command")).child(
                    div()
                        .id(format!("command-{}", item.id))
                        .focusable()
                        .tab_stop(true)
                        .h((w.viewport_size().height - unit(392.)).clamp(unit(72.), unit(192.)))
                        .bg(p.input)
                        .border_1()
                        .border_color(p.border)
                        .rounded(unit(6.))
                        .p(unit(12.))
                        .font(crate::ui::mono(cx))
                        .overflow_y_scroll()
                        .child(details.to_owned()),
                ),
            );
        }
        if req["requiresRiskAcknowledgement"] != false {
            let id = item.id.clone();
            let warning = tr(
                zh,
                "我已知晓该操作可能修改系统或数据，并确认继续。",
                "I understand that this operation may modify the system or data and confirm that I want to continue.",
            );
            body = body.child(
                div().text_color(p.danger).child(
                    SelectionControl::new("approval-risk")
                        .checked(item.acknowledged)
                        .disabled(item.busy)
                        .label(warning)
                        .on_change(cx.listener(move |ws, checked: &bool, _, cx| {
                            if !ws.store.locked
                                && let Some(item) =
                                    ws.approvals.front_mut().filter(|i| i.id == id && !i.busy)
                            {
                                item.acknowledged = *checked;
                                cx.notify();
                            }
                        })),
                ),
            );
        }
        if let Some(error) = &item.error {
            body = body.child(div().text_color(p.danger).child(error.clone()));
        }
        let id = item.id.clone();
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(black().opacity(0.36))
            .track_focus(&item.focus)
            .focus_trap(format!("approval-{id}"), &item.focus)
            .role(Role::Dialog)
            .aria_label(title.clone())
            .a11y_synthetic_children(|b| b.parent_node().set_modal())
            .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && !e.is_held {
                    ws.resolve_approval(&id, false, w, cx);
                }
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .id("approval-card")
                    .w(unit(620.))
                    .max_w(w.viewport_size().width - unit(32.))
                    .max_h(w.viewport_size().height - unit(48.))
                    .bg(p.modal)
                    .rounded(unit(crate::ui::confirm::FORM_RADIUS))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .text_size(text(13.))
                    .line_height(text(19.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_none()
                            .px(unit(16.))
                            .gap(unit(8.))
                            .h(unit(44.))
                            .border_b_1()
                            .border_color(p.border)
                            .child(icon("app-shield-check", 16., p.faint))
                            .child(div().flex_1().child(title))
                            .child(
                                Button::new("approval-close")
                                    .accessibility_label(cancel)
                                    .ghost()
                                    .with_size(unit(28.))
                                    .child(icon("app-close", 14., p.muted))
                                    .disabled(item.busy)
                                    .on_click(respond(false)),
                            ),
                    )
                    .child(
                        div()
                            .min_h_0()
                            .child(body)
                            .overflow_y_scrollbar()
                            .id(format!("review-{}", item.id)),
                    )
                    .child(
                        crate::ui::confirm::form_actions(p)
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "approval-cancel",
                                    cancel,
                                    ButtonVariant::Secondary,
                                )
                                .disabled(item.busy)
                                .on_click(respond(false)),
                            )
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "approval-confirm",
                                    tr(zh, "确定", "Confirm"),
                                    if req["destructive"] == true {
                                        ButtonVariant::Danger
                                    } else {
                                        ButtonVariant::Primary
                                    },
                                )
                                .disabled(!item.allowed())
                                .when(!item.allowed(), |b| {
                                    b.opacity(crate::ui::button::DISABLED_OPACITY)
                                })
                                .on_click(respond(true)),
                            ),
                    )
                    .test_support(),
            )
    }
}

#[cfg(test)]
mod tests {
    use fileterm_lib::services::action_review::{
        ActionApprovalDecision, ActionApprovalDetails, ActionApprovalSource,
        request_action_approval_with_id,
    };
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[gpui_kit::test]
    fn lock_hides_review_clears_consent_and_allows_expiry(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.has_lock_password = true;
                ws.queue_approval(
                    json!({
                        "source":"mcp","requestId":"locked","title":"Review",
                        "requiresRiskAcknowledgement":true
                    }),
                    w,
                    cx,
                );
            });
            w.render_frame(cx);
            w.click("approval-risk", cx);
            view.update(cx, |ws, cx| {
                assert!(ws.approvals[0].allowed());
                ws.lock(w, cx);
                assert!(!ws.approvals[0].acknowledged);
                ws.resolve_approval("locked", false, w, cx);
                assert!(!ws.approvals[0].busy);
            });
            w.render_frame(cx);
            assert!(w.try_find("approval-confirm").is_none());
        });
        cx.run_until_parked();
        cx.executor().advance_clock(super::ACTION_APPROVAL_TIMEOUT);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).store.locked);
            assert!(view.read(cx).approvals.is_empty());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn approvals_are_scoped_to_the_visible_request(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let app = cx.update(|_, cx| view.read(cx).store.app.clone());
        let mut request = std::pin::pin!(request_action_approval_with_id(
            &app,
            "first".into(),
            ActionApprovalSource::Cli,
            "test",
            ActionApprovalDetails {
                title: "Review".into(),
                summary: "Example".into(),
                target: Some("Local fixture".into()),
                details: Some("Example only".into()),
                destructive: true,
                requires_risk_acknowledgement: true,
            }
        ));
        let poll = |request: std::pin::Pin<
            &mut dyn Future<Output = Result<ActionApprovalDecision, fileterm_lib::AppError>>,
        >| {
            request.poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        };
        cx.update(|_, cx| {
            let _guard = view.read(cx).store.runtime.enter();
            assert!(poll(request.as_mut()).is_pending());
        });
        for (id, source) in [
            ("first", "cli"),
            ("ignored", "ai-copilot"),
            ("second", "mcp"),
        ] {
            let payload = json!({
                "requestId":id,"source":source,"title":"Review","requiresRiskAcknowledgement":true
            });
            app.emit("action:approval-request", payload).unwrap();
        }
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).approvals.len(), 2);
            let ring = w.find("selection-indicator").bounds();
            assert_eq!(ring.size.width, super::unit(14.));
            assert_eq!(ring.size.height, super::unit(14.));
            w.press("enter", cx);
            w.click("approval-confirm", cx);
            assert!(!view.read(cx).approvals[0].busy);
            w.click("approval-risk", cx);
            w.render_frame(cx);
            assert!(view.read(cx).approvals[0].allowed());
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let dot = w.find("selection-dot").bounds();
            assert_eq!(dot.size.width, super::unit(7.));
            assert_eq!(dot.size.height, super::unit(7.));
            w.click("approval-confirm", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let _guard = view.read(cx).store.runtime.enter();
            assert!(matches!(
                poll(request.as_mut()),
                std::task::Poll::Ready(Ok(ActionApprovalDecision::Approved))
            ));
            drop(_guard);
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                assert_eq!(ws.approvals[0].id, "second");
                assert!(!ws.approvals[0].allowed());
                ws.resolve_approval("first", false, w, cx);
                assert!(!ws.approvals[0].busy);
            });
            w.press("escape", cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).approvals.is_empty()));
        std::fs::remove_dir_all(root).unwrap();
    }
}
