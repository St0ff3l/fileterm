use super::*;
use crate::ui::unit;
use std::cmp::Ordering;

type Layout = HashMap<&'static str, Columns>;

pub(super) fn load_columns(ws: &Workspace, id: &str, page: MonitorPage, cx: &App) -> Layout {
    let profile = ws.sessions.snapshot["sessions"][id]["profileId"]
        .as_str()
        .unwrap_or_default();
    let tables: &[(&str, usize)] = match page {
        MonitorPage::Processes => &[("processes", 5)],
        MonitorPage::Network => &[("network-sockets", 9), ("network-peers", 5)],
        MonitorPage::System => &[
            ("system-cpu", 5),
            ("system-gpu", 8),
            ("system-cpu-usage", 8),
            ("system-memory", 4),
            ("system-swap", 4),
            ("system-network-interfaces", 5),
            ("system-filesystems", 5),
        ],
    };
    tables
        .iter()
        .map(|&(key, count)| (key, Columns::load(ws, profile, key, count, cx)))
        .collect()
}

pub(super) struct Resize {
    id: &'static str,
    start: f32,
    column: usize,
    widths: Vec<f32>,
}
impl Resize {
    pub fn update(&self, columns: &mut Layout, x: f32) {
        if let Some(layout) = columns.get_mut(self.id) {
            layout.resize(&self.widths, self.column, x - self.start);
        }
    }
}

impl Workspace {
    pub(super) fn commit_monitor_column(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.sessions.inspector.as_mut() else {
            return;
        };
        if let Some(resize) = state.dragging.take()
            && self.sessions.active.as_ref() == Some(&state.host)
            && let Some(profile) =
                self.sessions.snapshot["sessions"][&state.host]["profileId"].as_str()
            && let Some(layout) = state.columns.get_mut(resize.id)
        {
            layout.commit(&self.store, profile);
        }
        cx.notify();
    }
    pub(super) fn finish_monitor_drag(
        &mut self,
        e: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(state) = self.sessions.inspector.as_mut()
            && let Some(resize) = &state.dragging
        {
            resize.update(&mut state.columns, crate::ui::design(e.position.x));
            self.commit_monitor_column(cx);
        }
    }

    fn sort_monitor_column(&mut self, slot: usize, i: usize, cx: &mut Context<Self>) {
        if let Some(state) = self.sessions.inspector.as_mut() {
            state.sort[slot] = (i, state.sort[slot] == (i, false));
            cx.notify();
        }
    }
}
pub(super) struct Record {
    key: String,
    cells: Vec<String>,
    pub numbers: Vec<Option<f64>>,
    selected: bool,
}
impl Record {
    pub fn new(key: String, cells: Vec<String>, selected: bool) -> Self {
        let numbers = cells.iter().map(|s| s.parse::<f64>().ok()).collect();
        Self {
            key,
            cells,
            numbers,
            selected,
        }
    }
    fn compare(&self, other: &Self, (column, desc): (usize, bool), processes: bool) -> Ordering {
        if processes && matches!(column, 1 | 4) {
            let (left, right) = (&self.cells[column], &other.cells[column]);
            if column == 1 && (left.is_empty() || right.is_empty()) {
                return left.is_empty().cmp(&right.is_empty());
            }
            let order = crate::manager::natural_order(left, right);
            return if desc { order.reverse() } else { order };
        }
        let ord = match (self.numbers[column], other.numbers[column]) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (None, Some(_)) => return Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            _ => crate::manager::natural_order(&self.cells[column], &other.cells[column]),
        };
        if desc { ord.reverse() } else { ord }
    }
}
pub(super) struct Grid {
    pub id: &'static str,
    pub headers: Vec<&'static str>,
    pub rows: Vec<Record>,
    pub empty: &'static str,
    pub width: f32,
}

pub(super) fn widths(state: &Inspector, id: &'static str, n: usize, width: f32) -> Vec<f32> {
    if let Some(values) = state
        .columns
        .get(id)
        .and_then(|c| c.values.as_ref())
        .filter(|v| v.len() == n)
    {
        return values.clone();
    }
    if matches!(id, "network-sockets" | "network-peers") {
        return vec![(width / n as f32).max(110.); n];
    }
    if id != "processes" {
        return vec![(width / n as f32).max(50.); n];
    }
    let width = width.max(360.);
    let pid = (width * 0.14).clamp(68., 88.);
    let user = (width * 0.18).clamp(68., 110.);
    let cpu = (width * 0.18).clamp(68., 136.);
    vec![
        pid,
        user,
        user,
        cpu,
        (width - pid - 2. * user - cpu).max(50.),
    ]
}

