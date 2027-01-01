use super::*;
use crate::ui::{confirm, form_input, text};

impl Tools {
    pub(super) fn access_button(&self, entity: &Entity<Self>, p: Palette, zh: bool) -> Button {
        let privileged = self.access.elevated();
        let title = if privileged {
            tr(zh, "退出管理员访问", "Exit privileged access")
        } else {
            tr(zh, "使用 sudo 查询容器", "Query containers with sudo")
        };
        let entity = entity.clone();
        p.action_button("host-access")
            .small()
            .h(unit(28.))
            .bg(p.input)
            .border_1()
            .border_color(p.border)
            .map(crate::ui::button_tip(title))
            .aria_selected(privileged)
            .child(icon("material-admin_panel_settings", 14., p.muted))
            .compact_label(if privileged { "sudo" } else { "user" })
            .on_click(move |_, w, cx| {
                let t = entity.read(cx);
                if !t.current(cx) || t.module != Module::Containers {
                    return;
                }
                if t.access.elevated() {
                    entity.update(cx, |t, cx| t.change_access(Access::User, None, w, cx));
                } else {
                    Authorize::open(&entity, zh, w, cx);
                }
            })
    }

    pub(super) fn change_access(
        &mut self,
        access: Access,
        result: Option<List>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.current(cx) || self.module != Module::Containers {
            return;
        }
        self.reset(w, cx);
        self.lists[Module::Containers as usize] = None;
        self.elevated_sample = None;
        self.access = access;
        if let Some(list) = result {
            self.load = Load::Manual;
            self.finish(self.request, Ok(list), cx);
        } else {
            self.restore(cx);
        }
        cx.notify();
    }

    pub(super) fn detail_actions(
        &self,
        entity: &Entity<Self>,
        row: &Row,
        p: Palette,
        zh: bool,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap(unit(6.));
        let busy = self.detail.pending.is_some();
        if self.module == Module::Containers {
            let mut actions = div().flex().gap(unit(8.));
            for (action, key, label) in [
                (
                    DetailAction::Details,
                    "host-details",
                    tr(zh, "容器详情", "Container details"),
                ),
                (
                    DetailAction::Logs,
                    "host-logs",
                    tr(zh, "最近 200 行日志", "Last 200 log lines"),
                ),
            ] {
                let id = row.id.clone();
                let handle = entity.clone();
                actions = actions.child(
                    p.action_button(key)
                        .small()
                        .ghost()
                        .compact_label(label)
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            handle.update(cx, |t, cx| t.read_detail(&id, action, cx))
                        }),
                );
            }
            panel = panel.child(actions);
            if self.detail.mode.is_some() {
                let output = &self.detail.output;
                let content = if busy {
                    tr(zh, "正在读取…", "Loading…")
                } else if output.text.is_empty() && self.detail.error.is_none() && !output.truncated
                {
                    tr(zh, "没有匹配的记录", "No matching records")
                } else {
                    &output.text
                };
                // The list owns scrolling. A second viewport intercepts wheel and drag selection.
                panel = panel.child(
                    div()
                        .id("host-detail-text")
                        .test_support()
                        .focusable()
                        .tab_stop(true)
                        .font_family(if cfg!(windows) {
                            "Consolas"
                        } else {
                            "JetBrains Mono"
                        })
                        .text_size(crate::ui::text(12.))
                        .py(unit(6.))
                        .whitespace_normal()
                        .child(gpui_kit::base::SelectableText::new(
                            ("host-detail-output", self.sequence as usize),
                            content.to_owned(),
                        )),
                );
            }
        } else if self.module == Module::Tmux && query::valid_tmux(&row.id) {
            let id = row.id.clone();
            let tools = entity.downgrade();
            let title = tr(zh, "接入 tmux", "Attach to tmux");
            panel = panel.items_start().child(
                p.action_button("host-attach")
                    .ghost()
                    .small()
                    .disabled(busy)
                    .compact_label(title)
                    .on_click(move |_, w, cx| {
                        if let Some(entity) = tools.upgrade() {
                            Self::confirm_attach(&entity, id.clone(), zh, w, cx);
                        }
                    }),
            );
        }
        if self.module == Module::Containers
            && let Some(e) =
                self.detail
                    .error
                    .or(self.detail.output.truncated.then_some(Failure::Truncated))
        {
            panel = panel.child(
                div()
                    .id("host-detail-alert")
                    .role(Role::Alert)
                    .test_support()
                    .child(e.message(zh)),
            );
        }
        panel
    }
    pub(super) fn confirm_attach(
        entity: &Entity<Self>,
        id: String,
        zh: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        if !entity.update(cx, |tools, cx| {
            if !tools.current(cx)
                || tools.module != Module::Tmux
                || !query::valid_tmux(&id)
                || tools.selected.as_deref() != Some(&id)
                || tools.detail.pending.is_some()
            {
                return false;
            }
            tools.detail.error = None;
            true
        }) {
            return;
        }
        let tools = entity.downgrade();
        let cancel = cx.focus_handle();
        let initial = cancel.clone();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let title = tr(zh, "接入 tmux", "Attach to tmux");
            let owner = tools.upgrade();
            let state = owner.as_ref().map(|t| t.read(cx));
            let valid = state.is_some_and(|t| {
                t.current(cx) && t.module == Module::Tmux && t.selected.as_deref() == Some(&id)
            });
            let busy = valid && state.is_some_and(|t| t.detail.pending.is_some());
            let error = state.and_then(|t| t.detail.error);
            let tools = tools.clone();
            let id = id.clone();
            let message = tr(
                zh,
                "接入前请确认当前 SSH 终端在空白的 Shell 提示符处。",
                "Make sure the current SSH terminal is at an empty shell prompt before attaching.",
            );
            confirm::action(dialog, cx, title, Some(message))
                .in_window(w)
                .cancel_focus(initial.clone())
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .submitting(busy)
                .ok_disabled(!valid)
                .when_some(error, |d, e| {
                    d.child(crate::interaction::modal_error(
                        *cx.global::<Palette>(),
                        e.message(zh).into(),
                    ))
                })
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_cancel(move |_, _, _| !busy)
                .on_ok(move |_, w, cx| {
                    if let Some(dialog) = w.active_dialog(cx) {
                        let _ = tools.update(cx, |t, cx| {
                            if t.detail.pending.is_none() {
                                t.read_detail(&id, DetailAction::Attach, cx);
                                if t.detail.pending.is_some() {
                                    t.detail.dialog = Some((w.window_handle(), dialog));
                                    w.refresh();
                                }
                            }
                        });
                    }
                    false
                })
        });
        cancel.focus(w, cx);
    }
}

