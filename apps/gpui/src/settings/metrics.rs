//! Monitoring cards share the same vocabulary in connection drafts and defaults.
//! A drop is accepted only while its owner and the order at drag start still match.
use super::{controls::*, *};
use gpui_kit::component::Disableable;
use std::{cell::Cell, rc::Rc};
const METRICS: [(&str, &str, &str); 11] = [
    ("load", "负载", "Load"),
    ("cpu", "CPU", "CPU"),
    ("memory", "内存", "Memory"),
    ("swap", "交换", "Swap"),
    ("disk", "磁盘", "Disk"),
    ("gpu", "GPU", "GPU"),
    ("gpuMemory", "显存", "GPU memory"),
    ("gpuTemperature", "GPU 温度", "GPU temperature"),
    ("gpuPower", "GPU 功耗", "GPU power"),
    ("processes", "进程", "Processes"),
    ("network", "网络", "Network"),
];

pub(super) fn order(
    v: &Value,
    items: &[(&'static str, &'static str, &'static str)],
) -> Vec<&'static str> {
    let mut out = Vec::new();
    if let Some(arr) = v.as_array() {
        for entry in arr {
            if let Some((key, _, _)) = items.iter().find(|(key, _, _)| entry == key)
                && !out.contains(key)
            {
                out.push(*key);
            }
        }
    }
    for (key, _, _) in items {
        if !out.contains(key) {
            out.push(*key);
        }
    }
    out
}

const ORDER: &str = "resourceMonitoringMetricOrder";
const VISIBLE: &str = "resourceMonitoringMetrics";
pub(crate) type Change =
    Rc<dyn Fn(&mut Workspace, &'static str, Value, &mut Window, &mut Context<Workspace>)>;

struct Drag {
    owner: String,
    source: &'static str,
    order: Vec<&'static str>,
    after: Cell<bool>,
}
struct Preview(&'static str, Palette);
impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(self.1.card)
            .text_color(self.1.text)
            .rounded(unit(5.))
            .py(unit(6.))
            .px(unit(10.))
            .child(self.0)
    }
}

fn moved(
    items: &[&'static str],
    source: &str,
    target: &str,
    after: bool,
) -> Option<Vec<&'static str>> {
    if source == target {
        return None;
    }
    let mut next = items.to_vec();
    let item = next.remove(items.iter().position(|v| *v == source)?);
    let at = next.iter().position(|v| *v == target)?;
    next.insert(at + usize::from(after), item);
    (items != next).then_some(next)
}

pub(super) struct SortList {
    pub owner: String,
    pub field: &'static str,
    pub keys: Vec<&'static str>,
    pub update: Change,
    pub enabled: bool,
    pub zh: bool,
}

impl SortList {
    pub fn item(
        &self,
        body: Div,
        key: &'static str,
        title: &'static str,
        p: Palette,
        cx: &Context<Workspace>,
    ) -> Div {
        let Some(index) = self.keys.iter().position(|v| *v == key) else {
            return body;
        };
        if !self.enabled {
            return body;
        }
        let mut buttons = line()
            .occlude()
            .gap(unit(2.))
            .absolute()
            .right(unit(if self.field == ORDER { 28. } else { 40. }));
        let field = self.field;
        for (step, glyph) in [(-1, "app-arrow-up"), (1, "app-arrow-down")] {
            if let Some(target) = index
                .checked_add_signed(step)
                .and_then(|n| self.keys.get(n))
                && let Some(next) = moved(&self.keys, key, target, step > 0)
            {
                let change = self.update.clone();
                let a11y = if step > 0 {
                    tr(self.zh, "下移", "Move down")
                } else {
                    tr(self.zh, "上移", "Move up")
                };
                buttons = buttons.child(
                    p.icon_button((glyph, index))
                        .ghost()
                        .opacity(0.)
                        .group_hover("metric-card", |s| s.opacity(1.))
                        .focus_visible(|s| s.opacity(1.))
                        .size(unit(24.))
                        .p_0()
                        .accessibility_label(format!("{a11y} · {title}"))
                        .child(icon(glyph, 13., p.muted))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            cx.stop_propagation();
                            change(ws, field, json!(next), w, cx)
                        })),
                );
            }
        }
        let owner = self.owner.clone();
        let keys = self.keys.clone();
        let change = self.update.clone();
        div().child(
            body.group("metric-card")
                .when(field != ORDER, |d| d.relative().flex().items_center())
                .child(buttons)
                .id((field, index))
                .on_drag(
                    Drag {
                        owner: self.owner.clone(),
                        source: key,
                        order: self.keys.clone(),
                        after: Cell::new(false),
                    },
                    move |_, _, _, cx| cx.new(|_| Preview(title, p)),
                )
                .on_drag_move(|event: &DragMoveEvent<Drag>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        event.drag(cx).after.set(
                            event.event.position.y - event.bounds.origin.y
                                > event.bounds.size.height * 0.5,
                        );
                    }
                })
                .drag_over::<Drag>(move |s, d, _, _| {
                    if d.after.get() {
                        s.border_b_2().border_color(p.highlight)
                    } else {
                        s.border_t_2().border_color(p.highlight)
                    }
                })
                .on_drop(cx.listener(move |ws, d: &Drag, w, cx| {
                    if d.owner == owner
                        && d.order == keys
                        && let Some(next) = moved(&keys, d.source, key, d.after.get())
                    {
                        change(ws, field, json!(next), w, cx)
                    }
                }))
                .test_support(),
        )
    }
}