pub(super) fn heading(
    grid: &Grid,
    state: &Inspector,
    p: Palette,
    sort: Option<usize>,
    cx: &mut Context<Workspace>,
) -> Div {
    let id = grid.id;
    let columns = widths(state, id, grid.headers.len(), grid.width);
    let mut header = row(24.)
        .w_full()
        .bg(if p.dark { p.bg } else { p.hover })
        .border_b_1()
        .border_color(p.border)
        .text_color(p.muted)
        .font_family(MONO)
        .text_size(crate::ui::text(10.))
        .font_weight(FontWeight::MEDIUM);
    for (i, &title) in grid.headers.iter().enumerate() {
        let mut cell = row(24.)
            .id((id, i))
            .relative()
            .w(unit(columns[i]))
            .flex_shrink_0()
            .min_w_0()
            .px(unit(if id == "processes" && grid.width < 550. {
                5.
            } else {
                10.
            }))
            .gap(unit(5.))
            .child(div().min_w_0().truncate().child(title));
        if let Some(slot) = sort {
            let (field, desc) = state.sort[slot];
            cell = cell
                .role(Role::Button)
                .tab_index(0)
                .cursor_pointer()
                .aria_label(title)
                .when(field == i, |d| {
                    d.text_color(p.text).child(icon(
                        if desc {
                            "app-arrow-down"
                        } else {
                            "app-arrow-up"
                        },
                        11.,
                        p.faint,
                    ))
                })
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if !gpui_kit::base::TextSelection::has_selection(w, cx) {
                        ws.sort_monitor_column(slot, i, cx)
                    }
                }))
                .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        ws.sort_monitor_column(slot, i, cx);
                        w.prevent_default();
                        cx.stop_propagation();
                    }
                }));
        }
        if i + 1 < columns.len() {
            let widths = columns.clone();
            let by_key = columns.clone();
            cell = cell.child(
                div()
                    .id((SharedString::from(format!("{id}-resize")), i))
                    .role(Role::Splitter)
                    .aria_label(title)
                    .track_focus(&state.columns[id].handles[i])
                    .focus_visible(move |s| s.bg(p.focus_ring))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                        let sign = match e.keystroke.key.as_str() {
                            "left" => -1.,
                            "right" => 1.,
                            _ => return,
                        };
                        if let Some(state) = ws.sessions.inspector.as_mut() {
                            let resize = Resize {
                                id,
                                column: i,
                                widths: by_key.clone(),
                                start: 0.,
                            };
                            resize.update(
                                &mut state.columns,
                                sign * if e.keystroke.modifiers.shift {
                                    20.
                                } else {
                                    10.
                                },
                            );
                            state.dragging = Some(resize);
                            ws.commit_monitor_column(cx);
                        }
                        w.prevent_default();
                        cx.stop_propagation();
                    }))
                    .absolute()
                    .right_0()
                    .top_0()
                    .h_full()
                    .w(unit(6.))
                    .cursor_col_resize()
                    .hover(move |s| s.bg(p.highlight.opacity(0.28)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, e: &MouseDownEvent, w, cx| {
                            if let Some(state) = ws.sessions.inspector.as_mut()
                                && let Some(layout) = state.columns.get(id)
                            {
                                layout.handles[i].focus(w, cx);
                                state.dragging = Some(Resize {
                                    id,
                                    column: i,
                                    widths: widths.clone(),
                                    start: crate::ui::design(e.position.x),
                                });
                                cx.stop_propagation();
                            }
                        }),
                    )
                    .test_support(),
            );
        }
        header = header.child(cell.test_support());
    }
    header
}

