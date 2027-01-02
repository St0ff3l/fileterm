use super::Rope;
use gpui_kit::component::input::{RopeExt, TabSize};
use unicode_segmentation::UnicodeSegmentation;

// Match Monaco's indentationGuesser, including its preference for 2-space YAML.
pub(super) fn indentation(text: &str) -> TabSize {
    let mut scores = [0usize; 9];
    let (mut tabs, mut spaces) = (0, 0);
    let (mut previous, mut prefix) = ("", "");
    for line in text.lines().take(10_000) {
        let body = line.trim_start_matches([' ', '\t']);
        if body.is_empty() {
            continue;
        }
        let indent = &line[..line.len() - body.len()];
        if indent.contains('\t') {
            tabs += 1;
        } else if indent.len() > 1 {
            spaces += 1;
        }
        let common = prefix
            .bytes()
            .zip(indent.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let counts = |s: &str| {
            let n = s.bytes().filter(|&b| b == b' ').count();
            (n, s.len() - n)
        };
        let (a, b) = counts(&prefix[common..]);
        let (c, d) = counts(&indent[common..]);
        if (a == 0 || b == 0) && (c == 0 || d == 0) {
            let diff = a.abs_diff(c);
            let nt = b.abs_diff(d);
            if nt == 0
                && diff != 4
                && diff > 0
                && c > 0
                && previous.ends_with(',')
                && previous.as_bytes().get(c - 1) == Some(&b' ')
                && line.as_bytes().get(c) != Some(&b' ')
            {
                continue;
            }
            let divisor = nt.max(1);
            if diff.is_multiple_of(divisor)
                && let Some(n) = scores.get_mut(diff / divisor)
            {
                *n += 1;
            }
        }
        previous = line;
        prefix = indent;
    }
    let hard_tabs = tabs > spaces;
    let mut tab_size = 4;
    if !hard_tabs {
        let mut best = 0;
        for n in [2, 4, 6, 8, 3, 5, 7] {
            if scores[n] > best {
                tab_size = n;
                best = scores[n];
            }
        }
        if tab_size == 4 && best > 0 && 3 * scores[2] >= 2 * scores[4] {
            tab_size = 2;
        }
    }
    TabSize {
        tab_size,
        hard_tabs,
    }
}

// cursorColumns.js uses the first code point of each grapheme, not terminal wcwidth.
fn advance(cluster: &str, x: usize, tab: usize) -> usize {
    match cluster.chars().next().unwrap() as u32 {
        9 => x + tab - x % tab,
        0x2e80..=0xd7af
        | 0xf900..=0xfaff
        | 0xff01..=0xff5e
        | 0xffe0..=0xffe6
        | 0x1f1e6..=0x1f1ff
        | 8986
        | 8987
        | 9200
        | 9203
        | 9728..=10175
        | 11088
        | 11093
        | 127744..=128591
        | 128640..=128764
        | 128992..=129008
        | 129280..=129535
        | 129648..=129782 => x + 2,
        _ => x + 1,
    }
}

fn number(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    let n = digits.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    let magnitude = digits[..n].parse::<i64>().unwrap_or(i64::MAX);
    Some(if s.starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

// Return a zero-based line and UTF-16 column. The editor rope always stores LF.
pub(super) fn resolve(
    text: &Rope,
    crlf: bool,
    tab: usize,
    input: &str,
    zero: bool,
) -> Option<(usize, usize)> {
    let s = input.trim();
    let lines = text.lines_len();
    if let Some(value) = s.strip_prefix(':') {
        let n = number(value)?;
        let extra = usize::from(crlf);
        let len = text.len_utf16() + extra * (lines - 1);
        let offset = if zero { n } else { n - n.signum() };
        let index = if n < 0 {
            len.saturating_sub(offset.unsigned_abs() as usize)
        } else {
            (offset as usize).min(len)
        };
        let start = |row| text.byte_to_utf16_idx(text.line_start_offset(row)) + extra * row;
        let (mut low, mut high) = (0, lines);
        while low + 1 < high {
            let mid = low + (high - low) / 2;
            if start(mid) <= index {
                low = mid
            } else {
                high = mid
            }
        }
        return Some((
            low,
            (index - start(low)).min(text.slice_line(low).len_utf16()),
        ));
    }
    let mut parts = s.split([':', ',', '#']);
    let n = number(parts.next()?)?;
    let row = if n < 0 {
        lines.saturating_sub(n.unsigned_abs() as usize)
    } else {
        (n as usize).saturating_sub(1).min(lines - 1)
    };
    let column = parts.next().and_then(number).unwrap_or(1);
    if (0..=1).contains(&column) {
        return Some((row, 0));
    }
    let line = text.slice_line(row).to_string();
    let tab = tab.max(1);
    let target = if column < 0 {
        line.graphemes(true)
            .fold(0, |x, g| advance(g, x, tab))
            .saturating_sub(column.unsigned_abs() as usize)
    } else {
        column as usize - 1
    };
    let (mut x, mut col) = (0, 0);
    for g in line.graphemes(true) {
        let next = advance(g, x, tab);
        if next >= target && next - target >= target - x {
            break;
        }
        col += g.encode_utf16().count();
        if next >= target {
            break;
        }
        x = next;
    }
    Some((row, col))
}

pub(super) fn hint(
    text: &Rope,
    crlf: bool,
    tab: usize,
    query: &str,
    zero: bool,
    target: Option<(usize, usize)>,
) -> String {
    let offset = query.starts_with(':');
    let Some((row, col)) = target else {
        if offset {
            let start = usize::from(!zero);
            let end = (text.len_utf16() + usize::from(crlf) * (text.lines_len() - 1)) as i64
                - i64::from(zero);
            return format!("Type a character position to go to (from {start} to {end}).");
        }
        return format!(
            "Type a line number to go to (from 1 to {}).",
            text.lines_len()
        );
    };
    let line = row + 1;
    let body = text.slice_line(row);
    let width = |s: &str| s.graphemes(true).fold(0, |x, g| advance(g, x, tab.max(1))) + 1;
    let column = if offset {
        width(&body.to_string()[..body.utf16_to_byte_idx(col)])
    } else {
        let Some(part) = query.split([':', ',', '#']).nth(1) else {
            return format!(
                "Press 'Enter' to go to line {line} or enter colon : to add a column number."
            );
        };
        let max = width(&body.to_string()) as i64;
        let Some(n) = number(part) else {
            return format!(
                "Press 'Enter' to go to line {line} or enter a column number (from 1 to {max})."
            );
        };
        (if n < 0 { max + n } else { n }).clamp(1, max) as usize
    };
    format!("Press 'Enter' to go to line {line} at column {column}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation_and_visible_columns() {
        assert_eq!(indentation("a\n  b\n    c\nd").tab_size, 2);
        assert!(indentation("a\n\tb").hard_tabs);
        assert_eq!(indentation("a\n\tb").tab_size, 4);
        let text = Rope::from("a\n\t中😀e\u{301}Z\nxyz");
        for (s, pos) in [
            ("0", (0, 0)),
            ("12", (2, 0)),
            ("-2:3", (1, 0)),
            ("2,4", (1, 1)),
            ("2#6", (1, 1)),
            ("2:7", (1, 2)),
            ("2:9", (1, 4)),
            ("2:-1", (1, 6)),
            ("-1:-1", (2, 2)),
            ("2:99", (1, 7)),
            ("2:", (1, 0)),
        ] {
            assert_eq!(resolve(&text, false, 4, s, false), Some(pos), "{s}");
        }
        assert_eq!(resolve(&text, false, 4, "bad", false), None);
    }
    #[test]
    fn offsets_count_utf16_and_the_serialized_line_break() {
        let t = Rope::from("😀\na\n");
        for (s, crlf, zero, pos) in [
            (":3", false, false, (0, 2)),
            (":4", false, false, (1, 0)),
            (":4", true, false, (0, 2)),
            (":4", true, true, (1, 0)),
            (":-1", true, false, (2, 0)),
            (":-1", true, true, (1, 1)),
            (":-999", false, false, (0, 0)),
            (":999", true, false, (2, 0)),
        ] {
            assert_eq!(resolve(&t, crlf, 4, s, zero), Some(pos), "{s}");
        }
    }
}
