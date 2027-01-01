use super::*;

fn preserve(found: &str, value: &str) -> String {
    if found.is_empty() || value.is_empty() {
        return value.into();
    }
    let same = |sep| found.contains(sep) && found.split(sep).count() == value.split(sep).count();
    if same('-') != same('_') {
        let sep = if same('-') { '-' } else { '_' };
        return found
            .split(sep)
            .zip(value.split(sep))
            .map(|(a, b)| preserve(a, b))
            .collect::<Vec<_>>()
            .join(&sep.to_string());
    }
    if found.to_uppercase() == found {
        return value.to_uppercase();
    }
    if found.to_lowercase() == found {
        return value.to_lowercase();
    }
    let first = found.chars().next().unwrap();
    let mut chars = value.chars();
    let head = chars.next().unwrap();
    if first.is_uppercase() {
        format!("{}{}", head.to_uppercase(), chars.as_str())
    } else if first.is_lowercase() {
        format!("{}{}", head.to_lowercase(), chars.as_str())
    } else {
        value.into()
    }
}

// Monaco tracks the original selection in UTF-16. GPUI normally creates a cursor
// for every edit, which would make the next keystroke modify every match.
fn tracked_selection(
    text: &str,
    range: Range<usize>,
    edits: &[(Range<usize>, String)],
) -> Range<usize> {
    let at_eol =
        range.is_empty() && (range.end == text.len() || text[range.end..].starts_with('\n'));
    let marker = |pos: usize, stick_left: bool| {
        let mut delta = 0isize;
        for (removed, inserted) in edits {
            if pos < removed.start || (pos == removed.start && (stick_left || !removed.is_empty()))
            {
                break;
            }
            if pos < removed.end || (pos == removed.end && stick_left) {
                let mut units = text[removed.start..pos].encode_utf16().count();
                let mut byte = 0;
                for c in inserted.chars() {
                    if units < c.len_utf16() {
                        break;
                    }
                    units -= c.len_utf16();
                    byte += c.len_utf8();
                }
                return removed.start.saturating_add_signed(delta) + byte;
            }
            delta += inserted.len() as isize - removed.len() as isize;
        }
        pos.saturating_add_signed(delta)
    };
    let start = marker(range.start, at_eol);
    start..marker(range.end, !range.is_empty() || at_eol).max(start)
}

impl Document {
    pub(in crate::file_editor) fn replace_hits(
        &mut self,
        all: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable(cx)
            || self
                .owner
                .upgrade()
                .is_none_or(|ws| ws.read(cx).store.locked)
        {
            return;
        }
        if !self.finding(cx) {
            return;
        }
        // Recompute against current text even if an edit has not painted yet.
        self.input.update(cx, |state, cx| {
            let s = state.search_session();
            state.set_search_query(s.query.clone(), s.case_insensitive, cx)
        });
        self.refresh_matches(cx);
        let state = self.input.read(cx);
        let session = state.search_session();
        if !session.replace_mode || !state.is_replaceable() {
            return;
        }
        let hits = self.search.hits(&self.input, cx);
        if hits.is_empty() {
            return;
        }
        let selected = state.selected_range();
        if !all && !hits.contains(&selected) {
            self.find_next(false, cx);
            return;
        }
        let value = self.search.fields[1].read(cx).value();
        let text = state.value();
        let whole = all && self.search.scope.is_none() && hits.len() >= MATCHES_LIMIT;
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        if whole {
            edits.push((0..0, String::with_capacity(text.len())));
        }
        for (idx, range) in hits.iter().cloned().enumerate() {
            if !all && range != selected {
                continue;
            }
            let Some(found) = text.get(range.clone()) else {
                return;
            };
            let replacement = if session.is_regex() {
                let Some(m) = &self.search.custom else { return };
                let Some(re) = &m.pattern else { return };
                let segment = &m.segments[idx];
                let offset = range.start - segment.start;
                let Ok(Some(caps)) = re.captures_from_pos(&text[segment.clone()], offset) else {
                    return;
                };
                if caps.get(0).map(|m| m.range()) != Some(offset..offset + range.len()) {
                    return;
                }
                expand(&caps, &value, self.search.preserve)
            } else if self.search.preserve {
                preserve(found, &value)
            } else {
                value.to_string()
            };
            if let Some((prev, output)) = edits.last_mut()
                && (whole || prev.end == range.start)
            {
                output.push_str(&text[prev.end..range.start]);
                output.push_str(&replacement);
                prev.end = range.end;
            } else {
                edits.push((range, replacement));
            }
        }
        if whole {
            let (prev, output) = &mut edits[0];
            output.push_str(&text[prev.end..]);
            prev.end = text.len();
        }
        let reversed = state.is_selection_reversed();
        let tracked = all.then(|| tracked_selection(&text, selected, &edits));
        let end = edits[0].0.start + edits[0].1.len();
        self.input.update(cx, |state, cx| {
            // Record the tracked selection on redo, not one insertion cursor per hit.
            state.begin_undo_group();
            state.replace_ranges(edits, w, cx);
            state.set_selected_range_with_direction(
                tracked.unwrap_or(end..end),
                all && reversed,
                cx,
            );
            state.end_undo_group();
        });
        self.refresh_matches(cx);
        if !all {
            self.find_next(false, cx)
        }
        cx.notify();
    }
}

