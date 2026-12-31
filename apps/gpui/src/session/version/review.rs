use super::{Duration, Value, string};
use crate::{
    Palette,
    file_editor::DiffSyntax,
    ui::{text, unit},
};
use gpui_kit::{prelude::*, *};
use std::{ops::Range, time::Instant};

#[derive(PartialEq)]
enum Change {
    Equal,
    WholeLine,
    Text(Box<[Vec<Range<usize>>; 2]>),
}

#[derive(PartialEq)]
struct Line {
    sides: [Option<(usize, String)>; 2],
    change: Change,
}

#[derive(Default, PartialEq)]
pub(super) struct Comparison {
    lines: Vec<Line>,
    syntax: [DiffSyntax; 2],
    // Single-column mode shows each deleted block before its replacement.
    inline: Vec<(usize, usize)>,
    pub(super) removed: usize,
    pub(super) added: usize,
}
impl Comparison {
    pub(super) fn build(data: &Value, path: &str) -> Self {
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
        let deadline = Instant::now() + Duration::from_millis(300);
        let diff = similar::TextDiff::configure()
            .deadline(deadline)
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
                let change = if !changed {
                    Change::Equal
                } else if a.is_empty() || b.is_empty() {
                    Change::WholeLine
                } else {
                    let original = before[a.clone()].get(n).copied().unwrap_or("");
                    let modified = after[b.clone()].get(n).copied().unwrap_or("");
                    Change::Text(Box::new(changed_ranges(original, modified, deadline)))
                };
                lines.push(Line {
                    sides: [
                        col(a.start, a.end, diff.old_slices()),
                        col(b.start, b.end, diff.new_slices()),
                    ],
                    change,
                });
            }
        }
        let count = |side: usize, rows: &[&str]| {
            let content = rows.len() - usize::from(rows.last() == Some(&""));
            lines
                .iter()
                .filter(|l| {
                    l.change != Change::Equal
                        && l.sides[side].as_ref().is_some_and(|(n, _)| *n <= content)
                })
                .count()
        };
        let (removed, added) = (count(0, &before), count(1, &after));
        Self {
            lines,
            syntax: [DiffSyntax::new(path, old), DiffSyntax::new(path, new)],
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
        w: &Window,
        cx: &App,
    ) -> Div {
        let lines = self.clone();
        let font = crate::ui::mono(cx);
        let font_size = text(13.).to_pixels(w.rem_size());
        let cell = cx
            .text_system()
            .advance(cx.text_system().resolve_font(&font), font_size, '0')
            .map_or(unit(8.), |size| size.width);
        let theme = p.diff_editor;
        let digits = self.lines.len().max(1).ilog10().max(3) + 1;
        let number_width = (cell * digits as f32).round();
        let dpr = crate::ui::control_dpr(w.scale_factor());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .font(font)
            .font_weight(FontWeight::NORMAL)
            .text_size(text(13.))
            .line_height(text(20.))
            .text_color(theme.foreground)
            .bg(theme.background)
            .child(
                gpui_kit::list(state, move |i, _, _| {
                    let (row, visible) = if split { (i, 0) } else { lines.inline[i] };
                    let line = &lines.lines[row];
                    let changed = line.change != Change::Equal;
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
                            let marker = if changed && part.is_some() {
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
                                        .filter(|_| !changed || side == column)
                                        .map(|(n, _)| *n);
                                    let gutter = if split && column == 0 { 20. } else { 0. };
                                    Some(
                                        div()
                                            .flex_none()
                                            .w(unit(gutter) + number_width)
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
                            let code = div().relative().flex_1().min_w_0().overflow_hidden();
                            let code = if let Some((number, s)) = part {
                                let syntax = &lines.syntax[side];
                                let ranges: &[Range<usize>] = match &line.change {
                                    Change::Text(changes) => &changes[side],
                                    _ => &[],
                                };
                                let accent = color.opacity(56. / 255.);
                                let styled = syntax.line(
                                    *number,
                                    s,
                                    p.dark,
                                    ranges.iter().cloned().map(|r| {
                                        (
                                            r,
                                            HighlightStyle {
                                                background_color: Some(accent),
                                                ..Default::default()
                                            },
                                        )
                                    }),
                                );
                                let layout = styled.layout().clone();
                                // A replacement extending to another line fills the final line break.
                                let fill_end = matches!(line.change, Change::Text(_))
                                    && lines.lines.get(row + 1).is_some_and(|next| {
                                        matches!(next.change, Change::Text(_))
                                            && next.sides[1 - side].is_none()
                                    });
                                let len = s.len();
                                let empty: Vec<_> = ranges
                                    .iter()
                                    .filter(|r| r.is_empty())
                                    .map(|r| r.start)
                                    .collect();
                                code.id(("vc-line", i * 2 + side))
                                    .when(changed, |d| d.bg(color.opacity(25. / 255.)))
                                    .when(line.change == Change::WholeLine, |d| {
                                        d.child(div().absolute().size_full().bg(accent))
                                    })
                                    .when(s.starts_with([' ', '\t']), |d| {
                                        d.child(
                                            div()
                                                .absolute()
                                                .w(unit(1.))
                                                .h_full()
                                                .bg(syntax.indent(p.dark)),
                                        )
                                    })
                                    .when(!wrap, |d| d.whitespace_nowrap().overflow_x_scroll())
                                    .child(styled)
                                    .when(fill_end || !empty.is_empty(), |d| {
                                        d.child(
                                            canvas(
                                                |_, _, _| (),
                                                move |bounds, _, w, _| {
                                                    let height = text(20.).to_pixels(w.rem_size());
                                                    for &offset in &empty {
                                                        if let Some(point) =
                                                            layout.position_for_index(offset)
                                                        {
                                                            w.paint_quad(fill(
                                                                Bounds::new(
                                                                    point,
                                                                    size(unit(3.), height),
                                                                ),
                                                                accent,
                                                            ));
                                                        }
                                                    }
                                                    if fill_end
                                                        && let Some(point) =
                                                            layout.position_for_index(len)
                                                        && point.x < bounds.right()
                                                    {
                                                        w.paint_quad(fill(
                                                            Bounds::new(
                                                                point,
                                                                size(
                                                                    bounds.right() - point.x,
                                                                    height,
                                                                ),
                                                            ),
                                                            accent,
                                                        ));
                                                    }
                                                },
                                            )
                                            .absolute()
                                            .size_full(),
                                        )
                                    })
                                    .into_any_element()
                            } else {
                                // Monaco's diagonal fill repeats every 8 CSS pixels. GPUI's shader uses device pixels.
                                code.bg(pattern_slash(p.border, 2. * dpr, 6. * dpr))
                                    .into_any_element()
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
                        .ml(-unit(6.))
                        .w(unit(7.))
                        .border_r_1()
                        .border_color(p.border)
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(black().opacity(0.), 0.),
                            linear_color_stop(
                                black().opacity(if p.dark { 0.56 } else { 0.10 }),
                                1.,
                            ),
                        )),
                )
            })
    }
}

