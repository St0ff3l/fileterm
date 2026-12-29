use super::{Selection, label, masked, model::*, row};
use crate::{Workspace, icon, tr};
use fileterm_lib::commands;
use gpui_kit::{
    BoxShadow, Context, Div, Entity, FontWeight, Role, TestSupportExt, Window,
    component::{WindowExt, scroll::ScrollableElement, tooltip::Tooltip},
    div,
    prelude::*,
    px,
};
use serde_json::Value;

fn pid(v: &Value) -> String {
    v["pid"]
        .as_u64()
        .map(|p| p.to_string())
        .unwrap_or_else(|| "-".into())
}

impl Workspace {
    pub(super) fn process_panel(
        &self,
        metrics: &Value,
        state: &Entity<Selection>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let selected = state.read(cx).sort;
        let mut slots = row(26.)
            .id("process-tabs")
            .flex_1()
            .min_w_0()
            .p(px(2.))
            .rounded(px(6.))
            .bg(p.text.opacity(0.04));
        for (i, (sort, name)) in [
            (Sort::Memory, tr(zh, "内存", "Memory")),
            (Sort::Cpu, "CPU"),
            (Sort::Command, tr(zh, "命令", "Command")),
        ]
        .into_iter()
        .enumerate()
        {
            let active = selected == sort;
            let state = state.clone();
            slots = slots.child(
                row(22.)
                    .id(("process-sort", i))
                    .role(Role::Button)
                    .tab_index(0)
                    .aria_label(name)
                    .aria_selected(active)
                    .cursor_pointer()
                    .when(i < 2, |d| d.w(px(58.)))
                    .when(i == 2, |d| d.flex_1())
                    .justify_center()
                    .rounded(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active {
                        p.highlight.blend(p.muted.opacity(0.1))
                    } else {
                        p.muted
                    })
                    .when(active, |d| d.bg(p.hover.blend(p.accent.opacity(0.33))))
                    .when(!active, |d| {
                        d.hover(move |s| s.text_color(p.text).bg(p.text.opacity(0.03)))
                            .active(move |s| s.bg(p.active).text_color(p.text))
                    })
                    .focus_visible(move |s| {
                        s.shadow(vec![
                            BoxShadow::new(px(0.), px(0.), p.focus_ring).spread_radius(px(1.)),
                        ])
                    })
                    .child(name)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.store.locked {
                            return;
                        }
                        state.update(cx, |s, _| s.sort = sort);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let title = label(zh, "processes");
        let header = row(26.)
            .pl(px(6.))
            .gap(px(4.))
            .mb(px(3.))
            .child(slots)
            .child(
                row(24.)
                    .id("process-details")
                    .w(px(24.))
                    .justify_center()
                    .cursor_pointer()
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(title)
                    .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
                    .hover(move |s| s.bg(p.hover))
                    .child(icon("material-open_in_new", 14., p.muted))
                    .on_click(
                        cx.listener(move |ws, _, w, cx| ws.process_details(None, selected, w, cx)),
                    ),
            );
        let rows = processes(metrics, selected);
        let entries = (0..rows.len().max(4)).map(|i| {
            let entry = row(24.)
                .id(("process-row", i))
                .w_full()
                .font_family(super::MONO)
                .when(i % 2 == 0, |d| d.bg(p.panel));
            let Some(process) = rows.get(i) else {
                return entry;
            };
            let pid = process["pid"].as_u64();
            let cmd = text(&process["command"]).to_owned();
            let value = |field: &str| text(&process[field]).to_owned();
            entry
                .cursor_pointer()
                .tab_index(0)
                .role(Role::Button)
                .hover(move |s| s.bg(p.hover))
                .child(
                    div()
                        .w(px(64.))
                        .text_center()
                        .truncate()
                        .child(value("memory")),
                )
                .child(
                    div()
                        .w(px(58.))
                        .text_center()
                        .when(p.dark, |d| d.text_color(p.on_accent))
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(cpu_text(process)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(6.))
                        .truncate()
                        .child(cmd.clone()),
                )
                .tooltip(move |w, cx| Tooltip::new(cmd.clone()).build(w, cx))
                .on_click(cx.listener(move |ws, _, w, cx| ws.process_details(pid, selected, w, cx)))
        });
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .h(px(125.))
            .child(header)
            .child(
                div().h(px(96.)).overflow_hidden().child(
                    div()
                        .id("process-list")
                        .size_full()
                        .overflow_y_scrollbar()
                        .children(entries),
                ),
            )
    }

    fn details(
        &self,
        title: &'static str,
        head: Vec<&'static str>,
        rows: Vec<Vec<String>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (p, zh) = (self.palette, self.zh);
        let view = cx.weak_entity();
        let owner = self.sessions.active.clone();
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let valid = view.upgrade().is_some_and(|v| {
                let ws = v.read(cx);
                !ws.store.locked && ws.sessions.active == owner
            });
            if !valid {
                return dialog;
            }
            let line = |cells: Vec<String>| {
                row(28.)
                    .px(px(8.))
                    .gap(px(10.))
                    .children(cells.into_iter().enumerate().map(|(i, cell)| {
                        let last = i + 1 == head.len();
                        let content = div().flex_1().min_w_0().truncate().child(cell);
                        if last { content.flex_grow(2.) } else { content }
                    }))
            };
            let table = div()
                .flex()
                .flex_col()
                .text_size(px(12.))
                .text_color(p.text)
                .child(
                    line(head.iter().map(|s| s.to_string()).collect())
                        .bg(p.hover)
                        .text_color(p.muted)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .h(px((rows.len().max(1) * 28).min(336) as f32))
                        .overflow_hidden()
                        .child(
                            div()
                                .id("monitor-details-list")
                                .size_full()
                                .overflow_y_scrollbar()
                                .when(rows.is_empty(), |d| {
                                    d.child(row(28.).justify_center().child(tr(
                                        zh,
                                        "暂无数据",
                                        "No data",
                                    )))
                                })
                                .children(rows.iter().enumerate().map(|(i, cells)| {
                                    line(cells.clone())
                                        .id(("detail-row", i))
                                        .when(i % 2 == 0, |d| d.bg(p.panel))
                                        .tooltip({
                                            let tip = cells.join("   ");
                                            move |w, cx| Tooltip::new(tip.clone()).build(w, cx)
                                        })
                                })),
                        ),
                );
            dialog
                .width(px(if head.len() == 2 { 500. } else { 760. }))
                .title(title)
                .ok_text(tr(zh, "关闭", "Close"))
                .child(table)
        });
    }

