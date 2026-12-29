mod details;
mod meters;
mod model;
mod network;
#[cfg(test)]
mod tests;

use crate::{Palette, Workspace, icon, tr};
use fileterm_lib::commands;
use gpui_kit::{
    ClipboardItem, Context, Div, Entity, FontWeight, Role, SharedString, TestSupportExt, Window,
    component::{WindowExt, scroll::ScrollableElement, tooltip::Tooltip},
    div,
    prelude::*,
    px,
};
use model::*;
use serde_json::Value;

const TITLE: f32 = 91.;
const METERS: f32 = 6. * 28.;
const PROCESS: f32 = TITLE + 24. + 7. + METERS + 3.;
const NETWORK: f32 = PROCESS + 26. + 3. + 4. * 24.;
const CHART: f32 = 55.5;
const DISK: f32 = NETWORK + 36. + 4. + 8. + CHART + 17.;
const MONO: &str = if cfg!(target_os = "windows") {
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
    sort: Sort,
    mount: String,
    interface: String,
    copied: Option<(&'static str, u64)>,
    sequence: u64,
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
        .h(px(height))
        .min_w_0()
}

fn summary_address(
    ws: &Workspace,
    field: &'static str,
    address: &str,
    state: &Entity<Selection>,
    cx: &mut Context<Workspace>,
) -> Div {
    let p = ws.palette;
    let copy = address != "-";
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
    let state = state.clone();
    row(22.)
        .text_size(px(12.))
        .line_height(px(14.))
        .text_color(p.muted)
        .font_weight(FontWeight::MEDIUM)
        .child(div().w(px(44.)).flex_shrink_0().child(label(ws.zh, field)))
        .child(
            div()
                .id(("system-address", usize::from(field == "host")))
                .min_w_0()
                .flex_1()
                .truncate()
                .font_family(MONO)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if copied { p.success } else { p.text })
                .child(shown.clone())
                .when(copy, |d| {
                    d.role(Role::Button)
                        .tab_index(0)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(p.highlight))
                        .tooltip(move |w, cx| Tooltip::new(shown.clone()).build(w, cx))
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
        if merge_event(&mut self.sessions.snapshot, data)
            && !self.store.locked
            && self.sessions.active.is_some()
        {
            cx.notify();
        }
    }

    fn monitor_action(
        &mut self,
        id: &str,
        generation: u64,
        enabled: Option<bool>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sessions = &self.sessions.snapshot["sessions"];
        let (source_id, source) = monitor_source(sessions, id);
        if self.store.locked
            || self.sessions.active.as_deref() != Some(id)
            || !capable(source)
            || source["monitoring"]["generation"] != generation
        {
            return;
        }
        let app = self.store.app.clone();
        let id = source_id.to_owned();
        let targets = enabled.map(|v| peers(sessions, &id, v));
        self.snapshot_task(
            async move {
                if let (Some(enable), Some(targets)) = (enabled, targets) {
                    let mut latest = None;
                    for (target, generation) in targets {
                        latest = Some(
                            commands::app_set_monitoring_enabled(
                                app.clone(),
                                target,
                                generation,
                                enable,
                            )
                            .await?,
                        );
                    }
                    if let Some(snapshot) = latest {
                        return Ok(snapshot);
                    }
                } else {
                    commands::app_retry_monitoring(app.clone(), id, generation).await?;
                }
                commands::app_get_snapshot(app).await
            },
            false,
            w,
            cx,
        );
    }

    fn monitor_controls(&self, id: &str, session: &Value, cx: &mut Context<Self>) -> Div {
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
                .w(px(20.))
                .justify_center()
                .border_1()
                .border_color(p.border)
                .rounded(px(5.))
                .bg(p.sidebar)
                .role(Role::Button)
                .aria_label(title)
                .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
                .hover(move |s| s.bg(p.hover))
                .focus_visible(move |s| s.border_color(p.accent))
        };
        let controls = div()
            .absolute()
            .top(px(15.))
            .right(px(if collapsed { 11.5 } else { 16. }))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                control("toggle-system-sidebar", title)
                    .tab_index(0)
                    .cursor_pointer()
                    .child(icon("sidebar-toggle", 10.5, p.text))
                    .aria_selected(collapsed)
                    .on_click(cx.listener(|ws, _, _, cx| {
                        if !ws.store.locked {
                            ws.sessions.sidebar_collapsed =
                                !(ws.sessions.sidebar_collapsed || ws.focus_mode);
                            ws.focus_mode = false;
                            cx.notify();
                        }
                    }))
                    .test_support(),
            );
        let Some(generation) = session["monitoring"]["generation"]
            .as_u64()
            .filter(|_| session["capabilities"]["resourceMonitoring"] != false)
        else {
            return controls;
        };
        let enable = session["monitoring"]["phase"] == "stopped";
        let title = if enable {
            tr(zh, "启动监控", "Start monitoring")
        } else {
            tr(zh, "停止监控", "Stop monitoring")
        };
        let id = id.to_owned();
        let button = control("toggle-monitoring", title)
            .child(icon("power", 10., if enable { p.faint } else { p.text }))
            .when(!capable(session), |d| d.opacity(0.45))
            .when(capable(session), |d| {
                d.tab_index(0)
                    .cursor_pointer()
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if !ws.can_navigate() {
                            return;
                        }
                        if enable {
                            ws.monitor_action(&id, generation, Some(true), w, cx);
                        } else {
                            ws.confirm_monitor_stop(id.clone(), generation, w, cx);
                        }
                    }))
            });
        controls.child(button.test_support())
    }

    fn confirm_monitor_stop(
        &self,
        id: String,
        generation: u64,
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
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let id = id.clone();
            dialog
                .confirm()
                .title(title)
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .child(message)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        ws.monitor_action(&id, generation, Some(false), w, cx)
                    });
                    true
                })
        });
    }
    fn monitor_message(&self, id: &str, session: &Value, cx: &mut Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let status = &session["monitoring"];
        let phase = if session["connected"] == false || status["reason"] == "ssh-disconnected" {
            "offline"
        } else {
            text(&status["phase"])
        };
        let message = match phase {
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
        let id = id.to_owned();
        let generation = status["generation"].as_u64().unwrap_or_default();
        let mut body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .line_height(px(18.))
            .text_center()
            .gap(px(8.));
        if self.sessions.sidebar_collapsed || self.focus_mode {
            return body.child(
                div()
                    .id("monitor-status")
                    .tooltip(move |w, cx| Tooltip::new(message).build(w, cx))
                    .child("•••"),
            );
        }
        body = body.px(px(16.)).child(
            div()
                .id("monitor-status")
                .font_weight(FontWeight::SEMIBOLD)
                .child(message),
        );
        let hint = match phase {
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
        body.when(!hint.is_empty(), |d| {
            d.child(div().text_color(p.muted).child(hint))
        })
        .when(
            capable(session) && matches!(phase, "paused" | "waiting" | "failed" | "disconnected"),
            |d| {
                d.child(
                    row(26.)
                        .id("retry-monitoring")
                        .role(Role::Button)
                        .tab_index(0)
                        .cursor_pointer()
                        .bg(p.accent)
                        .text_color(p.on_accent)
                        .px(px(12.))
                        .rounded(px(5.))
                        .child(tr(zh, "立即重试监控", "Retry monitoring now"))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            ws.monitor_action(&id, generation, None, w, cx)
                        }))
                        .test_support(),
                )
            },
        )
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
        let (_, source) = monitor_source(&self.sessions.snapshot["sessions"], id);
        let metrics = &source["systemMetrics"];
        let state = w.use_keyed_state(SharedString::from(format!("sidebar:{id}")), cx, |_, _| {
            Selection::default()
        });
        let profile = self
            .store
            .profiles
            .iter()
            .find(|profile| profile["id"] == session["profileId"])
            .unwrap_or(&Value::Null);
        let visible = visible(profile, &self.store.preferences);
        let show = show_meters(profile, session, &self.store.preferences);
        let obscured = show
            && source["monitoring"].is_object()
            && (source["connected"] == false || source["monitoring"]["phase"] != "healthy");
        let mut sidebar = div()
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .w(px(if collapsed {
                44.
            } else {
                self.sessions.sidebar_width
            }))
            .border_r_1()
            .border_color(p.border_default)
            .text_color(p.text)
            .text_size(px(11.))
            .line_height(px(13.))
            .bg(p.sidebar);
        if self.store.locked {
            return sidebar;
        }
        if collapsed {
            sidebar = sidebar.pt(px(65.));
        } else {
            let host = profile["host"]
                .as_str()
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| text(&session["accessHost"]));
            sidebar = sidebar.child(
                div()
                    .flex_shrink_0()
                    .h(px(81.))
                    .pl(px(16.))
                    .pr(px(44.))
                    .py(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(p.border_default)
                    .child(summary_address(
                        self,
                        "ip",
                        text(&metrics["ip"]),
                        &state,
                        cx,
                    ))
                    .child(summary_address(self, "host", host, &state, cx)),
            );
        }
        if obscured {
            sidebar = sidebar.child(self.monitor_message(id, source, cx));
        } else if collapsed {
            if show {
                sidebar = sidebar.child(meters::collapsed(
                    self,
                    metrics,
                    &visible,
                    &state,
                    f32::from(w.viewport_size().height),
                    cx,
                ));
            }
        } else {
            let system_title = label(zh, "system");
            sidebar = sidebar.child(
                row(24.)
                    .id("system-info")
                    .role(Role::Button)
                    .tab_index(0)
                    .cursor_pointer()
                    .justify_center()
                    .mx(px(12.))
                    .mt(px(10.))
                    .mb(px(7.))
                    .rounded(px(5.))
                    .bg(p.text.opacity(0.04))
                    .hover(move |s| s.bg(p.hover))
                    .text_size(px(10.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(system_title)
                    .on_click(cx.listener(|ws, _, w, cx| ws.system_details(w, cx)))
                    .test_support(),
            );
            if show {
                let meters = meters::expanded(self, metrics, &visible, &state, cx);
                sidebar = sidebar.child(
                    div()
                        .mx(px(12.))
                        .h(px(METERS))
                        .mb(px(3.))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("resource-meters:{id}")))
                                .size_full()
                                .overflow_y_scrollbar()
                                .child(meters),
                        ),
                );
                if visible.contains(&"processes") {
                    sidebar = sidebar.child(self.process_panel(metrics, &state, cx));
                }
                if visible.contains(&"network") {
                    sidebar = sidebar.child(self.network_panel(metrics, &state, cx));
                }
                sidebar = sidebar.child(disk_panel(p, zh, metrics));
            }
        }
        sidebar.child(self.monitor_controls(id, source, cx))
    }
}

