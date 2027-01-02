use super::*;
use crate::Palette;
use crate::session::insights::{disk_percent, primary_disk};
use crate::ui::unit;

const WEIGHTS: [f32; 5] = [22., 28., 12., 17., 21.];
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
fn status_badge(p: Palette, row: &Row, dot: bool) -> Div {
    let c = match row.status {
        1 => p.success,
        2 => p.warning,
        _ => p.muted,
    };
    line()
        .gap(unit(4.))
        .px(unit(5.))
        .py(unit(2.))
        .rounded(unit(3.))
        .text_size(crate::ui::text(10.))
        .line_height(crate::ui::text(12.))
        .text_color(c)
        .bg(if row.status == 3 {
            p.chip
        } else {
            c.opacity(0.1)
        })
        .when(dot || row.status != 3, |d| {
            d.child(p.status_indicator(status_key(row.status), 1.))
        })
        .child(row.columns[3].clone())
}
fn ring(
    p: Palette,
    label: &'static str,
    value: Option<f64>,
    detail: Option<&str>,
    zh: bool,
) -> Div {
    let percent = value
        .filter(|v| v.is_finite())
        .map(|n| n.clamp(0., 100.) as f32);
    let text = percent
        .map(|v| format!("{}%", v.round()))
        .unwrap_or_else(|| "—".into());
    let accessible = if percent.is_some() {
        text.as_str()
    } else {
        tr(zh, "没有实时监控数据", "No live monitoring data")
    };
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .flex_col()
        .line_height(crate::ui::text(11.))
        .items_center()
        .gap(unit(3.))
        .text_size(crate::ui::text(11.))
        .child(
            line()
                .id(label)
                .role(Role::ProgressIndicator)
                .aria_label(format!("{label} · {accessible}"))
                .aria_min_numeric_value(0.)
                .aria_max_numeric_value(100.)
                .when_some(percent, |d, v| d.aria_numeric_value(v.round() as f64))
                .relative()
                .font_weight(FontWeight::SEMIBOLD)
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
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(crate::ui::text(9.))
                .child(label),
        )
        .when_some(detail.filter(|v| !v.trim().is_empty()), |d, v| {
            let v = v.to_owned();
            d.child(
                div()
                    .id(SharedString::from(format!("detail-{label}")))
                    .max_w_full()
                    .truncate()
                    .text_size(crate::ui::text(8.))
                    .text_color(p.muted)
                    .child(v.clone())
                    .tooltip(move |w, cx| crate::ui::compact_tip(v.clone(), w, cx)),
            )
        })
}

