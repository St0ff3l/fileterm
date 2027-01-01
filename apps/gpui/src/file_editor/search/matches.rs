use super::*;
use fancy_regex::{Regex, RegexBuilder};

#[derive(Default)]
pub(super) struct Matches {
    pub(super) ranges: Rc<Vec<Range<usize>>>,
    // Capture expansion must use the same clipped text as the original search.
    pub(super) segments: Vec<Range<usize>>,
    pub(super) error: Option<String>,
    pub(super) pattern: Option<Regex>,
    pub(super) fills: Option<RangeDecorationCollection>,
}

fn multiline(query: &str) -> bool {
    let mut chars = query.chars();
    while let Some(c) = chars.next() {
        if c == '\n' || (c == '\\' && matches!(chars.next(), Some('n' | 'r' | 'W'))) {
            return true;
        }
    }
    false
}

fn whole(text: &str, range: Range<usize>) -> bool {
    let separator = |c: char| c.is_whitespace() || (c.is_ascii_punctuation() && c != '_');
    let matched = &text[range.clone()];
    (text[..range.start]
        .chars()
        .next_back()
        .is_none_or(separator)
        || matched.starts_with(separator))
        && (text[range.end..].chars().next().is_none_or(separator) || matched.ends_with(separator))
}

impl Matches {
    fn collect(&mut self, text: &str, mut scopes: Vec<Range<usize>>, lines: bool, words: bool) {
        let Some(pattern) = &self.pattern else { return };
        scopes.sort_unstable_by_key(|r| r.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for scope in scopes {
            if let Some(last) = merged.last_mut()
                && scope.start <= last.end
            {
                last.end = last.end.max(scope.end);
            } else {
                merged.push(scope)
            }
        }
        let mut hits = vec![];
        for scope in merged {
            let Some(slice) = text.get(scope.clone()) else {
                continue;
            };
            let mut offset = scope.start;
            for segment in slice.splitn(if lines { usize::MAX } else { 1 }, '\n') {
                // Monaco allows an empty hit immediately after a nonempty hit, except at EOF.
                let mut next = 0;
                loop {
                    let m = match pattern.find_from_pos(segment, next) {
                        Ok(Some(m)) => m,
                        Ok(None) => break,
                        Err(error) => {
                            // A partial result must never be available to Replace All.
                            self.error = Some(error.to_string());
                            self.segments.clear();
                            return;
                        }
                    };
                    if !words || whole(segment, m.range()) {
                        hits.push(offset + m.start()..offset + m.end());
                        self.segments.push(offset..offset + segment.len());
                    }
                    next = m.end();
                    if next == segment.len() {
                        break;
                    }
                    if m.start() == next {
                        next += segment[next..].chars().next().unwrap().len_utf8();
                    }
                }
                offset += segment.len() + 1;
            }
        }
        self.ranges = Rc::new(hits);
    }
}

impl Document {
    pub(in crate::file_editor) fn finding(&self, cx: &App) -> bool {
        self.search.custom.is_some() || self.input.read(cx).search_session().is_active()
    }
    pub(in crate::file_editor) fn refresh_matches(&mut self, cx: &mut Context<Self>) {
        if !self.finding(cx) {
            return;
        }
        if let Some(old) = self.search.custom.take()
            && let Some(fills) = old.fills
        {
            fills.dispose(cx)
        }
        let state = self.input.read(cx);
        let s = state.search_session();
        if self.search.scope.is_none() && !s.is_regex() {
            if !s.is_active() {
                let value = s.query.clone();
                self.input.update(cx, |s, cx| {
                    s.set_search_query(value, s.search_session().case_insensitive, cx)
                });
            }
            return;
        }
        let mut matches = Matches::default();
        if !s.query.is_empty() {
            let text = state.value();
            let scopes = self
                .search
                .scope
                .as_ref()
                .map(|scope| scope.get_ranges(cx))
                .unwrap_or_else(|| std::iter::once(0..text.len()).collect());
            let query = if s.is_regex() {
                ecma::translate(&s.query)
            } else {
                Ok(regex::escape(&s.query))
            };
            let lines = if s.is_regex() {
                !multiline(&s.query)
            } else {
                !s.query.contains('\n')
            };
            let compiled = query.and_then(|query| {
                RegexBuilder::new(&query)
                    .case_insensitive(s.case_insensitive)
                    .multi_line(!lines)
                    .build()
                    .map_err(|error| {
                        use fancy_regex::{CompileError, Error, ParseError};
                        match error {
                            Error::ParseError(_, ParseError::InvalidClass) => {
                                "Unterminated character class".into()
                            }
                            Error::ParseError(_, ParseError::UnclosedOpenParen) => {
                                "Unterminated group".into()
                            }
                            Error::CompileError(ref reason)
                                if matches!(**reason, CompileError::InvalidBackref(_)) =>
                            {
                                "Invalid escape".into()
                            }
                            other => other.to_string(),
                        }
                    })
            });
            match compiled {
                Ok(pattern) => matches.pattern = Some(pattern),
                Err(message) => {
                    matches.error = Some(format!(
                        "Invalid regular expression: /{}/gu: {message}",
                        s.query
                    ))
                }
            }
            matches.collect(&text, scopes, lines, s.is_whole_word());
        }
        // GPUI's native search paints all document matches and drops empty ones.
        self.input.update(cx, |state, cx| {
            if state.search_session().is_active() {
                state.close_search(cx)
            }
            let marks: Vec<_> = matches
                .ranges
                .iter()
                .take(MATCHES_LIMIT)
                .filter(|r| !r.is_empty())
                .map(|r| {
                    RangeDecoration::new(r.clone())
                        .with_style(RangeDecorationStyle::Fill)
                        .with_color(rgba(0xea5c0055).into())
                })
                .collect();
            if !marks.is_empty() {
                matches.fills = Some(state.create_range_decorations_collection(marks, cx))
            }
        });
        self.search.custom = Some(matches);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Matches, Regex, multiline};
    #[test]
    fn aborted_search_never_exposes_partial_matches() {
        let mut m = Matches {
            pattern: Some(
                fancy_regex::RegexBuilder::new("ok|(x+x+)+(?>y)")
                    .backtrack_limit(1)
                    .build()
                    .unwrap(),
            ),
            ..Default::default()
        };
        let text = "ok\nxxxxxxxxxxy";
        m.collect(text, std::iter::once(0..text.len()).collect(), true, false);
        assert!(m.error.is_some());
        assert!(m.ranges.is_empty() && m.segments.is_empty());
    }
    #[test]
    fn all_hits_remain_available_past_the_decoration_limit() {
        let mut m = Matches {
            pattern: Some(Regex::new("猫").unwrap()),
            ..Default::default()
        };
        let text = "猫".repeat(super::MATCHES_LIMIT + 2);
        m.collect(&text, std::iter::once(0..text.len()).collect(), true, false);
        assert_eq!(m.ranges.len(), super::MATCHES_LIMIT + 2);
        assert_eq!(m.ranges.last().unwrap().end, text.len());
    }
    #[test]
    fn adjacent_empty_hits_advance_by_code_point_and_stop_at_segment_end() {
        let mut m = Matches {
            pattern: Some(Regex::new("a*").unwrap()),
            ..Default::default()
        };
        m.collect("a🔥a", std::iter::once(0..6).collect(), true, false);
        assert_eq!(*m.ranges, [0..1, 1..1, 5..6]);
    }
    #[test]
    fn scopes_clip_anchors_and_keep_empty_hits() {
        let mut m = Matches {
            pattern: Some(Regex::new("^|$").unwrap()),
            ..Default::default()
        };
        m.collect("x中y\nabc!", vec![7..9, 1..4], true, false);
        assert_eq!(*m.ranges, [1..1, 4..4, 7..7, 9..9]);
        assert!(multiline(r"a\nb"));
        assert!(!multiline(r"a\\nb"));
    }
}
