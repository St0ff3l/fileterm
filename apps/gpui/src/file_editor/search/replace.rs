use super::*;
use regex::RegexBuilder;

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
        if !self.input.read(cx).search_session().is_active() {
            return;
        }
        // Recompute against current text even if an edit has not painted yet.
        self.input.update(cx, |state, cx| {
            let s = state.search_session();
            state.set_search_query(s.query.clone(), s.case_insensitive, cx)
        });
        let state = self.input.read(cx);
        let session = state.search_session();
        if !session.replace_mode || !state.is_replaceable() || session.matcher.is_invalid() {
            return;
        }
        let mut hits = self.search.hits(&self.input, cx);
        if hits.is_empty() {
            return;
        }
        if !all {
            let selected = state.selected_range();
            if !hits.contains(&selected) {
                self.find_next(false, cx);
                return;
            }
            hits = Rc::new(vec![selected]);
        }
        let value = self.search.fields[1].read(cx).value();
        let pattern = if session.is_regex() {
            let mut query = session.query.clone();
            if session.is_whole_word() {
                query = format!(r"\b{{start-half}}(?:{query})\b{{end-half}}")
            }
            let Ok(regex) = RegexBuilder::new(&query)
                .case_insensitive(session.case_insensitive)
                .multi_line(true)
                .crlf(true)
                .build()
            else {
                return;
            };
            Some(regex)
        } else {
            None
        };
        let text = state.value();
        let mut edits = Vec::with_capacity(hits.len());
        for range in hits.iter().cloned() {
            let Some(found) = text.get(range.clone()) else {
                return;
            };
            let replacement = if let Some(re) = &pattern {
                let Some(caps) = re.captures_at(&text, range.start) else {
                    return;
                };
                if caps.get(0).map(|m| m.range()) != Some(range.clone()) {
                    return;
                }
                expand(&caps, &value, self.search.preserve)
            } else if self.search.preserve {
                preserve(found, &value)
            } else {
                value.to_string()
            };
            edits.push((range, replacement));
        }
        let end = edits[0].0.start + edits[0].1.len();
        self.input.update(cx, |state, cx| {
            state.replace_ranges(edits, w, cx);
            if !all {
                state.set_selected_range(end..end, cx)
            }
        });
        if !all {
            self.find_next(false, cx)
        }
        cx.notify();
    }
}

// Monaco treats $0 and $& as the full match and leaves unknown groups literal.
fn expand(caps: &regex::Captures<'_>, pattern: &str, keep: bool) -> String {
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
    fn segments_and_captures() {
        assert_eq!(preserve("FOO-Bar", "new-name"), "NEW-Name");
        assert_eq!(preserve("Foo_BAR", "tag_value"), "Tag_VALUE");
        let re = regex::Regex::new("(a)(b)").unwrap();
        let caps = re.captures("ab").unwrap();
        assert_eq!(expand(&caps, r"\u$0 \U$& $1 \u\u$0", false), "Ab AB a AB");
        assert_eq!(
            expand(&caps, "$2$1 $$ $& $0 $12 $9", true),
            "ba $ ab ab a2 $9"
        );
    }
}