pub(super) fn cell(value: String, width: f32) -> Div {
    div()
        .w(unit(width))
        .flex_shrink_0()
        .min_w_0()
        .px(unit(10.))
        .truncate()
        .child(value)
}
fn cpu_meter(value: String, n: f64, width: f32, pad: f32, p: Palette) -> Div {
    let color = if n >= 85. {
        p.danger
    } else if n >= 60. {
        p.warning
    } else {
        p.success
    };
    row(24.)
        .w(unit(width))
        .px(unit(pad))
        .justify_end()
        .when(width - 2. * pad >= 66., |d| {
            d.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .rounded_full()
                    .overflow_hidden()
                    .h(unit(4.))
                    .bg(p.text.opacity(0.1))
                    .when(n > 0., |d| {
                        d.child(
                            div()
                                .h_full()
                                .w(relative((n / 100.).min(1.) as f32))
                                .min_w(unit(3.))
                                .bg(color),
                        )
                    }),
            )
        })
        .child(div().w(unit(46.)).text_right().truncate().child(value))
}
impl Workspace {
    pub(super) fn monitor_grid(&self, mut grid: Grid, w: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let state = self.sessions.inspector.as_ref().unwrap();
        let id = grid.id;
        let slot = usize::from(id == "network-peers");
        let widths = widths(state, id, grid.headers.len(), grid.width);
        let header = heading(&grid, state, p, Some(slot), cx);
        let sort = state.sort[slot];
        grid.rows
            .sort_by(|a, b| a.compare(b, sort, id == "processes"));
        let handle = &state.scroll[slot];
        let mut body = div()
            .id(format!("{id}-data"))
            .size_full()
            .track_scroll(handle)
            .overflow_y_scroll()
            .on_click(cx.listener(|ws, _, _, cx| {
                if let Some(state) = ws.sessions.inspector.as_mut() {
                    state.selected = None;
                    cx.notify();
                }
            }));
        if grid.rows.is_empty() {
            body = body.child(
                row(72.)
                    .id(format!("{id}-empty"))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .justify_center()
                    .text_color(p.muted)
                    .child(grid.empty),
            );
        }
        let hidden = match (
            self.store.preferences["maskConnectionAddresses"] == true,
            id,
        ) {
            (true, "network-sockets") => Some(3),
            (true, "network-peers") => Some(0),
            _ => None,
        };
        for (i, record) in grid.rows.into_iter().enumerate() {
            let key = record.key;
            let mut line = row(24.)
                .id((SharedString::from(format!("{id}-row")), i))
                .w_full()
                .when(i > 0, |d| d.border_t_1().border_color(p.border))
                .when(i % 2 == 1, |d| d.bg(p.section))
                .when(record.selected, |d| d.bg(p.active));
            if slot == 0 {
                let select = move |ws: &mut Workspace, cx: &mut Context<Workspace>| {
                    if let Some(state) = ws.sessions.inspector.as_mut() {
                        state.selected = Some(key.clone());
                        state.scroll[1].set_offset(Default::default());
                        cx.notify();
                    }
                    cx.stop_propagation();
                };
                let keyboard = select.clone();
                line = line
                    .role(Role::ListBoxOption)
                    .aria_selected(record.selected)
                    .cursor_pointer()
                    .when(!record.selected, |d| d.hover(move |s| s.bg(p.hover)))
                    .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            w.prevent_default();
                            keyboard(ws, cx);
                        }
                    }))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if gpui_kit::base::TextSelection::has_selection(w, cx) {
                            cx.stop_propagation();
                        } else {
                            select(ws, cx)
                        }
                    }));
            } else {
                // Clicking a peer is not a click on the surrounding blank region.
                line = line.on_click(|_, _, cx| cx.stop_propagation());
            }
            let pad = if id == "processes" && grid.width < 550. {
                5.
            } else {
                10.
            };
            for (j, value) in record.cells.into_iter().enumerate() {
                if (id == "processes" && j == 0) || (id == "network-sockets" && j == 4) {
                    line = line.child(
                        row(23.)
                            .id((SharedString::from(format!("{id}-select")), i))
                            .test_support()
                            .w(unit(widths[j]))
                            .px(unit(pad))
                            .role(Role::Button)
                            .tab_index(0)
                            .aria_selected(record.selected)
                            .focus_visible(move |s| s.border_2().border_color(p.outline))
                            .child(
                                div()
                                    .truncate()
                                    .child(gpui_kit::base::SelectableText::new("key-text", value)),
                            ),
                    );
                    continue;
                }
                line = line.child(if id == "processes" && j == 3 {
                    cpu_meter(
                        value,
                        record.numbers[j].unwrap_or_default(),
                        widths[j],
                        pad,
                        p,
                    )
                    .into_any_element()
                } else if Some(j) == hidden {
                    div()
                        .w(unit(widths[j]))
                        .flex_shrink_0()
                        .min_w_0()
                        .px(unit(10.))
                        .truncate()
                        .child(Address::new("socket-address", value, true, p))
                        .into_any_element()
                } else {
                    let display = if id == "processes" && value.is_empty() {
                        "—".into()
                    } else {
                        value
                    };
                    let clipped = !display.is_empty()
                        && display != "-"
                        && crate::session::caption_width(&display, true, w)
                            > unit(widths[j] - 2. * pad + 1.);
                    div()
                        .id(("metric", j))
                        .w(unit(widths[j]))
                        .flex_shrink_0()
                        .min_w_0()
                        .px(unit(pad))
                        .truncate()
                        .child(gpui_kit::base::SelectableText::new(
                            "value",
                            display.clone(),
                        ))
                        .when(clipped, |d| {
                            d.tooltip(move |w, cx| crate::ui::compact_tip(display.clone(), w, cx))
                        })
                        .into_any_element()
                });
            }
            body = body.child(line.test_support());
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(unit(100.))
            .overflow_hidden()
            .font_family(MONO)
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(13.))
            .bg(p.panel)
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .child(
                div()
                    .id(format!("{id}-scroll-x"))
                    .size_full()
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .w(unit(widths.iter().sum::<f32>().max(grid.width)))
                            .child(header)
                            .child(
                                div()
                                    .id(format!("{id}-body"))
                                    .test_support()
                                    .flex_1()
                                    .min_h_0()
                                    .child(scroll::table(body, handle, p, unit(24.))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Ordering, Record};
    #[test]
    fn peer_addresses_compare_numeric_octets() {
        let row = |ip: &str| Record::new(ip.into(), vec![ip.into()], false);
        assert_eq!(
            row("192.0.2.9").compare(&row("192.0.2.10"), (0, false), false),
            Ordering::Less
        );
    }

    #[test]
    fn process_user_sort_keeps_missing_values_last() {
        let row = |name: &str| Record::new("1".into(), vec!["1".into(), name.into()], false);
        for desc in [false, true] {
            assert_eq!(
                row("").compare(&row("root"), (1, desc), true),
                Ordering::Greater
            );
            assert_eq!(
                row("user2")
                    .compare(&row("user10"), (1, desc), true)
                    .is_gt(),
                desc
            );
        }
    }
}
