use super::{Editor, Form};
use crate::{
    Workspace,
    chrome::HoverButton,
    icon, tr,
    ui::{compact_tip, form_input, text, unit},
};
use gpui_kit::{
    ClickEvent, Context, Div, Entity, Focusable, FontWeight, MouseButton, Role, TestSupportExt,
    base::A11yDisabledExt,
    component::input::{InputEvent, InputState},
    div,
    prelude::*,
};
use serde_json::Value;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Secret {
    key: &'static str,
    label: &'static str,
    inline: bool,
    optional: bool,
    saved: bool,
    cleared: bool,
    disabled: bool,
}

impl Secret {
    fn new(editor: &Editor, profiles: &[Value], key: &'static str, label: &'static str) -> Self {
        let form = &editor.form;
        let editing = editor.editing_id().is_some();
        let saved = match key {
            "password" => {
                let copied = form["copyPasswordFromProfileId"]
                    .as_str()
                    .is_some_and(|id| {
                        profiles.iter().any(|profile| {
                            profile["id"] == id
                                && profile["type"] == form["type"]
                                && profile["hasSavedPassword"] == true
                        })
                    });
                (editing && form["hasSavedPassword"] == true || copied)
                    && !editor.svn_credentials_changed(profiles)
            }
            "sudoPassword" => editing && form["hasSavedSudoPassword"] == true,
            "suPassword" => editing && form["hasSavedSuPassword"] == true,
            "otpSecret" => editing && form["hasSavedOtpSecret"] == true,
            _ => false,
        };
        let cleared = saved && form.get(key) == Some(&Value::Null);
        let empty = key == "password"
            && matches!(form["type"].as_str(), Some("ssh" | "sftp"))
            && matches!(form["authType"].as_str(), Some("password" | "kubernetes"))
            && form["useEmptyPassword"] == true;
        Self {
            key,
            label,
            inline: matches!(
                form["type"].as_str(),
                Some("rdp" | "vnc" | "telnet" | "serial")
            ),
            optional: form["type"] == "vnc"
                || (form["type"] == "rdp"
                    && form["rdpTlsOnly"] == true
                    && form["rdpPromptForLogin"] == true),
            saved,
            cleared,
            disabled: editor.busy() || cleared || empty,
        }
    }

    fn placeholder(self, zh: bool) -> String {
        if self.cleared {
            tr(
                zh,
                "保存时将清除已保存的{label}",
                "The saved {label} will be cleared when you save",
            )
        } else if self.saved {
            tr(
                zh,
                "留空保留已保存的{label}",
                "Leave blank to keep the saved {label}",
            )
        } else {
            tr(zh, "输入{label}", "Enter {label}")
        }
        .replace("{label}", self.label)
    }
}

impl Form<'_, '_> {
    fn secret_state(&mut self, field: Secret) -> Entity<InputState> {
        let key = field.key;
        let revision = self.editor.revision.clone();
        let svn = key == "password" && self.editor.form["type"] == "svn";
        let version = if svn {
            self.editor.svn_password_revision
        } else {
            0
        };
        let owner = self.cx.weak_entity();
        // Recreate only this input on clear/undo so an unsaved replacement can
        // never return via Undo or the input widget's edit history.
        let id = format!(
            "{}-{version}-{}-{}",
            self.key(key),
            field.saved,
            field.cleared
        );
        self.window
            .use_keyed_state(id, self.cx, |w, cx: &mut Context<InputState>| {
                cx.subscribe_in(
                    &cx.entity(),
                    w,
                    move |input, _, event: &InputEvent, w, cx| {
                        if matches!(event, InputEvent::Change)
                            && input.value().is_empty()
                            && !input.presentation().is_masked()
                        {
                            input.set_masked(true, w, cx);
                        }
                        let _ = owner.update(cx, |ws, cx| {
                            if let Some(editor) = &mut ws.editor
                                && !ws.store.locked
                                && editor.revision == revision
                                && (!svn || editor.svn_password_revision == version)
                            {
                                let current =
                                    Secret::new(editor, &ws.store.profiles, key, field.label);
                                if current.disabled
                                    || current.saved != field.saved
                                    || current.cleared != field.cleared
                                {
                                    return;
                                }
                                match event {
                                    InputEvent::Change => {
                                        editor.change(key, input.value().to_string().into());
                                        cx.notify();
                                    }
                                    InputEvent::PressEnter { .. } => ws.submit_editor(false, cx),
                                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                                }
                            }
                        });
                    },
                )
                .detach();
                InputState::new(w, cx)
                    .masked(true)
                    .default_value(
                        self.editor.form[key]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                    )
                    .placeholder(field.placeholder(self.zh))
            })
    }

