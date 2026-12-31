use super::{Duration, Value, string};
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
pub(super) struct Comparison {
    lines: Vec<Line>,
    // Single-column mode shows each deleted block before its replacement.
    inline: Vec<(usize, usize)>,
    pub(super) removed: usize,
    pub(super) added: usize,
}
impl Comparison {
    pub(super) fn build(data: &Value) -> Self {
        let old = string(&data["original"]);
        let new = string(&data["modified"]);
        // Keep the trailing cursor line in the view but exclude it from change counts.
        fn rows(source: &str) -> Vec<&str> {
            source
                .split('\n')
                .map(|s| s.strip_suffix('\r').unwrap_or(s))
                .collect()
        }
        let before = rows(old);
        let after = rows(new);
        let diff = similar::TextDiff::configure()
            .timeout(Duration::from_millis(300))
            .diff_slices(&before, &after);
        let mut lines = vec![];
        let mut inline = vec![];
        for op in diff.ops() {
            let changed = op.tag() != similar::DiffTag::Equal;
            let a = op.old_range();
            let b = op.new_range();
            let start = lines.len();
            if changed {
                inline.extend((0..a.len()).map(|n| (start + n, 0)));
            }
            inline.extend((0..b.len()).map(|n| (start + n, 1)));
            for n in 0..a.len().max(b.len()) {
                let col = |start: usize, end: usize, lines: &[&str]| {
                    let i = start + n;
                    (i < end).then(|| (i + 1, lines[i].into()))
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
        let count = |side: usize, rows: &[&str]| {
            let content = rows.len() - usize::from(rows.last() == Some(&""));
            lines
                .iter()
                .filter(|l| l.changed && l.sides[side].as_ref().is_some_and(|(n, _)| *n <= content))
                .count()
        };
        let (removed, added) = (count(0, &before), count(1, &after));
        Self {
            lines,
            inline,
            removed,
            added,
        }
    }

    pub(super) fn len(&self, split: bool) -> usize {
        if split {
            self.lines.len()
        } else {
            self.inline.len()
        }
    }

    pub(super) fn render(
        self: &std::rc::Rc<Self>,
        p: Palette,
        state: ListState,
        split: bool,
        wrap: bool,
        path: &str,
        cx: &App,
    ) -> Div {
        let lines = self.clone();
        let path = path.to_owned();
        let theme = p.diff_editor;
        let digits = self.lines.len().max(1).ilog10().max(3) + 1;
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .font(crate::ui::mono(cx))
            .text_size(text(13.))
            .line_height(text(20.))
            .text_color(theme.foreground)
            .bg(theme.background)
            .child(
                gpui_kit::list(state, move |i, _, _| {
                    let (row, visible) = if split { (i, 0) } else { lines.inline[i] };
                    let line = &lines.lines[row];
                    div()
                        .flex()
                        .w_full()
                        .when(i == 0, |d| d.pt(unit(12.)))
                        .when(i + 1 == lines.len(split), |d| d.pb(unit(12.)))
                        .children(line.sides.iter().enumerate().filter_map(|(side, part)| {
                            if !split && visible != side {
                                return None;
                            }
                            let color = if side == 0 { p.danger } else { p.success };
                            let marker = if line.changed && part.is_some() {
                                if side == 0 { "−" } else { "+" }
                            } else {
                                ""
                            };
                            let numbers =
                                line.sides.iter().enumerate().filter_map(|(column, cell)| {
                                    if split && column != side {
                                        return None;
                                    }
                                    let number = cell
                                        .as_ref()
                                        .filter(|_| !line.changed || side == column)
                                        .map(|(n, _)| *n);
                                    let gutter = if split && column == 0 { 20. } else { 0. };
                                    Some(
                                        div()
                                            .flex_none()
                                            .w(unit(gutter + digits as f32 * 8.))
                                            .text_right()
                                            .text_color(if number == Some(1) {
                                                theme.active_number
                                            } else {
                                                theme.number
                                            })
                                            .child(
                                                number.map(|n| n.to_string()).unwrap_or_default(),
                                            ),
                                    )
                                });
                            let code = div().flex_1().min_w_0().overflow_hidden();
                            let code = if let Some((_, s)) = part {
                                let highlight = line.changed.then(|| {
                                    let other = line.sides[1 - side]
                                        .as_ref()
                                        .map_or("", |(_, s)| s.as_str());
                                    (
                                        changed_range(s, other),
                                        HighlightStyle {
                                            background_color: Some(color.opacity(56. / 255.)),
                                            ..Default::default()
                                        },
                                    )
                                });
                                code.id(("vc-line", i * 2 + side))
                                    .when(line.changed, |d| d.bg(color.opacity(25. / 255.)))
                                    .when(!wrap, |d| d.whitespace_nowrap().overflow_x_scroll())
                                    .child(crate::file_editor::diff_line(
                                        &path, s, p.dark, highlight,
                                    ))
                                    .into_any_element()
                            } else {
                                code.bg(pattern_slash(p.border, 1., 7.)).into_any_element()
                            };
                            Some(
                                div()
                                    .flex()
                                    .min_h(unit(20.))
                                    .min_w_0()
                                    .when(split, |d| d.flex_1())
                                    .when(!split, |d| d.w_full())
                                    .children(numbers)
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(unit(18.))
                                            .text_color(theme.number)
                                            .child(marker),
                                    )
                                    .child(code),
                            )
                        }))
                        .into_any_element()
                })
                .size_full(),
            )
            .when(split, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(gpui_kit::relative(0.5))
                        .w(unit(1.))
                        .bg(p.border),
                )
            })
    }
}