    fn current_metrics(&self) -> Option<&Value> {
        let sessions = &self.sessions.snapshot["sessions"];
        let (_, source) = monitor_source(sessions, self.sessions.active.as_deref()?);
        if self.store.locked || source["connected"] != true {
            return None;
        }
        Some(&source["systemMetrics"])
    }

    pub(super) fn system_details(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.current_metrics() else {
            return;
        };
        let (zh, mask) = (
            self.zh,
            self.store.preferences["maskConnectionAddresses"] == true,
        );
        let os = &m["identity"];
        let mut rows = vec![
            vec![
                tr(zh, "操作系统", "Operating system").into(),
                text(&os["osName"]).into(),
            ],
            vec![
                tr(zh, "主机名", "Hostname").into(),
                masked(text(&os["hostname"]), mask),
            ],
            vec!["IP".into(), masked(text(&m["ip"]), mask)],
            vec![
                tr(zh, "内核", "Kernel").into(),
                format!("{} {}", text(&os["kernelName"]), text(&os["kernelVersion"])),
            ],
            vec![
                tr(zh, "架构", "Architecture").into(),
                text(&os["architecture"]).into(),
            ],
            vec![tr(zh, "运行", "Uptime").into(), uptime(m, zh)],
            vec![tr(zh, "负载", "Load").into(), load(m, zh)],
            vec![
                "CPU".into(),
                numeric(&m["cpuPercent"])
                    .map(|n| format!("{n}%"))
                    .unwrap_or_else(|| "-".into()),
            ],
            vec![
                tr(zh, "内存", "Memory").into(),
                text(&m["memoryUsage"]).into(),
            ],
            vec![tr(zh, "交换", "Swap").into(), text(&m["swapUsage"]).into()],
        ];
        rows.extend(
            disks(m)
                .into_iter()
                .map(|(path, usage)| vec![path.to_owned(), usage]),
        );
        self.details(
            label(zh, "system"),
            vec![tr(zh, "项目", "Property"), tr(zh, "值", "Value")],
            rows,
            w,
            cx,
        );
    }

    fn process_details(
        &self,
        selection: Option<u64>,
        sort: Sort,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(m) = self.current_metrics() else {
            return;
        };
        let zh = self.zh;
        let rows = processes(m, sort)
            .into_iter()
            .filter(|r| selection.is_none() || selection == r["pid"].as_u64())
            .map(|r| {
                vec![
                    pid(r),
                    text(&r["user"]).to_owned(),
                    cpu_text(r),
                    text(&r["memory"]).to_owned(),
                    text(&r["command"]).to_owned(),
                ]
            })
            .collect();
        self.details(
            label(zh, "processes"),
            vec![
                "PID",
                tr(zh, "用户", "User"),
                "CPU",
                tr(zh, "内存", "Memory"),
                tr(zh, "命令", "Command"),
            ],
            rows,
            w,
            cx,
        );
    }

    pub(super) fn network_details(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.active.clone() else {
            return;
        };
        let session = &self.sessions.snapshot["sessions"][&id];
        if self.store.locked || !capable(session) {
            return;
        }
        let generation = session["monitoring"]["generation"].clone();
        let job = self
            .store
            .runtime
            .spawn(commands::app_get_network_connections(
                self.store.app.clone(),
                id.clone(),
            ));
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, w, cx| {
                let session = &ws.sessions.snapshot["sessions"][&id];
                if ws.store.locked
                    || ws.sessions.active.as_ref() != Some(&id)
                    || !capable(session)
                    || session["monitoring"]["generation"] != generation
                {
                    return;
                }
                let value = match result {
                    Ok(v) => v,
                    Err(e) => {
                        ws.show_error(e, cx);
                        return;
                    }
                };
                let (zh, mask) = (
                    ws.zh,
                    ws.store.preferences["maskConnectionAddresses"] == true,
                );
                let rows = list(&value, "sockets")
                    .iter()
                    .map(|s| {
                        let address = |host: &str, port: &str| {
                            format!("{}:{}", masked(text(&s[host]), mask), s[port])
                        };
                        vec![
                            text(&s["protocol"]).into(),
                            text(&s["state"]).into(),
                            address("localAddress", "localPort"),
                            address("remoteAddress", "remotePort"),
                            text(&s["process"]).into(),
                        ]
                    })
                    .collect();
                ws.details(
                    label(zh, "network"),
                    vec![
                        tr(zh, "协议", "Protocol"),
                        tr(zh, "状态", "State"),
                        tr(zh, "本地", "Local"),
                        tr(zh, "远程", "Remote"),
                        tr(zh, "进程", "Process"),
                    ],
                    rows,
                    w,
                    cx,
                );
            });
        })
        .detach();
    }
}
