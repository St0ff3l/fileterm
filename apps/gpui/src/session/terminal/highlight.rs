//! Foreground-only decoration over the normal screen. The original cells,
//! including ANSI styles and the exact bytes used for selection, stay intact.
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

// The renderer uses lookaround for token boundaries. Check those separately
// so adjacent matches can share a delimiter in regex's linear-time engine.
static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)",
        r"(?P<error>error|err|failed|failure|fatal|critical|exception|panic|denied|refused|unauthori[sz]ed|oom|killed|segmentation\s+fault)",
        r"|(?P<warn>warning|warn|caution|deprecated|retry|retries|backoff)",
        r"|(?P<ok>ok|successful|success|passed|done|ready)",
        r"|(?P<info>info|notice|note)",
        r"|(?P<debug>debug|trace|verbose)",
        r"|(?P<time>\b[0-9]{4}[-/][0-9]{1,2}[-/][0-9]{1,2}[T ][0-9]{2}:[0-9]{2}:[0-9]{2}(?:[.,][0-9]+)?(?:Z|[+-][0-9]{2}:?[0-9]{2})?\b",
        r"|\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\s+[0-9]{1,2}\s+(?:[0-9]{2}:[0-9]{2}(?::[0-9]{2})?(?:[.,][0-9]+)?|[0-9]{4})\b",
        r"|(?:[0-9]{1,2}月\s+)?[0-9]{1,2}\s+[0-9]{2}:[0-9]{2}(?::[0-9]{2})?(?:[.,][0-9]+)?(?:\s+[0-9]{4})?",
        r"|\b[0-9]{1,2}/[0-9]{1,2}/[0-9]{4}\s+[0-9]{2}:[0-9]{2}(?::[0-9]{2})?\b)",
        r"|(?P<address>\bhttps?://\S+|\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}(?::[0-9]{1,5})?\b|\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b)",
        r"|(?P<mode>[-dlcbsp][-rwxst]{9})",
        r"|(?P<service>\b[a-z][a-z0-9_.@/\[\]-]*)\s*:\s",
        r"|(?P<flag>--[a-z0-9][a-z0-9_-]*|-[a-z0-9]+)",
        r"|(?P<num>[0-9]+(?:\.[0-9]+)?(?:ms|[kmgt]?b|px|rem|em|[smhdkgt%])?)"
    ))
    .expect("valid terminal log rules")
});

fn word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || b"./-_@".contains(&ch)
}

pub(super) fn ranges(text: &str) -> Vec<(Range<usize>, u8)> {
    let mut spans = Vec::new();
    for hit in TOKENS.captures_iter(text) {
        let span = hit
            .name("service")
            .unwrap_or_else(|| hit.get(0).unwrap())
            .range();
        let before = text.as_bytes()[..span.start]
            .last()
            .copied()
            .unwrap_or(b' ');
        let after = text.as_bytes().get(span.end).copied().unwrap_or(b' ');
        let color = if hit.name("time").is_some() {
            10
        } else if hit.name("address").is_some() {
            14
        } else if hit.name("service").is_some() {
            11
        } else if hit.name("flag").is_some() || hit.name("mode").is_some() {
            if !before.is_ascii_whitespace()
                || !(after.is_ascii_whitespace()
                    || (hit.name("flag").is_some() && b",;:=".contains(&after)))
            {
                continue;
            }
            11
        } else if word(before) || word(after) {
            continue;
        } else if hit.name("error").is_some() {
            9
        } else if hit.name("warn").is_some() {
            11
        } else if hit.name("ok").is_some() {
            10
        } else if hit.name("info").is_some() {
            12
        } else {
            13
        };
        spans.push((span, color));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::ranges;

    #[test]
    fn highlights_decimals_but_excludes_versions_and_paths() {
        let text = "Ubuntu 24.04 LTS (GNU/Linux 6.8.0 x86_64) ./log/error.txt foo_2 25ms";
        let hits: Vec<_> = ranges(text)
            .into_iter()
            .map(|(r, fg)| (&text[r], fg))
            .collect();
        assert_eq!(hits, [("24.04", 13), ("25ms", 13)]);
    }

    #[test]
    fn classifies_log_tokens_without_overlapping_spans() {
        let text = "2026-02-03 12:00:00 web[1]: ERROR 192.0.2.1:80 --local=ok drwxr-xr-x";
        let hits: Vec<_> = ranges(text)
            .into_iter()
            .map(|(r, fg)| (&text[r], fg))
            .collect();
        assert_eq!(
            hits,
            [
                ("2026-02-03 12:00:00", 10),
                ("web[1]", 11),
                ("ERROR", 9),
                ("192.0.2.1:80", 14),
                ("--local", 11),
                ("ok", 10),
                ("drwxr-xr-x", 11)
            ]
        );
    }
}