impl Workspace {
    pub(super) fn dashboard_columns(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let titles = [
            tr(zh, "名称", "Name"),
            tr(zh, "地址", "Address"),
            tr(zh, "类型", "Type"),
            tr(zh, "状态", "Status"),
            tr(zh, "标签", "Tags"),
        ];
        let mut header = line()
            .gap_0()
            .flex_none()
            .h(unit(34.))
            .text_size(crate::ui::text(12.))
            .text_color(p.muted)
            .bg(p.section)
            .when(self.has_batch_targets(), |d| {
                d.child(div().w(unit(38.)).flex_none())
            });
        for (i, title) in titles.into_iter().enumerate() {
            let mut cell = column(WEIGHTS[i])
                .px(unit(8.))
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
            .gap_0()
            .flex_none()
            .relative()
            .h(unit(34.))
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border_default)
            .when(self.has_batch_targets(), |d| {
                d.child(
                    div()
                        .w(unit(38.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(self.batch_check(row, cx)),
                )
            })
            .children(row.columns.iter().enumerate().map(|(i, text)| {
                column(WEIGHTS[i])
                    .px(unit(8.))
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
                    .when(i == 3, |d| d.flex().child(status_badge(p, row, false)))
                    .when(i == 0 || i == 2, |d| d.child(text.clone()))
                    .when(i == 1, |d| d.child(self.dashboard_address(row, false)))
                    .when(i == 4, |d| {
                        if text.is_empty() {
                            d.child("—")
                        } else {
                            d.child(self.server_tags(row, "list", 3, cx))
                        }
                    })
            }))
    }
    fn dashboard_address(&self, row: &Row, with_port: bool) -> Address {
        let profile = row.node.data;
        let network = profile["type"] != "serial";
        let mut value = summary(profile, false);
        if network
            && profile["type"] != "svn"
            && with_port
            && let Some(port) = profile["port"].as_u64()
        {
            value.push_str(&format!(":{port}"));
        }
        Address::new(
            if with_port {
                "inspector-address"
            } else {
                "dashboard-address"
            },
            value,
            network && self.store.preferences["maskConnectionAddresses"] == true,
            self.palette,
        )
    }

    fn dashboard_metrics<'a>(&'a self, row: &Row<'a>) -> &'a Value {
        let sessions = &self.sessions.snapshot["sessions"];
        let Some(tab) = row.tab else {
            return &Value::Null;
        };
        crate::session::insights::live_metrics(
            sessions,
            tab,
            row.id,
            chrono::Utc::now().timestamp_millis(),
        )
    }
    fn resources(&self, row: &Row) -> Div {
        let p = self.palette;
        let metrics = self.dashboard_metrics(row);
        let disk = primary_disk(metrics);
        div()
            .flex()
            .items_start()
            .gap(unit(4.))
            .py(unit(1.))
            .child(ring(
                p,
                "CPU",
                metrics["cpuPercent"].as_f64(),
                None,
                self.zh,
            ))
            .child(ring(
                p,
                tr(self.zh, "内存", "Memory"),
                metrics["memoryPercent"].as_f64(),
                metrics["memoryUsage"].as_str(),
                self.zh,
            ))
            .child(ring(
                p,
                tr(self.zh, "磁盘", "Disk"),
                disk_percent(disk),
                disk["usagePercent"]
                    .as_str()
                    .filter(|_| disk["mountPoint"] == "/"),
                self.zh,
            ))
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
            .min_h(unit(162.))
            .line_height(crate::ui::text(15.))
            .gap(unit(8.))
            .p(unit(12.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_default)
            .rounded(unit(6.))
            .child(
                line()
                    .child(icon(
                        if row.node.text("type") == "serial" {
                            "material-usb"
                        } else {
                            role_info(row.node.text("deviceRole"), self.zh).0
                        },
                        15.,
                        p.highlight,
                    ))
                    .child(
                        column(1.)
                            .text_size(crate::ui::text(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(cols[0].clone()),
                    )
                    .child(status_badge(p, row, false)),
            )
            .child(
                div()
                    .truncate()
                    .font_family("JetBrains Mono")
                    .text_size(crate::ui::text(11.))
                    .line_height(crate::ui::text(13.))
                    .text_color(p.muted)
                    .child(self.dashboard_address(row, false)),
            )
            .child(self.resources(row))
            .child(
                line()
                    .mt_auto()
                    .border_t_1()
                    .border_color(p.border)
                    .pt(unit(7.))
                    .text_size(crate::ui::text(10.))
                    .text_color(p.muted)
                    .child(column(1.).child(note))
                    .child(cols[2].clone())
                    .when(self.has_batch_targets(), |d| {
                        d.child(self.batch_check(row, cx))
                    }),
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
                    .flex_none()
                    .pt(unit(12.))
                    .pb(unit(2.))
                    .when(collapsed, |d| d.justify_center())
                    .when(!collapsed, |d| {
                        d.justify_between().pl(unit(14.)).pr(unit(16.))
                    })
                    .child(
                        p.icon_button("dashboard-inspector-toggle")
                            .size(unit(20.))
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
                    )
                    .when(!collapsed, |d| {
                        d.child(
                            div()
                                .text_size(crate::ui::text(11.))
                                .text_color(p.muted)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                    }),
            );
        if collapsed {
            return pane;
        }
        let mut details = div()
            .px(unit(10.))
            .pt(unit(3.))
            .pb(unit(12.))
            .flex()
            .flex_col()
            .gap(unit(12.))
            .text_size(crate::ui::text(13.));
        if let Some(row) = row {
            let metrics = self.dashboard_metrics(row);
            details = details
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(unit(8.))
                        .p(unit(13.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border_default)
                        .rounded(unit(6.))
                        .child(
                            line()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(crate::ui::text(15.))
                                        .line_height(crate::ui::text(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(row.columns[0].clone()),
                                )
                                .child(status_badge(p, row, true)),
                        )
                        .child(
                            div()
                                .truncate()
                                .font_family("JetBrains Mono")
                                .text_size(crate::ui::text(10.))
                                .line_height(crate::ui::text(12.))
                                .text_color(p.muted)
                                .child(self.dashboard_address(row, true)),
                        )
                        .child(
                            self.server_tags(row, "inspector", usize::MAX, cx)
                                .mt(unit(2.)),
                        ),
                )
                .child(self.server_actions(row.id, false, cx))
                .child(self.server_insights(row, metrics));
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
