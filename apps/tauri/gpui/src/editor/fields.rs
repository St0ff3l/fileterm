use gpui_kit::{
    Context, Div, Focusable, FontWeight, Role, SharedString, Window,
    component::{
        Disableable, IndexPath, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        select::{Select, SelectEvent, SelectItem, SelectState},
    },
    div,
    prelude::*,
    px,
};
use serde_json::Value;

use super::{
    Editor,
    network::{proxy_field, proxy_mode},
    options::rdp_mode,
    protocol,
};
use crate::{Palette, Workspace, tr};

#[derive(Clone)]
pub(crate) struct Choice(pub String, pub String);

impl SelectItem for Choice {
    type Value = String;
    fn title(&self) -> SharedString {
        self.1.clone().into()
    }
    fn value(&self) -> &String {
        &self.0
    }
}

pub(super) struct Form<'a, 'b> {
    pub editor: &'a Editor,
    pub palette: Palette,
    pub zh: bool,
    pub mask_addresses: bool,
    pub profiles: &'a [Value],
    pub collapse_transfers: bool,
    pub window: &'a mut Window,
    pub cx: &'a mut Context<'b, Workspace>,
}

pub(super) fn row() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .w_full()
        .min_w_0()
        .flex_shrink_0()
}

pub(super) fn group(p: Palette, label: &'static str) -> Div {
    let surface = if p.dark { p.panel } else { p.section };
    let radius = px(if p.dark { 0. } else { 6. });
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .mt(px(8.))
        .gap(px(10.))
        .pt(px(18.))
        .pb(px(21.))
        .px(px(13.))
        .rounded(radius)
        .bg(surface)
        // GPUI paints a parent border over its children. Place the outline
        // behind the legend so its padded background leaves a clean gap.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(radius)
                .border_1()
                .border_color(if p.dark {
                    p.text.opacity(0.1)
                } else {
                    p.border_default
                }),
        )
        .child(
            div()
                .absolute()
                .top(px(-8.))
                .left(px(11.))
                .px(px(8.))
                .bg(surface)
                .text_color(p.text)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.))
                .line_height(px(16.))
                .child(label),
        )
}

pub(super) fn field(label: &'static str) -> Div {
    field_with_label(label, false, true)
}

fn field_with_label(label: &'static str, toggle: bool, colon: bool) -> Div {
    div()
        .flex()
        .flex_grow(1.)
        .min_w_0()
        .items_center()
        .gap(px(6.))
        .when(!label.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .w(px(72.))
                    .font_weight(FontWeight::NORMAL)
                    .text_size(px(13.))
                    .line_height(px(if toggle { 20.8 } else { 15.6 }))
                    .pt(px(if toggle { 2. } else { 1. }))
                    .child(if colon {
                        format!("{label}:")
                    } else {
                        label.to_string()
                    }),
            )
        })
}

impl Form<'_, '_> {
    pub(super) fn key(&self, key: &str) -> SharedString {
        format!("{}-{key}", self.editor.revision).into()
    }

    pub fn hint(&self, text: &'static str) -> Div {
        div()
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(self.palette.muted)
            .child(text)
    }

