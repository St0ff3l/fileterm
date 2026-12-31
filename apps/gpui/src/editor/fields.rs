mod alias;

use crate::ui::PanelButton as _;
use crate::ui::unit;
use gpui_kit::{
    Context, Div, Focusable, FontWeight, Role, SharedString, TestSupportExt, Window,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::{InputEvent, InputState, TextareaState},
        select::{SelectEvent, SelectState},
    },
    div,
    prelude::*,
};
use serde_json::Value;

use super::{
    Editor,
    network::{proxy_field, proxy_mode},
    options::rdp_mode,
    protocol,
};
use crate::{Palette, Workspace, tr};

use crate::ui::select::{Choice, MenuItems};

pub(super) struct Form<'a, 'b> {
    pub editor: &'a Editor,
    pub rule_index: Option<usize>,
    pub palette: Palette,
    pub zh: bool,
    pub mask_addresses: bool,
    pub profiles: &'a [Value],
    pub collapse_transfers: bool,
    pub sidebar_defaults: &'a Value,
    pub window: &'a mut Window,
    pub cx: &'a mut Context<'b, Workspace>,
}

pub(crate) fn row() -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(16.))
        .w_full()
        .min_w_0()
        .flex_shrink_0()
}

pub(crate) fn group(p: Palette, label: &'static str) -> Div {
    // Center the legend on the fieldset line as its font size changes.
    let legend_height = if cfg!(target_os = "macos") && !label.is_ascii() {
        20.
    } else {
        16.
    };
    let surface = if p.dark { p.panel } else { p.section };
    let radius = unit(if p.dark { 0. } else { 6. });
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .mt(unit(8.))
        .gap(unit(10.))
        .pt(unit(18.))
        .pb(unit(21.))
        .px(unit(13.))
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
                .top(crate::ui::text(-legend_height * 0.5))
                .left(unit(11.))
                .px(unit(8.))
                .bg(surface)
                .text_color(p.text)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(crate::ui::text(14.))
                .line_height(crate::ui::text(legend_height))
                .child(label),
        )
}

pub(crate) fn field(label: &'static str) -> Div {
    field_with_label(label, false, true)
}

const LABEL_WIDTH: f32 = 72.;
const LABEL_GAP: f32 = 6.;

