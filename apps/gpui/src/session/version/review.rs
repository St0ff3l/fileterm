use super::{Duration, Value, list, string};
use crate::{
    Palette,
    ui::{text, unit},
};
use gpui_kit::{prelude::*, *};

#[derive(PartialEq)]
struct Line {
    sides: [Option<(usize, String)>; 2],
    changed: bool,
}

#[derive(Default, PartialEq)]
pub(super) struct Comparison(Vec<Line>, pub(super) usize, pub(super) usize);
impl Comparison {
    pub(super) fn build(data: &Value) -> Self {
        let old = string(&data["original"]);
        let new = string(&data["modified"]);
        let diff = similar::TextDiff::configure()
            .timeout(Duration::from_millis(300))
            .diff_lines(old, new);
        let mut lines = vec![];
        for op in diff.ops() {
            let changed = op.tag() != similar::DiffTag::Equal;
            let a = op.old_range();
            let b = op.new_range();
            for n in 0..a.len().max(b.len()) {
                let col = |start: usize, end: usize, lines: &[&str]| {
                    let i = start + n;
                    (i < end).then(|| (i + 1, lines[i].trim_end_matches(['\r', '\n']).into()))
                };
                lines.push(Line {
                    sides: [
                        col(a.start, a.end, diff.old_slices()),
                        col(b.start, b.end, diff.new_slices()),
                    ],
                    changed,
                });
            }
        }
        let count = |side: usize| {
            lines
                .iter()
                .filter(|l| l.changed && l.sides[side].is_some())
                .count()
        };
        let (removed, added) = (count(0), count(1));
        Self(lines, removed, added)
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn render(
        self: &std::rc::Rc<Self>,
        p: Palette,
        state: ListState,
        split: bool,
        wrap: bool,
        cx: &App,
    ) -> Div {
        let lines = self.clone();
        div()
            .flex_1()
            .min_h_0()
            .font(crate::ui::mono(cx))
            .text_size(text(12.))
            .line_height(unit(21.))
            .child(
                gpui_kit::list(state, move |i, _, _| {
                    let line = &lines.0[i];
                    div()
                        .flex()
                        .when(!split, |d| d.flex_col())
                        .w_full()
                        .children(line.sides.iter().enumerate().filter_map(|(side, part)| {
                            if !split && (part.is_none() || (!line.changed && side == 0)) {
                                return None;
                            }
                            let color = if side == 0 { p.danger } else { p.success };
                            Some(
                                div()
                                    .flex()
                                    .min_h(unit(21.))
                                    .min_w_0()
                                    .when(split, |d| d.flex_1())
                                    .when(!split, |d| d.w_full())
                                    .border_l_1()
                                    .border_color(p.border)
                                    .when(line.changed && part.is_some(), |d| {
                                        d.bg(color.opacity(0.14))
                                    })
                                    .when_some(part.as_ref(), |d, (n, s)| {
                                        let marker = if !split && line.changed {
                                            if side == 0 { "−" } else { "+" }
                                        } else {
                                            ""
                                        };
                                        d.child(
                                            div()
                                                .flex_none()
                                                .w(unit(54.))
                                                .pr(unit(8.))
                                                .text_right()
                                                .text_color(p.muted)
                                                .child(format!("{marker}{n}")),
                                        )
                                        .child(
                                            div()
                                                .id(("vc-line", i * 2 + side))
                                                .flex_1()
                                                .min_w_0()
                                                .when(!wrap, |d| {
                                                    d.whitespace_nowrap().overflow_x_scroll()
                                                })
                                                .child(s.clone()),
                                        )
                                    }),
                            )
                        }))
                        .into_any_element()
                })
                .size_full(),
            )
    }
}

// Each active lane awaits a parent. Merge lanes end when their parent is already pending.
#[derive(Default)]
pub(super) struct Graph<'a> {
    lanes: Vec<Option<(&'a str, usize)>>,
    next: usize,
}
impl<'a> Graph<'a> {
    fn allocate(&mut self, hash: &'a str) -> usize {
        if let Some(i) = self
            .lanes
            .iter()
            .position(|v| v.is_some_and(|v| v.0 == hash))
        {
            return i;
        }
        let i = self
            .lanes
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.lanes.len());
        if i == self.lanes.len() {
            self.lanes.push(None)
        }
        self.lanes[i] = Some((hash, self.next % 6));
        self.next += 1;
        i
    }
    pub(super) fn row(&mut self, log: &'a Value, p: Palette) -> Div {
        let colors = [p.highlight, p.success, p.purple, p.cyan, p.danger, p.info];
        let hash = string(&log["hash"]);
        let before = self.lanes.clone();
        let lane = self.allocate(hash);
        let color = self.lanes[lane].take().unwrap().1;
        let mut targets = vec![];
        for (n, parent) in list(&log["parents"])
            .iter()
            .filter_map(Value::as_str)
            .enumerate()
        {
            if n == 0 && !self.lanes.iter().any(|v| v.is_some_and(|v| v.0 == parent)) {
                self.lanes[lane] = Some((parent, color));
                targets.push(lane);
            } else {
                targets.push(self.allocate(parent));
            }
        }
        while self.lanes.last() == Some(&None) {
            self.lanes.pop();
        }
        let lanes = self.lanes.len().max(before.len()).max(lane + 1);
        let x = |i: usize| unit(7. + 14. * i as f32);
        let mut graph = div()
            .relative()
            .flex_none()
            .w(unit(lanes as f32 * 14.))
            .h_full();
        for (lower, lanes) in [(false, &before), (true, &self.lanes)] {
            for (i, c) in lanes.iter().enumerate() {
                if let Some((_, id)) = c {
                    graph = graph.child(
                        div()
                            .absolute()
                            .left(x(i))
                            .w(unit(1.5))
                            .h(relative(0.51))
                            .when(lower, |d| d.bottom_0())
                            .when(!lower, |d| d.top_0())
                            .bg(colors[*id]),
                    );
                }
            }
        }
        for target in targets {
            if target != lane {
                graph = graph.child(
                    div()
                        .absolute()
                        .left(x(lane.min(target)))
                        .top(relative(0.5))
                        .h(unit(1.5))
                        .w(unit(14. * lane.abs_diff(target) as f32))
                        .bg(colors[color]),
                );
            }
        }
        graph.child(
            div()
                .absolute()
                .left(x(lane) - unit(3.5))
                .top(relative(0.5))
                .mt(-unit(3.5))
                .size(unit(8.))
                .rounded_full()
                .bg(colors[color]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Comparison, Graph, Palette, list};
    use serde_json::json;
    #[test]
    fn replacements_align_and_extra_lines_leave_the_opposite_column_empty() {
        let c = Comparison::build(&json!({"original":"a\nb\nc\n","modified":"a\nx\ny\nc\n"}));
        assert_eq!(c.0.len(), 4);
        assert_eq!((c.1, c.2), (1, 2));
        assert!(c.0[1].changed);
        assert!(c.0[2].sides[0].is_none());
        assert_eq!(c.0[3].sides[1].as_ref().unwrap().0, 4);
        assert!(!c.0[3].changed);
    }
    #[test]
    fn merge_joins_pending_parent_before_reusing_lane() {
        let logs = json!([{"hash":"m","parents":["a","b"]},{"hash":"a","parents":["b"]},{"hash":"b","parents":[]}]);
        let mut g = Graph::default();
        for (log, expected) in list(&logs).iter().zip([2, 1, 0]) {
            g.row(log, Palette::new("fileterm-dark"));
            assert_eq!(g.lanes.iter().flatten().count(), expected);
        }
    }
}
