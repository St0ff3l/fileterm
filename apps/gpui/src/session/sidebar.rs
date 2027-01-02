use crate::ui::PanelButton as _;
mod details;
mod diagnostics;
mod inspector;
pub(crate) use inspector::{Inspector, MonitorPage};
mod meters;
mod model;
pub(crate) use model::{monitor_source, uptime};
mod network;
mod request;
use request::{Action, Intent};
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::monitor_fixture;

use crate::manager::dashboard::Address;
use crate::ui::unit;
use crate::{Palette, Workspace, icon, scroll, tr};
use gpui_kit::{
    ClipboardItem, Context, Div, Entity, FontWeight, Role, SharedString, TestSupportExt, Window,
    component::WindowExt, div, prelude::*,
};
use model::*;
use serde_json::Value;

const TITLE: f32 = 91.;
const METER_HEIGHT: f32 = 28.;
const METERS: f32 = 6. * METER_HEIGHT;
const PROCESS: f32 = TITLE + 24. + 7. + METERS + 3.;
const NETWORK: f32 = PROCESS + 26. + 3. + 4. * 24.;
const CHART: f32 = 55.5;
const DISK: f32 = NETWORK + 36. + 4. + 8. + CHART + 17.;
pub(super) const MONO: &str = if cfg!(target_os = "windows") {
    "Consolas"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "JetBrains Mono"
};

pub(super) fn snap_heights(height: f32) -> [f32; 4] {
    [DISK, TITLE, PROCESS, NETWORK].map(|y| height - y)
}

#[derive(Default)]
struct Selection {
    obscured: bool,
    can_open_details: bool,
    sort: Sort,
    mount: String,
    interface: String,
    copied: Option<(&'static str, u64)>,
    sequence: u64,
    chart: network::Motion,
    request: request::Request,
    diagnostics: diagnostics::Diagnostics,
}

fn label(zh: bool, field: &str) -> &'static str {
    match field {
        "ip" => "IP",
        "host" => tr(zh, "连接", "Access"),
        "system" => tr(zh, "系统信息", "System Info"),
        "processes" => tr(zh, "进程", "Processes"),
        "network" => tr(zh, "网络连接", "Network Connections"),
        _ => "-",
    }
}

fn masked(value: &str, mask: bool) -> String {
    if mask && value != "-" {
        "••••••••".into()
    } else {
        value.into()
    }
}

fn row(height: f32) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(unit(height))
        .min_w_0()
}

fn table_row(p: Palette, i: usize) -> Div {
    row(24.)
        .w_full()
        .font_family(MONO)
        .bg(if i.is_multiple_of(2) {
            p.card
        } else if p.dark {
            p.sidebar
        } else {
            p.hover
        })
}

fn summary_address(
    ws: &Workspace,
    field: &'static str,
    address: &str,
    state: &Entity<Selection>,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) -> Div {
    let p = ws.palette;
    let copy = address != "-" && !state.read(cx).obscured;
    let copied = state.read(cx).copied.is_some_and(|(name, _)| name == field);
    let shown = if copied {
        tr(ws.zh, "已复制", "Copied").to_owned()
    } else {
        masked(
            address,
            ws.store.preferences["maskConnectionAddresses"] == true,
        )
    };
    let address = address.to_owned();
    let widget = Address::new(field, address.clone(), true, p);
    let focus = w
        .use_keyed_state(
            SharedString::from(format!("copy-{:?}-{}", state.entity_id(), widget.key())),
            cx,
            |_, cx| cx.focus_handle(),
        )
        .read(cx)
        .clone();
    let conceal = copy && !copied && ws.store.preferences["maskConnectionAddresses"] == true;
    let state = state.clone();
    row(22.)
        .text_size(crate::ui::text(12.))
        .line_height(crate::ui::text(14.))
        .text_color(p.muted)
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .w(unit(44.))
                .flex_shrink_0()
                .child(label(ws.zh, field)),
        )
        .child(
            div()
                .id(("system-address", usize::from(field == "host")))
                .min_w_0()
                .flex_1()
                .truncate()
                .font_family(MONO)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if copied { p.success } else { p.text })
                .when(!conceal, |d| d.child(shown.clone()))
                .when(conceal, |d| d.child(widget.inside(focus.clone())))
                .when(copy, |d| {
                    d.role(Role::Button)
                        .track_focus(&focus)
                        .aria_label(shown.clone())
                        .tab_index(0)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(p.highlight))
                        .when(!conceal, |d| {
                            d.tooltip(move |w, cx| crate::ui::compact_tip(shown.clone(), w, cx))
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if ws.store.locked {
                                return;
                            }
                            cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                            let sequence = state.update(cx, |s, _| {
                                s.sequence += 1;
                                s.copied = Some((field, s.sequence));
                                s.sequence
                            });
                            let state = state.clone();
                            cx.spawn(async move |view, cx| {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(1500))
                                    .await;
                                let _ = view.update(cx, |_, cx| {
                                    if state.read(cx).copied == Some((field, sequence)) {
                                        state.update(cx, |s, _| s.copied = None);
                                        cx.notify();
                                    }
                                });
                            })
                            .detach();
                            cx.notify();
                        }))
                }),
        )
}