fn field_with_label(label: &'static str, toggle: bool, colon: bool) -> Div {
    div()
        .flex()
        .flex_grow(1.)
        .min_w_0()
        .items_center()
        .gap(unit(LABEL_GAP))
        .when(!label.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .w(unit(LABEL_WIDTH))
                    .font_weight(FontWeight::NORMAL)
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(if toggle { 20.8 } else { 15.6 }))
                    .pt(unit(if toggle { 2. } else { 1. }))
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
        if key == "name" && protocol(&self.editor.form) == "ssh-config" {
            return format!(
                "{}-{key}-{}",
                self.editor.revision, self.editor.alias_revision
            )
            .into();
        }
        if key == "adapterId" || key.starts_with("route") {
            return format!(
                "{}-{key}-{}",
                self.editor.revision, self.editor.interfaces.version
            )
            .into();
        }
        if key == "certificateFingerprint" {
            return format!(
                "{}-{key}-{}",
                self.editor.revision, self.editor.certificate_version
            )
            .into();
        }
        if key == "endpoint" {
            return format!(
                "{}-endpoint-{}-{}",
                self.editor.revision, self.editor.endpoint_version, self.mask_addresses
            )
            .into();
        }
        format!("{}-{}", self.editor.revision, self.field_id(key)).into()
    }

    fn field_id(&self, key: &str) -> String {
        if let Some(index) = self.rule_index {
            format!("forward-{index}-{key}")
        } else {
            key.to_owned()
        }
    }

    fn values(&self) -> &Value {
        let form = &self.editor.form;
        self.rule_index
            .map_or(form, |index| &form["forwards"][index])
    }

    pub fn hint(&self, text: &'static str) -> Div {
        div()
            .text_size(crate::ui::text(12.))
            .line_height(crate::ui::text(18.))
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
                    | "bindHost"
                    | "targetHost"
                    | "bindPort"
                    | "targetPort"
            ));
        let form = self.values();
        let saved = match key {
            "password" => {
                form["hasSavedPassword"] == true
                    && !self.editor.svn_credentials_changed(self.profiles)
            }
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
        let revision = self.editor.revision.clone();
        let index = self.rule_index;
        let disabled = self.editor.testing
            || cleared
            || (key == "remotePath"
                && form["type"] == "ssh"
                && form["followShellCwd"]
                    .as_bool()
                    .unwrap_or_else(|| super::draft::default_follow_shell_cwd(form)))
            || (key == "password"
                && matches!(form["authType"].as_str(), Some("password" | "kubernetes"))
                && form["useEmptyPassword"] == true);
        let stacked = matches!(
            key,
            "username"
                | "password"
                | "sudoPassword"
                | "suPassword"
                | "otpSecret"
                | "otpPrompt"
                | "certificateFingerprint"
        ) && matches!(form["type"].as_str(), Some("ssh" | "sftp" | "ftp" | "svn"));
        let form = &self.editor.form;
        let svn_secret = key == "password" && form["type"] == "svn";
        let password_revision = self.editor.svn_password_revision;
        let key_id = if svn_secret {
            format!("{}-{password_revision}-{saved}", self.key(key)).into()
        } else {
            self.key(key)
        };
        let input =
            self.window
                .use_keyed_state(key_id, self.cx, |window, cx: &mut Context<InputState>| {
                    cx.subscribe_self(move |input, event: &InputEvent, cx| {
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor
                                && !editor.testing
                                && !view.store.locked
                                && editor.revision == revision
                                && (!svn_secret
                                    || editor.svn_password_revision == password_revision)
                            {
                                match event {
                                    InputEvent::Change => {
                                        editor.change_field(
                                            index,
                                            key,
                                            input.value().to_string().into(),
                                        );
                                        cx.notify();
                                    }
                                    InputEvent::PressEnter { .. } => view.submit_editor(false, cx),
                                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                                }
                            }
                        });
                    })
                    .detach();
                    let mut input = InputState::new(window, cx).masked(masked);
                    if key == "otpPrompt" {
                        input = input.validate(|s, _| s.encode_utf16().count() <= 128);
                    }
                    input.default_value(value).placeholder(hint)
                });
        let focused = input
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        if masked && !focused && !input.read(self.cx).presentation().is_masked() {
            input.update(self.cx, |state, cx| state.set_masked(true, self.window, cx));
        }
        let p = self.palette;
        let input = crate::ui::form_input(&input, p, self.window, self.cx)
            .id(format!("editor-input-{}", self.field_id(key)))
            .aria_label(if label.is_empty() { key } else { label })
            .accessibility_id(key)
            .readonly(key == "sessionLogDirectory")
            .when(masked && focused, |input| input.mask_toggle())
            .disabled(disabled);
        let input = div().flex_1().min_w_0().child(input);
        let button = saved.then(|| {
            let title = if cleared {
                tr(self.zh, "撤销", "Undo")
            } else {
                tr(self.zh, "清除", "Clear")
            };
            self.palette
                .action_button(format!("clear-{key}"))
                .ghost()
                .small()
                .h(unit(22.))
                .toolbar_label(title)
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
                .gap(unit(6.))
                .h(unit(64.))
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
        let revision = self.editor.revision.clone();
        let state = self.window.use_keyed_state(
            self.key(key),
            self.cx,
            |window, cx: &mut Context<TextareaState>| {
                cx.subscribe_self(move |state, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor
                                && !view.store.locked
                                && editor.revision == revision
                            {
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
        field(label).items_start().child(
            div().flex_1().min_w_0().child(
                crate::ui::form_textarea(&state, self.palette, self.window, self.cx)
                    .h(unit(72.))
                    .aria_label(label)
                    .disabled(self.editor.testing),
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
        let serial = key == "endpoint" && self.editor.form["type"] == "serial";
        let value = if serial {
            self.editor.serial_selection().unwrap_or_default()
        } else if key == "protocol" {
            protocol(&self.editor.form).to_string()
        } else if key == "backspaceKey" && self.editor.form["type"] == "ssh" {
            super::terminal::ssh_backspace(self.editor.form[key].as_str()).to_owned()
        } else if key == "rdpMode" {
            rdp_mode(&self.editor.form).to_string()
        } else if key == "proxyMode" {
            proxy_mode(&self.editor.form)
        } else if key == "tunnelProfileId" {
            super::forwards::source(&self.editor.form).to_owned()
        } else if key == "adapterId" {
            self.editor.form["sshNetworkInterface"]["adapterId"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        } else if let Some(i) = super::jump::slot(key) {
            self.editor.hop_value(i, self.profiles)
        } else if key == "routeMode" {
            self.editor.route_mode().to_owned()
        } else if let Some(field) = proxy_field(key) {
            self.editor.form["proxy"][field]
                .as_str()
                .unwrap_or_default()
                .to_string()
        } else if let Some(number) = self.values()[key].as_u64() {
            number.to_string()
        } else {
            self.values()[key].as_str().unwrap_or_default().to_owned()
        };
        let revision = self.editor.revision.clone();
        let slot = self.rule_index;
        let endpoint_version = self.editor.endpoint_version.clone();
        let adapter_version = self.editor.interfaces.version.clone();
        let index = items
            .iter()
            .position(|item| item.0 == value)
            .or_else(|| (!serial && value.is_empty() && !items.is_empty()).then_some(0));
        let view = self.cx.weak_entity();
        // SelectState captures its options on creation. Refresh group labels and
        // selection when a snapshot or a locale change replaces the option set.
        let picker_key = if key == "group" {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut signature = DefaultHasher::new();
            for Choice(id, label) in &items {
                (id, label).hash(&mut signature);
            }
            format!("{}-{}", self.key(key), signature.finish()).into()
        } else {
            self.key(key)
        };
        let state = self.window.use_keyed_state(
            picker_key,
            self.cx,
            |window, cx: &mut Context<SelectState<MenuItems>>| {
                cx.subscribe_self(move |_, event: &SelectEvent<MenuItems>, cx| {
                    if let SelectEvent::Confirm(Some(selected)) = event {
                        let _ = view.update(cx, |view, cx| {
                            if let Some(editor) = &mut view.editor
                                && !editor.testing
                                && !view.store.locked
                                && editor.revision == revision
                            {
                                if key == "endpoint" && editor.endpoint_version != endpoint_version
                                {
                                    return;
                                }
                                if (key == "adapterId" || key.starts_with("route"))
                                    && editor.interfaces.version != adapter_version
                                {
                                    return;
                                }
                                if let Some(i) = super::jump::slot(key) {
                                    editor.change_hop(&view.store.profiles, i, selected);
                                } else {
                                    editor.change_field(slot, key, selected.clone().into());
                                }
                                if key == "protocol" {
                                    view.watch_endpoints(cx);
                                }
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
                SelectState::new(
                    MenuItems::from(items),
                    index.map(MenuItems::index),
                    window,
                    cx,
                )
            },
        );
        let aria_label = if serial {
            tr(
                self.zh,
                "选择已检测到的串口设备",
                "Select a detected serial port",
            )
        } else if label.is_empty() {
            key
        } else {
            label
        };
        let placeholder =
            if serial && self.editor.endpoints.is_empty() && self.editor.scan.is_none() {
                tr(
                    self.zh,
                    "未检测到串口设备，可手动输入路径",
                    "No serial ports detected. Enter a path manually.",
                )
                .to_owned()
            } else if serial {
                aria_label.to_owned()
            } else if value.is_empty() {
                tr(self.zh, "请选择", "Select").to_owned()
            } else {
                value
            };
        let ftp = matches!(key, "securityMode" | "transferMode");
        let field = if ftp {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(6.))
                .child(self.credential_label(key, label, false))
        } else if key == "protocol" {
            field("").mx(unit(-2.))
        } else if key == "routeMode" {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w_0()
                .gap(unit(6.))
                .child(
                    div()
                        .text_color(self.palette.muted)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(crate::ui::text(12.))
                        .line_height(crate::ui::text(15.6))
                        .child(label),
                )
        } else {
            super::terminal::select_field(key, label)
        };
        field.child(
            div()
                .when(key != "routeMode" && !ftp, |d| d.flex_1())
                .min_w_0()
                .child(crate::ui::select::form_field(
                    &state,
                    self.palette,
                    aria_label,
                    placeholder,
                    self.editor.testing
                        || (serial && self.editor.serial_picker_disabled())
                        || ((key.starts_with("route") || key.starts_with("jump"))
                            && self.editor.routing.busy())
                        || (key == "resourceMonitoringIntervalSeconds"
                            && self.editor.form["enableResourceMonitoring"] == false),
                ))
                .id(format!("editor-select-{}", self.field_id(key)))
                .test_support(),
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
        let checked = if key == "lowResource" {
            fallback
        } else {
            self.values()[key].as_bool().unwrap_or(fallback)
        };
        let index = self.rule_index;
        let revision = self.editor.revision.clone();
        let serial = key == "sshInputCompatibility" || key.starts_with("sessionLog");
        let auto_rts = matches!(key, "rtsOnOpen" | "rtsOnClose")
            && (self.editor.form["flowControl"] == "hardware"
                || self.editor.form["rs485Mode"] == "half-duplex");
        let button = Button::new(self.field_id(key))
            .custom(ButtonCustomVariant::new(self.cx).foreground(p.text))
            .role(Role::CheckBox)
            .h(unit(if compact {
                18.2
            } else if clipboard || serial {
                15.
            } else {
                24.
            }))
            .p_0()
            .child(
                if stacked {
                    field_with_label(label, true, true).flex_none()
                } else {
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(if clipboard || serial { LABEL_GAP } else { 8. }))
                }
                .child(
                    div()
                        .flex()
                        .when(clipboard, |d| d.w(unit(LABEL_WIDTH)))
                        .child(self.selection_mark(checked)),
                )
                .when(!stacked, |d| {
                    d.child(
                        div()
                            .font_weight(if compact {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_size(crate::ui::text(13.))
                            .line_height(crate::ui::text(15.))
                            .child(label)
                            .id(format!("editor-label-{}", self.field_id(key)))
                            .test_support(),
                    )
                }),
            )
            .accessibility_label(label)
            .toggled(checked)
            .disabled(self.editor.testing || auto_rts)
            .on_click(self.cx.listener(move |view, _, _, cx| {
                if let Some(editor) = &mut view.editor
                    && !view.store.locked
                    && editor.revision == revision
                {
                    editor.change_field(index, key, (!checked).into());
                    cx.notify();
                }
            }));
        div().flex().when(stacked, |d| d.flex_none()).child(button)
    }

    pub(super) fn selection_mark(&self, checked: bool) -> Div {
        let p = self.palette;
        let scale = self.window.scale_factor();
        let diameter = |size: f32| unit((size * scale).round() / scale);
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(diameter(14.))
            .mt(unit(1.))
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
