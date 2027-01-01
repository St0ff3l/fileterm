// Monaco uses JavaScript RegExp with the Unicode flag. Keep UTF-8 input intact:
// disabling Unicode in the Rust engine would also break dot and property escapes.
pub(super) fn translate(pattern: &str) -> Result<String, String> {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut class_start = false;
    let mut range_end = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if in_class && c != ']' {
            if class_start && c == '^' {
                class_start = false;
                out.push(c);
                continue;
            }
            class_start = false;
            let set = c == '\\'
                && chars
                    .as_str()
                    .starts_with(['d', 'D', 's', 'S', 'w', 'W', 'p', 'P']);
            if range_end && set {
                return Err("Invalid character class".into());
            }
            // A hyphen after a completed range starts a new atom in JS.
            if c != '\\' {
                if matches!(c, '[' | '&' | '~' | '-') {
                    out.push_str(&format!(r"\x{:02x}", c as u32));
                } else {
                    out.push(c);
                }
            } else {
                let escape = chars.next().ok_or("Invalid escape")?;
                push_escape(escape, &mut chars, &mut out, true)?;
            }
            if !range_end && chars.as_str().starts_with('-') && !chars.as_str().starts_with("-]") {
                if set {
                    return Err("Invalid character class".into());
                }
                chars.next();
                out.push('-');
                range_end = true;
            } else {
                range_end = false;
            }
            continue;
        }
        if c != '\\' {
            match c {
                '(' if !in_class && chars.as_str().starts_with('?') => {
                    let group = &chars.as_str()[1..];
                    if !group.starts_with([':', '=', '!', '<']) {
                        let flags = group.trim_start_matches(['i', 'm', 's', '-']);
                        if !flags.starts_with(':') {
                            return Err("Invalid group".into());
                        }
                    }
                }
                '[' if chars.as_str().starts_with(']') => {
                    chars.next();
                    out.push_str(r"[^\s\S]");
                    continue;
                }
                '[' if chars.as_str().starts_with("^]") => {
                    chars.nth(1);
                    out.push_str(r"[\s\S]");
                    continue;
                }
                '[' => {
                    in_class = true;
                    class_start = true;
                }
                ']' => in_class = false,
                '.' if !in_class => {
                    out.push_str(r"[^\r\n\u{2028}\u{2029}]");
                    continue;
                }
                _ => {}
            }
            out.push(c);
            continue;
        }
        let Some(escape) = chars.next() else {
            out.push(c);
            break;
        };
        // An unmatched capture contributes the empty string in ECMAScript.
        // Test participation without adding captures or making a matched group optional.
        if !in_class && matches!(escape, '1'..='9') {
            let mut index = escape.to_string();
            while chars.as_str().starts_with(|c: char| c.is_ascii_digit()) {
                index.push(chars.next().unwrap());
            }
            out.push_str(&format!(r"(?({index})\{index})"));
            continue;
        }
        if !in_class && escape == 'k' {
            let Some((name, rest)) = chars
                .as_str()
                .strip_prefix('<')
                .and_then(|v| v.split_once('>'))
            else {
                return Err("Invalid named reference".into());
            };
            if name.is_empty() || name.contains(['(', ')', '|', '<', '\\']) {
                return Err("Invalid capture group name".into());
            }
            chars = rest.chars();
            out.push_str(&format!(r"(?(<{name}>)\k<{name}>)"));
            continue;
        }
        push_escape(escape, &mut chars, &mut out, false)?;
    }
    Ok(out)
}