// Match on scalar boundaries so a partially shared UTF-8 prefix never splits a glyph.
fn changed_range(s: &str, other: &str) -> std::ops::Range<usize> {
    let start: usize = s
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix: usize = s[start..]
        .chars()
        .rev()
        .zip(other[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    start..s.len() - suffix
}

#[cfg(test)]
mod tests {
    use super::Comparison;
    use serde_json::json;
    #[test]
    fn changed_columns_and_trailing_cursor_keep_utf8_boundaries() {
        assert_eq!(super::changed_range("第一行", "第二行"), 3..6);
        assert_eq!(super::changed_range("a", "a!"), 1..1);
        for (old, new, counts) in [
            ("", "a\n", (0, 1)),
            ("a\r\n", "a\n", (0, 0)),
            ("a\n", "", (1, 0)),
            ("a", "a\n", (0, 0)),
        ] {
            let c = Comparison::build(&json!({"original":old,"modified":new}));
            assert_eq!((c.removed, c.added), counts);
        }
    }
    #[test]
    fn inline_diff_shows_the_entire_old_block_then_the_new_block() {
        let c = Comparison::build(&json!({"original":"a\nb\nc\nd","modified":"a\nx\ny\nz\nd"}));
        assert_eq!(c.len(true), 5);
        assert_eq!(c.len(false), 7);
        let text = c
            .inline
            .iter()
            .map(|&(i, side)| c.lines[i].sides[side].as_ref().unwrap().1.as_str())
            .collect::<Vec<_>>();
        assert_eq!(text, ["a", "b", "c", "x", "y", "z", "d"]);
    }
    #[test]
    fn replacements_align_and_extra_lines_leave_the_opposite_column_empty() {
        let c = Comparison::build(&json!({"original":"a\nb\nc\n","modified":"a\nx\ny\nc\n"}));
        assert_eq!(c.lines.len(), 5);
        assert_eq!((c.removed, c.added), (1, 2));
        assert!(c.lines[1].changed);
        assert!(c.lines[2].sides[0].is_none());
        assert_eq!(c.lines[3].sides[1].as_ref().unwrap().0, 4);
        assert!(!c.lines[3].changed);
    }
}
