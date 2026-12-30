use super::{Selection, Terminal, selection::Position};
use crate::ui::unit;
use crate::{Palette, Workspace, icon, tr};
use gpui_kit::{
    component::{
        button::{ButtonCustomVariant, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::*,
    *,
};

const HIGHLIGHT_LIMIT: usize = 2000;

#[derive(Clone, Copy)]
enum Seek {
    After(Position),
    Before(Position),
    Through(Position),
    Last,
}

pub(super) struct Search {
    input: Entity<InputState>,
    pub(super) results: Vec<Selection>,
    pub(super) current: usize,
    miss: bool,
    timer: Option<Task<()>>,
    pub(super) dirty: bool,
    refresh: Option<Task<()>>,
}

impl Search {
    pub(super) fn schedule_refresh(&mut self, id: &str, cx: &mut Context<Workspace>) {
        if !std::mem::take(&mut self.dirty) || self.input.read(cx).value().is_empty() {
            return;
        }
        let id = id.to_owned();
        self.refresh = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;
            let _ = view.update(cx, |ws, cx| {
                if let Some(term) = ws.sessions.screens.get_mut(&id)
                    && term.search.as_ref().is_some_and(|s| !s.dirty)
                {
                    term.update_find(id, true, cx);
                }
            });
        }));
    }

    pub(super) fn bar(
        &self,
        p: Palette,
        zh: bool,
        case: bool,
        regex: bool,
        cx: &Context<Workspace>,
    ) -> Div {
        let hover = if p.dark { p.hover } else { p.active };
        let action = |id: &'static str, selected: bool| {
            p.icon_button(id)
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(if selected { p.text } else { p.faint })
                        .hover(hover)
                        .hover_foreground(p.text)
                        .active(hover),
                )
                .p_0()
                .w(unit(24.))
                .h(unit(22.))
                .rounded(unit(4.))
        };
        let toggle = |id: &'static str, text: &'static str, label: &'static str, active: bool| {
            action(id, active)
                .when(active, |d| {
                    let (bg, border) = if p.dark {
                        (p.elevated.blend(p.text.opacity(0.16)), p.text.opacity(0.22))
                    } else {
                        (p.active, p.border_strong)
                    };
                    d.bg(bg).border_1().border_color(border)
                })
                .aria_selected(active)
                .accessibility_label(label)
                .tooltip(label)
                .child(
                    div()
                        .text_size(crate::ui::text(12.))
                        .when(active, |d| {
                            d.font_weight(FontWeight::BOLD).text_color(p.text)
                        })
                        .child(text),
                )
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if let Some(term) = ws.active_terminal_mut() {
                        if id == "find-case" {
                            term.find_case = !term.find_case;
                        } else {
                            term.find_regex = !term.find_regex;
                        }
                        if let Some(search) = &term.search {
                            search.input.update(cx, |input, cx| input.focus(w, cx));
                        }
                    }
                    ws.refresh_find(cx);
                }))
        };
        let button = |name: &'static str, label: &'static str| {
            let submit = name == "app-search";
            action(if submit { "find-submit" } else { name }, submit)
                .when(submit, |d| d.bg(hover))
                .accessibility_label(label)
                .tooltip(label)
                .child(crate::ui::inherited_icon(
                    name,
                    if submit { 14. } else { 13. },
                ))
        };
        div()
            .absolute()
            .top(unit(14.))
            .right(unit(14.))
            .w(unit(if self.miss { 440. } else { 340. }))
            .max_w_full()
            .occlude()
            .rounded(unit(7.))
            .flex()
            .gap(unit(2.))
            .items_center()
            .p(unit(4.))
            .bg(p.card)
            .border_1()
            .border_color(transparent_black())
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(5.))
                    .px(unit(6.))
                    .h(unit(24.))
                    .rounded(unit(4.))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border_strong)
                    .child(icon("app-search", 14., p.faint))
                    .child(
                        div().flex_1().min_w_0().child(
                            Styled::h(Input::new(&self.input), unit(22.))
                                .p_0()
                                .line_height(crate::ui::text(12.))
                                .appearance(false)
                                .bordered(false)
                                .aria_label(tr(zh, "查找", "Find"))
                                .font(crate::ui::mono(cx))
                                .text_size(crate::ui::text(12.)),
                        ),
                    ),
            )
            .when(!self.results.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(11.))
                        .min_w(unit(26.))
                        .text_center()
                        .child(format!(
                            "{}/{}",
                            if self.current < HIGHLIGHT_LIMIT {
                                self.current + 1
                            } else {
                                1
                            },
                            self.results.len().min(HIGHLIGHT_LIMIT)
                        )),
                )
            })
            .child(toggle(
                "find-case",
                "Aa",
                tr(zh, "区分大小写", "Match case"),
                case,
            ))
            .child(toggle(
                "find-regex",
                ".*",
                tr(zh, "使用正则表达式", "Use regular expression"),
                regex,
            ))
            .child(
                button("app-arrow-up", tr(zh, "上一个", "Previous"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.step_match(-1, cx))),
            )
            .child(
                button("app-arrow-down", tr(zh, "下一个", "Next"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.step_match(1, cx))),
            )
            .child(
                button("app-search", tr(zh, "查找", "Find"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.step_match(1, cx))),
            )
            .child(
                p.close_button("find-close", true, cx)
                    .accessibility_label(tr(zh, "关闭", "Close"))
                    .on_click(cx.listener(|ws, _, w, cx| ws.close_terminal_find(w, cx))),
            )
            .when(self.miss, |d| {
                d.child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.danger)
                        .child(tr(zh, "未找到匹配内容。", "No match found.")),
                )
            })
            .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                let Some(search) = ws.active_terminal().and_then(|t| t.search.as_ref()) else {
                    return;
                };
                let input = search.input.read(cx);
                if input.is_composing() {
                    return;
                }
                match e.keystroke.key.as_str() {
                    "enter" if !input.focus_handle(cx).is_focused(w) => return,
                    "escape" => ws.close_terminal_find(w, cx),
                    "enter" => ws.step_match(if e.keystroke.modifiers.shift { -1 } else { 1 }, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }
}

