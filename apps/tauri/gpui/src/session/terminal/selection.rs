use super::Terminal;
use crate::Workspace;
use gpui_kit::{ClipboardItem, Context};
use std::ops::Range;

// After history reaches capacity its length no longer tells us how many rows moved.
#[derive(Default)]
pub(super) struct Trim {
    normal: usize,
    alternate: usize,
}

impl vt100::Callbacks for Trim {
    fn on_scroll(&mut self, _: vt100::capture::RowContents<'_>, alternate: bool) {
        if alternate {
            self.alternate += 1;
        } else {
            self.normal += 1;
        }
    }
}

pub(super) type Position = (usize, u16);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Selection {
    pub column: bool,
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn range(self) -> Option<Range<Position>> {
        if self.column && self.head.1 == self.anchor.1 {
            return None;
        }
        (self.head != self.anchor).then(|| self.anchor.min(self.head)..self.anchor.max(self.head))
    }
    pub(super) fn columns(self, row: usize, cols: u16) -> Range<u16> {
        let Some(range) = self.range() else {
            return 0..0;
        };
        if row < range.start.0 || row > range.end.0 {
            return 0..0;
        }
        let (left, right) = if self.column {
            (
                self.anchor.1.min(self.head.1),
                self.anchor.1.max(self.head.1),
            )
        } else {
            (
                if row == range.start.0 {
                    range.start.1
                } else {
                    0
                },
                if row == range.end.0 {
                    range.end.1
                } else {
                    cols
                },
            )
        };
        left.min(cols)..right.min(cols)
    }
}

impl Terminal {
    pub(in crate::session) fn set_history_limit(&mut self, limit: usize) {
        let normal = self.parser.screen_mut().set_scrollback_capacity(limit);
        self.trim_selection(Trim {
            normal,
            alternate: 0,
        });
    }

    pub(super) fn trim_selection(&mut self, trim: Trim) {
        let n = if self.screen().alternate_screen() {
            trim.alternate
        } else {
            trim.normal
        };
        if n == 0 {
            return;
        }
        let shift = |(row, col): Position| row.checked_sub(n).map_or((0, 0), |row| (row, col));
        if let Some(s) = &mut self.selection {
            if s.anchor.0.max(s.head.0) < n {
                self.selection = None;
            } else {
                if s.column {
                    s.anchor.0 = s.anchor.0.saturating_sub(n);
                    s.head.0 = s.head.0.saturating_sub(n);
                } else {
                    s.anchor = shift(s.anchor);
                    s.head = shift(s.head);
                }
            }
        }
        if let Some(super::mouse::Drag::Selection {
            seed: Some((origin, _)),
            ..
        }) = &mut self.drag
        {
            origin.anchor = shift(origin.anchor);
            origin.head = shift(origin.head);
        }
        // Keep cached highlights aligned until the debounced search runs.
        if let Some(search) = &mut self.search {
            let lost = search.results.partition_point(|hit| hit.anchor.0 < n);
            search.dirty |= lost > 0;
            search.results.drain(..lost);
            search.current = search.current.saturating_sub(lost);
            for hit in &mut search.results {
                hit.anchor = shift(hit.anchor);
                hit.head = shift(hit.head);
            }
        }
    }

    pub(super) fn select_word(&mut self, row: u16, col: u16) {
        self.select_span(self.viewport() + usize::from(row), Some(col));
    }

    pub(super) fn select_span(&mut self, line: usize, col: Option<u16>) {
        let cols = self.screen().size().1.get();
        let mut start = line;
        let mut end = line;
        let mut wrapped = |i| {
            let mut result = false;
            self.visit_rows(i..i + 1, |s, _, r| result = s.row_wrapped(r));
            result
        };
        while start > 0 && wrapped(start - 1) {
            start -= 1;
        }
        while wrapped(end) {
            end += 1;
        }
        let mut span = Selection {
            column: false,
            anchor: (start, 0),
            head: (end, cols),
        };
        if let Some(col) = col {
            let col = col.min(cols - 1);
            let mut spaces = false;
            self.visit_rows(line..line + 1, |s, _, r| {
                spaces = s
                    .cell(r, col)
                    .is_some_and(|c| !c.is_wide_continuation() && matches!(c.contents(), "" | " "));
            });
            // xterm includes the clicked separator, but stops at adjacent separators.
            self.visit_rows(start..end + 1, |s, i, r| {
                if span.head < (i, 0) {
                    return;
                }
                for x in 0..cols {
                    let Some(cell) = s.cell(r, x) else { continue };
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    let text = cell.contents();
                    if !cell.has_contents() && x == cols - 1 && i < end {
                        continue;
                    }
                    let boundary = if spaces {
                        !matches!(text, "" | " ")
                    } else {
                        " ()[]{}',\"\x60".contains(text)
                    };
                    if boundary {
                        if (i, x) < (line, col) {
                            span.anchor = (i, x + if cell.is_wide() { 2 } else { 1 });
                        } else if (i, x) > (line, col) {
                            span.head = (i, x);
                            break;
                        }
                    }
                }
            });
        }
        self.selection = Some(span);
    }