// Monaco treats $0 and $& as the full match and leaves unknown groups literal.
fn expand(caps: &fancy_regex::Captures<'_, str>, pattern: &str, keep: bool) -> String {
    let mut out = String::new();
    let mut dynamic = false;
    let mut case_ops = Vec::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('\\', Some('u' | 'U' | 'l' | 'L')) => case_ops.push(chars.next().unwrap()),
            ('\\', Some('n' | 't' | '\\')) => out.push(match chars.next().unwrap() {
                'n' => '\n',
                't' => '\t',
                _ => '\\',
            }),
            ('$', Some('$')) => {
                chars.next();
                out.push('$')
            }
            ('$', Some('0'..='9' | '&')) => {
                let digit = chars.next().unwrap();
                let mut n = digit.to_digit(10).unwrap_or(0) as usize;
                if n != 0
                    && let Some(d) = chars.peek().and_then(|c| c.to_digit(10))
                    && n * 10 + (d as usize) < caps.len()
                {
                    n = n * 10 + d as usize;
                    chars.next();
                }
                dynamic = true;
                if n >= caps.len() {
                    out.push('$');
                    out.push(digit)
                } else if let Some(m) = caps.get(n) {
                    let mut ops = case_ops.iter().copied().peekable();
                    for c in m.as_str().chars() {
                        match ops.peek() {
                            Some('u' | 'U') => out.extend(c.to_uppercase()),
                            Some('l' | 'L') => out.extend(c.to_lowercase()),
                            _ => out.push(c),
                        }
                        if matches!(ops.peek(), Some('u' | 'l')) {
                            ops.next();
                        }
                    }
                }
                case_ops.clear();
            }
            _ => out.push(c),
        }
    }
    if keep && !dynamic {
        preserve(&caps[0], &out)
    } else {
        out
    }
}
#[cfg(test)]
mod tests {
    use super::{expand, preserve};
    #[test]
    fn marker_affinity_handles_insertions_deletion_and_astral_characters() {
        let insertion = [(1..1, "two".into())];
        assert_eq!(super::tracked_selection("ab", 1..1, &insertion), 4..4);
        assert_eq!(super::tracked_selection("a\n", 1..1, &insertion), 1..1);
        assert_eq!(super::tracked_selection("ab", 0..1, &insertion), 0..1);
        let deletion = [(0..3, String::new()), (4..7, String::new())];
        assert_eq!(super::tracked_selection("猫 猫 ", 4..7, &deletion), 1..1);
        let replacement = [(0..5, "abcd".into())];
        assert_eq!(super::tracked_selection("😀a", 0..4, &replacement), 0..2);
    }
    #[test]
    fn segments_and_captures() {
        assert_eq!(preserve("FOO-Bar", "new-name"), "NEW-Name");
        assert_eq!(preserve("Foo_BAR", "tag_value"), "Tag_VALUE");
        let re = fancy_regex::Regex::new("(a)(b)").unwrap();
        let caps = re.captures("ab").unwrap().unwrap();
        assert_eq!(expand(&caps, r"\u$0 \U$& $1 \u\u$0", false), "Ab AB a AB");
        assert_eq!(
            expand(&caps, "$2$1 $$ $& $0 $12 $9", true),
            "ba $ ab ab a2 $9"
        );
    }
}
