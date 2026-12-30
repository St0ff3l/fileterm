use super::*;
use gpui_kit::component::{checkbox::Checkbox, input::Input};

impl Tools {
    pub(super) fn access_button(&self, entity: &Entity<Self>, p: Palette, zh: bool) -> Button {
        let privileged = self.access.elevated();
        let title = if privileged {
            tr(zh, "退出管理员访问", "Exit privileged access")
        } else {
            tr(zh, "使用 sudo 查看容器", "View containers with sudo")
        };
        let entity = entity.clone();
        p.action_button("host-access")
            .small()
            .h(unit(28.))
            .bg(p.input)
            .border_1()
            .border_color(p.border)
            .tooltip(title)
            .accessibility_label(title)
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
        self.access = access;
        if let Some(list) = result {
            self.loading = true;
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
            let mut actions = div().flex().gap(unit(6.));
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
                        .aria_selected(self.detail.mode == Some(action))
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            handle.update(cx, |t, cx| t.read_detail(&id, action, cx))
                        }),
                );
            }
            panel = panel.child(actions);
            if self.detail.mode.is_some() {
                let output = &self.detail.output.text;
                let content = if busy {
                    tr(zh, "正在读取…", "Loading…")
                } else if output.is_empty() && self.detail.error.is_none() {
                    tr(zh, "暂无内容", "No output")
                } else {
                    output
                };
                panel = panel.child(crate::scroll::bounded(
                    "host-output",
                    220.,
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
                        .text_size(crate::ui::text(11.))
                        .py(unit(6.))
                        .whitespace_normal()
                        .child(content.to_owned()),
                    p,
                ));
            }
            if self.detail.output.truncated {
                panel = panel.child(div().text_color(p.warning).child(tr(
                    zh,
                    "输出已截断",
                    "Output was truncated",
                )));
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
                        let id = id.clone();
                        let tools = tools.clone();
                        w.open_alert_dialog(cx, move |dialog, _, cx| {
                            let id = id.clone();
                            let tools = tools.clone();
                            crate::ui::confirm::action(
                                dialog,
                                cx,
                                title,
                                Some(tr(
                                    zh,
                                    "在当前 SSH 终端中附加到此 tmux 会话？",
                                    "Attach to this tmux session in the current SSH terminal?",
                                )),
                            )
                            .ok_text(title)
                            .cancel_text(tr(zh, "取消", "Cancel"))
                            .on_ok(move |_, _, cx| {
                                let _ = tools.update(cx, |t, cx| {
                                    t.read_detail(&id, DetailAction::Attach, cx)
                                });
                                true
                            })
                        });
                    }),
            );
        }
        if let Some(e) = self.detail.error {
            panel = panel.child(div().text_color(p.danger).child(e.message(zh)));
        }
        panel
    }
}

pub(super) struct Authorize {
    tools: WeakEntity<Tools>,
    password: Entity<InputState>,
    saved: bool,
    use_saved: bool,
    busy: bool,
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
        let panel = cx.new(|cx| {
            let password = cx.new(|cx| {
                InputState::new(w, cx).masked(true).validate(|value, _| {
                    value.len() <= 8192 && !value.chars().any(char::is_control)
                })
            });
            Self {
                tools: tools.downgrade(),
                password,
                saved,
                use_saved: false,
                busy: false,
                error: None,
                zh,
            }
        });
        let view = panel.clone();
        w.open_dialog(cx, move |d, w, cx| {
            let busy = view.read(cx).busy;
            d.entrance(crate::ui::confirm::ENTRANCE)
                .centered()
                .width((w.viewport_size().width - unit(32.)).clamp(unit(250.), unit(430.)))
                .bg(cx.global::<Palette>().card)
                .keyboard(!busy)
                .close_button(!busy)
                .overlay_closable(!busy)
                .title(tr(zh, "使用 sudo 查看容器", "View containers with sudo"))
                .child(view.clone())
        });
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
            if !self.saved || !state.can_reuse(cx) {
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
        self.password.update(cx, |s, cx| s.set_value("", w, cx));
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
        if !self.busy {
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
                    w.close_dialog(cx);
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
        div().flex().flex_col().gap(unit(12.)).text_size(crate::ui::text(13.))
            .child(tr(zh,"授权只在当前 SSH 会话的容器面板中生效。免密时可留空。","Access applies only to this SSH container panel. Leave blank for passwordless sudo."))
            .when(self.saved,|d|d.child(Checkbox::new("host-sudo-saved")
                .checked(self.use_saved).disabled(busy)
                .label(tr(zh,"使用已保存的 sudo 密码","Use saved sudo password"))
                .on_click(cx.listener(|s,v:&bool,w,cx|{
                    if !s.busy{
                        s.use_saved = *v;
                        s.password.update(cx,|field,cx|field.set_value("",w,cx));
                        cx.notify();
                    }
                }))))
            .child(Input::new(&self.password).disabled(busy||self.use_saved).h(unit(32.)))
            .when_some(self.error,|d,e|d.child(div().text_color(p.danger).child(e.message(zh))))
            .child(div().flex().justify_end().gap(unit(8.))
                .child(p.panel_button("host-sudo-cancel",zh,w).disabled(busy).panel_label(tr(zh,"取消","Cancel"))
                    .on_click(cx.listener(|s,_,w,cx|if !s.busy{w.close_dialog(cx);})))
                .child(p.panel_button("host-sudo-confirm",zh,w).primary().disabled(busy)
                    .panel_label(if busy{tr(zh,"正在验证…","Checking…")}else{tr(zh,"授权","Authorize")})
                    .on_click(cx.listener(|s,_,w,cx|s.authorize(w,cx)))))
    }
}