impl Workspace {
    pub(super) fn apply_session_metrics(&mut self, data: Value, cx: &mut Context<Self>) {
        let id = data["tabId"].as_str().unwrap_or_default().to_owned();
        if merge_event(&mut self.sessions.snapshot, data) {
            self.sessions
                .insights
                .sample(&self.sessions.snapshot, &id, cx);
            if !self.store.locked && (self.sessions.active.is_some() || self.server_mode()) {
                cx.notify();
            }
        }
    }

    fn monitor_controls(
        &self,
        id: &str,
        session: &Value,
        state: &Entity<Selection>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh, collapsed) = (
            self.palette,
            self.zh,
            self.sessions.sidebar_collapsed || self.focus_mode,
        );
        let title = if collapsed {
            tr(zh, "显示系统侧栏", "Show system sidebar")
        } else {
            tr(zh, "隐藏系统侧栏", "Hide system sidebar")
        };
        let control = |key: &'static str, title: &'static str| {
            row(20.)
                .id(key)
                .w(unit(20.))
                .justify_center()
                .border_1()
                .border_color(p.border)
                .rounded(unit(5.))
                .bg(p.sidebar.opacity(0.82))
                .role(Role::Button)
                .aria_label(title)
                .tooltip(move |w, cx| crate::ui::compact_tip(title, w, cx))
                .hover(move |s| s.bg(p.hover))
                .focus_visible(move |s| s.border_color(p.accent))
        };
        let action_state = state.clone();
        let controls = div()
            .absolute()
            .top(unit(15.))
            .right(unit(if collapsed { 11.5 } else { 16. }))
            .flex()
            .flex_col()
            .gap(unit(10.))
            .child(
                control("toggle-system-sidebar", title)
                    .tab_index(0)
                    .cursor_pointer()
                    .child(icon("sidebar-toggle", 10.5, p.text))
                    .aria_selected(collapsed)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if !ws.store.locked {
                            ws.log_monitor(action_state.read(cx).diagnostics.toggle(collapsed));
                            ws.sessions.sidebar_collapsed =
                                !(ws.sessions.sidebar_collapsed || ws.focus_mode);
                            ws.focus_mode = false;
                            cx.notify();
                        }
                    }))
                    .test_support(),
            );
        if !session["monitoring"]["generation"].is_u64()
            || session["capabilities"]["resourceMonitoring"] == false
            || session["monitoring"]["phase"] == "unsupported"
        {
            return controls;
        }
        let enable = session["monitoring"]["phase"] == "stopped";
        let title = if enable {
            tr(zh, "启动监控", "Start monitoring")
        } else {
            tr(zh, "停止监控", "Stop monitoring")
        };
        let intent = Intent::capture(
            &self.sessions.snapshot,
            id,
            if enable { Action::Start } else { Action::Stop },
        );
        let busy = state.read(cx).request.busy();
        let state = state.clone();
        let button = control("toggle-monitoring", title)
            .when(busy, |d| d.child("…"))
            .when(!busy, |d| {
                d.child(icon(
                    "power",
                    10.,
                    if enable { p.text.opacity(0.5) } else { p.text },
                ))
            })
            .when(!capable(session) || busy, |d| d.opacity(0.45))
            .when_some(intent.filter(|_| !busy), |d, intent| {
                d.tab_index(0)
                    .cursor_pointer()
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if !ws.can_navigate() {
                            return;
                        }
                        if enable {
                            ws.submit_monitor(intent.clone(), &state, cx);
                        } else {
                            ws.confirm_monitor_stop(intent.clone(), state.clone(), w, cx);
                        }
                    }))
            });
        controls.child(button.test_support())
    }

    fn confirm_monitor_stop(
        &self,
        intent: Intent,
        state: Entity<Selection>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let title = tr(zh, "停止监控", "Stop monitoring");
        let message = tr(
            zh,
            "停止此连接的资源采集和自动重试？共享监控的标签页也会停止更新，SSH 终端连接将保留。",
            "Stop collecting metrics and retrying for all tabs sharing this connection? SSH terminals will stay connected.",
        );
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let intent = intent.clone();
            let state = state.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(message))
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, _, cx| {
                    let _ = view.update(cx, |ws, cx| ws.submit_monitor(intent.clone(), &state, cx));
                    true
                })
        });
    }
    fn monitor_message(
        &self,
        id: &str,
        session: &Value,
        state: &Entity<Selection>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let status = &session["monitoring"];
        let phase = if self
            .sessions
            .tabs
            .iter()
            .any(|t| t["id"] == id && t["status"] == "connecting")
        {
            "reconnecting"
        } else if session["connected"] == false || status["reason"] == "ssh-disconnected" {
            "offline"
        } else {
            text(&status["phase"])
        };
        let message = match phase {
            "reconnecting" => tr(zh, "正在重新连接 SSH…", "Reconnecting SSH…"),
            "starting" => tr(zh, "正在启动监控", "Starting monitoring"),
            "shared" => tr(zh, "监控由其他标签页共享", "Sharing another tab's monitor"),
            "stopped" => tr(zh, "监控已停止", "Monitoring stopped"),
            "paused" => tr(zh, "监控数据暂未更新", "Monitoring paused"),
            "waiting" => tr(zh, "等待重试监控", "Waiting to retry"),
            "recovering" => tr(zh, "正在恢复监控", "Recovering monitoring"),
            "failed" => tr(zh, "监控恢复失败", "Monitoring recovery failed"),
            "offline" => tr(zh, "SSH 连接已断开", "SSH disconnected"),
            "unsupported" => tr(zh, "当前目标无法采集监控数据", "Monitoring unavailable"),
            _ => tr(zh, "监控已断开", "Monitoring disconnected"),
        };
        let intent = Intent::capture(&self.sessions.snapshot, id, Action::Retry);
        let busy = state.read(cx).request.busy();
        let state = state.clone();
        if self.sessions.sidebar_collapsed || self.focus_mode {
            return div()
                .absolute()
                .top(unit(64.))
                .left(unit(8.))
                .when(phase != "stopped", |d| {
                    d.child(
                        div()
                            .id("monitor-status")
                            .role(Role::Status)
                            .aria_label(message)
                            .font_weight(FontWeight::BOLD)
                            .tooltip(move |w, cx| crate::ui::compact_tip(message, w, cx))
                            .child("!")
                            .test_support(),
                    )
                });
        }
        let loading = matches!(phase, "starting" | "recovering" | "reconnecting");
        let mut body = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .max_w(unit(240.))
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(16.5))
            .text_center()
            .text_color(p.muted)
            .gap(unit(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .id("monitor-status")
                    .role(Role::Status)
                    .aria_label(message)
                    .gap(unit(6.))
                    .text_color(p.text)
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(19.5))
                    .font_weight(FontWeight::BOLD)
                    .when(loading, |d| {
                        d.child(
                            crate::motion::loading_ring(
                                12.,
                                p.border,
                                p.muted,
                                std::time::Duration::from_millis(800),
                                cx,
                            )
                            .id("monitor-spinner")
                            .test_support(),
                        )
                    })
                    .child(message)
                    .test_support(),
            );
        let hint = match phase {
            "offline" => tr(
                zh,
                "SSH 连接恢复后，监控会自动重新启动；如果仍显示已停止，可点击右上角电源按钮启动监控",
                "Monitoring restarts after SSH reconnects. If it remains stopped, use the top-right power button to start it.",
            ),
            "stopped" => tr(
                zh,
                "采集和自动重试已停止，点击右上角电源按钮可启动监控",
                "Use the power button to restart monitoring.",
            ),
            "starting" => tr(
                zh,
                "正在建立监控通道并等待有效数据",
                "Waiting for the first sample.",
            ),
            "paused" => tr(
                zh,
                "仍在等待原监控通道返回有效数据",
                "Waiting for the current monitoring channel.",
            ),
            "recovering" => tr(
                zh,
                "仅恢复监控通道，不会主动重连 SSH 终端",
                "Recovering monitoring while keeping SSH connected.",
            ),
            _ => "",
        };
        if !hint.is_empty() {
            body = body.child(hint);
        }
        for line in request::timing(status, phase, chrono::Utc::now().timestamp_millis(), zh) {
            body = body.child(
                div()
                    .text_size(crate::ui::text(11.))
                    .text_color(p.muted)
                    .child(line),
            );
        }
        if let Some(error) = state.read(cx).request.message(zh) {
            body = body.child(
                div()
                    .id("monitor-error")
                    .test_support()
                    .text_color(p.danger)
                    .child(error),
            );
        }
        body = body.when_some(intent.filter(|_| phase != "reconnecting"), |d, intent| {
            use gpui_kit::component::{Disableable, button::ButtonVariants};
            d.child(
                p.action_button("retry-monitoring")
                    .primary()
                    .disabled(busy)
                    .panel_label(if busy {
                        tr(zh, "正在重试…", "Retrying…")
                    } else {
                        tr(zh, "立即重试监控", "Retry monitoring now")
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.submit_monitor(intent.clone(), &state, cx)
                    })),
            )
        });
        div()
            .absolute()
            .inset_0()
            .top(unit(78.))
            .occlude()
            .bg(p.panel.opacity(0.92))
            .flex()
            .justify_center()
            .items_start()
            .pt(unit(20.))
            .px(unit(16.))
            .pb(unit(12.))
            .child(body)
    }

    pub(super) fn session_sidebar(
        &self,
        id: &str,
        session: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh, collapsed) = (
            self.palette,
            self.zh,
            self.sessions.sidebar_collapsed || self.focus_mode,
        );
        let (source_id, source) = monitor_source(&self.sessions.snapshot["sessions"], id);
        let metrics = &source["systemMetrics"];
        let state = w.use_keyed_state(
            SharedString::from(format!(
                "sidebar:{id}:{source_id}:{}:{}:{}",
                session["aiSessionRevision"],
                session["monitoring"]["generation"],
                source["monitoring"]["generation"]
            )),
            cx,
            |_, _| Selection::default(),
        );
        let profile = self
            .store
            .profiles
            .iter()
            .find(|profile| profile["id"] == session["profileId"])
            .unwrap_or(&Value::Null);
        let visible = visible(profile, &self.store.preferences);
        let show = show_meters(profile, session, &self.store.preferences);
        let obscured = session["capabilities"]["resourceMonitoring"] != false
            && source["monitoring"].is_object()
            && (source["connected"] == false || source["monitoring"]["phase"] != "healthy");
        let mut sidebar = div()
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .w(unit(self.session_sidebar_width()))
            .when(self.server_mode(), |d| d.border_l_1())
            .when(!self.server_mode(), |d| d.border_r_1())
            .border_color(p.border_default)
            .text_color(p.text)
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(13.))
            .bg(p.sidebar);
        if self.store.locked {
            return sidebar;
        }
        let status = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .map(|t| &t["status"])
            .unwrap_or(&Value::Null);
        state.update(cx, |s, _| {
            s.obscured = obscured;
            s.can_open_details = session["connected"] == true && !obscured;
            s.diagnostics.observe(
                source_id,
                source,
                status,
                collapsed,
                chrono::Utc::now().timestamp_millis(),
                |line| self.log_monitor(line),
            );
        });
        if collapsed {
            sidebar = sidebar.pt(unit(65.));
        } else {
            let host = profile["host"]
                .as_str()
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| text(&session["accessHost"]));
            sidebar = sidebar.child(
                div()
                    .flex_shrink_0()
                    .h(unit(81.))
                    .pl(unit(16.))
                    .pr(unit(44.))
                    .py(unit(14.))
                    .flex()
                    .flex_col()
                    .gap(unit(8.))
                    .border_b_1()
                    .border_color(p.border_default)
                    .child(summary_address(
                        self,
                        "ip",
                        text(&metrics["ip"]),
                        &state,
                        w,
                        cx,
                    ))
                    .child(summary_address(self, "host", host, &state, w, cx)),
            );
        }
        self.monitor_clock(
            id,
            &state,
            &source["monitoring"],
            obscured && !collapsed,
            cx,
        );
        if let Some(error) = state.read(cx).request.message(zh)
            && !obscured
            && !collapsed
        {
            sidebar = sidebar.child(
                div()
                    .id("monitor-error")
                    .test_support()
                    .text_color(p.danger)
                    .px(unit(12.))
                    .child(error),
            );
        }
        if collapsed {
            if show {
                sidebar = sidebar.child(meters::collapsed(self, metrics, &visible, &state, w, cx));
            }
        } else {
            let system_title = label(zh, "system");
            let action_state = state.clone();
            let title = row(24.)
                .id("system-info")
                .role(Role::Button)
                .when(!obscured, |d| d.tab_index(0))
                .cursor_pointer()
                .justify_center()
                .mx(unit(12.))
                .mt(unit(10.))
                .mb(unit(7.))
                .rounded(unit(5.))
                .text_size(crate::ui::text(10.))
                .font_weight(FontWeight::MEDIUM)
                .child(system_title)
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if ws.can_navigate() {
                        ws.log_monitor(action_state.read(cx).diagnostics.open());
                        ws.system_details(w, cx);
                    }
                }));
            sidebar = sidebar.child(crate::chrome::HoverButton::new(title, move |d, t| {
                d.bg(p
                    .sidebar
                    .blend(p.text.opacity(0.04))
                    .blend(p.hover.opacity(t)))
            }));
            if show {
                let (meters, offsets) = meters::expanded(self, metrics, &visible, &state, w, cx);
                // Reconnecting, reusing a tab and first hydration reset the
                // meter viewport. Ordinary sample revisions preserve scroll.
                let viewport = format!(
                    "{id}:{source_id}:{}:{}:{}:{status}:{}",
                    source["profileId"],
                    session["aiSessionRevision"],
                    source["connected"],
                    metrics.is_object()
                );
                sidebar = sidebar.child(
                    div()
                        .mx(unit(12.))
                        .h(unit(METERS))
                        .mb(unit(3.))
                        .flex_shrink_0()
                        .child(scroll::metrics(&viewport, meters, p, offsets)),
                );
                if visible.contains(&"processes") {
                    sidebar = sidebar.child(self.process_panel(id, metrics, &state, w, cx));
                }
                if visible.contains(&"network") {
                    sidebar = sidebar.child(self.network_panel(metrics, &state, w, cx));
                }
                sidebar = sidebar.child(disk_panel(id, p, zh, metrics));
            }
        }
        if obscured {
            sidebar = sidebar.child(self.monitor_message(id, source, &state, cx));
        }
        sidebar.child(self.monitor_controls(id, source, &state, cx))
    }
}