    fn secret_action(&self, field: Secret) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let key = field.key;
        let undo = field.cleared;
        let title = if undo {
            tr(zh, "撤销", "Undo").to_owned()
        } else {
            tr(zh, "清除已保存的{label}", "Clear saved {label}").replace("{label}", field.label)
        };
        let revision = self.editor.revision.clone();
        let busy = self.editor.busy();
        let font = if undo {
            10.
        } else if field.inline {
            12.
        } else {
            11.
        };
        let button = div()
            .id(format!("clear-{key}"))
            .role(Role::Button)
            .aria_label(title.clone())
            .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(unit(4.))
            .border_1()
            .rounded(unit(if field.inline && !undo { 4. } else { 5. }))
            .px(unit(if undo {
                6.
            } else if field.inline {
                10.
            } else {
                8.
            }))
            .min_h(unit(if undo {
                18.
            } else if field.inline {
                36.
            } else {
                24.
            }))
            .font_weight(FontWeight::MEDIUM)
            .text_size(text(font))
            .line_height(text(font * 1.2))
            .whitespace_nowrap()
            .when(busy, |d| d.opacity(0.5).cursor_not_allowed())
            .when(!busy, |d| {
                d.tab_index(0).cursor_pointer().on_click(self.cx.listener(
                    move |ws: &mut Workspace, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(editor) = &mut ws.editor
                            && !editor.busy()
                            && !ws.store.locked
                            && editor.revision == revision
                        {
                            let current = Secret::new(editor, &ws.store.profiles, key, field.label);
                            if !current.saved || current.cleared != undo {
                                return;
                            }
                            if key == "password"
                                && !undo
                                && matches!(editor.form["type"].as_str(), Some("ssh" | "sftp"))
                            {
                                editor.change("useEmptyPassword", false.into());
                            }
                            editor.change(key, if undo { "".into() } else { Value::Null });
                            cx.notify();
                        }
                    },
                ))
            })
            .when(!undo, |d| d.child(icon("app-trash", 13., p.danger)))
            .child(if undo {
                tr(zh, "撤销", "Undo")
            } else {
                tr(zh, "清除已保存", "Clear saved")
            });
        let highlight = move |d: gpui_kit::Stateful<Div>, t: f32| {
            if undo {
                d.bg(p.hover)
                    .border_color(p.hover_color(p.border, p.outline, t))
                    .text_color(p.hover_color(p.text, p.accent, t))
            } else {
                d.bg(p.danger.opacity(0.1 * t))
                    .border_color(p.hover_color(p.border, p.danger, t))
                    .text_color(p.danger)
            }
        };
        let mut action = div().flex().items_center().gap(unit(6.)).min_w_0();
        if undo {
            let message = field.placeholder(zh);
            action = action.when(field.inline, |d| d.flex_wrap()).child(
                div()
                    .id(format!("editor-pending-{key}"))
                    .test_support()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(text(11.))
                    .line_height(text(13.2))
                    .text_color(p.danger)
                    .tooltip(move |w, cx| compact_tip(message.clone(), w, cx))
                    .child(tr(zh, "保存时清除", "Clear on save")),
            );
        }
        if busy {
            action.child(highlight(button, 0.).test_support().a11y_disabled(true))
        } else {
            action.child(HoverButton::new(button, highlight))
        }
    }

    fn secret_wrap(&mut self, field: Secret, input: Entity<InputState>) -> Div {
        let p = self.palette;
        let key = field.key;
        let focused = input
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        if field.disabled && !input.read(self.cx).presentation().is_masked() {
            input.update(self.cx, |s, cx| s.set_masked(true, self.window, cx));
        }
        let mut wrap = div()
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .when_else(
                field.inline,
                |d| d.flex_grow(1.).flex_shrink(1.).flex_basis(unit(220.)),
                |d| d.w_full(),
            )
            .child(
                form_input(&input, p, self.window, self.cx)
                    .id(format!("editor-input-{key}"))
                    .aria_label(field.label)
                    .accessibility_id(key)
                    .w_full()
                    .pr(unit(36.))
                    .disabled(field.disabled),
            );
        let eye_focus = self
            .window
            .use_keyed_state(self.key(key).to_string() + "-eye", self.cx, |_, cx| {
                cx.focus_handle()
            })
            .read(self.cx)
            .clone();
        if (focused || eye_focus.is_focused(self.window)) && !field.disabled {
            let visible = !input.read(self.cx).presentation().is_masked();
            let title = if visible {
                tr(self.zh, "隐藏{label}", "Hide {label}")
            } else {
                tr(self.zh, "显示{label}", "Show {label}")
            }
            .replace("{label}", field.label);
            let revision = self.editor.revision.clone();
            wrap = wrap.child(
                div()
                    .id(format!("editor-eye-{key}"))
                    .role(Role::Button)
                    .track_focus(&eye_focus)
                    .tab_index(0)
                    .focus_visible(move |s| s.border_2().border_color(p.outline))
                    .aria_toggled(visible.into())
                    .aria_label(title.clone())
                    .test_support()
                    .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
                    .absolute()
                    .right(unit(6.))
                    .top(unit(6.))
                    .size(unit(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(p.button_radius(true))
                    .cursor_pointer()
                    .text_color(p.faint)
                    .hover(move |s| s.text_color(p.text))
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(self.cx.listener(move |ws, _: &ClickEvent, w, cx| {
                        cx.stop_propagation();
                        if !ws.store.locked
                            && ws
                                .editor
                                .as_ref()
                                .is_some_and(|e| !e.busy() && e.revision == revision)
                        {
                            input.update(cx, |s, cx| s.set_masked(visible, w, cx));
                            cx.notify();
                        }
                    }))
                    .child(crate::ui::inherited_icon(
                        if visible { "app-eye-off" } else { "app-eye" },
                        15.,
                    )),
            );
        }
        wrap
    }

    pub(super) fn secret_field(&mut self, key: &'static str, label: &'static str) -> Div {
        let field = Secret::new(self.editor, self.profiles, key, label);
        let input = self.secret_state(field);
        let focus = input.read(self.cx).focus_handle(self.cx);
        let wrap = self.secret_wrap(field, input);
        let action = field.saved.then(|| self.secret_action(field));
        let heading = if field.inline {
            div()
                .flex()
                .flex_col()
                .justify_center()
                .w(unit(72.))
                .flex_none()
                .min_h(unit(36.))
                .text_size(text(13.))
                .line_height(text(16.25))
                .font_weight(FontWeight::NORMAL)
                .child(format!("{label}:"))
                .when(field.optional, |d| {
                    d.child(
                        div()
                            .mt(unit(2.))
                            .whitespace_nowrap()
                            .text_color(self.palette.faint)
                            .text_size(text(11.))
                            .line_height(text(13.75))
                            .child(tr(self.zh, "(可选)", "(optional)")),
                    )
                })
        } else {
            self.credential_label(key, label, field.saved && !field.cleared)
                .flex_1()
        }
        .when(!field.disabled, |d| {
            d.on_mouse_down(MouseButton::Left, move |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation();
                focus.focus(w, cx);
            })
        });
        let content = if field.inline {
            div()
                .flex()
                .items_start()
                .gap(unit(6.))
                .child(heading)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_wrap()
                        .items_center()
                        .min_w_0()
                        .gap_x(unit(8.))
                        .gap_y(unit(6.))
                        .child(wrap)
                        .children(action),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .gap(unit(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(10.))
                        .min_h(unit(22.))
                        .child(heading)
                        .children(action),
                )
                .child(wrap)
        };
        div()
            .min_w_0()
            .child(content.id(format!("editor-secret-{key}")).test_support())
    }
}
