// Monaco uses JavaScript RegExp with the Unicode flag. Keep UTF-8 input intact:
// disabling Unicode in the Rust engine would also break dot and property escapes.
pub(super) fn classes(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            match c {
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
    out
}

#[test]
fn javascript_classes_keep_unicode_literals_and_capture_indices() {
    for (pattern, text, expected) in [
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
        let re = fancy_regex::Regex::new(&classes(pattern)).unwrap();
        assert_eq!(
            re.find(text).unwrap().unwrap().as_str(),
            expected,
            "{pattern}"
        );
    }
}
