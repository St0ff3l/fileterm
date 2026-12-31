use super::{Position, Screen, Selection};
pub(crate) const HIGHLIGHT_LIMIT: usize = 2000;

#[derive(Clone, Copy)]
pub(crate) enum Seek {
    After(Position),
    Before(Position),
    Through(Position),
    Last,
}

impl Screen {
    // xterm caps decorations, but navigation can select one additional match.
    pub(crate) fn find_with_tail(
        &mut self,
        query: &str,
        seek: Option<Seek>,
        find_regex: bool,
        find_case: bool,
    ) -> Vec<Selection> {
        if query.is_empty() {
            return Vec::new();
        }
        let pattern = if find_regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let Ok(re) = regex::RegexBuilder::new(&pattern)
            .case_insensitive(!find_case)
            .build()
        else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        let (rows, cols) = self.size();
        let end = self.scrollback_len() + usize::from(rows.get());
        let mut text = String::new();
        let mut columns = Vec::new();
        let mut tail = None;
        self.visit_rows_while(0..end, |screen, index, row| {
            for col in 0..cols.get() {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                if cell.has_contents() {
                    text.push_str(cell.contents());
                } else {
                    text.push(' ');
                }
                columns.resize(
                    text.len(),
                    (index, col, col + if cell.is_wide() { 2 } else { 1 }),
                );
            }
            // Join soft wraps only. Each UTF-8 byte maps to the owning terminal cell.
            if screen.row_wrapped(row) && index + 1 < end {
                return true;
            }
            for found in re
                .find_iter(text.trim_end_matches(' '))
                .filter(|m| !m.is_empty())
            {
                let (start, left, _) = columns[found.start()];
                let (end, _, right) = columns[found.end() - 1];
                let hit = Selection {
                    column: false,
                    anchor: (start, left),
                    head: (end, right),
                };
                if hits.len() < HIGHLIGHT_LIMIT {
                    hits.push(hit);
                    if hits.len() == HIGHLIGHT_LIMIT
                        && match seek {
                            None => true,
                            Some(Seek::After(pos)) => hit.anchor > pos,
                            Some(Seek::Before(pos) | Seek::Through(pos)) => hit.anchor >= pos,
                            Some(Seek::Last) => false,
                        }
                    {
                        return false;
                    }
                } else {
                    match seek {
                        Some(Seek::After(pos)) if hit.anchor <= pos => continue,
                        Some(Seek::After(_)) => {
                            tail = Some(hit);
                            return false;
                        }
                        Some(Seek::Before(pos)) if hit.anchor >= pos => return false,
                        Some(Seek::Through(pos)) if hit.anchor > pos => return false,
                        _ => tail = Some(hit),
                    }
                }
            }
            text.clear();
            columns.clear();
            true
        });
        hits.extend(tail);
        hits
    }
}
