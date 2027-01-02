use super::*;
use gpui_kit::component::input::RopeExt;
use std::sync::LazyLock;

// Monaco caps decorations and the counter, never replace-all.
pub(super) const MATCHES_LIMIT: usize = 19_999;

// Monaco wordHelper's default definition includes decimal numbers with a suffix.
fn word(line: &str, cursor: usize) -> Option<&str> {
    static WORD: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"-?[0-9]*\.[0-9][a-zA-Z0-9_]*|[^\s\x60~!@#$%^&*()=+\[\]{}\\|;:'",.<>/?-]+"#,
        )
        .unwrap()
    });
    WORD.find_iter(line)
        .take_while(|m| m.start() <= cursor)
        .find(|m| cursor <= m.end())
        .map(|m| m.as_str())
}

fn seed(state: &EditorState, replace: bool) -> Option<String> {
    let range = state.selected_range();
    if range.is_empty() {
        if replace {
            return None;
        }
        let text = state.text();
        let row = state.cursor_position().line as usize;
        return word(
            &text.slice_line(row).to_string(),
            range.start - text.line_start_offset(row),
        )
        .map(str::to_owned);
    }
    let selected = state.selected_text();
    (state.text().offset_to_position(range.start).line
        == state.text().offset_to_position(range.end).line
        && selected.len_utf16() < 524288)
        .then(|| selected.to_string())
}

mod ecma;
mod matches;
mod panel;
mod replace;
use gpui_kit::component::input::{
    InputState, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle,
};
use std::ops::Range;

#[derive(Default)]
struct History {
    items: Vec<String>,
    index: Option<usize>,
}
impl History {
    fn add(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        self.items.retain(|v| v != &text);
        if self.items.len() >= 100 {
            self.items.remove(0);
        }
        self.items.push(text);
        self.index = None;
    }
    fn step(&mut self, back: bool, current: String) -> Option<String> {
        if self.index.is_none() && !self.items.contains(&current) {
            self.add(current.clone());
        }
        let count = self.items.len();
        if count == 0 {
            return None;
        }
        let mut next = self.index.unwrap_or(count);
        for _ in 0..2 {
            next = if back {
                next.saturating_sub(1)
            } else {
                (next + 1).min(count)
            };
            if self.items.get(next) != Some(&current) {
                break;
            }
        }
        self.index = (next < count).then_some(next);
        Some(self.items.get(next).cloned().unwrap_or_default())
    }
}

pub(super) struct Search {
    pub(super) fields: [Entity<InputState>; 2],
    custom: Option<matches::Matches>,
    scope: Option<RangeDecorationCollection>,
    preserve: bool,
    history: [History; 2],
    pending: Option<Task<()>>,
}

impl Search {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Document>) -> Self {
        let fields = std::array::from_fn(|i| {
            let field = cx.new(|cx| {
                InputState::new(w, cx).placeholder(if i == 0 { "Find" } else { "Replace" })
            });
            cx.subscribe(&field, move |doc, field, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                doc.search.history[i].index = None;
                if i == 0 {
                    doc.query(field.read(cx).value().to_string(), cx);
                    doc.select_nearest(cx);
                }
                doc.search.pending = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(500))
                        .await;
                    let _ = this.update(cx, |doc, cx| {
                        for (h, f) in doc.search.history.iter_mut().zip(&doc.search.fields) {
                            if h.index.is_none() {
                                h.add(f.read(cx).value().to_string())
                            }
                        }
                    });
                }));
                cx.notify();
            })
            .detach();
            field
        });
        Self {
            fields,
            custom: None,
            scope: None,
            preserve: false,
            history: Default::default(),
            pending: None,
        }
    }

    pub(super) fn error(&self) -> Option<&String> {
        self.custom.as_ref().and_then(|m| m.error.as_ref())
    }

    pub(super) fn hits(&self, input: &Entity<EditorState>, cx: &App) -> Rc<Vec<Range<usize>>> {
        self.custom
            .as_ref()
            .map(|m| m.ranges.clone())
            .unwrap_or_else(|| input.read(cx).search_session().matcher.matched_ranges())
    }
}