fn disk_panel(id: &str, p: Palette, zh: bool, metrics: &Value) -> Div {
    let mut rows = disks(metrics);
    if rows.is_empty() {
        rows.resize(8, ("", String::new()));
    }
    let line = |container: Div, left: String, right: String| {
        container
            .child(
                div()
                    .w(gpui_kit::relative(0.41))
                    .px(unit(12.))
                    .flex_shrink_0()
                    .truncate()
                    .child(left),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(unit(12.))
                    .truncate()
                    .child(right),
            )
    };
    div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            line(
                row(24.).font_family(MONO),
                tr(zh, "路径", "Path").into(),
                tr(zh, "可用/大小", "Avail/Size").into(),
            )
            .id("disk-header")
            .h(unit(25.))
            .border_t_1()
            .border_color(p.border_default)
            .text_color(p.muted)
            .font_weight(FontWeight::SEMIBOLD)
            .test_support(),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(scroll::pane(
                    format!("disk-table:{id}"),
                    div()
                        .flex()
                        .flex_col()
                        .children(rows.into_iter().enumerate().map(|(i, (path, usage))| {
                            let tip = format!("{path}  {usage}");
                            line(table_row(p, i), path.to_string(), usage)
                                .id(("disk-row", i))
                                .tooltip(move |w, cx| crate::ui::compact_tip(tip.clone(), w, cx))
                        })),
                    p,
                )),
        )
}