    pub fn input(&mut self, key: &'static str, label: &'static str, hint: &'static str) -> Div {
        let masked = matches!(
            key,
            "password" | "sudoPassword" | "suPassword" | "otpSecret" | "proxyPassword"
        ) || (self.mask_addresses
            && matches!(
                key,
                "host"
                    | "username"
                    | "port"
                    | "devicePath"
                    | "proxyHost"
                    | "proxyPort"
                    | "proxyUsername"
            ));
        let form = &self.editor.form;
        let saved = match key {
            "password" => form["hasSavedPassword"] == true,
            "sudoPassword" => form["hasSavedSudoPassword"] == true,
            "suPassword" => form["hasSavedSuPassword"] == true,
            "otpSecret" => form["hasSavedOtpSecret"] == true,
            _ => false,
        };
        let cleared = saved && form.get(key) == Some(&Value::Null);
        let hint = if cleared {
            tr(
                self.zh,
                "保存时将清除已保存的{label}",
                "The saved {label} will be cleared when you save",
            )
        } else if saved {
            tr(
                self.zh,
                "留空保留已保存的{label}",
                "Leave blank to keep the saved {label}",
            )
        } else if matches!(
            key,
            "password" | "suPassword" | "sudoPassword" | "otpSecret"
        ) {
            tr(self.zh, "输入{label}", "Enter {label}")
        } else {
            hint
        }
        .replace("{label}", label);
        let field_value = proxy_field(key)
            .map(|field| &form["proxy"][field])
            .unwrap_or(&form[key]);
        let value = match field_value {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => String::new(),
        };
        let view = self.cx.weak_entity();
        let input = self.window.use_keyed_state(
            self.key(key),
            self.cx,
            |window, cx: &mut Context<InputState>| {
                cx.subscribe_self(move |input, event: &InputEvent, cx| {
                    let _ = view.update(cx, |view, cx| {
                        if let Some(editor) = &mut view.editor
                            && !editor.testing
                        {
                            match event {
                                InputEvent::Change => {
                                    editor.change(key, input.value().to_string().into());
                                    cx.notify();
                                }
                                InputEvent::PressEnter { .. } => view.submit_editor(false, cx),
                                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                            }
                        }
                    });
                })
                .detach();
                InputState::new(window, cx)
                    .masked(masked)
                    .default_value(value)
                    .placeholder(hint)
            },
        );
        let disabled = self.editor.testing
            || cleared
            || (key == "remotePath" && form["type"] == "ssh" && form["followShellCwd"] == true)
            || (key == "password" && form["useEmptyPassword"] == true);
        let focused = input
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        if masked && !focused && !input.read(self.cx).presentation().is_masked() {
            input.update(self.cx, |state, cx| state.set_masked(true, self.window, cx));
        }
        let p = self.palette;
        let input = Styled::h(Input::new(&input), px(36.))
            .id(format!("editor-input-{key}"))
            .aria_label(if label.is_empty() { key } else { label })
            .accessibility_id(key)
            .readonly(key == "sessionLogDirectory")
            .when(masked && focused, |input| input.mask_toggle())
            .focus_bordered(false)
            .bg(p.input)
            .border_color(if focused {
                p.text.opacity(0.38)
            } else {
                p.border
            })
            .px(px(10.))
            .disabled(disabled)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(13.))
            .line_height(px(15.6))
            .rounded(px(4.));
        let input = div().flex_1().min_w_0().child(input);
        let stacked = matches!(
            key,
            "username"
                | "password"
                | "sudoPassword"
                | "suPassword"
                | "otpSecret"
                | "otpPrompt"
                | "certificateFingerprint"
        ) && matches!(form["type"].as_str(), Some("ssh" | "sftp" | "ftp"));
        let button = saved.then(|| {
            let title = if cleared {
                tr(self.zh, "撤销", "Undo")
            } else {
                tr(self.zh, "清除", "Clear")
            };
            Button::new(format!("clear-{key}"))
                .ghost()
                .small()
                .h(px(22.))
                .label(title)
                .disabled(self.editor.testing)
                .on_click(self.cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = &mut view.editor {
                        editor.change(key, if cleared { "".into() } else { Value::Null });
                        editor.revision = fileterm_lib::storage::new_id("draft");
                        cx.notify();
                    }
                }))
        });
        if stacked {
            let line = self
                .credential_label(key, label, saved && !cleared)
                .children(button);
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(6.))
                .h(px(64.))
                .child(line)
                .child(input)
        } else {
            let omit_colon =
                key == "port" || (form["type"] == "rdp" && matches!(key, "username" | "rdpDomain"));
            let label = if key == "password"
                && (form["type"] == "vnc"
                    || (form["rdpTlsOnly"] == true && form["rdpPromptForLogin"] == true))
            {
                tr(self.zh, "密码(可选)", "Password (optional)")
            } else {
                label
            };
            field_with_label(label, false, !omit_colon)
                .child(input)
                .children(button)
        }
    }

    pub fn multiline(&mut self, key: &'static str, label: &'static str, hint: &'static str) -> Div {
        let value = self.editor.form[key]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let view = self.cx.weak_entity();
        let state = self.window.use_keyed_state(
            self.key(key),
            self.cx,
            |window, cx: &mut Context<TextareaState>| {
                cx.subscribe_self(move |state, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor {
                                editor.change(key, state.value().to_string().into());
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
                TextareaState::new(window, cx)
                    .rows(2)
                    .default_value(value)
                    .placeholder(hint)
            },
        );
        let focused = state
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        let p = self.palette;
        field(label).items_start().child(
            div().flex_1().min_w_0().child(
                Textarea::new(&state)
                    .h(px(72.))
                    .bordered(false)
                    .border_1()
                    .bg(p.input)
                    .border_color(if focused {
                        p.text.opacity(0.38)
                    } else {
                        p.border
                    })
                    .rounded(px(4.))
                    .aria_label(label)
                    .disabled(self.editor.testing)
                    .text_size(px(13.)),
            ),
        )
    }

    pub fn select(
        &mut self,
        key: &'static str,
        label: &'static str,
        items: &[(&str, &str)],
    ) -> Div {
        self.choices(
            key,
            label,
            items
                .iter()
                .map(|(id, name)| Choice((*id).into(), (*name).into()))
                .collect(),
        )
    }

    pub fn choices(&mut self, key: &'static str, label: &'static str, items: Vec<Choice>) -> Div {
        let value = if key == "protocol" {
            protocol(&self.editor.form).to_string()
        } else if key == "rdpMode" {
            rdp_mode(&self.editor.form).to_string()
        } else if key == "proxyMode" {
            proxy_mode(&self.editor.form)
        } else if let Some(field) = proxy_field(key) {
            self.editor.form["proxy"][field]
                .as_str()
                .unwrap_or_default()
                .to_string()
        } else if let Some(number) = self.editor.form[key].as_u64() {
            number.to_string()
        } else {
            self.editor.form[key]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let index = items
            .iter()
            .position(|item| item.0 == value)
            .or_else(|| (value.is_empty() && !items.is_empty()).then_some(0));
        let view = self.cx.weak_entity();
        let state = self.window.use_keyed_state(
            self.key(key),
            self.cx,
            |window, cx: &mut Context<SelectState<Vec<Choice>>>| {
                cx.subscribe_self(move |_, event: &SelectEvent<Vec<Choice>>, cx| {
                    if let SelectEvent::Confirm(Some(selected)) = event {
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor
                                && !editor.testing
                            {
                                editor.change(key, selected.clone().into());
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
                SelectState::new(items, index.map(IndexPath::new), window, cx)
            },
        );
        let placeholder = if value.is_empty() {
            tr(self.zh, "请选择", "Select").to_owned()
        } else {
            value
        };
        super::terminal::select_field(key, label).child(
            div().flex_1().min_w_0().child(
                Select::new(&state)
                    .appearance(false)
                    .bg(self.palette.input)
                    .text_color(self.palette.text)
                    .font_weight(FontWeight::NORMAL)
                    .line_height(px(15.6))
                    .border_color(self.palette.border)
                    .rounded(px(4.))
                    .px(px(10.))
                    .accessibility_label(if label.is_empty() { key } else { label })
                    .accessibility_id(key)
                    .placeholder(placeholder)
                    .disabled(
                        self.editor.testing
                            || (key == "resourceMonitoringIntervalSeconds"
                                && self.editor.form["enableResourceMonitoring"] == false),
                    )
                    .h(px(36.))
                    .text_size(px(13.)),
            ),
        )
    }

    pub fn check(&self, key: &'static str, label: &'static str, fallback: bool) -> Div {
        self.checkbox(key, label, fallback, false)
    }

    pub(super) fn checkbox(
        &self,
        key: &'static str,
        label: &'static str,
        fallback: bool,
        compact: bool,
    ) -> Div {
        let p = self.palette;
        let stacked = matches!(key, "lowResource" | "followShellCwd");
        let clipboard = key == "desktopClipboard";
        let checked = self.editor.form[key].as_bool().unwrap_or(fallback);
        let serial = key == "sshInputCompatibility" || key.starts_with("sessionLog");
        let auto_rts = matches!(key, "rtsOnOpen" | "rtsOnClose")
            && (self.editor.form["flowControl"] == "hardware"
                || self.editor.form["rs485Mode"] == "half-duplex");
        let button = Button::new(key)
            .custom(ButtonCustomVariant::new(self.cx).foreground(p.text))
            .role(Role::CheckBox)
            .h(px(if compact {
                18.2
            } else if clipboard || serial {
                15.
            } else {
                24.
            }))
            .p_0()
            .gap(px(if clipboard {
                64.
            } else if serial {
                6.
            } else {
                8.
            }))
            .child(self.selection_mark(checked))
            .when(!stacked, |button| {
                button.child(
                    div()
                        .font_weight(if compact {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_size(px(13.))
                        .line_height(px(15.))
                        .child(label),
                )
            })
            .accessibility_label(label)
            .toggled(checked)
            .disabled(self.editor.testing || auto_rts)
            .on_click(self.cx.listener(move |view, _, _, cx| {
                if let Some(editor) = &mut view.editor {
                    editor.change(key, (!checked).into());
                    cx.notify();
                }
            }));
        let line = if stacked {
            field_with_label(label, true, true)
                .flex_grow(0.)
                .flex_shrink_0()
        } else {
            div().flex()
        };
        line.child(button)
    }

    pub(super) fn selection_mark(&self, checked: bool) -> Div {
        let p = self.palette;
        let scale = self.window.scale_factor();
        let diameter = |size: f32| px((size * scale).round() / scale);
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(diameter(14.))
            .mt(px(1.))
            .flex_shrink_0()
            .rounded_full()
            .bg(p.bg)
            .border_1()
            .border_color(if checked { p.highlight } else { p.border })
            .when(checked, |d| {
                d.child(div().size(diameter(7.)).rounded_full().bg(p.highlight))
            })
    }
}
