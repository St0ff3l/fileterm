use super::*;
use crate::Palette;
use gpui_kit::component::input::{Enter, Escape, Input, MoveDown, MoveUp};

impl Document {
    fn browse(&mut self, index: usize, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        let field = &self.search.fields[index];
        if let Some(value) =
            self.search.history[index].step(back, field.read(cx).value().to_string())
        {
            field.update(cx, |f, cx| {
                f.set_value(value.clone(), w, cx);
                f.select_all(w, cx)
            });
            if index == 0 {
                self.query(value, cx)
            }
        }
    }

    pub(in crate::file_editor) fn find_panel(
        &self,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.input.read(cx);
        let s = state.search_session();
        let hits = self.search.hits(&self.input, cx);
        let selected = state.selected_range();
        let index = hits.iter().take(MATCHES_LIMIT).position(|r| *r == selected);
        let invalid = s.matcher.is_invalid();
        let missing = hits.is_empty() && !s.query.is_empty();
        let status = if missing {
            "No results".into()
        } else if s.query.is_empty() {
            String::new()
        } else {
            let position = index.map_or_else(|| "?".to_owned(), |i| (i + 1).to_string());
            if hits.len() >= MATCHES_LIMIT {
                format!("{position} of {MATCHES_LIMIT}+")
            } else {
                format!("{position} of {}", hits.len())
            }
        };
        let replace = s.replace_mode;
        let blocked = hits.is_empty() || !self.editable(cx) || !state.is_replaceable();
        let color = |night, day| rgb(if p.dark { night } else { day });
        let button = |id: &'static str,
                      label: &'static str,
                      title: &'static str,
                      checked: bool,
                      disabled: bool| {
            p.action_button(id)
                .ghost()
                .w(unit(21.))
                .h(unit(22.))
                .p_0()
                .rounded(unit(3.))
                .label(label)
                .tooltip(title)
                .accessibility_label(title)
                .disabled(disabled)
                .when(checked, |b| {
                    b.bg(p.highlight.opacity(0.25))
                        .border_1()
                        .border_color(p.highlight)
                })
                .on_click(cx.listener(move |doc, _, w, cx| match id {
                    "find-close" => doc.close_find(w, cx),
                    "find-next" | "find-prev" => doc.find_next(id == "find-prev", cx),
                    "find-one" | "find-all" => doc.replace_hits(id == "find-all", w, cx),
                    "find-expand" => {
                        doc.input
                            .update(cx, |s, cx| s.set_search_replace_mode(!replace, cx));
                        cx.notify()
                    }
                    _ => doc.toggle_find(id, cx),
                }))
        };
        let field = |i: usize| {
            let input = &self.search.fields[i];
            let focused = input.read(cx).focus_handle(cx).is_focused(w);
            div()
                .flex()
                .items_center()
                .h(unit(26.))
                .flex_1()
                .min_w_0()
                .rounded(unit(3.))
                .bg(color(0x3c3c3c, 0xffffff))
                .border_1()
                .border_color(if focused {
                    color(0x007fd4, 0x0087e1).into()
                } else {
                    p.border_default.opacity(0.)
                })
                .capture_action(cx.listener(move |doc, _: &MoveUp, w, cx| {
                    doc.browse(i, true, w, cx);
                    cx.stop_propagation()
                }))
                .capture_action(cx.listener(move |doc, _: &MoveDown, w, cx| {
                    doc.browse(i, false, w, cx);
                    cx.stop_propagation()
                }))
                .capture_action(cx.listener(move |doc, _: &Enter, w, cx| {
                    if doc.find_shortcut("enter", w.modifiers(), w, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    if i == 0 {
                        doc.find_next(w.modifiers().shift, cx)
                    } else {
                        doc.replace_hits(false, w, cx)
                    }
                    cx.stop_propagation()
                }))
                .child(
                    Input::new(input)
                        .appearance(false)
                        .bordered(false)
                        .aria_label(if i == 0 { "Find" } else { "Replace" })
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .text_size(unit(13.)),
                )
        };
        let row = div()
            .flex()
            .items_center()
            .gap(unit(3.))
            .child(
                field(0)
                    .child(button("c", "Aa", "Match Case", !s.case_insensitive, false))
                    .child(button(
                        "w",
                        "ab",
                        "Match Whole Word",
                        s.is_whole_word(),
                        false,
                    ))
                    .child(button(
                        "r",
                        ".*",
                        "Use Regular Expression",
                        s.is_regex(),
                        false,
                    )),
            )
            .child(
                div()
                    .w(unit(64.))
                    .text_size(unit(12.))
                    .when(missing, |d| d.text_color(color(0xf48771, 0xa1260d)))
                    .child(status),
            )
            .child(button(
                "find-prev",
                "↑",
                "Previous Match",
                false,
                hits.is_empty(),
            ))
            .child(button(
                "find-next",
                "↓",
                "Next Match",
                false,
                hits.is_empty(),
            ))
            .child(button(
                "l",
                "≡",
                "Find in Selection",
                self.search.scope.is_some(),
                self.search.scope.is_none() && selected.is_empty(),
            ))
            .child(button("find-close", "×", "Close", false, false));
        let width = unit(560.).min((w.viewport_size().width - unit(52.)).max(px(0.)));
        div()
            .absolute()
            .top(unit(14.))
            .right(unit(23.))
            .w(width)
            .occlude()
            .bg(color(0x252526, 0xf3f3f3))
            .shadow_md()
            .py(unit(3.))
            .pr(unit(5.))
            .flex()
            .items_center()
            .capture_action(cx.listener(|doc, _: &Escape, w, cx| {
                doc.close_find(w, cx);
                cx.stop_propagation()
            }))
            .child(button(
                "find-expand",
                if replace { "⌄" } else { "›" },
                "Toggle Replace",
                false,
                !self.editable(cx),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(unit(3.))
                    .child(row)
                    .when(replace, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(unit(3.))
                                .pr(unit(119.))
                                .child(field(1).child(button(
                                    "p",
                                    "AB",
                                    "Preserve Case",
                                    self.search.preserve,
                                    false,
                                )))
                                .child(button("find-one", "⇥", "Replace", false, blocked))
                                .child(button("find-all", "⇉", "Replace All", false, blocked)),
                        )
                    })
                    .when(invalid, |d| {
                        let message = regex::Regex::new(&s.query)
                            .err()
                            .map(|e| {
                                match e
                                    .to_string()
                                    .lines()
                                    .last()
                                    .unwrap_or_default()
                                    .trim_start_matches("error: ")
                                {
                                    "unclosed character class" => {
                                        "Unterminated character class".into()
                                    }
                                    "unclosed group" => "Unterminated group".into(),
                                    other => other.to_string(),
                                }
                            })
                            .unwrap_or_default();
                        d.child(
                            div()
                                .w((width - unit(192.)).max(unit(100.)))
                                .bg(color(0x5a1d1d, 0xf2dede))
                                .border_1()
                                .border_color(color(0xbe1100, 0xbe1100))
                                .p(unit(4.))
                                .text_size(unit(12.))
                                .child(format!(
                                    "Invalid regular expression: /{}/gu: {message}",
                                    s.query
                                )),
                        )
                    }),
            )
    }
}