impl Document {
    fn query(&mut self, value: String, cx: &mut Context<Self>) {
        self.input.update(cx, |s, cx| {
            s.set_search_query(value, s.search_session().case_insensitive, cx)
        });
        self.refresh_matches(cx);
        cx.notify();
    }

    pub(super) fn open_find(&mut self, replace: bool, w: &mut Window, cx: &mut Context<Self>) {
        let state = self.input.read(cx);
        let session = state.search_session();
        let keep = replace
            && self.search.fields[0]
                .read(cx)
                .focus_handle(cx)
                .is_focused(w);
        let selection = if keep { None } else { seed(state, replace) };
        let focus = usize::from(replace && (keep || selection.is_some()));
        let value = selection
            .map(|s| {
                if session.is_regex() {
                    regex::escape(&s)
                } else {
                    s
                }
            })
            .unwrap_or_else(|| session.query.clone());
        self.query(value.clone(), cx);
        self.input
            .update(cx, |s, cx| s.set_search_replace_mode(replace, cx));
        self.search.fields[0].update(cx, |f, cx| f.set_value(value, w, cx));
        self.search.fields[focus].update(cx, |f, cx| {
            f.focus(w, cx);
            f.select_all(w, cx)
        });
        cx.notify();
    }
    pub(super) fn close_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = self.search.custom.take()
            && let Some(fills) = m.fills
        {
            fills.dispose(cx)
        }
        if let Some(scope) = self.search.scope.take() {
            scope.dispose(cx)
        }
        self.input.update(cx, |s, cx| {
            s.close_search(cx);
            s.focus(w, cx)
        });
        cx.notify();
    }
    fn toggle_scope(&mut self, cx: &mut Context<Self>) {
        if let Some(scope) = self.search.scope.take() {
            scope.dispose(cx);
            return;
        }
        self.search.scope = self.input.update(cx, |s, cx| {
            let ranges: Vec<_> = s
                .selections()
                .into_iter()
                .filter_map(|(mut r, _)| {
                    if !r.is_empty() && s.text().offset_to_position(r.end).character == 0 {
                        r.end -= 1
                    }
                    (!r.is_empty()).then(|| {
                        RangeDecoration::new(r)
                            .with_style(RangeDecorationStyle::Fill)
                            .with_color(
                                rgba(if cx.global::<crate::Palette>().dark {
                                    0x3a3d4166
                                } else {
                                    0xb4b4b44d
                                })
                                .into(),
                            )
                    })
                })
                .collect();
            (!ranges.is_empty()).then(|| s.create_range_decorations_collection(ranges, cx))
        });
    }
    pub(super) fn select_nearest(&self, cx: &mut Context<Self>) {
        let hits = self.search.hits(&self.input, cx);
        let start = self.input.read(cx).selected_range().start;
        let index = hits.partition_point(|hit| hit.start < start);
        if let Some(hit) = hits.get(index).or_else(|| hits.first()) {
            self.reveal_hit(hit, cx)
        }
    }

    fn reveal_hit(&self, r: &Range<usize>, cx: &mut Context<Self>) {
        self.input.update(cx, |s, cx| {
            for offset in [r.start, r.end] {
                s.unfold_at(s.text().offset_to_position(offset), cx);
            }
            s.set_selected_range(r.clone(), cx);
        });
    }
    pub(super) fn find_next(&self, back: bool, cx: &mut Context<Self>) {
        let hits = self.search.hits(&self.input, cx);
        let selected = self.input.read(cx).selected_range();
        let target = if back {
            hits.iter()
                .rev()
                .find(|r| r.end <= selected.start && **r != selected)
                .or_else(|| hits.last())
        } else {
            hits.iter()
                .find(|r| r.start >= selected.end && **r != selected)
                .or_else(|| hits.first())
        };
        if let Some(r) = target {
            self.reveal_hit(r, cx)
        }
        cx.notify();
    }
}
impl Document {
    pub(super) fn search_action(&mut self, replace: bool, w: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt;
        if w.has_active_dialog(cx) {
            return;
        }
        self.open_menu = None;
        self.act(
            if replace {
                controls::Action::Replace
            } else {
                controls::Action::Find
            },
            w,
            cx,
        );
        cx.stop_propagation();
        w.prevent_default();
    }

