use super::*;
use gpui_kit::component::input::RopeExt;
use std::sync::LazyLock;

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

pub(super) fn open(
    state: &mut EditorState,
    replace: bool,
    keep_query: bool,
    cx: &mut Context<EditorState>,
) {
    let session = state.search_session();
    let insensitive = session.case_insensitive;
    let query = if keep_query {
        None
    } else {
        seed(state, replace)
    }
    .map(|s| {
        if session.is_regex() {
            regex::escape(&s)
        } else {
            s
        }
    })
    .unwrap_or_else(|| session.query.clone());
    state.open_search(replace, cx);
    if state.search_session().query != query {
        state.set_search_query(query, insensitive, cx);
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

    pub(super) fn search_option(&self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let mods = Modifiers {
            alt: true,
            ..if cfg!(target_os = "macos") {
                Modifiers::command()
            } else {
                Modifiers::default()
            }
        };
        if key.modifiers != mods
            || !matches!(key.key.as_str(), "c" | "w" | "r")
            || self
                .owner
                .upgrade()
                .is_none_or(|ws| ws.read(cx).store.locked)
        {
            return false;
        }
        self.input.update(cx, |state, cx| {
            let s = state.search_session();
            match key.key.as_str() {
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
        true
    }
}

#[cfg(test)]
mod tests {
    use super::word;
    #[test]
    fn words_include_end_boundary_and_decimal_units() {
        assert_eq!(word("中文_name.ts", 6), Some("中文_name"));
        assert_eq!(word("x -0.75ms", 5), Some("-0.75ms"));
        assert_eq!(word("foo  bar", 3), Some("foo"));
        assert_eq!(word("foo  bar", 4), None);
    }
}
