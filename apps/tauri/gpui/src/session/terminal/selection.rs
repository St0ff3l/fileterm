use super::Terminal;
use crate::Workspace;
use gpui_kit::{ClipboardItem, Context};
use std::ops::Range;

pub(super) type Position = (usize, u16);

#[derive(Clone, Copy)]
pub(super) struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn range(self) -> Option<Range<Position>> {
        (self.head != self.anchor).then(|| self.anchor.min(self.head)..self.anchor.max(self.head))
    }
}

impl Terminal {
    pub(super) fn select_word(&mut self, row: u16, mut col: u16) {
        let s = self.screen();
        let len = s.size().1.get();
        col = col.min(len - 1);
        if col > 0
            && s.cell(row, col)
                .is_some_and(vt100::Cell::is_wide_continuation)
        {
            col -= 1;
        }
        let classify = |index| {
            let text = s.cell(row, index).map(vt100::Cell::contents).unwrap_or("");
            if text.trim().is_empty() {
                0
            } else if text
                .chars()
                .all(|c| c.is_alphanumeric() || "_-./:@~".contains(c))
            {
                1
            } else {
                2
            }
        };
        let class = classify(col);
        let mut left = col;
        let mut right = col + 1;
        while left > 0 {
            let mut prev = left - 1;
            if prev > 0
                && s.cell(row, prev)
                    .is_some_and(vt100::Cell::is_wide_continuation)
            {
                prev -= 1;
            }
            if classify(prev) != class {
                break;
            }
            left = prev;
        }
        while right < len
            && (s
                .cell(row, right)
                .is_some_and(vt100::Cell::is_wide_continuation)
                || classify(right) == class)
        {
            right += 1;
        }
        let line = self.viewport() + usize::from(row);
        self.selection = Some(Selection {
            anchor: (line, left),
            head: (line, right),
        });
    }

    // Read in viewport-sized batches. Scrolling is restored before the next
    // frame, and copying never duplicates the full history buffer.
    pub(super) fn visit_rows(
        &mut self,
        range: Range<usize>,
        mut visit: impl FnMut(&vt100::Screen, usize, u16),
    ) {
        let screen = self.parser.screen_mut();
        let original = screen.scrollback();
        let history = screen.scrollback_len();
        let rows = usize::from(screen.size().0.get());
        let mut index = range.start;
        let end = range.end.min(history + rows);
        while index < end {
            let page = index.min(history);
            screen.set_scrollback(history - page);
            while index < end.min(page + rows) {
                visit(screen, index, (index - page) as u16);
                index += 1;
            }
        }
        screen.set_scrollback(original);
    }

    pub(super) fn selected_text(&mut self) -> Option<String> {
        let range = self.selection?.range()?;
        let mut text = String::new();
        self.visit_rows(range.start.0..range.end.0 + 1, |screen, index, row| {
            let cols = screen.size().1.get();
            let left = if index == range.start.0 {
                range.start.1
            } else {
                0
            };
            let right = if index == range.end.0 {
                range.end.1
            } else {
                cols
            };
            text.push_str(&screen.contents_between(row, left.min(cols), row, right.min(cols)));
            if index < range.end.0 && !screen.row_wrapped(row) {
                text.push('\n');
            }
        });
        (!text.is_empty()).then_some(text)
    }
}

impl Workspace {
    pub(crate) fn terminal_copy(&mut self, cx: &mut Context<Self>) {
        if self.terminal_allowed()
            && let Some(text) = self.active_terminal_mut().and_then(Terminal::selected_text)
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
            anchor: (3, 4),
            head: (0, 1),
        });
        assert_eq!(term.selected_text().as_deref(), Some("bcdefg\nxyz\nlast"));
        assert_eq!(term.screen().scrollback(), 1);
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
}
