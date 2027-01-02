mod grid;
mod sockets;
mod system;

use super::{
    Address, MONO, masked,
    model::{bytes, cpu_text, display_uptime, list, load, monitor_source, numeric, text},
    row,
};
use crate::session::files::columns::Columns;
use crate::ui::unit;
use crate::{Palette, Workspace, icon, scroll, tabs::Tab, tr};
use gpui_kit::{
    component::input::{InputEvent, InputState},
    prelude::*,
    *,
};
use grid::{Grid, Record};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonitorPage {
    System,
    Processes,
    Network,
}

impl MonitorPage {
    pub(crate) fn title(self, zh: bool) -> &'static str {
        match self {
            Self::System => tr(zh, "系统信息", "System Info"),
            Self::Processes => tr(zh, "进程详情", "Process details"),
            Self::Network => tr(zh, "网络连接", "Network connections"),
        }
    }
    fn description(self, zh: bool) -> &'static str {
        match self {
            Self::System => tr(
                zh,
                "查看当前主机的系统概览、资源占用、网络与文件系统状态。",
                "View host overview, resource usage, network, and filesystem status.",
            ),
            Self::Processes => tr(
                zh,
                "按 CPU、内存和命令分别取前 40 条，合并去重后随监控更新。CPU 显示整机占比。",
                "Combines the first 40 processes from each sort by CPU, memory and command. CPU is a share of total capacity.",
            ),
            Self::Network => tr(
                zh,
                "查看当前主机的监听端口、进程与网络连接。",
                "View listening ports, processes and network connections on this host.",
            ),
        }
    }
    fn placeholder(self, zh: bool) -> &'static str {
        match self {
            Self::Processes => tr(
                zh,
                "按 PID、用户或命令筛选",
                "Filter by PID, user or command",
            ),
            _ => tr(
                zh,
                "筛选进程、PID、IP 或端口",
                "Filter by process, PID, IP or port",
            ),
        }
    }
}

pub(crate) struct Inspector {
    pub(crate) page: MonitorPage,
    pub(crate) search: Entity<InputState>,
    selected: Option<String>,
    sort: [(usize, bool); 2],
    scroll: [ScrollHandle; 2],
    host: String,
    columns: HashMap<&'static str, Columns>,
    dragging: Option<grid::Resize>,
    network: sockets::Network,
}

