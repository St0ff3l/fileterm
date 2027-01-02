use super::*;
use crate::editor::fields::{field as labeled, group, row};
use crate::ui::PanelButton as _;
use crate::ui::{confirm::dialog_button, text as font};
use gpui_kit::{FontWeight, TestSupportExt, WeakEntity, component::button::ButtonVariant};

pub(super) fn test_button(
    form: Entity<Route>,
    owner: WeakEntity<Workspace>,
) -> crate::form_window::Footer {
    Box::new(move |cx| {
        let form = form.clone();
        let owner = owner.clone();
        let route = form.read(cx);
        dialog_button(
            cx,
            *cx.global::<crate::Palette>(),
            "route-test",
            tr(route.zh, "测试", "Test"),
            ButtonVariant::Secondary,
        )
        .disabled(route.saving)
        .on_click(move |_, _, cx| {
            let Some(ws) = owner.upgrade() else { return };
            form.update(cx, |route, cx| {
                if route.saving || ws.read(cx).store.locked {
                    return;
                }
                route.section = 2;
                route.probe = None;
                route.error = None;
                cx.notify();
                let input = match route.probe_input(cx) {
                    Ok(input) => input,
                    Err(error) => {
                        route.section = 0;
                        route.error = Some(error.into());
                        return;
                    }
                };
                let store = &ws.read(cx).store;
                let job = store
                    .runtime
                    .spawn(commands::app_test_proxy_profile(store.app.clone(), input));
                route.saving = true;
                cx.spawn(async move |view, cx| {
                    let result = job
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()));
                    let _ = view.update(cx, |route, cx| {
                        route.saving = false;
                        match result {
                            Ok(r) if r.success => {
                                route.probe = Some(format!(
                                    "{} · {} ms",
                                    tr(route.zh, "连接成功", "Connected"),
                                    r.latency_ms.unwrap_or_default()
                                ))
                            }
                            Ok(r) => {
                                route.error = Some(r.error.unwrap_or_else(|| {
                                    tr(route.zh, "连接失败", "Connection failed").into()
                                }))
                            }
                            Err(e) => route.error = Some(e),
                        }
                        cx.notify();
                    });
                })
                .detach();
            });
        })
        .into_any_element()
    })
}

