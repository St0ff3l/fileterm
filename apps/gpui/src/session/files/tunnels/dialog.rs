use super::{Action, Failure, Modal, Panel, name, tr};
use crate::ui::PanelButton as _;
use crate::ui::{select::select, text, unit};
use gpui_kit::{
    App, Context, Div, Entity, TestSupportExt, Window,
    component::{
        Disableable, WindowExt,
        button::{ButtonVariant, ButtonVariants},
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

pub(super) struct Draft {
    // Registration precedes startup in TunnelManager::create. A retry of
    // this same draft must address its original, possibly stopped, row.
    id: String,
    kind: &'static str,
    fields: [Entity<InputState>; 5],
}

impl Draft {
    fn new(zh: bool, w: &mut Window, cx: &mut Context<Panel>) -> Self {
        let fields = std::array::from_fn(|i| {
            let input = cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(if matches!(i, 1 | 3) { "127.0.0.1" } else { "" })
                    .placeholder(if i == 0 {
                        tr(zh, "例如：数据库", "e.g. Database")
                    } else {
                        ""
                    })
            });
            cx.subscribe_in(&input, w, move |panel, sender, ev: &InputEvent, w, cx| {
                if matches!(ev, InputEvent::PressEnter { .. })
                    && matches!(panel.tunnels.modal, Some((_, Modal::Create)))
                    && panel
                        .tunnels
                        .draft
                        .as_ref()
                        .is_some_and(|draft| &draft.fields[i] == sender)
                {
                    panel.submit_tunnel(panel.tunnels.modal_ticket, w, cx);
                }
            })
            .detach();
            input
        });
        Self {
            id: fileterm_lib::storage::new_id("forward"),
            fields,
            kind: "local",
        }
    }

    fn rule(&self, zh: bool, cx: &App) -> Result<Value, String> {
        let get = |i: usize| self.fields[i].read(cx).value().trim().to_owned();
        let host = |i| {
            let value = get(i);
            let label = if i == 1 {
                tr(zh, "监听地址", "Listen Address")
            } else {
                tr(zh, "目标主机", "Target Host")
            };
            if value.is_empty()
                || value.chars().count() > 255
                || value.chars().any(char::is_control)
            {
                return Err(format!(
                    "{label} · {}",
                    tr(zh, "请输入有效的地址", "Enter a valid address")
                ));
            }
            Ok(value)
        };
        let port = |i| {
            let label = if i == 2 {
                tr(zh, "监听端口", "Listen Port")
            } else {
                tr(zh, "目标端口", "Target Port")
            };
            get(i)
                .parse::<u16>()
                .ok()
                .filter(|&p| p > 0)
                .ok_or_else(|| format!("{label} · 1–65535"))
        };
        let mut rule = json!({
            "id": self.id,
            "name": get(0),
            "kind": self.kind,
            "bindHost": host(1)?,
            "bindPort": port(2)?,
            "autoStart": false,
        });
        if self.kind != "dynamic" {
            rule["targetHost"] = host(3)?.into();
            rule["targetPort"] = port(4)?.into();
        }
        Ok(rule)
    }
}

impl Panel {
    fn prepare_modal(&mut self, cx: &App) -> Option<u64> {
        if !self.tunnels_live(cx) || self.tunnels.pending.is_some() || self.tunnels.modal.is_some()
        {
            return None;
        }
        self.tunnels.generation = self.tunnels.generation.wrapping_add(1);
        self.tunnels.modal_ticket = self.tunnels.generation;
        Some(self.tunnels.modal_ticket)
    }

    fn dismiss_tunnel(&mut self, key: u64, cx: &mut Context<Self>) {
        if key == self.tunnels.modal_ticket && self.tunnels.pending.is_none() {
            self.tunnels.modal = None;
            cx.notify();
        }
    }

    fn submit_tunnel(&mut self, key: u64, w: &mut Window, cx: &mut Context<Self>) {
        if key != self.tunnels.modal_ticket
            || self.tunnels.pending.is_some()
            || !self.tunnels_live(cx)
        {
            return;
        }
        let Some((id, modal)) = &self.tunnels.modal else {
            return;
        };
        if w.active_dialog(cx) != Some(*id) {
            return;
        }
        let action = match modal {
            Modal::Delete { row, .. } => Action::Delete(row.clone()),
            Modal::Create => {
                let Some(draft) = &self.tunnels.draft else {
                    return;
                };
                match draft.rule(self.zh, cx) {
                    Ok(rule) => Action::Create(rule),
                    Err(error) => {
                        self.tunnels.error = Some(Failure::Validation(error));
                        cx.notify();
                        return;
                    }
                }
            }
        };
        self.begin_tunnel(action, w, cx);
    }

