use super::{FoldRange, Range, Span, runs};

/// Larger documents only retain tokens spanning multiple lines. Tokens local
/// to the viewport can be produced without keeping every word of a log file.
const FULL_INDEX_LIMIT: usize = 512 * 1024;
const MAX_BLOCKS: usize = 64 * 1024;

pub(super) struct Index {
    spans: Vec<Span>,
    pub(super) folds: Vec<FoldRange>,
    pub(super) complete: bool,
}

impl Index {
    pub(super) fn parse(
        name: &str,
        source: &str,
        folding: bool,
        alive: impl Fn() -> bool,
    ) -> Option<Self> {
        let complete = source.len() <= FULL_INDEX_LIMIT;
        let mut spans = vec![];
        for (i, token) in runs(name, source).enumerate() {
            if i % 1024 == 0 && !alive() {
                return None;
            }
            if complete || source[token.0.clone()].contains('\n') {
                spans.push(token);
                if !complete && spans.len() == MAX_BLOCKS {
                    break;
                }
            }
        }
        let folds = if folding && complete {
            fold_ranges(source, &spans)
        } else {
            vec![]
        };
        Some(Self {
            spans,
            folds,
            complete,
        })
    }

    pub(super) fn intersecting(&self, range: Range<usize>) -> &[Span] {
        let start = self.spans.partition_point(|(r, _)| r.end <= range.start);
        let tail = &self.spans[start..];
        &tail[..tail.partition_point(|(r, _)| r.start < range.end)]
    }
}

fn fold_ranges(source: &str, spans: &[Span]) -> Vec<FoldRange> {
    let mut tokens = spans.iter().peekable();
    let mut result = Vec::new();
    let mut stack = Vec::new();
    let mut line = 0;
    for (index, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            line += 1;
            continue;
        }
        if !matches!(byte, b'{' | b'[' | b'}' | b']') {
            continue;
        }
        while tokens.peek().is_some_and(|(r, _)| r.end <= index) {
            tokens.next();
        }
        if tokens.peek().is_some_and(|(r, _)| r.contains(&index)) {
            continue;
        }
        match byte {
            b'{' | b'[' => stack.push((line, byte)),
            _ => {
                if let Some((start, open)) = stack.pop()
                    && line > start
                    && matches!((open, byte), (b'{', b'}') | (b'[', b']'))
                {
                    result.push(FoldRange::new(start, line));
                }
            }
        }
    }
    result.sort_by_key(|r| r.start_line);
    result
}
