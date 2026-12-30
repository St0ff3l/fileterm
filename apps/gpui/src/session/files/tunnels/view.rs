use super::super::icon;
use super::{Action, Panel, endpoint, name, running, tr};
use crate::ui::PanelButton as _;
use crate::{
    Page,
    ui::{text, unit},
};
use gpui_kit::{
    Context, Div, FontWeight, Role, TestSupportExt,
    component::{Disableable, button::ButtonVariants, scroll::ScrollableElement},
    div,
    prelude::*,
};
use serde_json::Value;

impl Panel {
    pub(in crate::session::files) fn tunnel_view(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let state = &self.tunnels;
        let loading = matches!(state.pending, Some(Action::List));
        let blocked = state.pending.is_some() || state.scope.is_none() || state.modal.is_some();
        let refresh = if loading {
            tr(zh, "正在刷新隧道状态", "Refreshing tunnel status")
        } else {
            tr(zh, "刷新隧道状态", "Refresh tunnel status")
        };
        let mut list = div()
            .id("session-tunnels")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .pt(unit(14.));
        if state.scope.is_none() || loading {
            list = list.child(
                div()
                    .id("tunnel-status")
                    .test_support()
                    .text_color(p.muted)
                    .child(if loading {
                        tr(zh, "正在加载隧道状态…", "Loading tunnel status…")
                    } else {
                        tr(zh, "SSH 会话未连接", "SSH session disconnected")
                    }),
            );
        } else if state.rows.is_empty() {
            let hint = tr(
                zh,
                "创建后会立即绑定端口，并在当前 SSH 会话断开时自动停止。",
                "New tunnels bind immediately and stop automatically when the current SSH session disconnects.",
            );
            let add = p
                .action_button("create-first-tunnel")
                .h(unit(36.))
                .disabled(blocked)
                .regular_label(tr(zh, "创建第一个隧道", "Create your first tunnel"))
                .on_click(cx.listener(|panel, _, w, cx| panel.new_tunnel(w, cx)));
            list = list.items_center().child(
                div()
                    .id("tunnel-empty")
                    .test_support()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(unit(6.))
                    .text_color(p.muted)
                    .child(icon("app-connections", 22., p.muted))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(tr(zh, "还没有运行时隧道", "No runtime tunnels")),
                    )
                    .child(hint)
                    .child(add),
            );
        } else {
            for (index, row) in state.rows.iter().enumerate() {
                list = list.child(self.tunnel_row(index, row, blocked, cx));
            }
        }
        let subtitle = tr(
            zh,
            "把端口接入当前 SSH 的加密通道，关闭标签后自动回收。",
            "Route ports through the current SSH connection until the tab closes.",
        );
        let title = div()
            .flex()
            .flex_col()
            .min_w_0()
            .flex_1()
            .child(
                div()
                    .text_size(text(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.highlight)
                    .child("SSH RUNTIME"),
            )
            .child(
                div()
                    .text_size(text(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(zh, "SSH 隧道", "SSH Tunnels")),
            )
            .child(div().text_color(p.muted).child(subtitle));
        let header = div()
            .flex()
            .flex_wrap()
            .gap(unit(8.))
            .items_center()
            .pb(unit(10.))
            .child(title)
            .child(
                p.action_button("session-proxies")
                    .ghost()
                    .h(unit(36.))
                    .disabled(blocked)
                    .regular_label(tr(zh, "代理与隧道", "Proxies & tunnels"))
                    .on_click(cx.listener(|panel, _, _, cx| panel.navigate(Page::Proxies, cx))),
            )
            .child(
                p.icon_button("reload-tunnels")
                    .size(unit(36.))
                    .disabled(blocked)
                    .tooltip(refresh)
                    .accessibility_label(refresh)
                    .child(icon("app-refresh", 15., p.text))
                    .on_click(
                        cx.listener(|panel, _, w, cx| panel.begin_tunnel(Action::List, w, cx)),
                    ),
            )
            .child(
                p.action_button("add-tunnel")
                    .primary()
                    .h(unit(36.))
                    .disabled(blocked)
                    .child(icon("app-plus", 14., p.text))
                    .regular_label(tr(zh, "新增隧道", "Add Tunnel"))
                    .on_click(cx.listener(|panel, _, w, cx| panel.new_tunnel(w, cx))),
            );
        let help = tr(
            zh,
            "本地 -L 访问服务端网络，远程 -R 回连本机，动态 -D 建立本机 SOCKS5 代理。",
            "Local -L reaches services from the server. Remote -R connects back to this machine. Dynamic -D provides a local SOCKS5 proxy.",
        );
        let purpose = div()
            .flex()
            .gap(unit(9.))
            .items_center()
            .px(unit(10.))
            .py(unit(8.))
            .rounded(unit(8.))
            .bg(p.panel)
            .child(icon("app-connections", 18., p.highlight))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(2.))
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
                        zh,
                        "端口通过当前 SSH 连接转发",
                        "Route ports through the current SSH connection",
                    )))
                    .child(div().text_color(p.muted).child(help)),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(unit(18.))
            .pt(unit(12.))
            .pb(unit(16.))
            .text_size(text(11.))
            .text_color(p.text)
            .child(header)
            .child(purpose)
            .child(
                div()
                    .min_h(unit(18.))
                    .mt(unit(12.))
                    .text_color(p.danger)
                    .when_some(state.failure(zh), |d, error| {
                        d.child(
                            div()
                                .id("tunnel-error")
                                .test_support()
                                .role(Role::Alert)
                                .child(error),
                        )
                    }),
            )
            .child(list.overflow_y_scrollbar())
    }

    fn tunnel_row(&self, index: usize, row: &Value, blocked: bool, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let pending = &self.tunnels.pending;
        let status = row["status"].as_str().unwrap_or("—");
        let color = match status {
            "running" => p.success,
            "starting" | "stopping" => p.warning,
            "error" => p.danger,
            _ => p.faint,
        };
        let live = running(row);
        let title = name(row);
        let target = if row["kind"] == "dynamic" {
            "SOCKS5".into()
        } else {
            self.tunnels.address(row, false)
        };
        let detail = format!(
            "{} · {} → {}",
            row["kind"].as_str().unwrap_or("—").to_uppercase(),
            self.tunnels.address(row, true),
            target
        );
        let expected = row.clone();
        let blocked = blocked || !self.tunnels.has_row(row);
        let generation = self.tunnels.generation;
        let label = match pending {
            Some(Action::Start(r)) if r == row => tr(zh, "启动中", "Starting"),
            Some(Action::Stop(r)) if r == row => tr(zh, "停止中", "Stopping"),
            _ if live => tr(zh, "停止", "Stop"),
            _ => tr(zh, "启动", "Start"),
        };
        div()
            .flex()
            .flex_none()
            .gap(unit(12.))
            .items_center()
            .px(unit(12.))
            .py(unit(11.))
            .rounded(unit(8.))
            .border_1()
            .border_color(p.border)
            .bg(p.card)
            .child(div().flex_none().rounded_full().size(unit(7.)).bg(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(unit(3.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .id(("runtime-endpoint", index))
                            .aria_label(detail.clone())
                            .test_support()
                            .truncate()
                            .text_color(p.muted)
                            .child(detail),
                    )
                    .when_some(
                        row["error"].as_str().filter(|e| !e.is_empty()),
                        |d, error| {
                            d.child(
                                div()
                                    .text_color(p.danger)
                                    .child(self.tunnels.service_error(error, zh)),
                            )
                        },
                    ),
            )
            .child(div().text_color(p.muted).child(status.to_owned()))
            .child(
                p.action_button(("file-tunnel", index))
                    .h(unit(36.))
                    .min_w(unit(76.))
                    .disabled(blocked)
                    .regular_label(label)
                    .on_click(cx.listener(move |panel, _, w, cx| {
                        let action = if live {
                            Action::Stop(expected.clone())
                        } else {
                            Action::Start(expected.clone())
                        };
                        if panel.tunnels.generation == generation {
                            panel.begin_tunnel(action, w, cx)
                        }
                    })),
            )
            .when(row["runtimeOnly"] == true, |d| {
                let row = row.clone();
                d.child(
                    p.action_button(("delete-tunnel", index))
                        .h(unit(36.))
                        .ghost()
                        .disabled(blocked)
                        .text_color(p.danger)
                        .regular_label(tr(zh, "删除", "Delete"))
                        .on_click(cx.listener(move |panel, _, w, cx| {
                            if panel.tunnels.generation == generation {
                                panel.delete_tunnel(&row, w, cx);
                            }
                        })),
                )
            })
    }
}

impl super::Tunnels {
    pub(super) fn address(&self, row: &Value, bind: bool) -> String {
        let (host, port) = if bind {
            ("bindHost", "bindPort")
        } else {
            ("targetHost", "targetPort")
        };
        if self.mask {
            format!("••••••••:{}", row[port].as_u64().unwrap_or_default())
        } else {
            endpoint(row, host, port)
        }
    }
}
