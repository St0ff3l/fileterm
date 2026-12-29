use super::*;
use crate::Palette;
use crate::ui::unit;

const WEIGHTS: [f32; 5] = [1.2, 1.5, 0.8, 1., 1.];
fn status_key(status: usize) -> &'static str {
    match status {
        1 => "connected",
        2 => "connecting",
        _ => "idle",
    }
}
fn line() -> Div {
    div().flex().items_center().gap(unit(8.))
}
fn ring(p: Palette, label: &'static str, value: Option<f64>) -> Div {
    let percent = value.map(|n| n.clamp(0., 100.) as f32);
    let text = percent
        .map(|v| format!("{}%", v.round()))
        .unwrap_or_else(|| "—".into());
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(unit(4.))
        .text_size(crate::ui::text(11.))
        .child(
            line()
                .relative()
                .justify_center()
                .size(unit(48.))
                .rounded_full()
                .bg(p.border_default)
                .child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            if let Some(amount) = percent.filter(|n| *n > 0.) {
                                let mut path = PathBuilder::stroke(unit(5.));
                                let steps = amount.ceil() as usize;
                                for i in 0..=steps {
                                    let a = std::f32::consts::TAU * amount * 0.01 * i as f32
                                        / steps as f32;
                                    let pos = point(
                                        b.center().x + unit(21.5 * a.sin()),
                                        b.center().y - unit(21.5 * a.cos()),
                                    );
                                    if i == 0 {
                                        path.move_to(pos)
                                    } else {
                                        path.line_to(pos)
                                    }
                                }
                                if let Ok(path) = path.build() {
                                    w.paint_path(path, p.success);
                                }
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                .child(
                    line()
                        .justify_center()
                        .rounded_full()
                        .size(unit(38.))
                        .bg(p.card)
                        .child(text),
                ),
        )
        .child(label)
}

impl Workspace {
    pub(super) fn dashboard_columns(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let titles = [
            tr(zh, "名称", "Name"),
            tr(zh, "地址", "Address"),
            tr(zh, "协议", "Protocol"),
            tr(zh, "状态", "Status"),
            tr(zh, "标签", "Tags"),
        ];
        let mut header = line()
            .px(unit(10.))
            .h(unit(36.))
            .text_size(crate::ui::text(12.))
            .text_color(p.muted)
            .bg(p.section);
        for (i, title) in titles.into_iter().enumerate() {
            let mut cell = column(WEIGHTS[i])
                .id(("dashboard-sort", i))
                .role(Role::Button)
                .aria_label(title)
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        ws.dashboard.order = model::cycle(ws.dashboard.order, i);
                        w.prevent_default();
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(title);
            if let Some(Order(col, descending)) = self.dashboard.order
                && col == i
            {
                cell = cell.child(if descending { " ↓" } else { " ↑" });
            }
            header = header.child(
                cell.on_click(cx.listener(move |ws, _, _, cx| {
                    ws.dashboard.order = model::cycle(ws.dashboard.order, i);
                    cx.stop_propagation();
                    cx.notify();
                }))
                .test_support(),
            );
        }
        header
    }
    pub(super) fn dashboard_line(&self, row: &Row, cx: &Context<Self>) -> Div {
        let p = self.palette;
        line()
            .px(unit(10.))
            .h(unit(40.))
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border)
            .children(row.columns.iter().enumerate().map(|(i, text)| {
                column(WEIGHTS[i])
                    .when(i == 0, |d| {
                        d.flex().items_center().gap(unit(5.)).child(icon(
                            if row.node.text("type") == "serial" {
                                "material-usb"
                            } else {
                                role_info(row.node.text("deviceRole"), self.zh).0
                            },
                            14.,
                            p.muted,
                        ))
                    })
                    .when(i == 3 && row.status != 3, |d| {
                        d.flex()
                            .items_center()
                            .gap(unit(6.))
                            .child(p.status_indicator(status_key(row.status), 1.))
                    })
                    .when(i == 3 && row.status == 1, |d| d.text_color(p.success))
                    .when(i != 4, |d| d.child(text.clone()))
                    .when(i == 4, |d| d.child(self.server_tags(row, "list", 3, cx)))
            }))
            .child(self.batch_check(row, cx))
    }
    fn dashboard_metrics<'a>(&'a self, row: &Row<'a>) -> &'a Value {
        let sessions = &self.sessions.snapshot["sessions"];
        let Some(tab) = row.tab.filter(|id| sessions[*id]["connected"] == true) else {
            return &Value::Null;
        };
        let (_, source) = crate::session::monitor_source(sessions, tab);
        &source["systemMetrics"]
    }
    fn resources(&self, row: &Row) -> Div {
        let p = self.palette;
        let metrics = self.dashboard_metrics(row);
        let disks = metrics["fileSystemRows"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let disk = disks
            .iter()
            .find(|d| d["mountPoint"] == "/")
            .or_else(|| disks.first())
            .and_then(|d| d["usagePercent"].as_str())
            .and_then(|s| s.trim_end_matches('%').parse().ok());
        line()
            .justify_around()
            .child(ring(p, "CPU", metrics["cpuPercent"].as_f64()))
            .child(ring(
                p,
                tr(self.zh, "内存", "Memory"),
                metrics["memoryPercent"].as_f64(),
            ))
            .child(ring(p, tr(self.zh, "磁盘", "Disk"), disk))
    }
    pub(super) fn dashboard_card(&self, row: &Row, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let cols = &row.columns;
        let note = if cols[4].is_empty() {
            div().truncate().child(row.node.text("note").to_owned())
        } else {
            self.server_tags(row, "card", 3, cx)
        };
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h(unit(148.))
            .gap(unit(8.))
            .p(unit(12.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_default)
            .rounded(unit(10.))
            .child(
                line()
                    .child(icon(
                        if row.node.text("type") == "serial" {
                            "material-usb"
                        } else {
                            role_info(row.node.text("deviceRole"), self.zh).0
                        },
                        16.,
                        p.muted,
                    ))
                    .child(
                        column(1.)
                            .text_size(crate::ui::text(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(cols[0].clone()),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(11.))
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .when(row.status != 3, |d| {
                                d.child(p.status_indicator(status_key(row.status), 1.))
                            })
                            .text_color(if row.status == 1 { p.success } else { p.muted })
                            .child(cols[3].clone()),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .text_size(crate::ui::text(12.))
                    .text_color(p.muted)
                    .child(cols[1].clone()),
            )
            .child(self.resources(row))
            .child(
                line()
                    .text_size(crate::ui::text(11.))
                    .text_color(p.muted)
                    .child(column(1.).child(note))
                    .child(cols[2].clone())
                    .child(self.batch_check(row, cx)),
            )
    }
    pub(super) fn dashboard_inspector(
        &self,
        row: Option<&Row>,
        collapsed: bool,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let title = tr(zh, "连接信息", "Connection details");
        let mut pane = div()
            .flex_none()
            .w(unit(width))
            .overflow_hidden()
            .flex()
            .flex_col()
            .h_full()
            .border_l_1()
            .border_color(p.border)
            .bg(p.sidebar)
            .child(
                line()
                    .h(unit(48.))
                    .flex_none()
                    .px(unit(8.))
                    .when(!collapsed, |d| {
                        d.child(column(1.).font_weight(FontWeight::SEMIBOLD).child(title))
                    })
                    .child(
                        p.icon_button("dashboard-inspector-toggle")
                            .ghost()
                            .size(unit(28.))
                            .p_0()
                            .accessibility_label(title)
                            .child(icon("sidebar-toggle", 11., p.text))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                ws.dashboard.collapsed = !collapsed;
                                if collapsed {
                                    ws.focus_mode = false;
                                }
                                cx.notify();
                            })),
                    ),
            );
        if collapsed {
            return pane;
        }
        let mut details = div()
            .p(unit(16.))
            .flex()
            .flex_col()
            .gap(unit(12.))
            .text_size(crate::ui::text(13.));
        if let Some(row) = row {
            let metrics = self.dashboard_metrics(row);
            details = details
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(row.columns[0].clone()),
                )
                .child(
                    if self.store.preferences["maskConnectionAddresses"] == true
                        || row.node.text("type") == "serial"
                    {
                        row.columns[1].clone()
                    } else if let Some(port) = row.node.data["port"].as_u64() {
                        format!("{}:{port}", row.columns[1])
                    } else {
                        row.columns[1].clone()
                    },
                )
                .child(
                    line()
                        .child(p.status_indicator(status_key(row.status), 1.))
                        .child(row.columns[3].clone()),
                )
                .child(self.server_tags(row, "inspector", usize::MAX, cx))
                .child(self.server_actions(row.id, false, cx))
                .child(self.server_insights(row, metrics));
            if !metrics.is_null() {
                details = details.child(self.resources(row));
            }
        } else {
            details = details.child(tr(
                zh,
                "选择连接以查看详情。",
                "Select a connection to view details.",
            ));
        }
        pane = pane.child(scroll::pane("dashboard-details".into(), details, p));
        pane
    }
}

