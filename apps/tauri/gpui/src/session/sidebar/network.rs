use super::{CHART, DISK, NETWORK, Selection, label, model::*, row};
use crate::ui::unit;
use crate::{Palette, Workspace, icon, tr};
use gpui_kit::{
    Context, Div, Entity, FontWeight, PathBuilder, Role, TestSupportExt, canvas,
    component::{
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
        tooltip::Tooltip,
    },
    div, point,
    prelude::*,
};
use serde_json::Value;

fn traffic(bytes: f32) -> String {
    if bytes >= 10485760. {
        format!("{:.0}M", bytes / 1048576.)
    } else if bytes >= 1048576. {
        format!("{:.1}M", bytes / 1048576.)
    } else if bytes >= 1024. {
        format!("{:.0}K", bytes / 1024.)
    } else {
        format!("{bytes:.0}B")
    }
}

fn chart(samples: &[Value], p: Palette) -> Div {
    let mut series = [([0f32; 2], false); 64];
    let mut peak = 1f32;
    for (slot, v) in series.iter_mut().rev().zip(samples.iter().rev()) {
        let rates = ["tx", "rx"].map(|key| numeric(&v[key]).unwrap_or_default().max(0.) as f32);
        peak = peak.max(rates[0]).max(rates[1]);
        *slot = (rates, v["breakBefore"] == true);
    }
    let scale = div()
        .w(unit(32.))
        .flex_shrink_0()
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .pt(unit(2.))
        .pb(unit(6.))
        .text_color(p.faint)
        .text_size(crate::ui::text(9.))
        .line_height(crate::ui::text(9.))
        .children([1., 0.66, 0.33].map(|f| traffic(peak * f)));
    let graph = canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            for (f, stroke, opacity) in [(0.12, 0.65, 0.16), (0.44, 0.5, 0.07), (0.76, 0.5, 0.07)] {
                let mut path = PathBuilder::stroke(unit(stroke));
                let y = bounds.origin.y + bounds.size.height * f;
                path.move_to(point(bounds.origin.x, y));
                path.line_to(point(bounds.right(), y));
                if let Ok(path) = path.build() {
                    w.paint_path(path, p.muted.opacity(opacity));
                }
            }
            for (index, color) in [p.network_tx, p.network_rx].into_iter().enumerate() {
                let mut path = PathBuilder::stroke(unit(if index == 0 { 1.2 } else { 1.8 }));
                let mut previous = bounds.bottom_left();
                for (i, (rates, gap)) in series.iter().enumerate() {
                    let x = bounds.origin.x + bounds.size.width * (i as f32 / 64.);
                    let y = bounds.bottom() - bounds.size.height * (rates[index] / peak);
                    let next = point(x, y);
                    if i == 0 || *gap {
                        path.move_to(next);
                    } else {
                        let mid = (previous.x + x) * 0.5;
                        path.cubic_bezier_to(next, point(mid, previous.y), point(mid, y));
                    }
                    previous = next;
                }
                if let Ok(path) = path.build() {
                    w.paint_path(path, color);
                }
            }
        },
    )
    .flex_1()
    .h_full();
    row(CHART).w_full().gap(unit(4.)).child(scale).child(
        div()
            .flex_1()
            .h_full()
            .flex()
            .px(unit(2.))
            .pt(unit(4.))
            .child(graph),
    )
}

impl Workspace {
    pub(super) fn network_panel(
        &self,
        metrics: &Value,
        state: &Entity<Selection>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let title = label(zh, "network");
        let interfaces = list(metrics, "networkInterfaces")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect::<Vec<_>>();
        let saved = &state.read(cx).interface;
        let current = if interfaces.contains(saved) {
            saved.clone()
        } else {
            metrics["activeNetworkInterface"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| interfaces.first().cloned())
                .unwrap_or_else(|| "-".into())
        };
        let rates = metrics["networkRatesByInterface"]
            .get(&current)
            .unwrap_or(&metrics["networkRates"]);
        let history = list(&metrics["networkSamplesByInterface"], &current);
        let history = if history.is_empty() {
            list(metrics, "networkSamples")
        } else {
            history
        };
        let select_width = ((self.sessions.sidebar_width - 25.) * 0.38).clamp(58., 92.);
        let rate = |key: &str, arrow, color| {
            row(14.)
                .flex_1()
                .gap(unit(2.))
                .text_color(color)
                .child(icon(arrow, 12., color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(super::MONO)
                        .font_weight(FontWeight::BOLD)
                        .text_size(crate::ui::text(10.))
                        .pt(unit(3.))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(rates[key].as_str().unwrap_or("0B").to_string()),
                )
        };
        let name = move |s: &str| {
            if s == "all" {
                tr(zh, "总计", "Total").to_string()
            } else {
                s.to_owned()
            }
        };
        let view = cx.weak_entity();
        let state = state.clone();
        let picker = Button::new("network-select")
            .ghost()
            .w(unit(select_width))
            .flex_shrink_0()
            .min_w_0()
            .h(unit(22.))
            .py_0()
            .px(unit(6.))
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(super::MONO)
                    .text_size(crate::ui::text(9.))
                    .font_weight(FontWeight::NORMAL)
                    .child(name(&current)),
            )
            .child(icon("app-chevron-down", 12., p.muted))
            .dropdown_menu(move |mut menu, _, _| {
                for interface in interfaces.iter().cloned() {
                    let state = state.clone();
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name(&interface))
                            .checked(interface == current)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |ws, cx| {
                                    if ws.store.locked {
                                        return;
                                    }
                                    state.update(cx, |s, _| s.interface = interface.clone());
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            });
        let header = row(36.)
            .id("network-panel")
            .border_t_1()
            .border_color(p.border)
            .px(unit(12.))
            .pt(unit(6.))
            .gap(unit(8.))
            .child(
                row(14.)
                    .id("network-rates")
                    .flex_1()
                    .gap(unit(8.))
                    .text_size(crate::ui::text(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(title)
                    .cursor_pointer()
                    .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
                    .child(rate("tx", "app-arrow-up", p.network_tx))
                    .child(rate("rx", "app-arrow-down", p.network_rx))
                    .on_click(cx.listener(|ws, _, w, cx| ws.network_details(w, cx)))
                    .test_support(),
            )
            .child(picker);
        div()
            .flex_shrink_0()
            .h(unit(DISK - NETWORK))
            .flex()
            .flex_col()
            .bg(p.panel)
            .child(header.test_support())
            .child(
                div()
                    .id("network-history")
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(title)
                    .cursor_pointer()
                    .mt(unit(4.))
                    .mx(unit(8.))
                    .p(unit(4.))
                    .h(unit(CHART + 8.))
                    .rounded(unit(4.))
                    .hover(move |s| s.bg(p.hover))
                    .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
                    .child(chart(history, p))
                    .on_click(cx.listener(|ws, _, w, cx| ws.network_details(w, cx))),
            )
    }
}
