use super::*;
use crate::ui::unit;
use std::cmp::Ordering;

pub(super) struct Resize {
    pub id: &'static str,
    start: f32,
    column: usize,
    widths: Vec<f32>,
    width: f32,
}
impl Resize {
    pub fn update(&self, x: f32) -> Vec<f32> {
        let mut next = self.widths.clone();
        let i = self.column;
        let min = (24. / self.width).min(next[i]).min(next[i + 1]);
        let diff = ((x - self.start) / self.width).clamp(min - next[i], next[i + 1] - min);
        next[i] += diff;
        next[i + 1] -= diff;
        next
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
    fn compare(&self, other: &Self, (column, desc): (usize, bool)) -> Ordering {
        let ord = match (self.numbers[column], other.numbers[column]) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (None, Some(_)) => return Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            _ => self.cells[column].cmp(&other.cells[column]),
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
    if let Some(values) = state.columns.get(id) {
        return values.clone();
    }
    if id != "processes" || width < 360. {
        return vec![1. / n as f32; n];
    }
    let pid = (width * 0.14).clamp(68., 88.) / width;
    let user = (width * 0.18).clamp(68., 110.) / width;
    let cpu = (width * 0.18).clamp(68., 136.) / width;
    vec![pid, user, user, cpu, 1. - pid - 2. * user - cpu]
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
            .w(relative(columns[i]))
            .min_w_0()
            .px(unit(10.))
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
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if let Some(state) = ws.sessions.inspector.as_mut() {
                        state.sort[slot] = (i, state.sort[slot] == (i, false));
                        state.scroll[slot].set_offset(Default::default());
                        cx.notify();
                    }
                }));
        }
        if i + 1 < columns.len() {
            let widths = columns.clone();
            let width = grid.width.max(1.);
            cell = cell.child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .h_full()
                    .w(unit(6.))
                    .cursor_col_resize()
                    .hover(move |s| s.bg(p.highlight.opacity(0.28)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, e: &MouseDownEvent, _, cx| {
                            if let Some(state) = ws.sessions.inspector.as_mut() {
                                state.dragging = Some(Resize {
                                    id,
                                    column: i,
                                    widths: widths.clone(),
                                    width,
                                    start: crate::ui::design(e.position.x),
                                });
                                cx.stop_propagation();
                            }
                        }),
                    ),
            );
        }
        header = header.child(cell.test_support());
    }
    header
}

pub(super) fn cell(value: String, width: f32) -> Div {
    div()
        .w(relative(width))
        .flex_shrink_0()
        .min_w_0()
        .px(unit(10.))
        .truncate()
        .child(value)
}
fn cpu_meter(value: String, n: f64, width: f32, p: Palette) -> Div {
    let color = if n >= 85. {
        p.danger
    } else if n >= 60. {
        p.warning
    } else {
        p.success
    };
    row(24.)
        .w(relative(width))
        .px(unit(10.))
        .gap(unit(5.))
        .child(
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
        .child(div().w(unit(38.)).text_right().truncate().child(value))
}
impl Workspace {
    pub(super) fn monitor_grid(&self, mut grid: Grid, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let state = self.sessions.inspector.as_ref().unwrap();
        let id = grid.id;
        let slot = usize::from(id == "network-peers");
        let widths = widths(state, id, grid.headers.len(), grid.width);
        let header = heading(&grid, state, p, Some(slot), cx);
        let sort = state.sort[slot];
        grid.rows.sort_by(|a, b| a.compare(b, sort));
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
                    .justify_center()
                    .text_color(p.muted)
                    .child(grid.empty),
            );
        }
        for (i, record) in grid.rows.into_iter().enumerate() {
            let key = record.key;
            let tip = record.cells.join("   ");
            let mut line = row(24.)
                .id((SharedString::from(format!("{id}-row")), i))
                .w_full()
                .when(i > 0, |d| d.border_t_1().border_color(p.border))
                .when(i % 2 == 1, |d| d.bg(p.section))
                .when(record.selected, |d| d.bg(p.active))
                .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
            if slot == 0 {
                line = line
                    .role(Role::ListBoxOption)
                    .aria_selected(record.selected)
                    .tab_index(0)
                    .cursor_pointer()
                    .when(!record.selected, |d| d.hover(move |s| s.bg(p.hover)))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if let Some(state) = ws.sessions.inspector.as_mut() {
                            state.selected = Some(key.clone());
                            state.scroll[1].set_offset(Default::default());
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }));
            }
            for (j, value) in record.cells.into_iter().enumerate() {
                line = line.child(if id == "processes" && j == 3 {
                    cpu_meter(value, record.numbers[j].unwrap_or_default(), widths[j], p)
                } else {
                    cell(value, widths[j])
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
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(scroll::vertical(body, handle, p)),
            )
    }
}