    // Read in viewport-sized batches. Scrolling is restored before the next
    // frame, and copying never duplicates the full history buffer.
    pub(super) fn visit_rows(
        &mut self,
        range: Range<usize>,
        mut visit: impl FnMut(&vt100::Screen, usize, u16),
    ) {
        self.visit_rows_while(range, |screen, index, row| {
            visit(screen, index, row);
            true
        });
    }

    pub(super) fn visit_rows_while(
        &mut self,
        range: Range<usize>,
        mut visit: impl FnMut(&vt100::Screen, usize, u16) -> bool,
    ) {
        let screen = self.parser.screen_mut();
        let original = screen.scrollback();
        let history = screen.scrollback_len();
        let rows = usize::from(screen.size().0.get());
        let mut index = range.start;
        let end = range.end.min(history + rows);
        'pages: while index < end {
            let page = index.min(history);
            screen.set_scrollback(history - page);
            while index < end.min(page + rows) {
                if !visit(screen, index, (index - page) as u16) {
                    break 'pages;
                }
                index += 1;
            }
        }
        screen.set_scrollback(original);
    }

    pub(super) fn selected_text(&mut self) -> Option<String> {
        let selection = self.selection?;
        let range = selection.range()?;
        let mut text = String::new();
        self.visit_rows(range.start.0..range.end.0 + 1, |screen, index, row| {
            let cols = screen.size().1.get();
            let selected = selection.columns(index, cols);
            let line = screen.contents_between(row, selected.start, row, selected.end);
            // xterm normalizes non-breaking spaces only when exporting the selection.
            if line.contains('\u{a0}') {
                text.push_str(&line.replace('\u{a0}', " "));
            } else {
                text.push_str(&line);
            }
            if index < range.end.0 && (selection.column || !screen.row_wrapped(row)) {
                text.push('\n');
            }
        });
        (!text.is_empty()).then_some(text)
    }
}

