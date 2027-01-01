// Monaco uses JavaScript RegExp with the Unicode flag. Keep UTF-8 input intact:
// disabling Unicode in the Rust engine would also break dot and property escapes.
pub(super) fn translate(pattern: &str) -> Result<String, String> {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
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
                // JS /u has no nested classes or set operations.
                '[' | '&' | '~' if in_class => {
                    out.push_str(&format!(r"\x{:02x}", c as u32));
                    continue;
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
                '[' => in_class = true,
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
        out.push_str(match escape {
            'w' => "[a-zA-Z0-9_]",
            'W' => "[^a-zA-Z0-9_]",
            'd' => "[0-9]",
            'D' => "[^0-9]",
            's' => r"[\t-\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]",
            'S' => r"[^\t-\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]",
            'b' if in_class => r"\x08",
            'b' => "(?:(?<![a-zA-Z0-9_])(?=[a-zA-Z0-9_])|(?<=[a-zA-Z0-9_])(?![a-zA-Z0-9_]))",
            'B' if !in_class => "(?:(?<![a-zA-Z0-9_])(?![a-zA-Z0-9_])|(?<=[a-zA-Z0-9_])(?=[a-zA-Z0-9_]))",
            _ => {
                out.push(c);
                out.push(escape);
                continue;
            }
        });
    }
    Ok(out)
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