    pub(super) fn find_shortcut(
        &mut self,
        key: &str,
        mods: Modifiers,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.finding(cx) {
            return false;
        }
        let main = if cfg!(target_os = "macos") {
            Modifiers::command()
        } else {
            Modifiers::control()
        };
        let plain = Modifiers::default();
        if key == "escape"
            && (mods == plain
                || mods
                    == Modifiers {
                        shift: true,
                        ..plain
                    })
        {
            self.close_find(w, cx)
        } else if key == "1"
            && mods
                == (Modifiers {
                    shift: true,
                    ..main
                })
        {
            self.replace_hits(false, w, cx)
        } else if key == "enter"
            && (mods == Modifiers { alt: true, ..main }
                || cfg!(target_os = "macos")
                    && mods == main
                    && self.search.fields[1]
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w))
        {
            self.replace_hits(true, w, cx)
        } else if key == "enter" && mods == (Modifiers { alt: true, ..plain }) {
            let hits = self.search.hits(&self.input, cx);
            self.input.update(cx, |s, cx| {
                s.set_selections(hits.iter().cloned().map(|r| (r, false)).collect(), cx);
                s.focus(w, cx)
            });
        } else {
            return false;
        }
        true
    }

    pub(super) fn search_option(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let mods = Modifiers {
            alt: true,
            ..if cfg!(target_os = "macos") {
                Modifiers::command()
            } else {
                Modifiers::default()
            }
        };
        if key.modifiers != mods
            || !matches!(key.key.as_str(), "c" | "w" | "r" | "l" | "p")
            || self
                .owner
                .upgrade()
                .is_none_or(|ws| ws.read(cx).store.locked)
        {
            return false;
        }
        self.toggle_find(key.key.as_str(), cx);
        true
    }
    pub(super) fn toggle_find(&mut self, key: &str, cx: &mut Context<Self>) {
        cx.notify();
        if key == "l" {
            if self.finding(cx) {
                self.toggle_scope(cx);
                self.refresh_matches(cx)
            }
            return;
        }
        if key == "p" {
            self.search.preserve = !self.search.preserve;
            return;
        }
        self.input.update(cx, |state, cx| {
            let s = state.search_session();
            match key {
                "c" => {
                    let active = s.is_active();
                    state.set_search_query(s.query.clone(), !s.case_insensitive, cx);
                    if !active {
                        state.close_search(cx);
                    }
                }
                "w" => state.set_search_whole_word(!s.is_whole_word(), cx),
                _ => state.set_search_regex(!s.is_regex(), cx),
            }
        });
        self.refresh_matches(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{History, word};
    #[test]
    fn history_restores_draft_and_removes_duplicates() {
        let mut history = History::default();
        for v in ["first", "last", "first", ""] {
            history.add(v.into());
        }
        let mut current = "draft".to_string();
        for (back, expected) in [
            (true, "first"),
            (true, "last"),
            (false, "first"),
            (false, "draft"),
            (false, ""),
            (true, "draft"),
        ] {
            current = history.step(back, current).unwrap();
            assert_eq!(current, expected);
        }
        history.add("draft".into());
        assert_eq!(history.step(true, "draft".into()).as_deref(), Some("first"));
    }
    #[test]
    fn words_include_end_boundary_and_decimal_units() {
        assert_eq!(word("中文_name.ts", 6), Some("中文_name"));
        assert_eq!(word("x -0.75ms", 5), Some("-0.75ms"));
        assert_eq!(word("foo  bar", 3), Some("foo"));
        assert_eq!(word("foo  bar", 4), None);
    }
}