impl Terminal {
    #[cfg(test)]
    fn find(&mut self, query: &str) -> Vec<Selection> {
        self.find_with_tail(query, None)
    }

    // xterm caps decorations, but navigation can select one additional match.
    fn find_with_tail(&mut self, query: &str, seek: Option<Seek>) -> Vec<Selection> {
        if query.is_empty() {
            return Vec::new();
        }
        let pattern = if self.find_regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let Ok(re) = regex::RegexBuilder::new(&pattern)
            .case_insensitive(!self.find_case)
            .build()
        else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        let (rows, cols) = self.screen().size();
        let end = self.screen().scrollback_len() + usize::from(rows.get());
        let mut text = String::new();
        let mut columns = Vec::new();
        let mut tail = None;
        self.visit_rows_while(0..end, |screen, index, row| {
            for col in 0..cols.get() {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation()
                    || (!cell.has_contents() && col == cols.get() - 1 && screen.row_wrapped(row))
                {
                    continue;
                }
                if cell.has_contents() {
                    text.push_str(cell.contents());
                } else {
                    text.push(' ');
                }
                columns.resize(
                    text.len(),
                    (index, col, col + if cell.is_wide() { 2 } else { 1 }),
                );
            }
            // Join soft wraps only. Each UTF-8 byte maps to the owning terminal cell.
            if screen.row_wrapped(row) && index + 1 < end {
                return true;
            }
            for found in re
                .find_iter(text.trim_end_matches(' '))
                .filter(|m| !m.is_empty())
            {
                let (start, left, _) = columns[found.start()];
                let (end, _, right) = columns[found.end() - 1];
                let hit = Selection {
                    column: false,
                    anchor: (start, left),
                    head: (end, right),
                };
                if hits.len() < HIGHLIGHT_LIMIT {
                    hits.push(hit);
                    if hits.len() == HIGHLIGHT_LIMIT
                        && match seek {
                            None => true,
                            Some(Seek::After(pos)) => hit.anchor > pos,
                            Some(Seek::Before(pos) | Seek::Through(pos)) => hit.anchor >= pos,
                            Some(Seek::Last) => false,
                        }
                    {
                        return false;
                    }
                } else {
                    match seek {
                        Some(Seek::After(pos)) if hit.anchor <= pos => continue,
                        Some(Seek::After(_)) => {
                            tail = Some(hit);
                            return false;
                        }
                        Some(Seek::Before(pos)) if hit.anchor >= pos => return false,
                        Some(Seek::Through(pos)) if hit.anchor > pos => return false,
                        _ => tail = Some(hit),
                    }
                }
            }
            text.clear();
            columns.clear();
            true
        });
        hits.extend(tail);
        hits
    }

