use super::{METER_HEIGHT, Selection, model::*, row};
use crate::ui::unit;
use crate::{Palette, Workspace, tr};
use gpui_kit::{
    Context, Div, Entity, FontWeight, Hsla, Role, TestSupportExt, Window,
    base::transition,
    component::{
        Disableable,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
        tooltip::Tooltip,
    },
    div,
    prelude::*,
    relative,
};
use serde_json::Value;

struct Metric {
    label: String,
    value: String,
    detail: String,
    percent: Option<f64>,
    style: MetricStyle,
}

enum MetricStyle {
    Standard,
    Disk(String),
    Memory,
    GpuModel,
    GpuLine,
}

impl Metric {
    fn plain(label: &str, value: String) -> Self {
        Self {
            label: label.into(),
            value,
            detail: String::new(),
            percent: None,
            style: MetricStyle::Standard,
        }
    }
    fn usage(label: &str, number: Option<f64>, detail: String) -> Self {
        Self {
            label: label.into(),
            value: number
                .map(|n| format!("{n}%"))
                .unwrap_or_else(|| "-".into()),
            detail,
            percent: Some(number.unwrap_or(0.).clamp(0., 100.)),
            style: MetricStyle::Standard,
        }
    }
    fn rounded_usage(label: &str, percent: &Value, detail: String) -> Self {
        Self::usage(
            label,
            numeric(percent).map(|n| n.round().clamp(0., 100.)),
            detail,
        )
    }
    fn color(&self, p: Palette) -> Hsla {
        match self.percent.unwrap_or_default() {
            n if n >= 85. => p.danger,
            n if n >= 60. => p.warning,
            _ => p.success,
        }
    }
    fn fill(
        &self,
        state: &Entity<Selection>,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<f32> {
        self.percent.map(|n| {
            transition(
                (("meter", state.entity_id()), self.label.clone()),
                (n / 100.) as f32,
                crate::motion::movement(),
                w,
                cx,
            )
        })
    }
}

fn mounts(metrics: &Value) -> Vec<&Value> {
    list(metrics, "fileSystemRows")
        .iter()
        .filter(|r| {
            let mount = text(&r["mountPoint"]).to_ascii_lowercase();
            let name = text(&r["name"]).to_ascii_lowercase();
            mount == "/"
                || (![
                    "tmpfs", "devtmpfs", "proc", "sysfs", "overlay", "squashfs", "ramfs",
                ]
                .iter()
                .any(|prefix| name.starts_with(prefix))
                    && !matches!(
                        mount.split('/').nth(1),
                        Some("dev" | "proc" | "sys" | "run" | "tmp")
                    ))
        })
        .collect()
}

pub(super) fn gpu_temperature(gpu: &Value) -> String {
    numeric(&gpu["temperatureCelsius"])
        .map(|n| format!("{}°C", n.round()))
        .unwrap_or_else(|| "-".into())
}

pub(super) fn gpu_power(gpu: &Value) -> String {
    let value = text(&gpu["powerUsage"]);
    let limit = text(&gpu["powerLimit"]);
    if value != "-" && limit != "-" {
        format!("{value} / {limit}")
    } else {
        value.to_owned()
    }
}

fn rows(zh: bool, metrics: &Value, visible: &[&str], mount: &str) -> Vec<Metric> {
    let mut rows = vec![Metric::plain(
        tr(zh, "运行", "Uptime"),
        display_uptime(metrics, zh),
    )];
    for &name in visible {
        let mut metric = match name {
            "load" => Metric::plain(tr(zh, "负载", "Load"), load(metrics, zh)),
            "cpu" => Metric::usage("CPU", numeric(&metrics["cpuPercent"]), String::new()),
            "memory" => Metric::usage(
                tr(zh, "内存", "Memory"),
                numeric(&metrics["memoryPercent"]),
                text(&metrics["memoryUsage"]).to_owned(),
            ),
            "swap" => Metric::usage(
                tr(zh, "交换", "Swap"),
                numeric(&metrics["swapPercent"]),
                text(&metrics["swapUsage"]).to_owned(),
            ),
            "disk" => {
                let disks = mounts(metrics);
                let disk = disks
                    .iter()
                    .find(|r| r["mountPoint"] == mount)
                    .or_else(|| {
                        disks
                            .iter()
                            .find(|r| matches!(text(&r["mountPoint"]), "/" | "C:" | "C:\\"))
                    })
                    .or_else(|| disks.first())
                    .copied()
                    .unwrap_or(&Value::Null);
                let mut metric = Metric::rounded_usage(
                    tr(zh, "磁盘", "Disk"),
                    &disk["usagePercent"],
                    if disk.is_null() {
                        "-".to_owned()
                    } else {
                        format!("{} / {}", text(&disk["available"]), text(&disk["size"]))
                    },
                );
                metric.style = MetricStyle::Disk(text(&disk["mountPoint"]).to_owned());
                metric
            }
            "gpu" | "gpuMemory" | "gpuTemperature" | "gpuPower" => {
                let gpus = list(metrics, "gpuInfoRows");
                for (i, gpu) in gpus.iter().enumerate() {
                    let mut metric = match name {
                        "gpu" => Metric::rounded_usage(
                            "GPU",
                            &gpu["usagePercent"],
                            text(&gpu["model"]).to_owned(),
                        ),
                        "gpuMemory" => Metric::rounded_usage(
                            tr(zh, "显存", "VRAM"),
                            &gpu["memoryPercent"],
                            format!("{} / {}", text(&gpu["memoryUsed"]), text(&gpu["memory"])),
                        ),
                        "gpuTemperature" => Metric::plain(
                            tr(zh, "GPU 温度", "GPU temperature"),
                            gpu_temperature(gpu),
                        ),
                        _ => Metric::plain(tr(zh, "GPU 功耗", "GPU power"), gpu_power(gpu)),
                    };
                    if name == "gpu" {
                        metric.style = MetricStyle::GpuModel;
                    } else if metric.percent.is_none() {
                        metric.style = MetricStyle::GpuLine;
                    }
                    if gpus.len() > 1 {
                        metric.label.push_str(&format!(" {}", i + 1));
                    }
                    rows.push(metric);
                }
                continue;
            }
            _ => continue,
        };
        if name == "memory" {
            metric.style = MetricStyle::Memory;
        }
        rows.push(metric);
    }
    rows
}

fn disk_selector(
    p: Palette,
    current: String,
    disks: Vec<String>,
    state: Entity<Selection>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let view = cx.weak_entity();
    Button::new("select-monitor-disk")
        .ghost()
        .disabled(state.read(cx).obscured)
        .accessibility_label(current.clone())
        .tooltip(current.clone())
        .p_0()
        .h(unit(18.))
        .w_full()
        .justify_start()
        .child(
            div()
                .min_w_0()
                .w_full()
                .truncate()
                .text_left()
                .text_color(p.faint)
                .font_family(super::MONO)
                .text_size(crate::ui::text(9.))
                .child(current.clone()),
        )
        .dropdown_menu(move |mut menu, _, _| {
            for disk in disks.iter().cloned() {
                let view = view.clone();
                let state = state.clone();
                menu = menu.item(
                    PopupMenuItem::new(disk.clone())
                        .checked(current == disk)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |ws, cx| {
                                if ws.store.locked {
                                    return;
                                }
                                state.update(cx, |s, _| s.mount = disk.clone());
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}

#[derive(Clone)]
struct Part {
    key: &'static str,
    label: &'static str,
    value: String,
    color: Hsla,
    ratio: f32,
}

fn composition(zh: bool, metrics: &Value, p: Palette) -> Vec<Part> {
    let total = text(&metrics["memoryUsage"])
        .split_once('/')
        .map(|(_, n)| bytes(n))
        .unwrap_or_default();
    if total <= 0. || !total.is_finite() {
        return vec![];
    }
    [
        ("memoryAppUsage", tr(zh, "应用", "App"), p.warning),
        ("memoryCacheUsage", tr(zh, "缓存", "Cache"), p.success),
        ("memoryKernelUsage", tr(zh, "内核", "Kernel"), p.info),
    ]
    .into_iter()
    .filter_map(|(key, label, color)| {
        let value = text(&metrics[key]);
        let ratio = bytes(value) / total;
        (ratio > 0. && ratio.is_finite()).then(|| Part {
            key,
            label,
            color,
            value: value.to_owned(),
            ratio: ratio.min(1.) as f32,
        })
    })
    .collect()
}
fn memory_tip(parts: Vec<Part>, caption: String, p: Palette) -> Tooltip {
    Tooltip::element(move |_, _| {
        div()
            .w(unit(140.))
            .flex()
            .flex_col()
            .text_size(crate::ui::text(11.))
            .child(row(24.).child(div().truncate().child(caption.clone())))
            .children(parts.iter().map(|part| {
                row(24.)
                    .gap(unit(8.))
                    .child(div().size(unit(8.)).rounded_full().bg(part.color))
                    .child(div().flex_1().text_color(p.muted).child(part.label))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(part.value.clone()),
                    )
            }))
    })
}

pub(super) fn expanded(
    ws: &Workspace,
    metrics: &Value,
    visible: &[&str],
    state: &Entity<Selection>,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) -> (Div, Vec<f32>) {
    let p = ws.palette;
    let disks: Vec<_> = mounts(metrics)
        .iter()
        .filter_map(|r| r["mountPoint"].as_str().map(str::to_owned))
        .collect();
    let values = rows(ws.zh, metrics, visible, &state.read(cx).mount);
    let mut offsets = Vec::with_capacity(values.len());
    let mut offset = 0.;
    let mut container = div().flex().flex_col().flex_shrink_0().w_full();
    for (i, metric) in values.into_iter().enumerate() {
        offsets.push(offset);
        let color = metric.color(p);
        let fill = metric.fill(state, w, cx);
        let label = div()
            .w(relative(0.30))
            .flex_shrink_0()
            .min_w(unit(48.))
            .max_w(unit(84.))
            .text_size(crate::ui::text(10.))
            .text_color(if metric.percent.is_some() {
                p.text
            } else {
                p.muted
            });
        let label = if let MetricStyle::Disk(current) = &metric.style
            && disks.len() > 1
        {
            label
                .flex()
                .items_center()
                .gap(unit(4.))
                .child(div().flex_shrink_0().child(metric.label))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(disk_selector(
                            p,
                            current.clone(),
                            disks.clone(),
                            state.clone(),
                            cx,
                        )),
                )
        } else {
            label.truncate().child(metric.label)
        };
        let tip = format!("{}  {}", metric.detail, metric.value);
        let parts = if matches!(metric.style, MetricStyle::Memory) {
            composition(ws.zh, metrics, p)
        } else {
            vec![]
        };
        let part_tip = parts.clone();
        let detail = metric.detail.clone();
        let caption = metric.detail.clone();
        let height = if matches!(metric.style, MetricStyle::GpuLine) {
            METER_HEIGHT
        } else {
            20.
        };
        offset += if metric.percent.is_some() {
            METER_HEIGHT
        } else {
            height
        };
        let info = row(height)
            .id(("metric", i))
            .role(Role::Button)
            .when(!state.read(cx).obscured, |d| d.tab_index(0))
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .justify_end()
            .hover(move |s| s.bg(p.hover))
            .tooltip(move |w, cx| {
                if part_tip.is_empty() {
                    crate::session::compact_tip(tip.trim().to_owned(), p, w, cx)
                } else {
                    memory_tip(part_tip.clone(), detail.clone(), p).build(w, cx)
                }
            })
            .on_click(cx.listener(|ws, _, w, cx| ws.system_details(w, cx)))
            .when(!metric.detail.is_empty(), |d| {
                d.child(
                    div()
                        .ml(unit(1.))
                        .mr(unit(7.))
                        .size(unit(8.))
                        .rounded_full()
                        .flex_shrink_0()
                        .when(!matches!(metric.style, MetricStyle::GpuModel), |d| {
                            d.bg(color)
                        }),
                )
                .child(div().flex_1().min_w_0().truncate().child(metric.detail))
            })
            .child(
                div()
                    .min_w(unit(if metric.percent.is_some() { 44. } else { 0. }))
                    .text_right()
                    .truncate()
                    .child(metric.value),
            )
            .test_support();
        container = container.child(row(height).w_full().gap(unit(8.)).child(label).child(info));
        if let Some(fill) = fill {
            let mut bar = div()
                .flex()
                .gap(unit(2.))
                .w_full()
                .h(unit(5.))
                .mt(unit(3.))
                .flex_shrink_0()
                .rounded(unit(4.))
                .overflow_hidden()
                .bg(if p.dark {
                    p.hover
                } else {
                    p.text.opacity(0.12)
                });
            for (index, part) in parts.iter().enumerate() {
                let ratio = transition(
                    (("meter", state.entity_id()), part.key),
                    part.ratio,
                    crate::motion::movement(),
                    w,
                    cx,
                );
                bar = bar.child(
                    div()
                        .h_full()
                        .flex_shrink_0()
                        .w(relative(ratio))
                        .bg(part.color)
                        .when(index == 0, |d| d.rounded_l(unit(4.)))
                        .when(
                            index + 1 == parts.len()
                                && parts.iter().map(|p| p.ratio).sum::<f32>() >= 1.,
                            |d| d.rounded_r(unit(4.)),
                        ),
                );
            }
            if parts.is_empty() {
                if fill > 0. {
                    bar = bar.child(div().h_full().w(relative(fill)).rounded(unit(4.)).bg(color))
                }
                container = container.child(bar);
            } else {
                container = container.child(
                    bar.id("memory-composition")
                        .tooltip(move |w, cx| {
                            memory_tip(parts.clone(), caption.clone(), p).build(w, cx)
                        })
                        .test_support(),
                );
            }
        }
    }
    (container, offsets)
}

pub(super) fn collapsed(
    ws: &Workspace,
    metrics: &Value,
    visible: &[&str],
    state: &Entity<Selection>,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) -> Div {
    let p = ws.palette;
    let viewport = crate::ui::design(w.viewport_size().height);
    let visible: Vec<_> = visible
        .iter()
        .copied()
        .filter(|v| matches!(*v, "cpu" | "memory" | "swap" | "disk"))
        .collect();
    let values = rows(ws.zh, metrics, &visible, &state.read(cx).mount);
    let mut container = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_evenly()
        .pt(unit(20.))
        .pb(unit(18.))
        .gap(unit(12.));
    for (i, mut metric) in values.into_iter().enumerate() {
        metric.percent = metric.percent.map(f64::round);
        let Some(fill) = metric.fill(state, w, cx) else {
            continue;
        };
        let color = metric.color(p);
        let value = format!("{}%", metric.percent.unwrap_or_default());
        let tip = if metric.detail.is_empty() {
            format!("{}: {}", metric.label, metric.value)
        } else {
            format!("{}: {} · {value}", metric.label, metric.detail)
        };
        container = container.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .min_h_0()
                .w_full()
                .id(("compact-meter", i))
                .role(Role::ProgressIndicator)
                .aria_label(tip.clone())
                .justify_center()
                .gap(unit(8.))
                .tooltip(move |w, cx| crate::session::compact_tip(tip.clone(), p, w, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .h(unit((0.12 * viewport).clamp(78., 120.)))
                        .min_h(unit(78.))
                        .w(unit(8.))
                        .rounded_full()
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.border_default.opacity(0.62))
                        .bg(p.hover.opacity(0.62))
                        .child(
                            div()
                                .w_full()
                                .h(relative(fill))
                                .min_h(unit(4.))
                                .rounded_full()
                                .bg(color),
                        ),
                )
                .child(
                    div()
                        .w(unit(40.))
                        .flex_shrink_0()
                        .items_center()
                        .gap(unit(3.))
                        .text_size(crate::ui::text(9.))
                        .line_height(crate::ui::text(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .text_size(crate::ui::text(10.))
                                .line_height(crate::ui::text(10.))
                                .text_color(p.muted)
                                .child(metric.label),
                        )
                        .child(div().font_family(super::MONO).child(value)),
                )
                .test_support(),
        );
    }
    container
}