    pub(super) fn delete_tunnel(&mut self, row: &Value, w: &mut Window, cx: &mut Context<Self>) {
        if row["runtimeOnly"] != true || !self.tunnels.has_row(row) {
            return;
        }
        let Some(key) = self.prepare_modal(cx) else {
            return;
        };
        let owner = cx.weak_entity();
        let row = row.clone();
        let cancel = cx.focus_handle();
        let initial = cancel.clone();
        let id = w.open_alert_dialog(cx, move |dialog, w, cx| {
            let Some(view) = owner.upgrade() else {
                return dialog;
            };
            let panel = view.read(cx);
            let Some((_, Modal::Delete { row, failed })) = &panel.tunnels.modal else {
                return dialog;
            };
            if panel.tunnels.modal_ticket != key {
                return dialog;
            }
            let busy = panel.tunnels.pending.is_some();
            let zh = panel.zh;
            let name = name(row);
            let addr = panel.tunnels.address(row, true);
            let description = if zh {
                format!("确定删除隧道“{name}”吗？删除后 {addr} 的监听会立即停止，且无法恢复。")
            } else {
                format!(
                    "Delete tunnel “{name}”? The listener at {addr} will stop immediately \
                     and cannot be recovered."
                )
            };
            let body = div()
                .id("confirm-delete-tunnel")
                .test_support()
                .child(description);
            let submit = owner.clone();
            let close = owner.clone();
            crate::ui::confirm::action(dialog, cx, tr(zh, "删除隧道", "Delete Tunnel"), Some(body))
                .in_window(w)
                .cancel_focus(initial.clone())
                .ok_variant(ButtonVariant::Danger)
                .ok_text(tr(zh, "删除", "Delete"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .submitting(busy)
                .when_some(
                    if *failed {
                        panel.tunnels.failure(zh)
                    } else {
                        None
                    },
                    |d, e| {
                        d.child(
                            crate::interaction::modal_error(panel.palette, e)
                                .id("tunnel-delete-error")
                                .test_support(),
                        )
                    },
                )
                .on_cancel(move |_, _, _| !busy)
                .on_ok(move |_, w, cx| {
                    let _ = submit.update(cx, |panel, cx| panel.submit_tunnel(key, w, cx));
                    false
                })
                .on_close(move |_, _, cx| {
                    let _ = close.update(cx, |panel, cx| panel.dismiss_tunnel(key, cx));
                })
        });
        self.tunnels.modal = Some((id, Modal::Delete { row, failed: false }));
        cancel.focus(w, cx);
        cx.notify();
    }

    pub(super) fn new_tunnel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.prepare_modal(cx) else {
            return;
        };
        self.tunnels.error = None;
        self.tunnels
            .draft
            .get_or_insert_with(|| Draft::new(self.zh, w, cx));
        let owner = cx.weak_entity();
        let id = w.open_dialog(cx, move |dialog, w, cx| {
            let Some(view) = owner.upgrade() else {
                return dialog;
            };
            view.update(cx, |panel, cx| {
                if panel.tunnels.modal_ticket != key || panel.tunnels.draft.is_none() {
                    return dialog;
                }
                let busy = panel.tunnels.pending.is_some();
                let (p, zh) = (panel.palette, panel.zh);
                let close = owner.clone();
                let submit = owner.clone();
                let buttons = crate::ui::confirm::form_actions(p)
                    .mx(-unit(16.))
                    .pb(unit(24.))
                    .child(
                        p.action_button("cancel-add-tunnel")
                            .disabled(busy)
                            .panel_label(tr(zh, "取消", "Cancel"))
                            .min_w(unit(68.))
                            .px(unit(14.))
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                if key == panel.tunnels.modal_ticket
                                    && panel.tunnels.pending.is_none()
                                    && let Some((id, _)) = panel.tunnels.modal.take()
                                {
                                    w.defer(cx, move |w, cx| w.close_dialog_by_id(id, cx));
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        p.action_button("submit-add-tunnel")
                            .primary()
                            .disabled(busy)
                            .panel_label(if busy {
                                tr(zh, "添加中", "Adding")
                            } else {
                                tr(zh, "添加并启动", "Add and Start")
                            })
                            .on_click(
                                cx.listener(move |panel, _, w, cx| panel.submit_tunnel(key, w, cx)),
                            ),
                    );
                crate::ui::confirm::panel_dialog(dialog, p, w, 560.)
                    .title(crate::ui::confirm::closable_heading(
                        p,
                        tr(zh, "新增运行时隧道", "Add Runtime Tunnel"),
                        Some("app-connections"),
                        busy,
                    ))
                    .pb(unit(0.))
                    .rounded(unit(crate::ui::confirm::FORM_RADIUS))
                    .gap(unit(16.))
                    .child(panel.tunnel_fields(key, w, cx))
                    .footer(buttons)
                    .keyboard(!busy)
                    .overlay_closable(!busy)
                    .on_ok(move |_, w, cx| {
                        let _ = submit.update(cx, |panel, cx| panel.submit_tunnel(key, w, cx));
                        false
                    })
                    .on_cancel(move |_, _, _| !busy)
                    .on_close(move |_, _, cx| {
                        let _ = close.update(cx, |panel, cx| panel.dismiss_tunnel(key, cx));
                    })
            })
        });
        self.tunnels.modal = Some((id, Modal::Create));
        cx.notify();
    }

    fn tunnel_fields(&self, key: u64, w: &Window, cx: &Context<Self>) -> Div {
        let draft = self.tunnels.draft.as_ref().unwrap();
        let busy = self.tunnels.pending.is_some();
        let (p, zh) = (self.palette, self.zh);
        let field = |i: usize, id: &'static str, label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(unit(8.))
                .flex_1()
                .min_w_0()
                .child(div().text_color(p.faint).child(label))
                .child(
                    div().id(("tunnel-field", i)).test_support().child(
                        crate::ui::form_input(&draft.fields[i], p, w, cx)
                            .accessibility_id(id)
                            .aria_label(label)
                            .disabled(busy)
                            .h(unit(36.))
                            .w_full(),
                    ),
                )
        };
        let section = |title: &'static str| {
            crate::ui::confirm::group(p, title)
                .px(unit(24.))
                .gap(unit(12.))
        };
        let options = [
            ("local", tr(zh, "本地 -L", "Local -L")),
            ("remote", tr(zh, "远程 -R", "Remote -R")),
            ("dynamic", tr(zh, "动态 -D (SOCKS5)", "Dynamic -D (SOCKS5)")),
        ];
        let hint = match draft.kind {
            "remote" => tr(
                zh,
                "远端主机访问监听地址和端口时，流量会通过 SSH 回连到目标主机。",
                "Connections to the remote listener are routed back to the target through SSH.",
            ),
            "dynamic" => tr(
                zh,
                "在本机创建 SOCKS5 代理，流量通过当前 SSH 连接转发。",
                "Create a local SOCKS5 proxy using this SSH connection.",
            ),
            _ => tr(
                zh,
                "本机应用访问 127.0.0.1:监听端口时，流量会通过 SSH 转到目标主机。适合访问服务器内网的数据库或管理后台。",
                "Local connections to the listening port are forwarded to the target through SSH.",
            ),
        };
        let kind = select(
            "new-tunnel-kind",
            json!(draft.kind),
            options
                .iter()
                .map(|(id, label)| (json!(id), label.to_string()))
                .collect(),
            p,
            cx,
            move |panel, v, _, cx| {
                if key == panel.tunnels.modal_ticket
                    && panel.tunnels.pending.is_none()
                    && matches!(panel.tunnels.modal, Some((_, Modal::Create)))
                    && let Some(draft) = &mut panel.tunnels.draft
                    && let Some((kind, _)) = options.iter().find(|(kind, _)| v == *kind)
                {
                    draft.kind = kind;
                    cx.notify();
                }
            },
        );
        let dynamic = draft.kind == "dynamic";
        div()
            .flex()
            .flex_col()
            .gap(unit(14.))
            .text_color(p.text)
            .text_size(text(12.))
            .child(
                section(tr(zh, "常规", "General"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(unit(8.))
                            .w(gpui_kit::relative(0.5))
                            .pr(unit(6.))
                            .child(div().text_color(p.faint).child(tr(zh, "类型", "Type")))
                            .child(if busy {
                                div()
                                    .h(unit(36.))
                                    .text_color(p.muted)
                                    .child(
                                        options.iter().find(|(v, _)| *v == draft.kind).unwrap().1,
                                    )
                                    .into_any_element()
                            } else {
                                kind.into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .bg(p.input)
                            .border_1()
                            .border_color(p.border)
                            .border_l_0()
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(unit(2.))
                                    .bg(p.cyan),
                            )
                            .px(unit(12.))
                            .py(unit(10.))
                            .text_color(p.muted)
                            .whitespace_normal()
                            .line_height(text(20.))
                            .child(hint),
                    )
                    .child(field(0, "tunnel-name", tr(zh, "名称", "Name"))),
            )
            .child(
                section(if dynamic {
                    tr(zh, "监听", "Listen")
                } else {
                    tr(zh, "转发规则", "Forwarding Rules")
                })
                .child(
                    div()
                        .flex()
                        .gap(unit(12.))
                        .child(field(
                            1,
                            "tunnel-bind-host",
                            tr(zh, "监听地址", "Listen Address"),
                        ))
                        .child(field(
                            2,
                            "tunnel-bind-port",
                            tr(zh, "监听端口", "Listen Port"),
                        )),
                )
                .when(!dynamic, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap(unit(12.))
                            .child(field(
                                3,
                                "tunnel-target-host",
                                tr(zh, "目标主机", "Target Host"),
                            ))
                            .child(field(
                                4,
                                "tunnel-target-port",
                                tr(zh, "目标端口", "Target Port"),
                            )),
                    )
                }),
            )
            .child(div().min_h(unit(18.)).text_color(p.danger).when_some(
                self.tunnels.failure(zh),
                |d, error| {
                    d.child(
                        div()
                            .id("tunnel-draft-error")
                            .role(gpui_kit::Role::Alert)
                            .test_support()
                            .child(error),
                    )
                },
            ))
    }
}
