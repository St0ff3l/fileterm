use super::Screen;
use std::ops::Range;
pub(crate) type Position = (usize, u16);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Selection {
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
    pub(crate) fn columns(self, row: usize, cols: u16) -> Range<u16> {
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

impl Screen {
    pub(crate) fn visit_rows_while(
        &mut self,
        range: Range<usize>,
        mut visit: impl FnMut(&Screen, usize, u16) -> bool,
    ) {
        let screen = self;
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
}