fn disk_panel(p: Palette, zh: bool, metrics: &Value) -> Div {
    let mut rows = disks(metrics);
    if rows.is_empty() {
        rows.resize(8, ("", String::new()));
    }
    let line = |left: String, right: String| {
        row(24.)
            .font_family(MONO)
            .child(
                div()
                    .w(gpui_kit::relative(0.41))
                    .px(px(12.))
                    .flex_shrink_0()
                    .truncate()
                    .child(left),
            )
            .child(div().flex_1().min_w_0().px(px(12.)).truncate().child(right))
    };
    div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            line(
                tr(zh, "路径", "Path").into(),
                tr(zh, "可用/大小", "Avail/Size").into(),
            )
            .id("disk-header")
            .h(px(25.))
            .border_t_1()
            .border_color(p.border_default)
            .text_color(p.muted)
            .font_weight(FontWeight::SEMIBOLD)
            .test_support(),
        )
        .child(
            div().flex_1().min_h_0().overflow_hidden().child(
                div()
                    .id("disk-table")
                    .size_full()
                    .overflow_y_scrollbar()
                    .children(rows.into_iter().enumerate().map(|(i, (path, usage))| {
                        let tip = format!("{path}  {usage}");
                        line(path.to_string(), usage)
                            .id(("disk-row", i))
                            .when(i % 2 == 0, |d| d.bg(p.panel))
                            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    })),
            ),
        )
}