    #[cfg(test)]
    pub(super) fn set_test_search(&mut self, w: &mut Window, cx: &mut App, query: &str) {
        let results = self.find(query);
        self.search = Some(Search {
            input: cx.new(|cx| InputState::new(w, cx)),
            current: results.len().saturating_sub(1),
            miss: false,
            timer: None,
            dirty: false,
            refresh: None,
            results,
        });
        self.highlight_match();
    }

    fn update_find(&mut self, id: String, passive: bool, cx: &mut Context<Workspace>) {
        let Some(search) = self.search.as_ref() else {
            return;
        };
        let query = search.input.read(cx).value().to_string();
        let seek = search
            .results
            .get(search.current)
            .filter(|_| passive)
            .map(|hit| Seek::Through(hit.anchor));
        let results = self.find_with_tail(&query, seek);
        if let Some(search) = &mut self.search {
            search.refresh = None;
            search.dirty = false;
            let old = search.results.get(search.current).map(|hit| hit.anchor);
            search.current = if passive {
                old.map_or(results.len(), |anchor| {
                    results.partition_point(|hit| hit.anchor <= anchor)
                })
                .saturating_sub(1)
            } else {
                0
            };
            if results.is_empty() && passive && (search.miss || search.timer.is_some()) {
                return;
            }
            search.miss = false;
            search.timer = (!query.is_empty() && results.is_empty()).then(|| {
                cx.spawn(async move |view, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(350))
                        .await;
                    let _ = view.update(cx, |ws, cx| {
                        if let Some(search) = ws
                            .sessions
                            .screens
                            .get_mut(&id)
                            .and_then(|t| t.search.as_mut())
                        {
                            search.miss = true;
                            cx.notify();
                        }
                    });
                })
            });
            search.results = results;
            if !passive {
                self.highlight_match();
            } else if self.selection.is_none() || self.selection.map(|s| s.anchor) == old {
                self.selection = search.results.get(search.current).copied();
            }
            cx.notify();
        }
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
        cx.subscribe(&input, move |ws, _, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change)
                || ws.sessions.pane_id() != Some(id.as_str())
                || !ws.terminal_allowed()
            {
                return;
            }
            ws.refresh_find(cx);
        })
        .detach();
        input.update(cx, |input, cx| input.focus(w, cx));
        term.search = Some(Search {
            input,
            results: Vec::new(),
            current: 0,
            miss: false,
            timer: None,
            dirty: false,
            refresh: None,
        });
        cx.notify();
    }

    fn refresh_find(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        let Some(term) = self.active_terminal_mut() else {
            return;
        };
        term.update_find(id, false, cx);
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
        {
            let anchor = search.results.get(search.current).map(|hit| hit.anchor);
            let stale = search.dirty || search.refresh.is_some();
            let boundary = match step {
                -1 => search.current == 0 || search.current >= HIGHLIGHT_LIMIT,
                _ => search.current + 1 >= HIGHLIGHT_LIMIT,
            };
            if stale || (boundary && search.results.len() >= HIGHLIGHT_LIMIT) {
                let query = search.input.read(cx).value();
                let seek = match (step, anchor) {
                    (-1, _) if search.current == 0 => Some(Seek::Last),
                    (-1, Some(pos)) => Some(Seek::Before(pos)),
                    (_, Some(pos)) => Some(Seek::After(pos)),
                    _ => None,
                };
                let results = term.find_with_tail(&query, seek);
                let search = term.search.as_mut().unwrap();
                search.refresh = None;
                search.dirty = false;
                search.timer = None;
                search.miss = !query.is_empty() && results.is_empty();
                search.current = match seek {
                    Some(Seek::After(pos)) => {
                        let next = results.partition_point(|hit| hit.anchor <= pos);
                        if next < results.len() { next } else { 0 }
                    }
                    Some(Seek::Before(pos)) => results
                        .partition_point(|hit| hit.anchor < pos)
                        .checked_sub(1)
                        .unwrap_or_else(|| results.len().saturating_sub(1)),
                    Some(Seek::Last) => results.len().saturating_sub(1),
                    _ => 0,
                };
                search.results = results;
            } else if search.results.is_empty() {
                search.timer = None;
                search.miss = !search.input.read(cx).value().is_empty();
            } else {
                search.current = (search.current as isize + step)
                    .rem_euclid(search.results.len() as isize)
                    as usize;
            }
            term.highlight_match();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