fn toggle(values: &[Value], keys: &[&str], enabled: bool) -> Value {
    let mut next = values.to_vec();
    if enabled {
        for key in keys {
            if !next.iter().any(|v| v == key) {
                next.push(json!(key))
            }
        }
    } else {
        next.retain(|v| !keys.iter().any(|key| v == key))
    }
    Value::Array(next)
}

pub(crate) struct Cards<'a> {
    pub owner: String,
    pub values: &'a Value,
    pub fallback: &'a Value,
    pub enabled: bool,
    pub update: Change,
}
impl Cards<'_> {
    pub(crate) fn render(
        &self,
        p: Palette,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Div {
        let width = crate::ui::design(w.viewport_size().width);
        let compact = width <= 420.;
        let field = |k: &str| {
            if self.values[k].is_array() {
                &self.values[k]
            } else {
                &self.fallback[k]
            }
        };
        let keys = order(field(ORDER), &METRICS);
        let all = field(VISIBLE).as_array().cloned().unwrap_or_else(|| {
            vec![
                json!("load"),
                json!("cpu"),
                json!("memory"),
                json!("swap"),
                json!("disk"),
                json!("processes"),
                json!("network"),
            ]
        });
        let meters: Vec<_> = keys
            .iter()
            .copied()
            .filter(|&k| !matches!(k, "processes" | "network"))
            .collect();

        let list = SortList {
            zh,
            owner: self.owner.clone(),
            field: ORDER,
            keys: meters.clone(),
            enabled: self.enabled,
            update: {
                let change = self.update.clone();
                Rc::new(move |ws, key, mut next, w, cx| {
                    if let Some(values) = next.as_array_mut() {
                        values.extend([json!("processes"), json!("network")]);
                        change(ws, key, next, w, cx)
                    }
                })
            },
        };
        let mut checkbox = |cx: &mut Context<Workspace>,
                            id: &'static str,
                            title: &'static str,
                            group: Vec<&'static str>| {
            let values = all.clone();
            let change = self.update.clone();
            let active = values.iter().any(|v| group.iter().any(|key| v == key));
            let listener = cx.listener(move |ws, on: &bool, w, cx| {
                change(ws, VISIBLE, toggle(&values, &group, *on), w, cx)
            });
            crate::ui::selection::SelectionControl::new(id)
                .label(title)
                .checked(active)
                .disabled(!self.enabled)
                .into_checkbox(w, cx, listener)
                .flex_1()
                .min_w_0()
                .flex_row_reverse()
                .items_center()
                .gap(unit(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(crate::ui::text(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
        };
        let row = || {
            line()
                .gap(unit(4.))
                .min_h(unit(34.))
                .px(unit(10.))
                .border_1()
                .border_color(p.border)
                .rounded(unit(6.))
                .bg(p.card)
                .when(self.enabled, |d| d.hover(|s| s.bg(p.hover)))
        };
        let visible = meters.iter().any(|key| all.iter().any(|v| v == key));
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .child(row().child(checkbox(
                cx,
                "all-meters",
                tr(zh, "侧栏监控项", "Sidebar metrics"),
                meters.clone(),
            )));
        let processes = row().child(checkbox(
            cx,
            "processes",
            tr(zh, "进程", "Processes"),
            vec!["processes"],
        ));
        let network = row().child(checkbox(
            cx,
            "network",
            tr(zh, "网络", "Network"),
            vec!["network"],
        ));
        let mut cards = div()
            .grid()
            .grid_cols(if compact {
                1
            } else if width <= 900. {
                2
            } else {
                3
            })
            .gap_x(unit(8.))
            .gap_y(unit(if compact { 4. } else { 6. }));
        for key in meters.into_iter().filter(|_| visible) {
            let Some((_, cn, en)) = METRICS.iter().find(|m| m.0 == key) else {
                continue;
            };
            let title = tr(zh, cn, en);
            let control = checkbox(cx, key, title, vec![key]);
            let handle = div()
                .size(unit(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(icon("app-drag-handle", 15., p.faint));
            let card = row()
                .min_h(unit(if compact { 36. } else { 38. }))
                .px(unit(if compact { 7. } else { 8. }))
                .py(unit(if compact { 5. } else { 6. }))
                .gap(unit(8.))
                .child(handle)
                .child(control);
            cards = cards.child(list.item(card, key, title, p, cx));
        }
        let reset = self.update.clone();
        body = body.when(visible, |d|d.child(line().gap(unit(10.)).justify_between()
            .child(hint(p,tr(zh,"选择侧栏显示的指标；这里只影响显示，不会改变资源采集开关。","Choose which metrics appear in the sidebar. This does not change data collection.")).flex_1().text_size(crate::ui::text(11.)).line_height(crate::ui::text(16.5)))
            .child(p.action_button("reset-metrics").small().h(unit(26.)).px(unit(7.)).rounded(unit(6.)).disabled(!self.enabled)
                .child(line().gap(unit(4.)).text_size(crate::ui::text(11.)).line_height(crate::ui::text(11.)).font_weight(FontWeight::NORMAL).child(icon("manager-app-refresh",13.,p.text)).child(tr(zh,"重置顺序","Reset order")))
                .on_click(cx.listener(move |ws,_,w,cx|reset(ws, ORDER, json!(METRICS.map(|m| m.0)), w, cx)))))
            .child(cards));
        body.child(processes).child(network)
    }
}

#[cfg(test)]
mod tests {
    use super::{moved, toggle};
    use serde_json::json;
    #[test]
    fn reordering_and_disabling_meters_keeps_independent_panels() {
        let order = ["load", "gpu", "cpu"];
        assert_eq!(
            moved(&order, "load", "gpu", true).unwrap(),
            ["gpu", "load", "cpu"]
        );
        assert_eq!(
            moved(&order, "cpu", "load", false).unwrap(),
            ["cpu", "load", "gpu"]
        );
        assert!(moved(&order, "cpu", "missing", true).is_none());
        let values = [json!("cpu"), json!("network"), json!("processes")];
        assert_eq!(
            toggle(&values, &order, false),
            json!(["network", "processes"])
        );
        assert_eq!(
            toggle(&values, &order, true),
            json!(["cpu", "network", "processes", "load", "gpu"])
        );
    }
}