fn push_escape(
    escape: char,
    chars: &mut std::str::Chars<'_>,
    out: &mut String,
    in_class: bool,
) -> Result<(), String> {
    let replacement = match escape {
        'w' => "[a-zA-Z0-9_]",
        'W' => "[^a-zA-Z0-9_]",
        'd' => "[0-9]",
        'D' => "[^0-9]",
        's' => {
            r"[\t-\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]"
        }
        'S' => {
            r"[^\t-\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]"
        }
        'b' if in_class => r"\x08",
        'b' => "(?:(?<![a-zA-Z0-9_])(?=[a-zA-Z0-9_])|(?<=[a-zA-Z0-9_])(?![a-zA-Z0-9_]))",
        'B' if !in_class => {
            "(?:(?<![a-zA-Z0-9_])(?![a-zA-Z0-9_])|(?<=[a-zA-Z0-9_])(?=[a-zA-Z0-9_]))"
        }
        'v' => r"\x0b",
        '0' if !chars.as_str().starts_with(|c: char| c.is_ascii_digit()) => r"\x00",
        'c' => {
            let c = chars
                .next()
                .filter(char::is_ascii_alphabetic)
                .ok_or("Invalid Unicode escape")?;
            out.push_str(&format!(r"\x{:02x}", (c as u8) & 31));
            return Ok(());
        }
        'x' | 'u' | 'p' | 'P' => {
            let braced = escape != 'x' && chars.as_str().starts_with('{');
            let n = if braced {
                chars.as_str().find('}').ok_or("Invalid Unicode escape")? + 1
            } else if escape == 'x' {
                2
            } else if escape == 'u' {
                4
            } else {
                return Err("Invalid property name".into());
            };
            let digits = chars.as_str().get(..n).ok_or("Invalid escape")?;
            if !braced && !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid escape".into());
            }
            // JS /u combines adjacent fixed-width surrogate escapes into one atom.
            if escape == 'u'
                && !braced
                && let Ok(high @ 0xd800..=0xdbff) = u16::from_str_radix(digits, 16)
                && let Some(rest) = chars.as_str()[n..].strip_prefix(r"\u")
                && let Some(hex) = rest.get(..4)
                && let Ok(low @ 0xdc00..=0xdfff) = u16::from_str_radix(hex, 16)
            {
                let scalar = 0x10000 + ((high as u32 - 0xd800) << 10) + (low as u32 - 0xdc00);
                out.push_str(&format!(r"\u{{{scalar:x}}}"));
                *chars = rest[4..].chars();
                return Ok(());
            }
            out.push('\\');
            out.push(escape);
            out.push_str(digits);
            *chars = chars.as_str()[n..].chars();
            return Ok(());
        }
        '-' if in_class => r"\x2d",
        'n' | 't' | 'r' | 'f' | '/' | '^' | '$' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']'
        | '{' | '}' | '|' | '\\' => {
            out.push('\\');
            out.push(escape);
            return Ok(());
        }
        _ => return Err("Invalid escape".into()),
    };
    out.push_str(replacement);
    Ok(())
}

#[test]
fn javascript_classes_keep_unicode_literals_and_capture_indices() {
    for (pattern, text, expected) in [
        (r"[]|b", "ab", "b"),
        (r"[^]+", "猫😀", "猫😀"),
        (r"[[]", "[", "["),
        (r"[a&&b]+", "a&b", "a&b"),
        (r"[a~~b]+", "a~b", "a~b"),
        (r"\w+", "猫a", "a"),
        (r"\d+", "١1", "1"),
        (r"[\w.]+", "猫.A", ".A"),
        (r"[^\d]+", "١1", "١"),
        (r"\bcat\b", "猫cat猫", "cat"),
        (r"\B猫\B", " 猫 ", "猫"),
        (r"\s+", "\u{85}\u{feff}", "\u{feff}"),
        (r".", "\u{2028}😀", "😀"),
        (r"\\w", r"猫\w", r"\w"),
        (r"(?<pair>猫)\k<pair>", "猫猫", "猫猫"),
        (r"\b(\w)\1", "猫aa", "aa"),
    ] {
        let re = fancy_regex::Regex::new(&translate(pattern).unwrap()).unwrap();
        assert_eq!(
            re.find(text).unwrap().unwrap().as_str(),
            expected,
            "{pattern}"
        );
    }
}

#[test]
fn references_require_the_exact_capture_only_when_it_participated() {
    for p in [r"^(a)?b\1$", r"^(?<n>a)?b\k<n>$"] {
        let re = fancy_regex::Regex::new(&translate(p).unwrap()).unwrap();
        for (text, expected) in [("b", true), ("aba", true), ("ab", false), ("ba", false)] {
            assert_eq!(re.is_match(text).unwrap(), expected, "{p} {text}");
        }
    }
    assert!(translate("(?i)a").is_err());
    assert!(translate("(?>x)").is_err());
    assert_eq!(translate(r"\(\?i\)").unwrap(), r"\(\?i\)");
    assert_eq!(translate("(?i:a)").unwrap(), "(?i:a)");
    assert!(fancy_regex::Regex::new(&translate(r"(a)\2").unwrap()).is_err());
}

#[test]
fn unicode_escape_and_range_rules_match_monaco() {
    for pattern in [
        r"\a",
        r"\x{41}",
        r"\07",
        r"\-",
        r"[\w-a]",
        r"[a-\d]",
        r"[a--b]",
        r"[\B]",
        r"[z-a]",
        r"[\p{L}-a]",
    ] {
        assert!(
            !translate(pattern).is_ok_and(|p| fancy_regex::Regex::new(&p).is_ok()),
            "{pattern}"
        );
    }
    for (pattern, text) in [
        (r"\cA\v\0", "\x01\x0b\0"),
        (r"[\-]", "-"),
        (r"[-\d]", "1"),
        (r"[a-b-\d]", "-"),
        (r"[\d-]", "-"),
        (r"[--a]", "0"),
        (r"[\x41-\u005a]", "Z"),
        (r"\u{1F600}", "😀"),
        (r"^\uD83D\uDE00+$", "😀😀"),
        (r"[\uD83D\uDE00-\uD83D\uDE02]", "😁"),
        (r"\p{Script=Han}", "猫"),
        (r"\p{L}", "猫"),
        (r"\/", "/"),
    ] {
        let p = translate(pattern).unwrap();
        assert!(
            fancy_regex::Regex::new(&p).unwrap().is_match(text).unwrap(),
            "{pattern}"
        );
    }
}
