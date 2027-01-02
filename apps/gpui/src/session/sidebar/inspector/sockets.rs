use super::*;
use crate::ui::unit;
use fileterm_lib::commands;
use gpui_kit::component::menu::DropdownMenu;
use std::collections::HashSet;
use std::time::Duration;
#[cfg(test)]
mod tests;

#[derive(Clone, PartialEq)]
struct Scope {
    page: EntityId,
    id: String,
    revision: Value,
    generation: Value,
    profile: Value,
    access: Value,
    user: Value,
}

#[derive(Default)]
pub(super) struct Network {
    all: bool,
    snapshot: Value,
    updated: String,
    busy: bool,
    pending: bool,
    sequence: u64,
    scope: Option<Scope>,
    error: Option<&'static str>,
    task: Option<Task<()>>,
}
impl Network {
    fn reset(&mut self, scope: Option<Scope>) {
        *self = Self {
            all: self.all,
            sequence: self.sequence,
            scope,
            ..Default::default()
        };
    }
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
    fn socket_scope(&self) -> Option<Scope> {
        let state = self.sessions.inspector.as_ref()?;
        let id = self.sessions.active.as_deref()?;
        let session = &self.sessions.snapshot["sessions"][id];
        if self.store.locked
            || state.page != MonitorPage::Network
            || session["connected"] != true
            || session["capabilities"]["resourceMonitoring"] == false
        {
            return None;
        }
        Some(Scope {
            page: state.search.entity_id(),
            id: id.to_owned(),
            revision: session["aiSessionRevision"].clone(),
            generation: session["monitoring"]["generation"].clone(),
            profile: session["profileId"].clone(),
            access: session["fileAccessMode"].clone(),
            user: session["sudoUser"].clone(),
        })
    }

    // React's effect depends on tab, access and connection. Discard the previous
    // snapshot immediately, including privileged rows hidden by a mode change.
    fn sync_network(&mut self, cx: &mut Context<Self>) {
        let scope = self.socket_scope();
        let Some(state) = self
            .sessions
            .inspector
            .as_mut()
            .filter(|i| i.page == MonitorPage::Network)
        else {
            return;
        };
        if state.network.scope == scope {
            return;
        }
        state.selected = Some(String::new());
        state.network.reset(scope);
        self.refresh_sockets(cx);
        cx.notify();
    }

    pub(in crate::session) fn refresh_sockets(&mut self, cx: &mut Context<Self>) {
        self.start_sockets(true, cx);
    }

    fn start_sockets(&mut self, manual: bool, cx: &mut Context<Self>) {
        let Some(scope) = self.socket_scope() else {
            return;
        };
        let state = self.sessions.inspector.as_mut().unwrap();
        let net = &mut state.network;
        if net.scope.as_ref() != Some(&scope) {
            net.reset(Some(scope.clone()));
            state.selected = Some(String::new());
        }
        if net.pending || (!manual && net.error.is_some()) {
            return;
        }
        net.pending = true;
        net.busy = manual;
        net.sequence += 1;
        let ticket = net.sequence;
        cx.notify();
        // Test contexts finish the same request with a synthetic result.
        #[cfg(all(test, windows))]
        if cx.has_global::<crate::visual::PreviewDialogs>() {
            self.finish_sockets(&scope, ticket, Ok(serde_json::json!({"sockets":[]})), cx);
            return;
        }
        if cfg!(test) {
            return;
        }
        let job = self
            .store
            .runtime
            .spawn(commands::app_get_network_connections(
                self.store.app.clone(),
                scope.id.clone(),
            ));
        net.task = Some(cx.spawn(async move |view, cx| {
            let started = std::time::Instant::now();
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            if manual && let Some(wait) = Duration::from_millis(360).checked_sub(started.elapsed())
            {
                cx.background_executor().timer(wait).await;
            }
            let retry = view
                .update(cx, |ws, cx| ws.finish_sockets(&scope, ticket, result, cx))
                .unwrap_or(false);
            if retry {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let _ = view.update(cx, |ws, cx| {
                    if ws.socket_scope().as_ref() == Some(&scope)
                        && ws
                            .sessions
                            .inspector
                            .as_ref()
                            .is_some_and(|s| s.network.sequence == ticket)
                    {
                        ws.start_sockets(false, cx);
                    }
                });
            }
        }));
    }

