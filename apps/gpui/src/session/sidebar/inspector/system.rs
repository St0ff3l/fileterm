use super::*;
use crate::ui::unit;

fn percent(value: &Value) -> String {
    numeric(value)
        .map(|value| format!("{value:.1}%"))
        .unwrap_or_else(|| "-".into())
}
fn display(value: &Value) -> String {
    if value.is_number() {
        value.to_string()
    } else {
        text(value).to_owned()
    }
}
fn card(p: Palette, title: &'static str) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .flex_shrink_0()
        .rounded(unit(4.))
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .child(
            row(28.)
                .px(unit(10.))
                .bg(if p.dark { p.bg } else { p.hover })
                .font_weight(FontWeight::MEDIUM)
                .text_size(crate::ui::text(11.))
                .child(title)
                .border_b_1()
                .border_color(p.border),
        )
}

impl Workspace {
    pub(super) fn system_cards(
        &self,
        session: &Value,
        available: f32,
        narrow: bool,
        small: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let state = self.sessions.inspector.as_ref().unwrap();
        let mask = self.store.preferences["maskConnectionAddresses"] == true;
        let metrics = &session["systemMetrics"];
        let os = &metrics["identity"];
        let host = self
            .store
            .profiles
            .iter()
            .find(|item| item["id"] == session["profileId"])
            .and_then(|profile| profile["host"].as_str())
            .unwrap_or_else(|| text(&session["accessHost"]));
        let summary = [
            (
                tr(zh, "操作系统", "Operating system"),
                display(&os["osName"]),
            ),
            (tr(zh, "内核", "Kernel"), display(&os["kernelName"])),
            (
                tr(zh, "内核版本", "Kernel version"),
                display(&os["kernelVersion"]),
            ),
            (
                tr(zh, "硬件架构", "Architecture"),
                display(&os["architecture"]),
            ),
            (tr(zh, "主机名", "Hostname"), display(&os["hostname"])),
            (tr(zh, "连接", "Access"), host.to_owned()),
            ("IP", text(&metrics["ip"]).to_owned()),
            (tr(zh, "运行", "Uptime"), display_uptime(metrics, zh)),
            (tr(zh, "负载", "Load"), load(metrics, zh)),
        ];
        let mut overview = card(p, tr(zh, "概览", "Overview"));
        for (i, items) in summary.chunks(if narrow { 1 } else { 2 }).enumerate() {
            let mut line = row(24.)
                .when(i > 0, |d| d.border_t_1().border_color(p.border))
                .when(i % 2 == 1, |d| d.bg(p.section));
            for (j, (key, value)) in items.iter().enumerate() {
                let index = i * if narrow { 1 } else { 2 } + j;
                let conceal = mask && matches!(index, 5 | 6);
                let tip = masked(value, conceal);
                line = line.child(
                    row(24.)
                        .id(("system-field", i * 2 + j))
                        .w(relative(if narrow { 1. } else { 0.5 }))
                        .px(unit(10.))
                        .gap(unit(10.))
                        .when(j == 0 && !narrow, |d| d.border_r_1().border_color(p.border))
                        .child(
                            div()
                                .w(unit(if small { 90. } else { 110. }))
                                .text_size(crate::ui::text(10.))
                                .child(*key),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(MONO)
                                .text_size(crate::ui::text(11.))
                                .child(Address::new(
                                    "system-address-value",
                                    value.clone(),
                                    conceal,
                                    p,
                                )),
                        )
                        .tooltip(move |w, cx| crate::ui::compact_tip(tip.clone(), w, cx)),
                );
            }
            overview = overview.child(line);
        }
        let mut table = |id: &'static str,
                         title: &'static str,
                         headers: Vec<&'static str>,
                         values: Vec<Vec<String>>| {
            let width = (if !narrow && matches!(id, "system-memory" | "system-swap") {
                0.5
            } else {
                1.
            }) * available;
            let grid = Grid {
                id,
                headers,
                rows: Vec::new(),
                empty: "-",
                width,
            };
            let mut body = div()
                .font_family(MONO)
                .text_size(crate::ui::text(11.))
                .line_height(crate::ui::text(13.))
                .child(grid::heading(&grid, state, p, None, cx));
            let widths = grid::widths(state, id, grid.headers.len(), width);
            if values.is_empty() {
                body = body.child(row(24.).px(unit(10.)).child("-"));
            }
            for (i, cells) in values.into_iter().enumerate() {
                let tooltip = cells.join("   ");
                body = body.child(
                    row(24.)
                        .id((SharedString::from(format!("{id}-item")), i))
                        .when(i > 0, |d| d.border_t_1().border_color(p.border))
                        .when(i % 2 == 1, |d| d.bg(p.section))
                        .tooltip(move |w, cx| crate::ui::compact_tip(tooltip.clone(), w, cx))
                        .children(
                            cells
                                .into_iter()
                                .zip(&widths)
                                .map(|(v, &w)| grid::cell(v, w)),
                        ),
                );
            }
            card(p, title).child(
                div()
                    .id(format!("{id}-scroll-x"))
                    .w_full()
                    .overflow_x_scroll()
                    .child(body.w(unit(widths.iter().sum::<f32>().max(width)))),
            )
        };
        let name = tr(zh, "名称", "Name");
        let cpu = table(
            "system-cpu",
            "CPU",
            vec![
                name,
                tr(zh, "核心数", "Cores"),
                tr(zh, "频率", "Frequency"),
                tr(zh, "缓存", "Cache"),
                "BogoMips",
            ],
            list(metrics, "cpuInfoRows")
                .iter()
                .map(|v| {
                    let mut hz = display(&v["frequencyMHz"]);
                    if hz != "-" {
                        hz.push_str(" MHz");
                    }
                    vec![
                        display(&v["model"]),
                        display(&v["cores"]),
                        hz,
                        display(&v["cache"]),
                        display(&v["bogomips"]),
                    ]
                })
                .collect(),
        );
        let gpu = table(
            "system-gpu",
            "GPU",
            vec![
                name,
                tr(zh, "厂商", "Vendor"),
                tr(zh, "驱动", "Driver"),
                tr(zh, "内存", "Memory"),
                "GPU %",
                tr(zh, "显存 (已使用)", "VRAM (Used)"),
                tr(zh, "GPU 温度", "GPU temperature"),
                tr(zh, "GPU 功耗", "GPU power"),
            ],
            list(metrics, "gpuInfoRows")
                .iter()
                .map(|v| {
                    vec![
                        display(&v["model"]),
                        display(&v["vendor"]),
                        display(&v["driver"]),
                        display(&v["memory"]),
                        percent(&v["usagePercent"]),
                        display(&v["memoryUsed"]),
                        super::super::meters::gpu_temperature(v),
                        super::super::meters::gpu_power(v),
                    ]
                })
                .collect(),
        );
        let usage = table(
            "system-cpu-usage",
            tr(zh, "CPU占用", "CPU usage"),
            vec![
                tr(zh, "用户", "User"),
                tr(zh, "系统", "System"),
                "Nice",
                tr(zh, "空闲", "Idle"),
                "IO",
                tr(zh, "硬件中断", "IRQ"),
                tr(zh, "软件中断", "Soft IRQ"),
                tr(zh, "实时", "Realtime"),
            ],
            vec![
                [
                    "user", "system", "nice", "idle", "ioWait", "irq", "softIrq", "steal",
                ]
                .iter()
                .map(|k| percent(&metrics["cpuUsage"][*k]))
                .collect(),
            ],
        );
        let mut memory = div().flex().when(narrow, |d| d.flex_col()).gap(unit(12.));
        for (id, title, k) in [
            ("system-memory", tr(zh, "内存", "Memory"), "memoryBreakdown"),
            ("system-swap", tr(zh, "交换", "Swap"), "swapBreakdown"),
        ] {
            let data = &metrics[k];
            memory = memory.child(
                table(
                    id,
                    title,
                    vec![
                        tr(zh, "总计", "Total"),
                        tr(zh, "已使用", "Used"),
                        tr(zh, "剩余", "Remaining"),
                        tr(zh, "已用", "Usage"),
                    ],
                    vec![vec![
                        display(&data["total"]),
                        display(&data["used"]),
                        display(&data["available"]),
                        percent(&data["percent"]),
                    ]],
                )
                .when(!narrow, |d| d.flex_1()),
            );
        }
        let network = table(
            "system-network-interfaces",
            tr(zh, "网络接口", "Network Interfaces"),
            vec![
                name,
                tr(zh, "发送", "Sent"),
                tr(zh, "接收", "Received"),
                tr(zh, "发送速度", "Send rate"),
                tr(zh, "接收速度", "Receive rate"),
            ],
            list(metrics, "networkInterfaceRows")
                .iter()
                .map(|v| {
                    ["name", "txTotal", "rxTotal", "txRate", "rxRate"]
                        .iter()
                        .map(|k| display(&v[*k]))
                        .collect()
                })
                .collect(),
        );
        let disk = table(
            "system-filesystems",
            tr(zh, "文件系统", "Filesystems"),
            vec![
                name,
                tr(zh, "大小", "Size"),
                tr(zh, "已用", "Usage"),
                tr(zh, "可用", "Available"),
                tr(zh, "挂载点", "Mount point"),
            ],
            list(metrics, "fileSystemRows")
                .iter()
                .map(|v| {
                    vec![
                        display(&v["name"]),
                        format!("{} / {}", text(&v["used"]), text(&v["size"])),
                        display(&v["usagePercent"]),
                        display(&v["available"]),
                        display(&v["mountPoint"]),
                    ]
                })
                .collect(),
        );
        div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .children([overview, cpu, gpu, usage, memory, network, disk])
    }
}