impl Workspace {
    pub(crate) fn terminal_copy(&mut self, cx: &mut Context<Self>) {
        if self.terminal_allowed()
            && let Some(text) = self.active_terminal_mut().and_then(|t| {
                t.selected_text()
                    .or_else(|| super::vim::selection(t.screen()))
            })
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn terminal_select_all(&mut self, cx: &mut Context<Self>) {
        if self.terminal_allowed()
            && let Some(term) = self.active_terminal_mut()
        {
            let (rows, cols) = term.screen().size();
            term.selection = Some(Selection {
                column: false,
                anchor: (0, 0),
                head: (
                    term.screen().scrollback_len() + usize::from(rows.get()) - 1,
                    cols.get(),
                ),
            });
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{nonzero, parser};
    use super::Selection;

    #[test]
    fn copy_across_pages_respects_wrap_and_restores_offset() {
        let mut term = parser(100);
        term.resize(nonzero(2), nonzero(5));
        term.process(b"abcdefg\r\nxyz\r\nlast");
        term.scroll(1);
        term.selection = Some(Selection {
            column: false,
            anchor: (3, 4),
            head: (0, 1),
        });
        assert_eq!(term.selected_text().as_deref(), Some("bcdefg\nxyz\nlast"));
        assert_eq!(term.screen().scrollback(), 1);
    }

    #[test]
    fn saturated_history_trims_reversed_selection_without_copying_new_output() {
        let mut term = parser(2);
        term.resize(nonzero(2), nonzero(12));
        term.process(b"zero\r\none\r\ntwo\r\nthree");
        term.selection = Some(Selection {
            column: false,
            anchor: (2, 3),
            head: (1, 1),
        });
        assert_eq!(term.selected_text().as_deref(), Some("ne\ntwo"));
        term.process(b"\r\nfour");
        assert_eq!(term.selected_text().as_deref(), Some("ne\ntwo"));
        term.process(b"\r\nfive");
        assert_eq!(term.selected_text().as_deref(), Some("two"));
        term.process(b"\r\nsix\r\nseven");
        assert!(term.selection.is_none());
    }

    #[test]
    fn clearing_scrollback_keeps_visible_selection_on_its_original_line() {
        let mut term = parser(4);
        term.resize(nonzero(2), nonzero(12));
        term.process(b"zero\r\none\r\ntwo");
        term.select_word(0, 0);
        term.process(b"\x1b[3J");
        assert_eq!(term.selected_text().as_deref(), Some("one"));
    }

    #[test]
    fn live_history_limit_preserves_screen_and_surviving_selection() {
        let mut term = parser(100);
        term.resize(nonzero(2), nonzero(8));
        term.process(b"a\r\nb\r\nc\r\nd\r\ne");
        term.scroll(3);
        term.select_word(1, 0);
        term.set_history_limit(2);
        assert_eq!(term.screen().scrollback(), 2);
        assert_eq!(term.selected_text().as_deref(), Some("b"));
        term.set_history_limit(0);
        assert!(term.selection.is_none());
        assert_eq!(term.screen().contents(), "d\ne");
        term.process(b"\x1b[?1049halt");
        term.set_history_limit(u32::MAX as usize);
        assert_eq!(term.screen().scrollback_capacity(), 0);
        term.process(b"\x1b[?1049l\r\nf");
        assert_eq!(term.screen().scrollback_len(), 1);
        assert_eq!(term.screen().contents(), "e\nf");
    }

    #[test]
    fn wide_wrap_padding_is_not_a_space_or_a_hard_break() {
        for (separator, expected) in [("", "中文a=b!"), ("\r\n", "文a=b!")] {
            let mut term = parser(100);
            term.resize(nonzero(2), nonzero(5));
            term.process("x 中".as_bytes());
            term.process(separator.as_bytes());
            term.process("文a=b! z\r\nlast".as_bytes());
            term.scroll(1);
            term.select_word(0, 1);
            assert_eq!(term.selected_text().as_deref(), Some(expected));
        }
    }

    #[test]
    fn wrapped_spans_cross_history_without_moving_viewport() {
        let mut term = parser(100);
        term.resize(nonzero(2), nonzero(6));
        term.process("x 中文a=b!123 z\r\nlast".as_bytes());
        term.scroll(1);
        let before = term.viewport();
        term.select_word(0, 1);
        assert_eq!(term.selected_text().as_deref(), Some("中文a=b!123"));
        term.select_span(before, None);
        assert_eq!(term.selected_text().as_deref(), Some("x 中文a=b!123 z"));
        assert_eq!(term.viewport(), before);
    }

    #[test]
    fn word_selection_preserves_ideographic_spaces_and_exports_plain_spaces() {
        let mut term = parser(10);
        term.flush_output();
        term.process("x 中\u{a0}文\u{3000}字 y".as_bytes());
        for col in [2, 4, 7, 8, 9] {
            term.select_word(0, col);
            assert_eq!(term.selected_text().as_deref(), Some("中 文\u{3000}字"));
        }
        term.select_word(0, 1);
        assert_eq!(term.selected_text().as_deref(), Some(" "));
        assert_eq!(term.screen().cell(0, 4).unwrap().contents(), "\u{a0}");
    }

    #[test]
    fn word_selection_includes_a_wide_leading_glyph() {
        let mut term = parser(10);
        term.flush_output();
        term.process("中文 test.sh".as_bytes());
        term.select_word(0, 1);
        assert_eq!(term.selected_text().as_deref(), Some("中文"));
        term.select_word(0, 6);
        assert_eq!(term.selected_text().as_deref(), Some("test.sh"));
    }

    #[test]
    fn rectangular_selection_keeps_columns_across_wrap_and_history_trim() {
        let mut term = parser(2);
        term.resize(nonzero(2), nonzero(6));
        term.process("a中文b123456abcdef".as_bytes());
        for (anchor, head) in [((2, 1), (0, 5)), ((0, 5), (2, 1)), ((0, 1), (2, 5))] {
            let selection = Selection {
                anchor,
                head,
                column: true,
            };
            term.selection = Some(selection);
            assert_eq!(selection.columns(1, 6), 1..5);
            assert_eq!(selection.columns(3, 6), 0..0);
            assert_eq!(term.selected_text().as_deref(), Some("中文\n2345\nbcde"));
        }
        term.set_history_limit(0);
        assert_eq!(term.selected_text().as_deref(), Some("2345\nbcde"));
        term.selection.as_mut().unwrap().head.1 = 1;
        assert!(term.selected_text().is_none());
    }
}