pub(super) struct Authorize {
    tools: WeakEntity<Tools>,
    password: Entity<InputState>,
    dialog: Option<gpui_kit::component::dialog::DialogId>,
    pub(super) use_saved: bool,
    pub(super) busy: bool,
    error: Option<Failure>,
    zh: bool,
}

impl Authorize {
    pub(super) fn open(
        tools: &Entity<Tools>,
        zh: bool,
        w: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let saved = tools.read(cx).can_reuse(cx);
        let panel = cx.new(|cx: &mut Context<Self>| {
            let password = cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(if saved {
                        "••••••••••••"
                    } else {
                        ""
                    })
                    .masked(true)
                    .validate(|value, _| {
                        value.len() <= 8192 && !value.chars().any(char::is_control)
                    })
            });
            cx.subscribe_in(&password, w, |form, field, event: &InputEvent, w, cx| {
                if form.busy {
                    return;
                }
                match event {
                    InputEvent::Focus | InputEvent::Change if form.use_saved => {
                        form.use_saved = false;
                        field.update(cx, |s, cx| s.set_placeholder("", w, cx));
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => form.authorize(w, cx),
                    _ => {}
                }
            })
            .detach();
            Self {
                tools: tools.downgrade(),
                password,
                dialog: None,
                use_saved: saved,
                busy: false,
                error: None,
                zh,
            }
        });
        let view = panel.clone();
        let dialog = w.open_alert_dialog(cx, move |d, w, cx| {
            let busy = view.read(cx).busy;
            let submit = view.clone();
            let title = tr(zh, "使用 sudo 查询容器", "Query containers with sudo");
            confirm::form(
                d,
                w,
                cx,
                title,
                Some("material-admin_panel_settings"),
                560.,
                busy,
            )
            .child(view.clone())
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_text(title)
            .submitting(busy)
            .on_cancel(move |_, _, _| !busy)
            .on_ok(move |_, w, cx| {
                submit.update(cx, |s, cx| s.authorize(w, cx));
                false
            })
        });
        panel.update(cx, |s, _| s.dialog = Some(dialog));
        #[cfg(all(test, target_os = "macos"))]
        if tools.read(cx).revision == "region-preview" {
            cx.set_global(super::regression::PreviewAuthorization(panel.downgrade()));
        }
        if !saved {
            panel
                .read(cx)
                .password
                .clone()
                .update(cx, |field, cx| field.focus(w, cx));
        }
        panel
    }
    pub(super) fn authorize(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.tools.upgrade() else {
            return;
        };
        let state = owner.read(cx);
        if self.busy
            || !state.current(cx)
            || state.module != Module::Containers
            || state.access.elevated()
        {
            return;
        }
        let access = if self.use_saved {
            if !state.can_reuse(cx) {
                self.error = Some(Failure::Permission);
                cx.notify();
                return;
            }
            Access::Saved
        } else {
            Access::Entered(self.password.read(cx).value().to_string())
        };
        let query = state.endpoint(access.clone());
        let runtime = state.runtime.clone();
        self.busy = true;
        self.error = None;
        cx.notify();
        w.refresh();
        if cfg!(test) {
            return;
        }
        let task = runtime.spawn(query.query(Module::Containers));
        cx.spawn_in(w, async move |this, cx| {
            let result = task.await.unwrap_or(Err(Failure::Query));
            let _ = this.update_in(cx, |panel, w, cx| panel.finish(access, result, w, cx));
        })
        .detach();
    }
    pub(super) fn finish(
        &mut self,
        access: Access,
        result: Result<List, Failure>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.busy || self.dialog.is_none() || w.active_dialog(cx) != self.dialog {
            return;
        }
        self.busy = false;
        w.refresh();
        let Some(owner) = self.tools.upgrade() else {
            return;
        };
        if !owner.read(cx).current(cx) || owner.read(cx).module != Module::Containers {
            self.error = Some(Failure::Query);
        } else {
            match result {
                Ok(list) => {
                    owner.update(cx, |t, cx| t.change_access(access, Some(list), w, cx));
                    if let Some(dialog) = self.dialog.take() {
                        w.close_dialog_by_id(dialog, cx);
                    }
                }
                Err(e) => self.error = Some(e),
            }
        }
        cx.notify();
    }
}
impl Render for Authorize {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let p = *cx.global::<Palette>();
        let busy = self.busy;
        let login = self
            .tools
            .upgrade()
            .and_then(|entity| {
                let tools = entity.read(cx);
                let owner = tools.owner.upgrade()?;
                let ws = owner.read(cx);
                ws.sessions.snapshot["sessions"][&tools.id]["loginUser"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "-".into());
        let password = tr(zh, "认证密码", "Authentication password");
        let description = tr(
            zh,
            "授权仅用于当前 SSH 会话的容器列表、统计、详情和日志。",
            "Authorization applies to container lists, stats, details, and logs for this SSH session.",
        );
        let general = confirm::group(p, tr(zh, "常规", "General"))
            .gap(unit(6.))
            .child(
                div()
                    .whitespace_normal()
                    .text_color(p.muted)
                    .child(description),
            )
            .child(confirm::ssh_login(p, zh, login));
        let auth = confirm::group(p, tr(zh, "认证", "Authentication"))
            .gap(unit(6.))
            .child(password)
            .child(
                form_input(&self.password, p, w, cx)
                    .id("host-sudo-password")
                    .accessibility_id("host-sudo-password")
                    .aria_label(password)
                    .disabled(busy),
            );
        let hint = tr(
            zh,
            "免密 sudo 可留空。本次输入的密码只在主机工具打开期间使用。",
            "Leave blank for passwordless sudo. An entered password is used only while Host tools is open.",
        );
        div()
            .flex()
            .flex_col()
            .pt(unit(10.))
            .gap(unit(8.))
            .text_size(text(12.))
            .text_color(p.text)
            .child(general)
            .child(auth)
            .child(confirm::access_note(p, zh, hint))
            .when_some(self.error, |d, e| {
                d.child(crate::interaction::modal_error(p, e.message(zh).into()))
            })
    }
}