pub(super) fn time(at: &Value, zh: bool, short: bool) -> String {
    let Some(stamp) = at
        .as_i64()
        .and_then(chrono::DateTime::from_timestamp_millis)
    else {
        return "—".into();
    };
    let format = match (zh, short) {
        (true, true) => "%H:%M",
        (false, true) => "%I:%M %p",
        (true, false) => "%Y年%-m月%-d日 %H:%M",
        (false, false) => "%b %-d, %Y, %-I:%M %p",
    };
    stamp
        .with_timezone(&chrono::Local)
        .format(format)
        .to_string()
}
impl Workspace {
    fn server_insights(&self, row: &Row, metrics: &Value) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let cache = &self.sessions.insights;
        let live = crate::session::insights::project(metrics, 0);
        let config = if metrics.is_null() {
            &cache.config[row.id]
        } else {
            &live
        };
        let heading = |title: &'static str| {
            div()
                .pt(unit(8.))
                .border_t_1()
                .border_color(p.border)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
        };
        let mut panel = div().flex().flex_col().gap(unit(10.)).child(heading(tr(
            zh,
            "服务器配置",
            "Server configuration",
        )));
        if config.is_null() {
            panel = panel.child(
                div()
                    .text_color(p.muted)
                    .child(tr(zh, "暂无数据", "No data")),
            );
        } else {
            if metrics.is_null() {
                panel = panel.child(
                    div()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(11.))
                        .child(format!(
                            "{} {}",
                            tr(zh, "最后更新", "Updated"),
                            time(&config["updatedAt"], zh, true)
                        )),
                );
            }
            let text = |key: &str| config[key].as_str().unwrap_or_default();
            let mut os = text("osName").to_string();
            if os.is_empty() {
                os = format!("{} {}", text("hostname"), text("kernelVersion"))
                    .trim()
                    .to_owned();
            }
            if !os.is_empty() && !os.contains(text("architecture")) {
                os.push_str(&format!(" ({})", text("architecture")));
            }
            let mut cpu = text("cpuModel").to_owned();
            if let Some(n) = config["cpuCores"].as_u64() {
                cpu.push_str(&format!(" ({n} {})", tr(zh, "核", "cores")));
            }
            let mut disk = text("diskSize").to_owned();
            if !disk.is_empty() && !text("diskUsed").is_empty() {
                disk = format!("{} / {disk}", text("diskUsed"));
            }
            if let Some(n) = config["diskPercent"].as_f64() {
                disk.push_str(&format!(" · {n:.0}%"));
            }
            for (label, value) in [
                (tr(zh, "系统", "System"), os),
                (
                    tr(zh, "运行时间", "Uptime"),
                    crate::session::uptime(config, zh),
                ),
                (tr(zh, "处理器", "Processor"), cpu),
                (tr(zh, "内存", "Memory"), text("memoryTotal").into()),
                (tr(zh, "磁盘", "Disk"), disk),
            ] {
                panel = panel.child(
                    line()
                        .items_start()
                        .child(
                            div()
                                .w(unit(72.))
                                .flex_none()
                                .text_color(p.muted)
                                .child(label),
                        )
                        .child(div().flex_1().min_w_0().child(if value.is_empty() {
                            "—".to_owned()
                        } else {
                            value
                        })),
                );
            }
        }
        panel = panel.child(heading(tr(zh, "连接历史", "Connection history")));
        let history = cache.history[row.id]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if history.is_empty() {
            panel = panel.child(div().text_color(p.muted).child(tr(
                zh,
                "暂无连接记录",
                "No connection history yet",
            )));
        }
        for event in history.iter().take(12) {
            let ok = event["ok"] == true;
            panel = panel.child(
                line()
                    .justify_between()
                    .text_size(crate::ui::text(12.))
                    .child(time(&event["at"], zh, false))
                    .child(
                        div()
                            .text_color(if ok { p.success } else { p.danger })
                            .child(if ok {
                                tr(zh, "成功", "Success")
                            } else {
                                tr(zh, "连接失败", "Connection failed")
                            }),
                    ),
            );
            if let Some(msg) = event["error"].as_str()
                && self.store.preferences["maskConnectionAddresses"] != true
            {
                panel = panel.child(
                    div()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(11.))
                        .child(msg.to_owned()),
                );
            }
        }
        panel
    }
}
