use super::super::actions::DesktopProtocol;
use super::{view::time, *};

fn system_name(config: &Value) -> String {
    let text = |key: &str| config[key].as_str().unwrap_or_default().trim();
    let mut name = text("osName").to_owned();
    if name.is_empty() {
        return name;
    }
    if name.eq_ignore_ascii_case("linux") {
        for key in ["hostname", "kernelVersion"] {
            if !text(key).is_empty() {
                name.push(' ');
                name.push_str(text(key));
            }
        }
    }
    let architecture = text("architecture");
    if !architecture.is_empty() && !name.contains(architecture) {
        name.push_str(&format!(" ({architecture})"));
    }
    name
}

fn processor(config: &Value, zh: bool) -> String {
    let mut cpu = config["cpuModel"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if !cpu.is_empty()
        && let Some(n) = config["cpuCores"].as_u64().filter(|&n| n > 0)
    {
        cpu.push_str(&format!(" ({n} {})", tr(zh, "核", "cores")));
    }
    cpu
}

fn line() -> Div {
    div().flex().items_center().gap(unit(8.))
}

fn disk_summary(p: crate::Palette, config: &Value, zh: bool) -> Div {
    let size = config["diskSize"].as_str().filter(|s| !s.is_empty());
    let used = config["diskUsed"].as_str().filter(|s| !s.is_empty());
    let value = match (used, size) {
        (Some(u), Some(s)) => format!("{u} / {s}"),
        (_, Some(s)) => s.to_owned(),
        _ => "—".into(),
    };
    line()
        .min_w_0()
        .child(div().truncate().child(value))
        .when_some(config["diskPercent"].as_f64(), |d, pct| {
            let pct = pct.clamp(0., 100.).round();
            d.child(
                div()
                    .id("inspector-disk-track")
                    .flex_1()
                    .min_w(unit(24.))
                    .h(unit(4.))
                    .rounded_full()
                    .bg(p.border_default)
                    .role(Role::ProgressIndicator)
                    .aria_label(tr(zh, "磁盘", "Disk"))
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(100.)
                    .aria_numeric_value(pct)
                    .child(
                        div()
                            .w(relative(pct as f32 / 100.))
                            .h_full()
                            .rounded_full()
                            .bg(p.success),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(crate::ui::text(10.))
                    .child(format!("{pct}%")),
            )
        })
}

impl Workspace {
    fn hardware(&self, config: &Value, cached: bool) -> impl IntoElement + use<> {
        let (p, zh) = (self.palette, self.zh);
        let mut body = div()
            .id("inspector-config")
            .test_support()
            .flex()
            .flex_col()
            .gap(unit(11.))
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(14.5))
            .font_weight(FontWeight::MEDIUM)
            .child(
                line()
                    .child(icon("material-dns", 13., p.highlight))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(16.))
                            .child(tr(zh, "服务器配置", "Server configuration")),
                    )
                    .when(cached && config.is_object(), |d| {
                        d.child(
                            div()
                                .text_color(p.muted)
                                .ml_auto()
                                .text_size(crate::ui::text(9.))
                                .child(format!(
                                    "{} {}",
                                    tr(zh, "最后更新", "Updated"),
                                    time(&config["updatedAt"], zh, true)
                                )),
                        )
                    }),
            );
        if !config.is_object() {
            return body.child(
                div()
                    .text_color(p.muted)
                    .child(tr(zh, "暂无数据", "No data")),
            );
        }
        let label = |title| {
            div()
                .font_weight(FontWeight::NORMAL)
                .text_size(crate::ui::text(10.))
                .line_height(crate::ui::text(12.))
                .flex_none()
                .text_color(p.muted)
                .child(title)
        };
        for (key, title, value) in [
            ("system", tr(zh, "系统", "System"), system_name(config)),
            (
                "uptime",
                tr(zh, "运行时间", "Uptime"),
                crate::session::uptime(config, zh),
            ),
            ("cpu", tr(zh, "处理器", "Processor"), processor(config, zh)),
            (
                "memory",
                tr(zh, "内存", "Memory"),
                config["memoryTotal"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            ),
        ] {
            let value = if value.is_empty() || value == "-" {
                "—".to_owned()
            } else {
                value
            };
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(2.))
                    .child(label(title))
                    .child(
                        div()
                            .id(key)
                            .min_w_0()
                            .truncate()
                            .child(value.clone())
                            .tooltip(move |w, cx| crate::ui::compact_tip(value.clone(), w, cx)),
                    ),
            );
        }
        body.child(
            div()
                .flex()
                .flex_col()
                .gap(unit(2.))
                .child(label(tr(zh, "磁盘", "Disk")))
                .child(disk_summary(p, config, zh)),
        )
    }

    pub(super) fn server_insights(&self, row: &Row, metrics: &Value) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let cache = &self.sessions.insights;
        let card = || {
            div()
                .flex()
                .flex_col()
                .p(unit(12.))
                .rounded(unit(6.))
                .border_1()
                .border_color(p.border_default)
                .bg(p.card)
                .gap(unit(8.))
                .font_weight(FontWeight::MEDIUM)
                .text_size(crate::ui::text(11.))
                .line_height(crate::ui::text(14.))
        };
        let mut sections = div().flex().flex_col().gap(unit(12.));
        if DesktopProtocol::from_kind(row.node.text("type")).is_none() {
            sections = sections.child(if metrics.is_null() {
                card().child(self.hardware(&cache.config[row.id], true))
            } else {
                card().child(self.hardware(&crate::session::insights::project(metrics, 0), false))
            });
        }
        let mut panel = card().child(
            line()
                .id("inspector-history")
                .test_support()
                .child(icon("app-history", 13., p.highlight))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(crate::ui::text(12.))
                        .line_height(crate::ui::text(16.))
                        .child(tr(zh, "连接历史", "Connection history")),
                ),
        );
        let history = cache.history[row.id]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if history.is_empty() {
            return sections.child(panel.child(div().text_color(p.muted).child(tr(
                zh,
                "暂无连接记录",
                "No connection history yet",
            ))));
        }
        for (i, event) in history.iter().take(12).enumerate() {
            let ok = event["ok"] == true;
            let color = if ok { p.success } else { p.danger };
            let error = event["error"].as_str().filter(|s| {
                !s.is_empty() && self.store.preferences["maskConnectionAddresses"] != true
            });
            panel =
                panel.child(
                    line()
                        .id(("inspector-event", i))
                        .text_size(crate::ui::text(10.))
                        .child(div().size(unit(6.)).flex_none().rounded_full().bg(color))
                        .child(div().truncate().flex_1().min_w_0().child(time(
                            &event["at"],
                            zh,
                            false,
                        )))
                        .child(
                            div()
                                .text_color(color)
                                .bg(color.opacity(0.1))
                                .rounded(unit(3.))
                                .px(unit(5.))
                                .text_size(crate::ui::text(9.))
                                .child(if ok {
                                    tr(zh, "成功", "Success")
                                } else {
                                    tr(zh, "连接失败", "Connection failed")
                                }),
                        )
                        .when_some(error, |d, error| {
                            let message = error.to_owned();
                            d.tooltip(move |w, cx| crate::ui::compact_tip(message.clone(), w, cx))
                        }),
                );
        }
        sections.child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::{processor, system_name};
    use serde_json::{Value, json};
    #[test]
    fn linux_metadata_is_specific_and_architecture_is_never_duplicated() {
        let mut config = json!({"osName":"Linux","hostname":"demo","kernelVersion":"6.2","architecture":"arm64","cpuCores":4});
        assert_eq!(system_name(&config), "Linux demo 6.2 (arm64)");
        assert_eq!(processor(&config, true), "");
        config["cpuModel"] = json!("Example");
        assert_eq!(processor(&config, false), "Example (4 cores)");
        config["osName"] = json!("Example OS arm64");
        assert_eq!(system_name(&config), "Example OS arm64");
        config["osName"] = Value::Null;
        assert_eq!(system_name(&config), "");
    }
}