    fn finish_sockets(
        &mut self,
        scope: &Scope,
        ticket: u64,
        result: Result<Value, String>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.socket_scope().as_ref() != Some(scope) {
            self.sync_network(cx);
            return false;
        }
        let net = &mut self.sessions.inspector.as_mut().unwrap().network;
        if !net.pending || net.sequence != ticket || net.scope.as_ref() != Some(scope) {
            return false;
        }
        net.pending = false;
        net.busy = false;
        let zh = self.zh;
        match result {
            Ok(value) if value["sockets"].is_array() => {
                net.snapshot = value;
                net.updated = chrono::Local::now().format("%H:%M:%S").to_string();
                net.error = None;
            }
            error => {
                let e = error.err().unwrap_or_default();
                net.error = Some(if e.contains("PLATFORM_UNSUPPORTED") {
                    tr(
                        zh,
                        "网络连接详情暂仅支持 Linux 远端。",
                        "Connection details currently support Linux hosts only.",
                    )
                } else if e.contains("SS_REQUIRED") {
                    tr(
                        zh,
                        "远端缺少 ss 和 netstat，请安装 iproute2 或 net-tools。",
                        "Neither ss nor netstat is available. Install iproute2 or net-tools.",
                    )
                } else {
                    tr(
                        zh,
                        "读取失败，数据可能已过期。请检查 SSH 连接和 exec 通道后刷新。",
                        "Could not refresh; data may be stale. Check SSH and exec access, then refresh.",
                    )
                });
            }
        }
        cx.notify();
        net.error.is_none()
    }
    fn socket_choice(
        &self,
        sort: bool,
        width: f32,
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
        p.flat_button(
            if sort {
                "network-sort"
            } else {
                "network-scope"
            },
            cx,
        )
        .h(unit(36.))
        .w(unit(width))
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
            let indices: &[usize] = if sort {
                &[4, 1, 0, 2, 3, 5, 6, 7, 8]
            } else {
                &[0, 1]
            };
            for &i in indices {
                let title = options[i];
                let view = view.clone();
                menu = menu.item(
                    crate::ui::menu_action(title, false)
                        .checked(i == current)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |ws, cx| {
                                if let Some(state) = ws.sessions.inspector.as_mut() {
                                    if sort {
                                        state.sort[0] = (i, false)
                                    } else {
                                        state.network.all = i == 1;
                                    }
                                    cx.notify();
                                }
                            });
                        }),
                );
            }
            menu
        })
    }
    fn socket_access(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.active.clone().filter(|_| self.can_navigate()) else {
            return;
        };
        let session = &self.sessions.snapshot["sessions"][&id];
        if self.socket_scope().is_none()
            || session["remoteFilesLoading"] == true
            || !self
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == id && t["sessionType"] == "ssh")
        {
            return;
        }
        if session["fileAccessMode"] == "root" {
            if !cfg!(test) {
                self.snapshot_task(
                    crate::session::files::set_access(self.store.app.clone(), id, false),
                    false,
                    w,
                    cx,
                );
            }
        } else {
            self.request_network_root(&id, w, cx);
        }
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
        let empty = Network::default();
        let scope = self.socket_scope();
        let net = if state.network.scope != scope {
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |ws, cx| ws.sync_network(cx));
            });
            &empty
        } else {
            &state.network
        };
        let mask = self.store.preferences["maskConnectionAddresses"] == true;
        let connected = scope.is_some();
        let port = tr(zh, "端口", "Port");
        let upload = tr(zh, "上传", "Upload");
        let download = tr(zh, "下载", "Download");
        let listeners = tr(zh, "监听端口", "Listening ports");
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
        let compact = width < 640.;
        let stacked = width < 320.;
        let column = if width < 200. {
            width
        } else {
            (width - 8.) / 2.
        };
        let access = if stacked {
            column
        } else if compact {
            74.
        } else {
            88.
        };
        let refresh = if stacked {
            column
        } else if compact {
            if zh { 52. } else { 78. }
        } else if zh {
            68.
        } else {
            94.
        };
        let choice = if stacked {
            column
        } else {
            (width - access - refresh - 24.) / 2.
        };
        let search = self.workspace_search(
            &state.search,
            if compact {
                width
            } else {
                width - 290. - access - refresh - 32.
            },
            state.page.placeholder(zh),
            w,
            cx,
        );
        // The network toolbar overrides only the resting secondary button fill.
        let [_, hover, active, ink] = p.secondary_colors();
        let action = |id: &'static str, enabled: bool, loading: bool| {
            row(36.)
                .id(id)
                .justify_center()
                .border_1()
                .border_color(p.secondary_border())
                .text_color(ink)
                .bg(p.input)
                .rounded(p.button_radius(false))
                .text_size(crate::ui::text(13.))
                .gap(unit(8.))
                .role(Role::Button)
                .when(enabled, |d| {
                    d.tab_index(0)
                        .focus_visible(move |s| s.border_color(p.highlight))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .active(move |s| s.bg(active))
                })
                .when(!enabled && !loading, |d| {
                    d.opacity(crate::ui::button::DISABLED_OPACITY)
                })
        };
        let access_enabled = connected && session["remoteFilesLoading"] != true;
        let refresh_enabled = connected && !net.pending;
        let buttons = div()
            .flex()
            .flex_shrink_0()
            .when(stacked, |d| d.w_full().flex_wrap())
            .gap(unit(8.))
            .min_w_0()
            .child(self.socket_choice(
                false,
                if compact { choice } else { 140. },
                vec![listeners, all],
                cx,
            ))
            .child(self.socket_choice(true, if compact { choice } else { 150. }, sorts, cx))
            .child(
                action("socket-access", access_enabled, false)
                    .w(unit(access))
                    .aria_selected(root)
                    .child(icon("material-admin_panel_settings", 14., ink))
                    .child(crate::ui::button::Size::Regular.label(if root {
                        session["sudoUser"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("root")
                            .to_owned()
                    } else {
                        "user".to_owned()
                    }))
                    .when(access_enabled, |d| {
                        d.on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                            if matches!(e.keystroke.key.as_str(), "enter" | "space") && !e.is_held {
                                w.prevent_default();
                                cx.stop_propagation();
                                ws.socket_access(w, cx);
                            }
                        }))
                    })
                    .when(access_enabled, |d| {
                        d.on_click(cx.listener(|ws, _, w, cx| ws.socket_access(w, cx)))
                    })
                    .test_support(),
            )
            .child(
                action("socket-refresh", refresh_enabled, connected && net.pending)
                    .w(unit(refresh))
                    .when(net.busy, |d| {
                        d.child(crate::motion::loading_ring(
                            14.,
                            ink.opacity(0.2),
                            ink,
                            Duration::from_millis(600),
                            cx,
                        ))
                    })
                    .when(!net.busy, |d| {
                        d.child(crate::ui::button::Size::Regular.label(tr(zh, "刷新", "Refresh")))
                    })
                    .when(refresh_enabled, |d| {
                        d.on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                            if matches!(e.keystroke.key.as_str(), "enter" | "space") && !e.is_held {
                                w.prevent_default();
                                cx.stop_propagation();
                                ws.refresh_sockets(cx);
                            }
                        }))
                    })
                    .when(refresh_enabled, |d| {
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
                "SSH disconnected. Collection resumes after reconnecting.",
            )
            .into()
        } else if let Some(e) = net.error {
            e.to_owned()
        } else if net.updated.is_empty() {
            tr(zh, "正在读取网络连接…", "Loading network connections…").into()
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
                " · Partial snapshot: results truncated",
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
                        .map(|k| {
                            if v[*k].is_null() {
                                return String::new();
                            }
                            v[*k]
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| number(&v[*k]))
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                        .contains(query))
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
        let address = |v: &Value| -> String {
            match text(v) {
                "::" => tr(zh, "所有 IPv6 地址", "All IPv6 addresses"),
                "0.0.0.0" => tr(zh, "所有 IPv4 地址", "All IPv4 addresses"),
                s => s,
            }
            .to_owned()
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
                        address(&v["localAddress"]),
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
                        text(&v["remoteAddress"]).into(),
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
                    .child(buttons)
                    .id("network-toolbar")
                    .test_support(),
            )
            .child(
                div()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(17.))
                    .child(status),
            )
            .when(net.snapshot["source"] == "netstat", |d| {
                d.child(
                    div()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(12.))
                        .child(tr(
                            zh,
                            "当前使用 netstat，无法提供连接流量。安装 ss（iproute2 软件包）后刷新，可获取内核支持的流量统计。",
                            "Using netstat; connection traffic is unavailable. Install ss (the iproute2 package), then refresh for kernel-supported traffic counters.",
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
                        tr(zh, "正在读取网络连接…", "Loading network connections…")
                    } else {
                        tr(zh, "没有匹配的端口或连接", "No matching ports or connections")
                    },
                },
                w,cx,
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
                            .flex()
                            .min_w_0()
                            .truncate()
                            .child(Address::new(
                                "socket-selected-address",
                                address(&s["localAddress"]),
                                mask,
                                p,
                            ))
                            .child(format!(
                                " · {port} {} · {}",
                                s["localPort"],
                                text(&s["protocol"]).to_uppercase()
                            )),
                    )
                }),
        );
        let mut note=tr(
            zh,
            "3 秒刷新，离页暂停。进程信息受权限限制；流量为活动连接累计值，非网卡总量；未知为 —。",
            "Refreshes every 3s; pauses off-tab. Process details require permission. Traffic totals cover active connections, not interfaces; unknown: —.",
        ).to_owned();
        if sockets.iter().any(|v| v["txBytesSource"] == "acked") {
            note.push_str(tr(
                zh,
                " 旧版上传按已确认字节统计。",
                " Legacy upload uses acknowledged bytes.",
            ));
        }
        body.child(self.monitor_grid(
            Grid {
                id: "network-peers",
                headers: vec![
                    tr(zh, "远端 IP", "Remote IP"),
                    port,
                    tr(zh, "状态", "State"),
                    upload,
                    download,
                ],
                rows: peers,
                width,
                empty: tr(zh, "当前没有连接", "No current connections"),
            },
            w,
            cx,
        ))
        .child(
            div()
                .mt(unit(-6.))
                .text_size(crate::ui::text(12.))
                .line_height(crate::ui::text(17.))
                .text_color(p.muted)
                .child(note),
        )
    }
}
