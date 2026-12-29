use super::*;
use crate::ui::unit;
use fileterm_lib::commands;
use gpui_kit::component::{
    WindowExt,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use std::collections::HashSet;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Network {
    all: bool,
    snapshot: Value,
    updated: String,
    busy: bool,
    error: Option<&'static str>,
    task: Option<Task<()>>,
}
fn key(v: &Value) -> String {
    [
        "protocol",
        "localAddress",
        "localPort",
        "pid",
        "remoteAddress",
        "remotePort",
        "state",
    ]
    .iter()
    .map(|k| v[*k].to_string())
    .collect::<Vec<_>>()
    .join("|")
}
fn related<'a>(v: &'a Value, sockets: &'a [Value]) -> Vec<&'a Value> {
    if v["listening"] != true {
        return vec![v];
    }
    let addr = text(&v["localAddress"]);
    sockets
        .iter()
        .filter(|p| {
            let peer = text(&p["localAddress"]);
            p["listening"] != true
                && p["localPort"] == v["localPort"]
                && p["protocol"] == v["protocol"]
                && (peer == addr
                    || addr == "*"
                    || matches!(addr, "::" | "0.0.0.0") && peer.contains(':') == addr.contains(':'))
        })
        .collect()
}
fn traffic(rows: &[&Value], field: &str) -> Option<f64> {
    if rows.is_empty() {
        return None;
    }
    rows.iter().map(|v| numeric(&v[field])).sum()
}
fn bytes_label(value: Option<f64>) -> String {
    let Some(mut value) = value else {
        return "—".into();
    };
    if value < 1024. {
        return format!("{value:.0} B");
    }
    for unit in ["KiB", "MiB", "GiB", "TiB"] {
        value /= 1024.;
        if value < 1024. || unit == "TiB" {
            return format!("{value:.1} {unit}");
        }
    }
    unreachable!()
}
fn number(v: &Value) -> String {
    v.as_u64()
        .map(|n| n.to_string())
        .unwrap_or_else(|| "—".into())
}

impl Workspace {
    pub(super) fn refresh_sockets(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.active.clone() else {
            return;
        };
        let Some(state) = self.sessions.inspector.as_mut() else {
            return;
        };
        if state.page != MonitorPage::Network || state.network.busy || self.store.locked {
            return;
        }
        let zh = self.zh;
        state.network.busy = true;
        state.network.error = None;
        state.network.task=Some(cx.spawn(async move|view,cx|{
            loop{
                let Ok(work)=view.update(cx,|ws,_|{
                    let session=&ws.sessions.snapshot["sessions"][&id];
                    if ws.sessions.active.as_ref()!=Some(&id)||ws.store.locked||session["connected"]!=true{
                        return None;
                    }
                    let generation=session["monitoring"]["generation"].clone();
                    let job=ws.store.runtime.spawn(commands::app_get_network_connections(ws.store.app.clone(),id.clone()));
                    Some((generation,job))
                })else {return};
                if let Some((generation,job))=work{
                    let result=job.await.map_err(|e|e.to_string()).and_then(|r|r.map_err(|e|e.to_string()));
                    let retry=view.update(cx,|ws,cx|{
                        let Some(state)=ws.sessions.inspector.as_mut() else{return false};
                        let net=&mut state.network;
                        let session=&ws.sessions.snapshot["sessions"][&id];
                        net.busy=false;
                        if ws.store.locked||ws.sessions.active.as_ref()!=Some(&id)||session["connected"]!=true||session["monitoring"]["generation"]!=generation{
                            return true;
                        }
                        match result{
                            Ok(value)=>{
                                net.snapshot=value;
                                net.updated=chrono::Local::now().format("%H:%M:%S").to_string();
                                net.error=None;
                            }
                            Err(e)=>{
                                net.error=Some(if e.contains("PLATFORM_UNSUPPORTED"){tr(zh,"网络连接详情暂仅支持 Linux 远端。","Network details require a Linux remote.")}
                                else if e.contains("SS_REQUIRED"){tr(zh,"远端缺少 ss 和 netstat，请安装 iproute2 或 net-tools。","Remote ss and netstat are unavailable.")}
                                else{tr(zh,"读取失败，数据可能已过期。请检查 SSH 连接和 exec 通道后刷新。","Refresh failed. Check the SSH connection and retry.")});
                            }
                        }
                        cx.notify();
                        net.error.is_none()
                    }).unwrap_or(false);
                    if !retry{return}
                }
                cx.background_executor().timer(Duration::from_secs(3)).await;
            }
        }));
        cx.notify();
    }
    fn socket_choice(
        &self,
        sort: bool,
        options: Vec<&'static str>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.sessions.inspector.as_ref().unwrap();
        let p = self.palette;
        let current = if sort {
            state.sort[0].0
        } else {
            usize::from(state.network.all)
        };
        let view = cx.weak_entity();
        Button::new(if sort {
            "network-sort"
        } else {
            "network-scope"
        })
        .ghost()
        .h(unit(36.))
        .w(unit(if sort { 150. } else { 140. }))
        .min_w_0()
        .px(unit(10.))
        .bg(p.input)
        .border_1()
        .border_color(p.border)
        .rounded(unit(4.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(crate::ui::text(13.))
                .child(options[current]),
        )
        .child(icon("app-chevron-down", 12., p.muted))
        .dropdown_menu(move |mut menu, _, _| {
            for (i, &title) in options.iter().enumerate() {
                let view = view.clone();
                menu = menu.item(PopupMenuItem::new(title).checked(i == current).on_click(
                    move |_, _, cx| {
                        let _ = view.update(cx, |ws, cx| {
                            if let Some(state) = ws.sessions.inspector.as_mut() {
                                if sort {
                                    state.sort[0] = (i, false)
                                } else {
                                    state.network.all = i == 1;
                                }
                                state.scroll[0].set_offset(Default::default());
                                cx.notify();
                            }
                        });
                    },
                ));
            }
            menu
        })
    }
    fn socket_access(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.active.clone().filter(|_| self.can_navigate()) else {
            return;
        };
        let session = &self.sessions.snapshot["sessions"][&id];
        let root = session["fileAccessMode"] == "root";
        let generation = session["monitoring"]["generation"].clone();
        let apply = move |ws: &mut Self, w: &mut Window, cx: &mut Context<Self>| {
            let current = &ws.sessions.snapshot["sessions"][&id];
            if ws.can_navigate()
                && ws.sessions.active.as_ref() == Some(&id)
                && ws
                    .sessions
                    .inspector
                    .as_ref()
                    .is_some_and(|i| i.page == MonitorPage::Network)
                && current["connected"] == true
                && current["remoteFilesLoading"] != true
                && current["monitoring"]["generation"] == generation
                && (current["fileAccessMode"] == "root") == root
            {
                ws.snapshot_task(
                    crate::session::files::set_access(ws.store.app.clone(), id.clone(), !root),
                    false,
                    w,
                    cx,
                );
            }
        };
        if root {
            return apply(self, w, cx);
        }
        let view = cx.weak_entity();
        let zh = self.zh;
        w.open_alert_dialog(cx, move |d, _, cx| {
            let view = view.clone();
            let apply = apply.clone();
            crate::ui::confirm::action(
                d,
                cx,
                tr(zh, "切换文件访问模式", "Change file access"),
                Some(tr(
                    zh,
                    "以 root 身份访问此会话的远程文件和网络连接信息？",
                    "Use root access for this session’s files and network information?",
                )),
            )
            .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_text(tr(zh, "切换", "Change"))
            .on_ok(move |_, w, cx| {
                let _ = view.update(cx, |ws, cx| apply(ws, w, cx));
                true
            })
        });
    }
    pub(super) fn socket_list(
        &self,
        session: &Value,
        query: &str,
        width: f32,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let state = self.sessions.inspector.as_ref().unwrap();
        let net = &state.network;
        let mask = self.store.preferences["maskConnectionAddresses"] == true;
        let connected = session["connected"] == true;
        let port = tr(zh, "端口", "Port");
        let upload = tr(zh, "上传", "Upload");
        let download = tr(zh, "下载", "Download");
        let listeners = tr(zh, "监听端口", "Listeners");
        let all = tr(zh, "全部连接", "All sockets");
        let headers = vec![
            "PID",
            tr(zh, "进程", "Process"),
            tr(zh, "协议", "Protocol"),
            tr(zh, "本地地址", "Local address"),
            port,
            tr(zh, "IP 数", "IPs"),
            tr(zh, "连接数", "Connections"),
            upload,
            download,
        ];
        let mut sorts = headers.clone();
        sorts[4] = tr(zh, "按端口排序", "Sort by port");
        sorts[1] = tr(zh, "按进程排序", "Sort by process");
        let root = session["fileAccessMode"] == "root";
        let search = self.workspace_search(
            &state.search,
            if width < 640. { width } else { width - 480. },
            state.page.placeholder(zh),
            w,
            cx,
        );
        let action = |id| {
            row(36.)
                .id(id)
                .justify_center()
                .border_1()
                .border_color(p.border)
                .bg(p.input)
                .rounded(unit(4.))
                .text_size(crate::ui::text(13.))
                .gap(unit(8.))
                .role(Role::Button)
                .when(connected, |d| {
                    d.tab_index(0)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover))
                })
        };
        let buttons = row(36.)
            .gap(unit(8.))
            .min_w_0()
            .child(self.socket_choice(false, vec![listeners, all], cx))
            .child(self.socket_choice(true, sorts, cx))
            .child(
                action("socket-access")
                    .w(unit(90.))
                    .aria_selected(root)
                    .child(icon("material-admin_panel_settings", 14., p.text))
                    .child(if root { "root" } else { "user" })
                    .when(connected, |d| {
                        d.on_click(cx.listener(|ws, _, w, cx| ws.socket_access(w, cx)))
                    }),
            )
            .child(
                action("socket-refresh")
                    .w(unit(68.))
                    .child(if net.busy {
                        "…"
                    } else {
                        tr(zh, "刷新", "Refresh")
                    })
                    .when(connected && !net.busy, |d| {
                        d.on_click(cx.listener(|ws, _, _, cx| ws.refresh_sockets(cx)))
                    })
                    .test_support(),
            );
        let sockets = list(&net.snapshot, "sockets");
        let count = sockets.iter().filter(|v| v["listening"] == true).count();
        let mut status = if !connected {
            tr(
                zh,
                "SSH 已断开，重连后自动恢复采集。",
                "SSH disconnected. Sampling resumes on reconnect.",
            )
            .into()
        } else if let Some(e) = net.error {
            e.to_owned()
        } else if net.updated.is_empty() {
            tr(zh, "正在读取网络连接…", "Loading sockets…").into()
        } else {
            format!(
                "{count} {listeners} · {} {all} · {}",
                sockets.len(),
                net.updated
            )
        };
        if net.snapshot["truncated"] == true {
            status.push_str(tr(
                zh,
                " · 数据已截断，仅显示部分连接",
                " · Results truncated",
            ))
        }
        let visible = sockets
            .iter()
            .filter(|v| {
                (net.all || v["listening"] == true)
                    && (query.is_empty()
                        || [
                            "pid",
                            "process",
                            "protocol",
                            "localAddress",
                            "localPort",
                            "remoteAddress",
                            "remotePort",
                        ]
                        .iter()
                        .any(|k| v[*k].to_string().to_lowercase().contains(query)))
            })
            .collect::<Vec<_>>();
        let selected = state
            .selected
            .as_ref()
            .and_then(|k| {
                visible
                    .iter()
                    .find(|v| key(v) == *k)
                    .or_else(|| visible.first())
            })
            .copied();
        let address = |v: &Value| {
            masked(
                match text(&v["localAddress"]) {
                    "::" => tr(zh, "所有 IPv6 地址", "All IPv6 addresses"),
                    "0.0.0.0" => tr(zh, "所有 IPv4 地址", "All IPv4 addresses"),
                    s => s,
                },
                mask,
            )
        };
        let rows = visible
            .iter()
            .map(|v| {
                let peers = related(v, sockets);
                let ips = peers
                    .iter()
                    .map(|r| text(&r["remoteAddress"]))
                    .collect::<HashSet<_>>();
                let (tx, rx) = (traffic(&peers, "txBytes"), traffic(&peers, "rxBytes"));
                let mut r = Record::new(
                    key(v),
                    vec![
                        number(&v["pid"]),
                        v["process"]
                            .as_str()
                            .unwrap_or(tr(
                                zh,
                                "权限不足或进程已退出",
                                "Restricted or exited process",
                            ))
                            .into(),
                        text(&v["protocol"]).to_uppercase(),
                        address(v),
                        number(&v["localPort"]),
                        ips.len().to_string(),
                        peers.len().to_string(),
                        bytes_label(tx),
                        bytes_label(rx),
                    ],
                    selected.is_some_and(|s| std::ptr::eq(*v, s)),
                );
                r.numbers[7] = tx;
                r.numbers[8] = rx;
                r
            })
            .collect();
        let peers = selected
            .map(|s| related(s, sockets))
            .unwrap_or_default()
            .into_iter()
            .map(|v| {
                let (tx, rx) = (numeric(&v["txBytes"]), numeric(&v["rxBytes"]));
                let mut r = Record::new(
                    key(v),
                    vec![
                        masked(text(&v["remoteAddress"]), mask),
                        number(&v["remotePort"]),
                        text(&v["state"]).into(),
                        bytes_label(tx),
                        bytes_label(rx),
                    ],
                    false,
                );
                r.numbers[3] = tx;
                r.numbers[4] = rx;
                r
            })
            .collect();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap(unit(8.))
                    .when(width < 640., |d| d.flex_col())
                    .child(search)
                    .child(buttons),
            )
            .child(
                div()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(14.))
                    .child(status),
            )
            .when(net.snapshot["source"] == "netstat", |d| {
                d.child(
                    div()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(12.))
                        .child(tr(
                            zh,
                            "当前使用 netstat，安装 iproute2 可获取更完整的流量信息。",
                            "Using netstat. Install iproute2 for traffic details.",
                        )),
                )
            })
            .child(self.monitor_grid(
                Grid {
                    id: "network-sockets",
                    headers,
                    rows,
                    width,
                    empty: if net.busy {
                        tr(zh, "正在读取网络连接…", "Loading sockets…")
                    } else {
                        tr(zh, "没有匹配的端口或连接", "No matching sockets")
                    },
                },
                cx,
            ));
        body = body.child(
            row(24.)
                .gap(unit(12.))
                .text_size(crate::ui::text(11.))
                .child(tr(zh, "连接详情", "Connection details"))
                .when_some(selected, |d, s| {
                    d.child(
                        div()
                            .text_color(p.muted)
                            .font_family(MONO)
                            .truncate()
                            .child(format!(
                                "{} · {port} {} · {}",
                                address(s),
                                s["localPort"],
                                text(&s["protocol"]).to_uppercase()
                            )),
                    )
                }),
        );
        body.child(self.monitor_grid(Grid{id:"network-peers",headers:vec![tr(zh,"远端 IP","Remote IP"),port,tr(zh,"状态","State"),upload,download],rows:peers,width,empty:tr(zh,"当前没有连接","No connections")},cx))
            .child(div().mt(unit(-6.)).text_size(crate::ui::text(12.)).line_height(crate::ui::text(14.)).text_color(p.muted).child(tr(zh,"3 秒刷新，离页暂停。进程信息受权限限制；流量为活动连接累计值，非网卡总量；未知为 —。","Refreshes every 3 seconds while visible. Process data depends on permissions. Traffic totals cover active connections. Unknown values appear as —.")))
    }
}
