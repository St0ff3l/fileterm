//! The editor requests visible byte ranges. Keep the same lexical context
//! across scrolling, folding and edits, including when the opening delimiter
//! is outside the viewport.
mod index;
mod lex;
#[cfg(test)]
mod tests;

use crate::Palette;
use gpui_kit::{
    Context, HighlightStyle, SharedString, Task, Window,
    component::input::{
        EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter,
        InputHighlighterFactory, Rope, RopeExt, SyntaxContext,
    },
};
use index::Index;
use lex::runs;
use std::{
    cell::Cell,
    ops::Range,
    rc::Rc,
    sync::{Arc, OnceLock},
    time::Duration,
};

type Span = (Range<usize>, &'static str);

// Same foreground budget and edit delay as GPUI's optional Syntect adapter.
const SYNC_LIMIT: usize = 64 * 1024;
const EDIT_DELAY: Duration = Duration::from_millis(150);

// Corresponds to the vs-dark and vs token colors used in file-editor-modal.tsx.
fn token_color(dark: bool, language: &str, name: &str) -> gpui_kit::Hsla {
    let (night, day) = match (language, name) {
        ("yaml", "field") => (0x3dc9b0, 0x008080),
        ("yaml", "string") | ("json", "string" | "keyword") => (0xce9178, 0x0451a5),
        ("json", "field") => (0x9cdcfe, 0xa31515),
        (_, "number") => (0xb5cea8, 0x098658),
        (_, "comment") => (0x608b4e, 0x008000),
        (_, "string") => (0xce9178, 0xa31515),
        (_, "field") => (0x9cdcfe, 0x863b00),
        (_, "variable") => (0x74b0df, 0x001188),
        _ => (0x569cd6, 0x0000ff),
    };
    gpui_kit::rgb(if dark { night } else { day }).into()
}

/// Use the editor's language lookup and token colors for visible diff rows.
pub(crate) fn diff_line(
    path: &str,
    source: &str,
    dark: bool,
    changed: Option<(Range<usize>, HighlightStyle)>,
) -> gpui_kit::StyledText {
    let lang = super::languages::detect(path, source);
    let tokens = (lang != "plaintext" && source.len() <= SYNC_LIMIT)
        .then(|| runs(lang, source))
        .into_iter()
        .flatten()
        .map(|(range, name)| {
            (
                range,
                HighlightStyle {
                    color: Some(token_color(dark, lang, name)),
                    ..Default::default()
                },
            )
        });
    gpui_kit::StyledText::new(source.to_owned())
        .with_highlights(gpui_kit::combine_highlights(tokens, changed))
}

struct Syntax {
    name: SharedString,
    text: Rope,
    palette: Rc<Cell<Palette>>,
    parsed: Arc<OnceLock<Index>>,
    work: Option<Task<()>>,
}

pub(super) fn factory(palette: Rc<Cell<Palette>>) -> InputHighlighterFactory {
    Rc::new(move |lang| {
        if lang == "plaintext" || lang.is_empty() {
            return None;
        }
        Some(Box::new(Syntax {
            name: lang.to_owned().into(),
            text: Rope::new(),
            palette: palette.clone(),
            parsed: Default::default(),
            work: None,
        }))
    })
}

impl Syntax {
    fn visible_spans(&self, range: &Range<usize>) -> Vec<Span> {
        let index = self.parsed.get();
        if let Some(index) = index.filter(|idx| idx.complete) {
            return index.intersecting(range.clone()).to_vec();
        }

        // Until the worker finishes use just the visible lines. When a compact
        // index arrives, never tokenize the middle of a known opaque block.
        let mut start = self
            .text
            .line_start_offset(self.text.offset_to_point(range.start).row);
        // An exclusive end at column zero must not draw in a possibly huge
        // following line that GPUI deliberately omitted from this range.
        let last = self.text.offset_to_point(range.end);
        let end = if last.column == 0 {
            range.end
        } else {
            self.text.line_end_offset(last.row).max(range.end)
        };
        let mut spans = vec![];
        let append = |out: &mut Vec<Span>, start: usize, end: usize| {
            if start >= end || end - start > SYNC_LIMIT {
                return;
            }
            let source = self.text.slice(start..end).to_string();
            out.extend(runs(&self.name, &source).map(|(r, k)| (r.start + start..r.end + start, k)));
        };
        if let Some(index) = index {
            for (block, kind) in index.intersecting(start..end) {
                append(&mut spans, start, block.start);
                spans.push((block.clone(), *kind));
                start = block.end;
            }
        }
        append(&mut spans, start, end);
        spans
    }
}

impl InputHighlighter for Syntax {
    fn language(&self) -> SharedString {
        self.name.clone()
    }

    fn update(
        &mut self,
        _: Option<InputEdit>,
        text: &Rope,
        folding: bool,
        w: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        let debounce = self.text.len() > 0;
        self.work = None;
        self.parsed = Default::default();
        self.text = text.clone();
        if text.len() <= SYNC_LIMIT {
            if let Some(index) = Index::parse(&self.name, &text.to_string(), folding, || true) {
                let _ = self.parsed.set(index);
            }
            return;
        }

        let target = Arc::downgrade(&self.parsed);
        let live = target.clone();
        let name = self.name.to_string();
        let text = text.clone();
        self.work = Some(cx.spawn_in(w, async move |entity, cx| {
            if debounce {
                cx.background_executor().timer(EDIT_DELAY).await;
            }
            let index = cx
                .background_executor()
                .spawn(async move {
                    Index::parse(&name, &text.to_string(), folding, || {
                        live.strong_count() != 0
                    })
                })
                .await;
            // A replaced language, closed document or newer edit owns a
            // different cell. Old work must never update this editor's folds.
            let (Some(target), Some(index)) = (target.upgrade(), index) else {
                return;
            };
            let folds = index.folds.clone();
            if target.set(index).is_ok() {
                let _ = entity.update(cx, |state, cx| {
                    state.apply_highlighter_fold_candidates(folds, cx);
                });
            }
        }));
    }

    fn update_batch(
        &mut self,
        edits: &[(InputEdit, Rope)],
        folding: bool,
        w: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        if let Some((last, text)) = edits.last() {
            self.update(Some(*last), text, folding, w, cx);
        }
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        if range.is_empty() {
            return vec![];
        }
        if range.end > self.text.len() {
            return vec![(range.clone(), HighlightStyle::default())];
        }
        let mut last = range.start;
        let mut styled = Vec::new();
        let p = self.palette.get();
        for (span, name) in self.visible_spans(range) {
            let a = span.start.max(range.start);
            let b = span.end.min(range.end);
            if b <= a {
                continue;
            }
            if last < a {
                styled.push((last..a, HighlightStyle::default()));
            }
            // Use the editor palette for syntax, keeping the resolver's font styling.
            let mut style = resolver.style(name).unwrap_or_default();
            style.color = Some(token_color(p.dark, &self.name, name));
            styled.push((a..b, style));
            last = b;
        }
        if last < range.end {
            styled.push((last..range.end, HighlightStyle::default()));
        }
        styled
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        self.parsed
            .get()
            .map(|index| index.folds.clone())
            .unwrap_or_default()
    }

    fn syntax_contexts(&self, range: &Range<usize>) -> Option<Vec<(Range<usize>, SyntaxContext)>> {
        let index = self.parsed.get().filter(|idx| idx.complete)?;
        if range.is_empty() || range.end > self.text.len() {
            return None;
        }
        Some(
            index
                .intersecting(range.clone())
                .iter()
                .filter_map(|(span, name)| {
                    let kind = match *name {
                        "comment" => SyntaxContext::Comment,
                        "string" => SyntaxContext::String,
                        "field"
                            if matches!(
                                self.text.slice(span.clone()).chars().next(),
                                Some('"' | '\'' | '`')
                            ) =>
                        {
                            SyntaxContext::String
                        }
                        _ => return None,
                    };
                    Some((span.start.max(range.start)..span.end.min(range.end), kind))
                })
                .collect(),
        )
    }
}
