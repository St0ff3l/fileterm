use super::{Selection, Terminal};
use crate::ui::unit;
use crate::{Palette, Workspace, icon, tr};
use gpui_kit::{
    component::{
        Sizable,
        button::ButtonVariants,
        input::{Input, InputEvent, InputState},
    },
    prelude::*,
    *,
};

pub(super) struct Search {
    input: Entity<InputState>,
    pub(super) results: Vec<Selection>,
    pub(super) current: usize,
}

impl Search {
    pub(super) fn bar(&self, p: Palette, zh: bool, cx: &Context<Workspace>) -> Div {
        let count = if self.results.is_empty() {
            "0/0".to_string()
        } else {
            format!("{}/{}", self.current + 1, self.results.len())
        };
        let button = |name: &'static str, label: &'static str| {
            p.icon_button(name)
                .ghost()
                .small()
                .p_0()
                .size(unit(24.))
                .accessibility_label(label)
                .child(icon(name, 15., p.text))
        };
        div()
            .absolute()
            .top(unit(14.))
            .right(unit(14.))
            .w(unit(340.))
            .max_w_full()
            .occlude()
            .rounded(unit(7.))
            .flex()
            .gap(unit(2.))
            .items_center()
            .p(unit(4.))
            .bg(p.sidebar)
            .border_1()
            .border_color(p.border_default)
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.input)
                        .small()
                        .text_size(crate::ui::text(13.)),
                ),
            )
            .child(
                div()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(11.))
                    .px(unit(4.))
                    .child(count),
            )
            .child(
                button("app-chevron-up", tr(zh, "上一个", "Previous"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.step_match(-1, cx))),
            )
            .child(
                button("app-chevron-down", tr(zh, "下一个", "Next"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.step_match(1, cx))),
            )
            .child(
                button("material-close", tr(zh, "关闭", "Close"))
                    .on_click(cx.listener(|ws, _, w, cx| ws.close_terminal_find(w, cx))),
            )
            .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                match e.keystroke.key.as_str() {
                    "escape" => ws.close_terminal_find(w, cx),
                    "enter" => ws.step_match(if e.keystroke.modifiers.shift { -1 } else { 1 }, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }
}

impl Terminal {
    fn find(&mut self, query: &str) -> Vec<Selection> {
        if query.is_empty() {
            return Vec::new();
        }
        let query = query.to_lowercase();
        let mut hits = Vec::new();
        let (rows, cols) = self.screen().size();
        let end = self.screen().scrollback_len() + usize::from(rows.get());
        let mut text = String::new();
        let mut columns = Vec::new();
        self.visit_rows(0..end, |screen, index, row| {
            if hits.len() >= 2000 {
                return;
            }
            text.clear();
            columns.clear();
            for col in 0..cols.get() {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                if cell.has_contents() {
                    text.push_str(&cell.contents().to_lowercase());
                } else {
                    text.push(' ');
                }
                columns.resize(text.len(), (col, col + if cell.is_wide() { 2 } else { 1 }));
            }
            for (offset, _) in text.match_indices(&query) {
                hits.push(Selection {
                    anchor: (index, columns[offset].0),
                    head: (index, columns[offset + query.len() - 1].1),
                });
                if hits.len() == 2000 {
                    break;
                }
            }
        });
        hits
    }

    #[cfg(test)]
    pub(super) fn set_test_search(&mut self, w: &mut Window, cx: &mut App, query: &str) {
        let results = self.find(query);
        self.search = Some(Search {
            input: cx.new(|cx| InputState::new(w, cx)),
            current: results.len() - 1,
            results,
        });
        self.highlight_match();
    }

    fn highlight_match(&mut self) {
        let Some(search) = self.search.as_ref() else {
            return;
        };
        self.selection = search.results.get(search.current).copied();
        let Some(hit) = self.selection else { return };
        let line = hit.anchor.0;
        let top = self.viewport();
        let rows = usize::from(self.grid.rows.get());
        if !(top..top + rows).contains(&line) {
            let offset = self
                .screen()
                .scrollback_len()
                .saturating_sub(line.saturating_sub(rows / 2));
            self.parser.screen_mut().set_scrollback(offset);
        }
    }
}

impl Workspace {
    pub(crate) fn terminal_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.terminal_allowed() {
            return;
        }
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        let zh = self.zh;
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        if let Some(search) = &term.search {
            search.input.update(cx, |input, cx| input.focus(w, cx));
            return;
        }
        let input = cx.new(|cx| InputState::new(w, cx).placeholder(tr(zh, "查找", "Find")));
        cx.subscribe(&input, move |ws, query, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change)
                || ws.sessions.pane_id() != Some(id.as_str())
                || !ws.terminal_allowed()
            {
                return;
            }
            let Some(term) = ws.active_terminal_mut() else {
                return;
            };
            let results = term.find(&query.read(cx).value());
            if let Some(search) = &mut term.search {
                search.current = results.len().saturating_sub(1);
                search.results = results;
                term.highlight_match();
                cx.notify();
            }
        })
        .detach();
        input.update(cx, |input, cx| input.focus(w, cx));
        term.search = Some(Search {
            input,
            results: Vec::new(),
            current: 0,
        });
        cx.notify();
    }

    fn close_terminal_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(term) = self.active_terminal_mut() {
            term.search = None;
            term.selection = None;
        }
        self.sessions.focus.focus(w, cx);
        cx.notify();
    }

    fn step_match(&mut self, step: isize, cx: &mut Context<Self>) {
        if let Some(term) = self.active_terminal_mut()
            && let Some(search) = &mut term.search
            && !search.results.is_empty()
        {
            search.current =
                (search.current as isize + step).rem_euclid(search.results.len() as isize) as usize;
            term.highlight_match();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_uses_grid_columns_instead_of_utf8_offsets() {
        let mut term = super::super::parser(100);
        term.flush_output();
        term.process("中文 Demo demo".as_bytes());
        let hits = term.find("DEMO");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].anchor, (0, 5));
        assert_eq!(hits[1].head, (0, 14));
    }
}
