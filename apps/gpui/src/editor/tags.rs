use super::fields::Form;
use crate::{
    Palette, Workspace,
    chrome::HoverButton,
    icon, motion, tr,
    ui::{text, unit},
};
use gpui_kit::{
    Animation, AnimationExt, BoxShadow, ClickEvent, Context, Div, Entity, Focusable, FontWeight,
    KeyDownEvent, MouseButton, MouseDownEvent, Role, Styled, TestSupportExt,
    component::input::{Input, InputEvent, InputState},
    deferred, div,
    prelude::*,
    relative, rgba,
};
use serde_json::Value;
use std::{collections::HashSet, time::Duration};

fn distinct<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .map(str::to_owned)
        .collect()
}

pub(super) fn group_names(
    zh: bool,
    folders: &[Value],
    profiles: &[Value],
    form: &Value,
) -> Vec<String> {
    distinct(
        std::iter::once(tr(zh, "默认", "Default"))
            .chain(folders.iter().filter_map(|f| f["name"].as_str()))
            .chain(profiles.iter().filter_map(|p| p["group"].as_str()))
            .chain(form["group"].as_str()),
    )
}

fn tags(current: &Value) -> impl Iterator<Item = &str> {
    current
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn append_tags(current: &Value, raw: &str) -> Value {
    let combined = tags(current).chain(raw.split(['\n', '\r', ',', '，']));
    Value::from(distinct(combined))
}

fn suggestions(profiles: &[Value], selected: &[String], draft: &str) -> Vec<String> {
    let query = draft.trim().to_lowercase();
    let mut options = distinct(profiles.iter().flat_map(|p| tags(&p["tags"])));
    options.retain(|item| {
        !selected.contains(item) && (query.is_empty() || item.to_lowercase().contains(&query))
    });
    options.sort_by_cached_key(|item| (item.to_lowercase(), std::cmp::Reverse(item.clone())));
    options.truncate(8);
    options
}

#[derive(Default)]
struct Cursor {
    active: Option<usize>,
    dismissed: bool,
    hovered: bool,
}

impl Cursor {
    fn cycle(&mut self, down: bool, count: usize) {
        self.active = Some(match (down, self.active) {
            (true, None) => 0,
            (true, Some(i)) => (i + 1) % count,
            (false, Some(i)) if i > 0 && i < count => i - 1,
            _ => count - 1,
        });
    }
}

fn change_tags(
    view: &mut Workspace,
    revision: &str,
    cx: &mut Context<Workspace>,
    edit: impl FnOnce(&Value) -> Value,
) {
    if !view.store.locked
        && let Some(editor) = &mut view.editor
        && !editor.testing
        && editor.revision == revision
    {
        let next = edit(&editor.form["tags"]);
        editor.change("tags", next);
        cx.notify();
    }
}

impl Form<'_, '_> {
    fn tag_field(&mut self, cursor: &Entity<Cursor>) -> Entity<InputState> {
        let owner = self.cx.weak_entity();
        let revision = self.editor.revision.clone();
        let cursor = cursor.clone();
        self.window.use_keyed_state(
            self.key("tags"),
            self.cx,
            |w, cx: &mut Context<InputState>| {
                cx.subscribe_in(
                    &cx.entity(),
                    w,
                    move |input, _, event: &InputEvent, w, cx| {
                        let value = input.value();
                        let commit = match event {
                            InputEvent::Blur | InputEvent::PressEnter { .. } => {
                                !value.trim().is_empty()
                            }
                            InputEvent::Change => {
                                !input.is_composing() && value.contains([',', '，', '\r', '\n'])
                            }
                            InputEvent::Focus => false,
                        };
                        cursor.update(cx, |cursor, cx| {
                            cursor.active = None;
                            if matches!(event, InputEvent::Focus | InputEvent::Blur) {
                                cursor.dismissed = matches!(event, InputEvent::Blur);
                            }
                            cx.notify();
                        });
                        let _ = owner.update(cx, |view, cx| {
                            if commit {
                                change_tags(view, &revision, cx, |current| {
                                    append_tags(current, &value)
                                });
                            } else {
                                // Suggestions live in the editor, outside the input view.
                                cx.notify();
                            }
                        });
                        if commit {
                            input.set_value("", w, cx);
                        }
                    },
                )
                .detach();
                InputState::new(w, cx)
            },
        )
    }

    pub(super) fn tags(&mut self) -> Div {
        let p = self.palette;
        let label = tr(self.zh, "标签", "Tags");
        let disabled = self.editor.testing;
        let selected = distinct(tags(&self.editor.form["tags"]));
        let cursor = self
            .window
            .use_keyed_state(self.key("tag-cursor"), self.cx, |_, _| Cursor::default());
        let state = self.tag_field(&cursor);
        let placeholder = if selected.is_empty() {
            tr(
                self.zh,
                "输入标签后按回车添加",
                "Type a tag and press Enter",
            )
        } else {
            ""
        };
        if state.read(self.cx).presentation().placeholder().as_ref() != placeholder {
            state.update(self.cx, |s, cx| {
                s.set_placeholder(placeholder, self.window, cx)
            });
        }
        let focus = state.read(self.cx).focus_handle(self.cx);
        let focused = focus.is_focused(self.window);
        let active = cursor.read(self.cx).active;
        let options = if focused && !disabled && !cursor.read(self.cx).dismissed {
            suggestions(self.profiles, &selected, &state.read(self.cx).value())
        } else {
            Vec::new()
        };
        let open = !options.is_empty();
        let revision = self.editor.revision.clone();
        let keys = cursor.clone();
        let input = state.clone();
        let field_focus = focus.clone();
        let pointer = cursor.clone();
        let normal =
            gpui_kit::base::Transition::new(Duration::from_millis(150)).ease(motion::ease_out);
        let hover = gpui_kit::base::transition(
            "editor-tags-hover",
            if !disabled && pointer.read(self.cx).hovered {
                1f32
            } else {
                0.
            },
            normal.clone(),
            self.window,
            self.cx,
        );
        let amount = gpui_kit::base::transition(
            "editor-tags-focus",
            if !disabled && focused { 1f32 } else { 0. },
            normal,
            self.window,
            self.cx,
        );
        let shell = div()
            .id("editor-tags-shell")
            .relative()
            .role(Role::EditableComboBox)
            .aria_label(label)
            .aria_expanded(open)
            .flex()
            .w_full()
            .flex_wrap()
            .min_w_0()
            .items_center()
            .gap(unit(5.))
            .min_h(unit(36.))
            .py(unit(4.))
            .px(unit(8.))
            .rounded(unit(4.))
            .border_1()
            .border_color(p.hover_color(p.border, p.border_default, hover))
            .bg(p.input)
            .on_hover(move |inside, _, cx| {
                pointer.update(cx, |state, cx| {
                    state.hovered = *inside;
                    cx.notify();
                });
            })
            .when(disabled, |d| d.opacity(0.55).cursor_not_allowed())
            .when(!disabled, |d| {
                d.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| field_focus.focus(w, cx))
            })
            .capture_key_down(self.cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                if disabled
                    || input.read(cx).is_composing()
                    || !input.read(cx).focus_handle(cx).is_focused(w)
                {
                    return;
                }
                let Some(editor) = ws
                    .editor
                    .as_ref()
                    .filter(|editor| editor.revision == revision && !editor.testing)
                else {
                    return;
                };
                let draft = input.read(cx).value();
                let key = e.keystroke.key.as_str();
                match key {
                    "up" | "down" | "escape" | "enter" if open => {
                        let known = distinct(tags(&editor.form["tags"]));
                        let filtered = suggestions(&ws.store.profiles, &known, &draft);
                        if filtered.is_empty() {
                            return;
                        }
                        match key {
                            "escape" => keys.update(cx, |c, _| {
                                c.dismissed = true;
                                c.active = None;
                            }),
                            "enter" => {
                                let Some(item) = keys.read(cx).active.and_then(|i| filtered.get(i))
                                else {
                                    return;
                                };
                                change_tags(ws, &revision, cx, |current| {
                                    append_tags(current, item)
                                });
                                keys.update(cx, |c, _| c.active = None);
                                input.update(cx, |s, cx| s.set_value("", w, cx));
                            }
                            _ => keys.update(cx, |c, _| c.cycle(key == "down", filtered.len())),
                        }
                    }
                    "backspace"
                        if draft.is_empty() && tags(&editor.form["tags"]).next().is_some() =>
                    {
                        change_tags(ws, &revision, cx, |current| {
                            let mut values = distinct(tags(current));
                            values.pop();
                            values.into()
                        });
                        keys.update(cx, |c, _| c.active = None);
                    }
                    _ => return,
                }
                w.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }));
        let mut shell = shell
            .when(amount > 0., |d| {
                let mut theme = p;
                theme.input_focus = p.hover_color(p.input, p.input_focus, amount);
                theme.input_focus_inset = p.input_focus_inset.opacity(amount);
                theme.input_focus_outer = p.input_focus_outer.opacity(amount);
                theme.focused_field(d, "editor-tags-inset")
            })
            .test_support();
        for (index, tag) in selected.iter().enumerate() {
            let caption = tag.clone();
            let mut chip = div()
                .id(("editor-tag", index))
                .test_support()
                .flex()
                .items_center()
                .gap(unit(4.))
                .max_w_full()
                .h(unit(24.))
                .pl(unit(8.))
                .pr(unit(6.))
                .rounded(unit(4.))
                .border_1()
                .border_color(p.border)
                .bg(p.chip)
                .text_color(p.text)
                .text_size(text(11.))
                .line_height(text(11.))
                .font_weight(FontWeight::MEDIUM)
                .tooltip(move |w, cx| crate::ui::compact_tip(caption.clone(), w, cx))
                .child(div().min_w_0().truncate().child(tag.clone()));
            if !disabled {
                let revision = self.editor.revision.clone();
                let target = tag.clone();
                let button = div()
                    .id(format!("editor-remove-tag-{index}"))
                    .role(Role::Button)
                    .aria_label(format!("{}: {tag}", tr(self.zh, "移除标签", "Remove tag")))
                    .tab_index(0)
                    .cursor_pointer()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(unit(2.))
                    .size(unit(16.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(self.cx.listener(move |ws, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        change_tags(ws, &revision, cx, |current| {
                            let mut values = distinct(tags(current));
                            values.retain(|value| value != &target);
                            values.into()
                        });
                    }));
                chip = chip.child(
                    HoverButton::new(button, move |d, t| {
                        d.bg(p.hover.opacity(t)).child(icon(
                            "app-close",
                            11.,
                            p.hover_color(p.faint, p.text, t),
                        ))
                    })
                    .fast_transition(false),
                );
            }
            shell = shell.child(chip);
        }
        shell = shell.child(
            div()
                .min_w(unit(64.))
                .flex_grow(1.)
                .flex_shrink(1.)
                .flex_basis(unit(88.))
                .child(
                    Styled::h(Input::new(&state), unit(26.))
                        .id("editor-input-tags")
                        .aria_label(label)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .px(unit(2.))
                        .py_0()
                        .text_size(text(13.))
                        .disabled(disabled),
                ),
        );
        let mut field = div().relative().flex_1().min_w_0().child(shell);
        if open {
            field = field.child(self.tag_menu(options, active, state, cursor, p));
        }
        div()
            .flex()
            .w_full()
            .min_w_0()
            .items_start()
            .gap(unit(6.))
            .child(
                div()
                    .id("editor-tags-label")
                    .test_support()
                    .flex()
                    .items_center()
                    .w(unit(72.))
                    .flex_none()
                    .min_h(unit(36.))
                    .font_weight(FontWeight::NORMAL)
                    .text_size(text(13.))
                    .line_height(text(15.6))
                    .pt(unit(1.))
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            w.prevent_default();
                            cx.stop_propagation();
                            focus.focus(w, cx);
                        })
                    })
                    .child(format!("{label}:")),
            )
            .child(field)
    }

    fn tag_menu(
        &self,
        options: Vec<String>,
        active: Option<usize>,
        input: Entity<InputState>,
        cursor: Entity<Cursor>,
        p: Palette,
    ) -> impl IntoElement + use<> {
        let rows = options.into_iter().enumerate().map(|(index, tag)| {
            let input = input.clone();
            let cursor = cursor.clone();
            let revision = self.editor.revision.clone();
            let caption = tag.clone();
            let selected = active == Some(index);
            let option = div()
                .id(("editor-tag-option", index))
                .role(Role::ListBoxOption)
                .aria_selected(selected)
                .aria_label(tag.clone())
                .h(unit(28.))
                .w_full()
                .flex()
                .items_center()
                .flex_none()
                .min_w_0()
                .px(unit(8.))
                .rounded(unit(4.))
                .cursor_pointer()
                .text_size(text(13.))
                .font_weight(FontWeight::NORMAL)
                .on_mouse_down(
                    MouseButton::Left,
                    self.cx.listener(move |ws, _: &MouseDownEvent, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation();
                        change_tags(ws, &revision, cx, |current| append_tags(current, &tag));
                        cursor.update(cx, |c, _| c.active = None);
                        input.update(cx, |s, cx| {
                            s.set_value("", w, cx);
                            s.focus(w, cx);
                        });
                    }),
                )
                .child(div().min_w_0().truncate().child(caption));
            HoverButton::new(option, move |d, t| {
                d.bg(p.hover.opacity(t))
                    .text_color(p.hover_color(p.menu_text, p.text, t))
            })
            .fast_transition(selected)
        });
        let shadow = if p.dark {
            BoxShadow::new(unit(0.), unit(16.), rgba(0x00000057).into()).blur_radius(unit(40.))
        } else {
            BoxShadow::new(unit(0.), unit(12.), rgba(0x0f172a1f).into()).blur_radius(unit(32.))
        };
        let menu = div()
            .id("editor-tag-suggestions")
            .role(Role::ListBox)
            .test_support()
            .absolute()
            .top(relative(1.))
            .left_0()
            .right_0()
            .mt(unit(4.))
            .occlude()
            .flex()
            .flex_col()
            .gap(unit(2.))
            .p(unit(4.))
            .border_1()
            .border_color(p.menu_border)
            .rounded(unit(10.))
            .bg(p.context_menu)
            .shadow(vec![shadow])
            .child(crate::scroll::bounded(
                "editor-tag-scroll",
                170.,
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(unit(2.))
                    .children(rows),
                p,
            ));
        if self.cx.reduce_motion() {
            deferred(menu)
        } else {
            deferred(menu.with_animation(
                "tag-options-enter",
                Animation::new(Duration::from_millis(180)),
                |menu, t| {
                    let amount = motion::ease_out(t);
                    menu.opacity(amount).mt(unit(4. * amount))
                },
            ))
        }
        .with_priority(40)
    }
}

#[cfg(test)]
mod tests;
