use crate::ui::selection::SelectionControl;
use crate::{
    Workspace, icon, tr,
    ui::{text, unit},
};
use fileterm_lib::{
    commands,
    services::action_review::{
        ACTION_APPROVAL_TIMEOUT, ActionApprovalDetails, ActionApprovalSource,
    },
};
use gpui_kit::{
    base::FocusTrapElement,
    component::{Disableable, button::ButtonVariant, scroll::ScrollableElement},
    prelude::*,
    *,
};
use serde_json::Value;

pub(crate) struct Pending {
    id: String,
    source: ActionApprovalSource,
    request: ActionApprovalDetails,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
    command_scroll: ScrollHandle,
    pub(super) acknowledged: bool,
    busy: bool,
    error: Option<String>,
}

impl Pending {
    fn allowed(&self) -> bool {
        !self.busy && (!self.request.requires_risk_acknowledgement || self.acknowledged)
    }
}

impl Workspace {
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn preview_busy_approval(&mut self) {
        self.approvals.front_mut().expect("approval preview").busy = true;
    }

    pub(crate) fn queue_approval(
        &mut self,
        request: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = request["requestId"].as_str() else {
            return;
        };
        let source = match request["source"].as_str() {
            Some("cli") => ActionApprovalSource::Cli,
            Some("mcp") => ActionApprovalSource::Mcp,
            _ => return,
        };
        if id.trim().is_empty()
            || id.len() > 200
            || id.trim() != id
            || id.chars().any(char::is_control)
            || self.approvals.iter().any(|p| p.id == id)
        {
            return;
        }
        let focus = cx.focus_handle();
        let previous = if self.approvals.is_empty() && !self.store.locked {
            w.focused(cx)
        } else {
            None
        };
        // Keep only the public review fields, never an arbitrary event payload.
        let field = |key: &str| {
            request[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        self.approvals.push_back(Pending {
            id: id.to_owned(),
            source,
            request: ActionApprovalDetails {
                title: field("title").unwrap_or_default(),
                summary: field("summary").unwrap_or_default(),
                target: field("target"),
                details: field("details"),
                destructive: request["destructive"] == true,
                requires_risk_acknowledgement: request["requiresRiskAcknowledgement"] != false,
            },
            focus: focus.clone(),
            previous,
            command_scroll: ScrollHandle::new(),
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
            let _ = view.update_in(cx, |ws, w, cx| ws.finish_approval(&focus, w, cx));
        })
        .detach();
    }

    // A later request can reuse an ID after an earlier decision. Bind timers,
    // clicks and completion callbacks to the actual presentation instance.
    fn finish_approval(&mut self, focus: &FocusHandle, w: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.approvals.iter().position(|p| p.focus == *focus) else {
            return;
        };
        let item = self.approvals.remove(index).unwrap();
        if index != 0 {
            return;
        }
        if let Some(next) = self.approvals.front_mut() {
            next.previous = item.previous;
        } else if !self.store.locked && item.focus.contains_focused(w, cx) {
            if let Some(previous) = item.previous.filter(|h| h.is_rendered(w)) {
                w.focus(&previous, cx);
            } else if self.sessions.active.is_some() {
                self.sessions.focus.focus(w, cx)
            } else {
                self.focus.focus(w, cx)
            }
        }
        cx.notify();
    }

    fn resolve_approval(
        &mut self,
        focus: &FocusHandle,
        approve: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.approvals.front_mut() else {
            return;
        };
        if self.store.locked || item.focus != *focus || item.busy || (approve && !item.allowed()) {
            return;
        }
        item.busy = true;
        item.error = None;
        let id = item.id.clone();
        let focus = item.focus.clone();
        let app = self.store.app.clone();
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = commands::app_resolve_action_approval(app, id, approve).await;
            let _ = view.update_in(cx, |ws, w, cx| match result {
                Ok(()) => ws.finish_approval(&focus, w, cx),
                Err(e) => {
                    if let Some(item) = ws.approvals.front_mut().filter(|p| p.focus == focus) {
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
        let title = req.title.clone();
        let (source, color) = if item.source == ActionApprovalSource::Cli {
            ("CLI", p.highlight)
        } else {
            ("MCP", p.success)
        };
        let cancel = tr(zh, "取消", "Cancel");
        let group = |label| {
            // The shared legend occupies 18px. Round the CSS 19.5px line
            // before layout, including the fieldset border in the padding.
            crate::ui::confirm::fieldset(p, label, 13.)
                .pt(text(2.))
                .px(unit(17.))
                .pb(unit(13.))
                .gap(unit(8.))
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(8.5))
            .px(unit(16.))
            .pt(unit(11.))
            .pb(unit(14.))
            .child(
                group(tr(zh, "常规", "General"))
                    .child(div().text_color(p.muted).child(req.summary.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(12.))
                            .text_color(p.muted)
                            .justify_between()
                            .child(tr(zh, "来源", "Source"))
                            .child(
                                div()
                                    .id("approval-source")
                                    .test_support()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .min_w(unit(42.))
                                    .h(unit(22.))
                                    .font(crate::ui::mono(cx))
                                    .text_size(text(10.))
                                    .line_height(text(10.))
                                    .font_weight(FontWeight(650.))
                                    .text_color(color)
                                    .border_1()
                                    .border_color(color)
                                    .rounded_full()
                                    .px(unit(8.))
                                    .child(source),
                            ),
                    )
                    .when_some(req.target.as_ref(), |d, target| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(unit(6.))
                                .min_w_0()
                                .child(div().text_color(p.muted).child(tr(
                                    zh,
                                    "执行目标",
                                    "Target",
                                )))
                                .child(
                                    div()
                                        .id("approval-target")
                                        .test_support()
                                        .bg(p.input)
                                        .border_1()
                                        .border_color(p.border)
                                        .rounded(unit(4.))
                                        .py(unit(8.))
                                        .px(unit(10.))
                                        .child(target.clone()),
                                ),
                        )
                    }),
            );
        if let Some(details) = &req.details {
            let label = tr(zh, "命令", "Command");
            let scroll = item.command_scroll.clone();
            let command = div()
                .id("approval-command-scroll")
                .size_full()
                .focusable()
                .tab_stop(true)
                .aria_label(label)
                .rounded(unit(5.))
                .border_2()
                .border_color(transparent_black())
                .focus_visible(move |s| s.border_color(p.outline))
                .px(unit(10.))
                .py(unit(8.))
                .font(crate::ui::mono(cx))
                .line_height(text(21.))
                .track_scroll(&scroll)
                .overflow_y_scroll()
                .on_key_down(cx.listener(move |_, e: &KeyDownEvent, w, cx| {
                    let (top, bottom) = (scroll.offset().y, -scroll.max_offset().y);
                    let line = text(21.).to_pixels(w.rem_size());
                    let page = (scroll.bounds().size.height - line).max(line);
                    let y = match e.keystroke.key.as_str() {
                        "up" => top + line,
                        "down" => top - line,
                        "pageup" => top + page,
                        "pagedown" => top - page,
                        "home" => px(0.),
                        "end" => bottom,
                        _ => return,
                    };
                    scroll.set_offset(point(px(0.), y.clamp(bottom, px(0.))));
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(details.clone());
            body = body.child(
                group(label).child(
                    div()
                        .id("approval-command")
                        .test_support()
                        .flex_none()
                        .h(
                            (w.viewport_size().height * 0.30).clamp(unit(120.), unit(192.))
                                + unit(2.),
                        )
                        .bg(p.input)
                        .border_1()
                        .border_color(p.border)
                        .rounded(unit(6.))
                        .overflow_hidden()
                        .child(crate::scroll::vertical(command, &item.command_scroll, p)),
                ),
            );
        }
        if req.requires_risk_acknowledgement {
            let focus = item.focus.clone();
            let warning = tr(
                zh,
                "我已知晓该操作可能修改系统或数据，并确认继续。",
                "I understand that this operation may modify the system or data and confirm that I want to continue.",
            );
            let risk = SelectionControl::new("approval-risk")
                .checked(item.acknowledged)
                .disabled(item.busy)
                .label(warning);
            let row = div().text_color(p.danger);
            body = body.child(if item.busy {
                // Only the indicator fades while the warning remains readable.
                row.flex()
                    .items_start()
                    .gap(unit(8.))
                    .child(risk.into_checkbox(w, cx, |_, _, _| {}).flex_none())
                    .child(div().min_w_0().whitespace_normal().child(warning))
            } else {
                row.child(
                    risk.on_change(cx.listener(move |ws, checked: &bool, _, cx| {
                        if !ws.store.locked
                            && let Some(item) = ws
                                .approvals
                                .front_mut()
                                .filter(|i| i.focus == focus && !i.busy)
                        {
                            item.acknowledged = *checked;
                            cx.notify();
                        }
                    })),
                )
            });
        }
        if let Some(error) = &item.error {
            body = body.child(div().text_color(p.danger).child(error.clone()));
        }
        let respond = |approved| {
            let focus = item.focus.clone();
            cx.listener(move |ws, _: &ClickEvent, w, cx| {
                ws.resolve_approval(&focus, approved, w, cx)
            })
        };
        let focus = item.focus.clone();
        let busy = item.busy;
        let (spinner_color, spinner_gap) = if req.destructive {
            (p.on_danger, p.danger_action)
        } else {
            (p.on_accent, p.accent)
        };
        let narrow = w.viewport_size().width <= unit(640.);
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(p.overlay)
            .track_focus(&item.focus)
            .focus_trap(format!("approval-{}", item.id), &item.focus)
            .role(Role::Dialog)
            .aria_label(title.clone())
            .a11y_synthetic_children(move |b| {
                b.parent_node().set_modal();
                if busy {
                    b.parent_node().set_busy();
                }
            })
            .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && !w.default_prevented() {
                    w.prevent_default();
                    if !e.is_held {
                        ws.resolve_approval(&focus, false, w, cx);
                    }
                }
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .id("approval-card")
                    // The renderer loads workstation.css after the feature.
                    // Its equally specific ConfirmActionDialog rule wins.
                    .w(unit(if narrow { 360. } else { 540. }))
                    .max_w(w.viewport_size().width - unit(48.))
                    .max_h(w.viewport_size().height - unit(48.))
                    .bg(p.modal)
                    .shadow(vec![
                        BoxShadow::new(unit(0.), unit(24.), black().opacity(0.28))
                            .blur_radius(unit(48.))
                            .spread_radius(unit(-12.)),
                        BoxShadow::new(unit(0.), unit(0.), black().opacity(0.1))
                            .spread_radius(unit(1.)),
                    ])
                    .rounded(unit(if narrow { 16. } else { 18. }))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .text_size(text(13.))
                    .text_color(p.text)
                    .font_weight(FontWeight::NORMAL)
                    .line_height(text(20.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_none()
                            .px(unit(16.))
                            .gap(unit(8.))
                            .h(unit(44.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(text(18.2))
                            .border_b_1()
                            .border_color(p.border)
                            .child(icon("app-shield-check", 16., p.faint))
                            .child(div().flex_1().min_w_0().truncate().child(title))
                            .child(
                                p.close_button("approval-close", false)
                                    .accessibility_label(cancel)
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
                            .when(narrow, |d| d.flex_col_reverse().flex_nowrap())
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "approval-cancel",
                                    cancel,
                                    ButtonVariant::Secondary,
                                )
                                .when(narrow, |b| b.w_full())
                                .disabled(item.busy)
                                .when(busy, |b| b.opacity(0.6))
                                .on_click(respond(false)),
                            )
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "approval-confirm",
                                    tr(zh, "确定", "Confirm"),
                                    if req.destructive {
                                        ButtonVariant::Danger
                                    } else {
                                        ButtonVariant::Primary
                                    },
                                )
                                .when(narrow, |b| b.w_full())
                                // Match reserveLoadingSpace: keep the accessible
                                // label and its width, with a centered spinner.
                                .when(busy, |b| {
                                    b.text_color(transparent_black()).child(
                                        div()
                                            .id("approval-spinner")
                                            .test_support()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(crate::motion::loading_ring(
                                                12.,
                                                spinner_color,
                                                spinner_gap,
                                                std::time::Duration::from_millis(600),
                                                cx,
                                            )),
                                    )
                                })
                                .disabled(!item.allowed())
                                .when(!item.allowed(), |b| b.opacity(0.6))
                                .on_click(respond(true)),
                            ),
                    )
                    .test_support(),
            )
    }
}

#[cfg(test)]
mod tests;