impl Workspace {
    pub(in crate::session) fn system_details(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.show_monitor(MonitorPage::System, None, w, cx)
    }
    pub(in crate::session) fn network_details(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.show_monitor(MonitorPage::Network, None, w, cx)
    }
    pub(crate) fn show_monitor(
        &mut self,
        page: MonitorPage,
        pid: Option<u64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.sessions.active.clone().filter(|_| self.can_navigate()) else {
            return;
        };
        let tab = Tab::Monitor(id.clone(), page);
        let index = if let Some(index) = self.sessions.order.iter().position(|t| *t == tab) {
            index
        } else {
            let insert_at = self.sessions.selected() + 1;
            self.sessions.order.insert(insert_at, tab);
            if self.sessions.home >= insert_at {
                self.sessions.home += 1;
            }
            insert_at
        };
        self.reveal_tab(index);
        self.focus.focus(w, cx);
        if page != MonitorPage::Processes
            && self
                .sessions
                .inspector
                .as_ref()
                .is_some_and(|i| i.page == page && i.host == id)
        {
            return;
        }
        let zh = self.zh;
        let search = cx.new(|cx| InputState::new(w, cx).placeholder(page.placeholder(zh)));
        cx.subscribe(&search, |ws, _, event: &InputEvent, cx| {
            if let Some(inspector) = ws.sessions.inspector.as_mut()
                && matches!(event, InputEvent::Change)
            {
                inspector.scroll[0].set_offset(Default::default());
                cx.notify();
            }
        })
        .detach();
        let is_network = page == MonitorPage::Network;
        self.sessions.inspector = Some(Inspector {
            page,
            search,
            selected: if is_network {
                Some(String::new())
            } else {
                pid.map(|n| n.to_string())
            },
            sort: [if is_network { (4, false) } else { (3, true) }, (0, false)],
            scroll: Default::default(),
            host: id.clone(),
            columns: grid::load_columns(self, &id, page, cx),
            dragging: None,
            network: Default::default(),
        });
        if let Some(pid) = pid {
            let (_, source) = monitor_source(&self.sessions.snapshot["sessions"], &id);
            let mut rows = list(&source["systemMetrics"], "topProcesses")
                .iter()
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| {
                numeric(&b["cpu"])
                    .partial_cmp(&numeric(&a["cpu"]))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(index) = rows.iter().position(|item| item["pid"] == pid) {
                self.sessions.inspector.as_ref().unwrap().scroll[0]
                    .set_offset(point(px(0.), -unit(index.saturating_sub(2) as f32 * 24.)));
            }
        }
        if is_network {
            self.refresh_sockets(cx);
        }
        cx.notify();
    }

    pub(in crate::session) fn monitor_workspace(
        &self,
        id: &str,
        width: f32,
        height: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = self.sessions.inspector.as_ref().unwrap();
        let p = self.palette;
        let zh = self.zh;
        let (x, y) = if w.viewport_size().width <= unit(820.) {
            (16., 18.)
        } else {
            (28., 24.)
        };
        let available = (width - x * 2.).max(1.);
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .overflow_hidden()
            .on_mouse_move(cx.listener(|ws, event: &MouseMoveEvent, _, cx| {
                if let Some(state) = ws.sessions.inspector.as_mut()
                    && let Some(resize) = &state.dragging
                {
                    resize.update(&mut state.columns, crate::ui::design(event.position.x));
                    if !event.dragging() {
                        ws.commit_monitor_column(cx)
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_monitor_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_monitor_drag));
        let table = state.page != MonitorPage::System;
        let heading = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(unit(6.))
            .mb(unit(18.))
            .child(
                div()
                    .text_size(crate::ui::text(22.))
                    .line_height(crate::ui::text(if table { 31. } else { 25. }))
                    .font_weight(FontWeight::BOLD)
                    .child(state.page.title(zh)),
            )
            .child(
                div()
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(if table { 19. } else { 15. }))
                    .text_color(p.muted)
                    .child(state.page.description(zh)),
            );
        let (_, source) = monitor_source(&self.sessions.snapshot["sessions"], id);
        if state.page == MonitorPage::System {
            let body = div()
                .px(unit(x))
                .py(unit(y))
                .child(heading)
                .child(self.system_cards(
                    source,
                    available,
                    w.viewport_size().width <= unit(1120.),
                    x == 16.,
                    cx,
                ));
            return root.child(scroll::pane(format!("system-info:{id}"), body, p));
        }
        let query = state.search.read(cx).value().trim().to_lowercase();
        root = root
            .px(unit(x))
            .pt(unit(y))
            .pb(unit(8.))
            .child(heading)
            .capture_key_down(cx.listener(|ws, ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key == "escape"
                    && let Some(state) = &ws.sessions.inspector
                    && !state.search.read(cx).value().is_empty()
                {
                    state.search.update(cx, |s, cx| s.set_value("", w, cx));
                    state.scroll[0].set_offset(Default::default());
                    cx.notify();
                    cx.stop_propagation();
                }
            }));
        if state.page == MonitorPage::Processes {
            return root.child(self.process_list(source, &query, available, w, cx).flex_1());
        }
        let content = self.socket_list(
            &self.sessions.snapshot["sessions"][id],
            &query,
            available,
            w,
            cx,
        );
        root.child(content.h(unit((height - y - 72.).max(1.))))
    }

    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn preview_monitor(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let size = w.viewport_size();
        self.monitor_workspace(
            "terminal-demo",
            crate::ui::design(size.width),
            crate::ui::design(size.height),
            w,
            cx,
        )
    }

    fn process_list(
        &self,
        session: &Value,
        query: &str,
        width: f32,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = self.sessions.inspector.as_ref().unwrap();
        let (zh, p) = (self.zh, self.palette);
        let unavailable = if session["connected"] != true {
            tr(zh, "SSH 连接已断开", "SSH disconnected")
        } else if session["capabilities"]["resourceMonitoring"] == false {
            tr(
                zh,
                "当前目标无法采集监控数据",
                "Monitoring is unavailable for this target",
            )
        } else {
            match session["monitoring"]["phase"].as_str() {
                Some("healthy") => "",
                None if session["monitoring"].is_null() => "",
                Some("starting") => tr(zh, "正在启动监控", "Starting monitoring"),
                Some("stopped") => tr(zh, "监控已停止", "Monitoring stopped"),
                _ => tr(zh, "监控数据暂未更新", "Monitoring data is delayed"),
            }
        };
        let all = if unavailable.is_empty() {
            list(&session["systemMetrics"], "topProcesses")
        } else {
            &[]
        };
        let mut selected = None;
        let records = all
            .iter()
            .filter_map(|item| {
                let pid = item["pid"].as_u64()?.to_string();
                let user = item["user"].as_str().unwrap_or_default();
                let cmd = item["command"].as_str().unwrap_or_default();
                if !query.is_empty()
                    && !format!("{pid} {user} {cmd}").to_lowercase().contains(query)
                {
                    return None;
                }
                let is_selected = state.selected.as_ref() == Some(&pid);
                if is_selected {
                    let user = if user.is_empty() { "—" } else { user };
                    let cmd = if cmd.is_empty() { "—" } else { cmd };
                    selected = Some((format!("PID {pid} · {user}"), cmd.to_owned()));
                }
                let memory = text(&item["memory"]);
                let mut row = Record::new(
                    pid.clone(),
                    vec![
                        pid,
                        user.into(),
                        memory.into(),
                        item["cpu"]
                            .as_str()
                            .map(|v| format!("{v}%"))
                            .unwrap_or_else(|| cpu_text(item)),
                        cmd.into(),
                    ],
                    is_selected,
                );
                row.numbers[2] =
                    Some(numeric(&item["memoryBytes"]).unwrap_or_else(|| bytes(memory)));
                row.numbers[3] = numeric(&item["cpu"]);
                Some(row)
            })
            .collect::<Vec<_>>();
        let count = if query.is_empty() {
            all.len().to_string()
        } else {
            format!("{} / {}", records.len(), all.len())
        };
        let status = row(if unavailable.is_empty() { 17. } else { 0. })
            .gap(unit(16.))
            .text_size(crate::ui::text(12.))
            .line_height(crate::ui::text(14.))
            .text_color(p.muted)
            .when(unavailable.is_empty(), |d| {
                d.child(format!("{} · {count}", tr(zh, "进程", "Processes")))
                    .when_some(
                        session["monitoring"]["lastSampleAt"]
                            .as_i64()
                            .filter(|time| *time != 0)
                            .and_then(chrono::DateTime::from_timestamp_millis),
                        |d, time| {
                            d.child(format!(
                                "{}{}",
                                tr(zh, "最后更新：", "Last update: "),
                                time.with_timezone(&chrono::Local).format(if zh {
                                    "%H:%M:%S"
                                } else {
                                    "%-I:%M:%S %p"
                                })
                            ))
                        },
                    )
            });
        let toolbar = div()
            .flex()
            .gap(unit(8.))
            .flex_shrink_0()
            .when(width >= 648., |d| d.justify_between().items_center())
            .when(width < 648., |d| d.flex_col())
            .child(self.workspace_search(
                &state.search,
                width.min(360.),
                state.page.placeholder(zh),
                w,
                cx,
            ))
            .child(status);
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .min_h_0()
            .child(toolbar)
            .child(self.monitor_grid(
                Grid {
                    id: "processes",
                    headers: vec![
                        "PID",
                        tr(zh, "用户", "User"),
                        tr(zh, "内存", "Memory"),
                        "CPU",
                        tr(zh, "命令行", "Command line"),
                    ],
                    rows: records,
                    empty: if unavailable.is_empty() {
                        tr(
                            zh,
                            "当前监控样本中没有匹配的进程",
                            "No matching processes in the current sample",
                        )
                    } else {
                        unavailable
                    },
                    width,
                },
                w,
                cx,
            ));
        if let Some((title, command)) = selected {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .pb(unit(8.))
                    .flex_shrink_0()
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(14.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(gpui_kit::base::SelectableText::new("process-pid", title)),
                    )
                    .child(scroll::bounded(
                        "process-command-scroll",
                        140.,
                        div()
                            .font_family(MONO)
                            .child(gpui_kit::base::SelectableText::new(
                                "process-command",
                                command,
                            )),
                        p,
                    )),
            );
        }
        body
    }
}