// Compute inner decorations once on the comparison worker, under the same deadline as the outer diff.
fn changed_ranges(a: &str, b: &str, deadline: Instant) -> [Vec<Range<usize>>; 2] {
    let start: usize = a
        .chars()
        .zip(b.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix: usize = a[start..]
        .chars()
        .rev()
        .zip(b[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let [old, new] = [a, b].map(|s| &s[start..s.len() - suffix]);
    if old.len() + new.len() > 65536 || Instant::now() >= deadline {
        return [old, new].map(|s| std::iter::once(start..start + s.len()).collect());
    }
    let diff = similar::TextDiff::configure()
        .deadline(deadline)
        .diff_chars(old, new);
    let mut edits: [Vec<Range<usize>>; 2] = Default::default();
    let mut offsets = [start; 2];
    for op in diff.ops() {
        let (tag, left, right) = op.as_tag_tuple();
        let spans = [&diff.old_slices()[left], &diff.new_slices()[right]];
        for side in 0..2 {
            let before = offsets[side];
            offsets[side] += spans[side].iter().map(|s| s.len()).sum::<usize>();
            if tag != similar::DiffTag::Equal {
                edits[side].push(before..offsets[side]);
            }
        }
    }
    extend_words(a, b, &mut edits);
    edits
}

// Monaco's advanced diff expands an ASCII word when less than 2/3 of it is
// shared, e.g. 30 → 60. Restrict the scans to the neighboring equal spans.
fn extend_words(a: &str, b: &str, edits: &mut [Vec<Range<usize>>; 2]) {
    let mut previous = 0;
    for i in 0..edits[0].len() {
        let [old, new] = edits;
        let next = old.get(i + 1).map_or(a.len(), |r| r.start);
        let before = &a.as_bytes()[previous..old[i].start];
        let after = &a.as_bytes()[old[i].end..next];
        previous = old[i].end;
        if !a.as_bytes()[old[i].clone()]
            .iter()
            .chain(&b.as_bytes()[new[i].clone()])
            .all(u8::is_ascii_alphanumeric)
        {
            continue;
        }
        let prefix = before
            .iter()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric())
            .count();
        let suffix = after
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .count();
        if old[i].len() + new[i].len() > prefix + suffix {
            for range in [&mut old[i], &mut new[i]] {
                range.start -= prefix;
                range.end += suffix;
            }
            previous += suffix;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Comparison};
    use serde_json::json;
    #[test]
    fn changed_columns_and_trailing_cursor_keep_utf8_boundaries() {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        assert_eq!(
            super::changed_ranges("第一行", "第二行", deadline)[0][0],
            3..6
        );
        assert_eq!(super::changed_ranges("a", "a!", deadline)[0][0], 1..1);
        assert_eq!(
            super::changed_ranges("30 中间 3", "60 中间 4", deadline)[0],
            [0..2, 10..11]
        );
        assert_eq!(super::changed_ranges("301", "601", deadline)[0][0], 0..1);
        for (old, new, counts) in [
            ("", "a\n", (0, 1)),
            ("a\r\n", "a\n", (0, 0)),
            ("a\n", "", (1, 0)),
            ("a", "a\n", (0, 0)),
        ] {
            let c = Comparison::build(&json!({"original":old,"modified":new}), "file.rs");
            assert_eq!((c.removed, c.added), counts);
        }
    }
    #[test]
    fn inline_diff_shows_the_entire_old_block_then_the_new_block() {
        let c = Comparison::build(
            &json!({"original":"a\nb\nc\nd","modified":"a\nx\ny\nz\nd"}),
            "file.rs",
        );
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
        let c = Comparison::build(
            &json!({"original":"a\nb\nc\n","modified":"a\nx\ny\nc\n"}),
            "file.rs",
        );
        assert_eq!(c.lines.len(), 5);
        assert_eq!((c.removed, c.added), (1, 2));
        assert!(matches!(c.lines[1].change, Change::Text(_)));
        assert!(c.lines[2].sides[0].is_none());
        assert_eq!(c.lines[3].sides[1].as_ref().unwrap().0, 4);
        assert!(matches!(c.lines[3].change, Change::Equal));
    }
}