impl Render for Route {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let p = *cx.global::<crate::Palette>();
        let busy = self.saving;
        let feedback = |color: gpui_kit::Hsla| {
            crate::ui::inline_notice(div())
                .px(unit(12.))
                .py(unit(10.))
                .border_color(p.border.blend(color.opacity(0.28)))
                .bg(color.opacity(0.08))
                .text_color(color)
                .whitespace_normal()
        };
        let ssh = self.tunnel && selected(&self.kind, cx) == "ssh";
        let input = |label: &'static str, state: &Text| {
            crate::ui::form_input(state, p, w, cx)
                .aria_label(label)
                .disabled(busy)
        };
        let select = |label: &'static str, state: &Picker, disabled: bool| {
            div()
                .flex_1()
                .min_w_0()
                .child(crate::ui::select::form_field(
                    state,
                    p,
                    label,
                    "",
                    busy || disabled,
                ))
        };
        let general = tr(zh, "常规", "General");
        let linked = tr(zh, "关联连接", "Connections");
        let probe = tr(zh, "连通性测试", "Connectivity test");
        let mut nav = div()
            .w(unit(190.))
            .flex_none()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .py(unit(12.))
            .px(unit(8.))
            .gap(unit(4.));
        for (i, label) in [general, linked, probe]
            .into_iter()
            .take(if self.tunnel { 2 } else { 3 })
            .enumerate()
        {
            nav = nav.child(
                p.flat_button(("route-page", i), cx)
                    .accessibility_label(label)
                    .aria_selected(self.section == i)
                    .w_full()
                    .justify_start()
                    .h(unit(32.))
                    .px(unit(12.))
                    .rounded(unit(6.))
                    .when(self.section == i, |b| b.bg(p.hover))
                    .child(
                        div()
                            .w_full()
                            .text_size(font(13.))
                            .text_color(p.text)
                            .child(label),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.section = i;
                        cx.notify();
                    })),
            );
        }
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .px(unit(26.))
            .py(unit(18.));
        if self.section == 1 {
            let links = group(p, linked);
            body = body.child(
                links
                    .when(self.bound.is_empty(), |d| {
                        d.child(tr(zh, "暂无关联连接", "No linked connections"))
                    })
                    .children(self.bound.clone()),
            );
        } else if self.section == 2 {
            body = body.child(
                group(p, probe)
                    .child(format!(
                        "{}:{}",
                        value(&self.host, cx),
                        value(&self.port, cx)
                    ))
                    .child(labeled(tr(zh, "测试目标", "Test target")).child(div().id("proxy-test-target").test_support().flex_1().min_w_0().child(input(tr(zh, "测试目标", "Test target"), &self.probe_target))))
                    .child(div().text_size(font(12.)).text_color(p.muted).child(tr(zh, "留空测试代理服务器连通性；输入目标时经代理连接指定地址。", "Leave empty to test proxy reachability; enter a target to connect through the proxy.")))
                    .when(busy, |d| {
                        d.child(feedback(p.info).child(tr(zh, "测试中…", "Testing…")))
                    })
                    .when_some(self.probe.clone(), |d, message| {
                        d.child(feedback(p.success).child(message))
                    }),
            );
        } else {
            let name = if self.tunnel {
                tr(zh, "隧道名称", "Name")
            } else {
                tr(zh, "名称", "Name")
            };
            let kind = if self.tunnel {
                tr(zh, "隧道类型", "Type")
            } else {
                tr(zh, "代理协议", "Protocol")
            };
            let mut base = group(p, general)
                .child(labeled(name).child(input(name, &self.name)))
                .child(labeled(kind).child(select(
                    kind,
                    &self.kind,
                    self.tunnel && self.id.is_some(),
                )));
            let note = |message: &'static str| {
                crate::ui::inline_notice(row())
                    .items_start()
                    .gap(unit(9.))
                    .px(unit(12.))
                    .py(unit(10.))
                    .bg(p.panel.blend(p.cyan.opacity(0.07)))
                    .border_color(p.border.blend(p.cyan.opacity(0.22)))
                    .text_size(font(12.))
                    .line_height(font(18.6))
                    .text_color(p.muted)
                    .child(icon("app-info", 15., p.cyan))
                    .child(div().flex_1().min_w_0().whitespace_normal().child(message))
            };
            if ssh {
                base = base.child(note(tr(zh,
                    "保存可复用的 SSH 端口转发规则。勾选随连接启动的规则会在终端连接成功后启动。",
                    "Save reusable SSH forwarding rules. Rules set to start on connect run when the terminal connects.",
                )));
                let label = tr(zh, "SSH 连接", "SSH Connection");
                let standalone = group(p, tr(zh, "独立运行", "Standalone"))
                    .child(labeled(label).child(select(label, &self.connection, false)))
                    .child(SelectionControl::new("route-standalone-auto")
                        .label(tr(zh, "应用启动时自动启动", "Start automatically when FileTerm starts"))
                        .checked(self.auto)
                        .disabled(busy || selected(&self.connection, cx).is_empty())
                        .on_change(cx.listener(|form, v: &bool, _, cx| {
                            form.auto = *v;
                            cx.notify();
                        })))
                    .child(note(tr(zh,
                        "选择 SSH 连接后，可直接在隧道列表手动启停转发，无需打开终端标签页；勾选“应用启动时自动启动”会在打开 FileTerm 时自动连接。",
                        "Choose an SSH connection to start and stop forwarding from the tunnel list without opening a terminal tab. Enabling auto-start launches it automatically when FileTerm opens.")));
                let mut rules = group(p, tr(zh, "转发规则", "Forwarding rules"));
                for (i, r) in self.rules.iter().enumerate() {
                    let kind = tr(zh, "类型", "Type");
                    let bind = tr(zh, "监听地址", "Bind host");
                    let listen = tr(zh, "监听端口", "Bind port");
                    let host = tr(zh, "目标主机", "Destination");
                    let port = tr(zh, "目标端口", "Target port");
                    let label = match selected(&r.kind, cx) {
                        "remote" => tr(zh, "远程转发", "Remote forwarding"),
                        "dynamic" => tr(zh, "动态转发", "Dynamic forwarding"),
                        _ => tr(zh, "本地转发", "Local forwarding"),
                    };
                    rules = rules.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(unit(10.))
                            .p(unit(12.))
                            .rounded(unit(8.))
                            .border_1()
                            .border_color(p.border_default)
                            .flex_none()
                            .text_color(p.muted)
                            .text_size(font(12.))
                            .child(
                                lined()
                                    .child(format!("{:02}", i + 1))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_color(p.text)
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(label),
                                    )
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            Styled::h(
                                                input(tr(zh, "规则名称", "Rule name"), &r.name),
                                                unit(24.),
                                            )
                                            .appearance(false)
                                            .bordered(false)
                                            .py_0()
                                            .text_size(font(12.)),
                                        ),
                                    )
                                    .child(
                                        p.icon_button(format!("remove-{}", r.id))
                                            .ghost()
                                            .small()
                                            .accessibility_label(tr(zh, "移除规则", "Remove rule"))
                                            .child(icon("app-trash", 14., p.faint))
                                            .disabled(busy)
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.rules.remove(i);
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                lined()
                                    .child(control(kind, select(kind, &r.kind, false)))
                                    .child(control(bind, input(bind, &r.bind_host)))
                                    .child(control(listen, input(listen, &r.bind_port))),
                            )
                            .when(selected(&r.kind, cx) != "dynamic", |d| {
                                d.child(
                                    lined()
                                        .child(
                                            control(host, input(host, &r.target_host))
                                                .flex_grow(2.),
                                        )
                                        .child(control(port, input(port, &r.target_port))),
                                )
                            })
                            .child(
                                SelectionControl::new(format!("auto-{}", r.id))
                                    .label(tr(zh, "连接后自动启动", "Start on connect"))
                                    .checked(r.auto)
                                    .disabled(busy)
                                    .on_change(cx.listener(move |s, v: &bool, _, cx| {
                                        s.rules[i].auto = *v;
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                body = body.child(base).child(standalone).child(
                    rules.child(
                        lined().child(
                            p.action_button("forward-rule")
                                .child(icon("app-plus", 16., p.muted))
                                .regular_label(tr(zh, "添加隧道", "Add tunnel"))
                                .disabled(busy)
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.rules.push(Rule::new(&Value::Null, s.zh, w, cx));
                                    cx.notify();
                                })),
                        ),
                    ),
                );
            } else {
                let mut auth = group(p, tr(zh, "认证", "Authentication"));
                if self.tunnel {
                    let label = tr(zh, "超时（秒）", "Timeout (s)");
                    base = base
                        .child(note(tr(zh, "HTTP 隧道通过 Web 中继脚本传输目标 TCP 流量，不等同于 HTTP CONNECT 代理。", "An HTTP tunnel carries target TCP traffic through a web relay script; it is not an HTTP CONNECT proxy.")))
                        .child(labeled("URL").child(input("URL", &self.script_url)))
                        .child(labeled(label).child(input(label, &self.timeout)))
                        .child(note(tr(zh, "目标主机和端口仍填写在连接配置中，由 HTTP 隧道服务端视角建立连接。", "The target host and port remain in the connection settings and are opened from the relay server.")));
                } else {
                    let host = tr(zh, "主机", "Host");
                    let port = tr(zh, "端口", "Port");
                    let user = tr(zh, "用户名", "Username");
                    base = base.child(
                        row()
                            .child(labeled(host).flex_1().child(input(host, &self.host)))
                            .child(
                                labeled(port)
                                    .flex_none()
                                    .w(unit(160.))
                                    .child(input(port, &self.port)),
                            ),
                    );
                    auth = auth.child(labeled(user).child(input(user, &self.username)));
                }
                let label = if self.tunnel {
                    "Token"
                } else {
                    tr(zh, "密码", "Password")
                };
                auth = auth.child(
                    labeled(label).child(
                        input(label, &self.secret)
                            .mask_toggle()
                            .disabled(busy || self.clear_secret),
                    ),
                );
                if self.saved {
                    auth = auth.child(
                        SelectionControl::new("route-clear-secret")
                            .checked(self.clear_secret)
                            .label(tr(zh, "清除已保存的凭据", "Clear saved credential"))
                            .disabled(busy)
                            .on_change(cx.listener(|s, v: &bool, _, cx| {
                                s.clear_secret = *v;
                                cx.notify();
                            })),
                    );
                }
                if !self.tunnel {
                    let hint = tr(
                        zh,
                        "如代理服务器需要身份验证，请填写凭据。密码将通过本机系统加密安全存储。",
                        "Enter credentials if the proxy requires authentication. Passwords are stored encrypted.",
                    );
                    auth = auth.child(
                        div()
                            .ml(unit(82.))
                            .mt(unit(6.))
                            .text_size(font(12.))
                            .text_color(p.muted)
                            .child(hint),
                    );
                }
                body = body.child(base).child(auth);
            }
        }
        div()
            .size_full()
            .flex()
            .text_size(font(13.))
            .child(nav)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().child(crate::scroll::pane(
                        format!("route-section-{}", self.section),
                        body,
                        p,
                    )))
                    .when_some(self.error.clone(), |d, e| {
                        d.child(feedback(p.danger).mx(unit(26.)).child(e))
                    }),
            )
    }
}
