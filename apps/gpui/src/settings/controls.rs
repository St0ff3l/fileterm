use super::*;
use crate::ui::selection::SelectionControl;
pub(super) use crate::ui::selection::radio_mark;
use crate::ui::{typography::TrackedLabel, unit};
use gpui_kit::base::RadioGroup;

// Match .advanced-toggle-list. The kit group owns arrow navigation and tab stops.
pub(super) fn radio_options<T: Copy + PartialEq + 'static, const N: usize>(
    p: Palette,
    id: &'static str,
    choices: [(T, &'static str, &'static str); N],
    selected: Option<T>,
    disabled: bool,
    change: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> RadioGroup {
    let change = std::rc::Rc::new(change);
    RadioGroup::new(id)
        .flex()
        .flex_col()
        .flex_none()
        .border_1()
        .border_color(p.border)
        .rounded(unit(8.))
        .overflow_hidden()
        .children(
            choices
                .into_iter()
                .enumerate()
                .map(|(index, (value, title, detail))| {
                    let change = change.clone();
                    let checked = Some(value) == selected;
                    crate::ui::selection::radio_option((id, index), title, p, checked, disabled)
                        .set_position(index + 1, N)
                        .py(unit(10.))
                        .px(unit(12.))
                        .when(index != 0, |r| r.border_t_1().border_color(p.border))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(unit(3.))
                                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                                .child(hint(p, detail).text_color(p.muted)),
                        )
                        .on_change(move |active, _, w, cx| {
                            if active && !disabled && !checked {
                                change(&value, w, cx)
                            }
                        })
                }),
        )
}

pub(super) fn panel() -> Div {
    div().flex().flex_col().gap(unit(20.)).w_full().min_w_0()
}
pub(super) fn field_placeholder(
    key: &str,
    zh: bool,
    ai: &providers::Form,
    sync: &sync::SyncState,
) -> Option<&'static str> {
    match key {
        "apiKey" => Some(ai.key_placeholder(zh)),
        "name" => Some(tr(
            zh,
            "例如：OpenAI 或本地 Ollama",
            "e.g. OpenAI or local Ollama",
        )),
        "mcp-filter" => Some(tr(
            zh,
            "搜索名称、主机或协议…",
            "Search name, host or protocol…",
        )),
        "baseUrl" => Some("https://api.example.com/v1"),
        "model-custom" => Some(tr(
            zh,
            "输入模型 ID（例：deepseek-r1）",
            "Enter model ID (e.g. deepseek-r1)",
        )),
        "currentLockPassword" => Some(tr(zh, "输入当前主密码", "Enter current master password")),
        "lockPassword" => Some(tr(zh, "输入主密码", "Enter master password")),
        "lockRepeat" | "backupRepeat" => Some(tr(zh, "再次输入新密码", "Enter new password again")),
        "currentBackupPassword" => Some(tr(
            zh,
            "输入当前远程备份密码",
            "Enter current backup password",
        )),
        "backupPassword" => Some(tr(
            zh,
            "至少 8 个字符，包含大小写字母",
            "At least 8 characters with upper and lowercase letters",
        )),
        "url" => Some("https://dav.example.com/remote.php/dav/files/me"),
        "remotePath" => Some("fileterm-connections.json"),
        "secretAccessKey" if sync.has_saved_secret() => Some(tr(
            zh,
            "留空以保留已保存密钥",
            "Leave blank to keep the saved key",
        )),
        "endpoint" => Some("https://<account-id>.r2.cloudflarestorage.com"),
        "region" => Some("auto"),
        "object-path" => Some("fileterm/connections.json"),
        "password" => Some(tr(
            zh,
            "留空以保留已保存登录密码",
            "Leave blank to keep the saved login password",
        )),
        "agent-socket" => Some(tr(zh, "留空使用 SSH_AUTH_SOCK", "Empty uses SSH_AUTH_SOCK")),
        "theme-name" => Some(tr(zh, "例如：我的深色主题", "For example: My dark theme")),
        _ => None,
    }
}
pub(super) fn configured_badge(p: Palette, label: &'static str, active: bool) -> Div {
    let color = if active { p.success } else { p.faint };
    div()
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(color)
        .px(unit(8.))
        .py(unit(3.))
        .text_size(crate::ui::text(11.))
        .line_height(crate::ui::text(13.2))
        .text_color(color)
        .child(label)
}
pub(super) fn section(p: Palette, title: &'static str) -> Div {
    section_with_heading(p, div().line_height(crate::ui::text(15.)).child(title))
}

// Preserve normal wrapping for long translated headings. The Chinese labels
// in the appearance panel use the renderer's h3 and theme-config-label tracking.
fn appearance_caption(title: &'static str, spacing: f32, line: f32, mac_line: f32) -> Div {
    let tracked = !title.is_ascii();
    let height = if tracked && cfg!(target_os = "macos") {
        mac_line
    } else {
        line
    };
    div().line_height(crate::ui::text(height)).when_else(
        tracked,
        |d| d.child(TrackedLabel(title.into(), spacing, Some(unit(140.)))),
        |d| d.child(title),
    )
}

pub(super) fn appearance_section(p: Palette, title: &'static str) -> Div {
    section_with_heading(p, appearance_caption(title, 0.05, 15., 18.))
}

fn section_with_heading(p: Palette, heading: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .gap(unit(16.))
        .child(
            heading
                .border_b_1()
                .border_color(p.border)
                .pb(unit(8.))
                .text_size(crate::ui::text(13.))
                .font_weight(FontWeight::SEMIBOLD),
        )
}
// Match the renderer's .settings-tools-hint width in the active UI font.
pub(super) fn tools_hint(w: &Window, p: Palette, text: &'static str) -> Div {
    let fonts = w.text_system();
    let size = crate::ui::text(12.).to_pixels(w.rem_size());
    let ch = fonts
        .ch_advance(fonts.resolve_font(&w.text_style().font()), size)
        .unwrap_or(size * 0.56);
    hint(p, text).mt(-unit(4.)).max_w(ch * 64.)
}

pub(super) fn hint(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(crate::ui::text(12.))
        .line_height(crate::ui::text(19.2))
        .text_color(p.faint)
        .child(text.into())
}
pub(super) fn row(
    p: Palette,
    label: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> Div {
    let detail = detail.into();
    div()
        .flex()
        .items_center()
        .min_w_0()
        .gap(unit(12.))
        .min_h(unit(36.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(4.))
                .child(
                    div()
                        .text_size(crate::ui::text(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.into()),
                )
                .when(!detail.is_empty(), |d| d.child(hint(p, detail))),
        )
}
pub(super) fn field_label(p: Palette, title: &'static str) -> Div {
    field_with_heading(
        div()
            .line_height(crate::ui::text(13.))
            .text_color(p.muted)
            .child(title),
    )
}

pub(super) fn appearance_field(p: Palette, title: &'static str) -> Div {
    field_with_heading(appearance_caption(title, 0.03, 13., 16.).text_color(p.faint)).gap(unit(7.))
}

fn field_with_heading(heading: Div) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .flex()
        .flex_col()
        .gap(unit(6.))
        .child(
            heading
                .text_size(crate::ui::text(11.))
                .font_weight(FontWeight::SEMIBOLD),
        )
}
pub(super) fn line() -> Div {
    div().flex().items_center().min_w_0().gap(unit(12.))
}

pub(super) use crate::ui::select::select;

pub(super) fn pref<'a>(prefs: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(prefs, |v, key| &v[key])
}
pub(super) fn patch(path: &str, value: Value) -> Value {
    let Some((root, key)) = path.split_once('.') else {
        return json!({(path):value});
    };
    let mut object = json!({});
    object[key] = value;
    json!({(root):object})
}

impl Workspace {
    pub(super) fn settings_input(
        &mut self,
        key: &'static str,
        title: &'static str,
        initial: &str,
        masked: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.field_control(key, title, initial, masked, self.settings.pending(), w, cx)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn field_control(
        &mut self,
        key: &'static str,
        title: &'static str,
        initial: &str,
        masked: bool,
        disabled: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let initial = self
            .settings
            .field_conflicts
            .get(key)
            .cloned()
            .unwrap_or_else(|| initial.to_owned());
        let restore_focus = self.settings.field_focus == Some(key);
        let input = self.settings.fields.entry(key).or_insert_with(|| {
            let input = cx.new(|cx| {
                let mut input = InputState::new(w, cx).default_value(initial).masked(masked);
                if key == "theme-name" {
                    input = input.validate(|s, _| s.encode_utf16().count() <= 128);
                }
                if let Some(text) =
                    field_placeholder(key, self.zh, &self.settings.ai, &self.settings.sync)
                {
                    input = input.placeholder(text);
                }
                input
            });
            cx.subscribe_in(&input, w, move |ws, field, event: &InputEvent, w, cx| {
                if !ws.settings_current(generation) || ws.settings.fields.get(key) != Some(field) {
                    return;
                }
                if matches!(event, InputEvent::Change) {
                    if ws
                        .settings
                        .field_conflicts
                        .get(key)
                        .is_some_and(|original| field.read(cx).value().as_ref() != original)
                    {
                        ws.settings.field_conflicts.remove(key);
                    }
                    if !ws.settings.field_conflicts.contains_key(key) {
                        ws.settings.feedback = None;
                    }
                    cx.notify();
                }
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                    && !field.read(cx).is_composing()
                {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        ws.settings.field_conflicts.remove(key);
                    }
                    match key {
                        "history-limit" if matches!(event, InputEvent::PressEnter { .. }) => {
                            ws.history_enter(w, cx)
                        }
                        "history-limit" => ws.commit_history_limit(w, cx),
                        "agent-socket" => ws.commit_agent_socket(w, cx),
                        _ => {}
                    }
                }
            })
            .detach();
            input
        });
        if restore_focus {
            self.settings.field_focus = None;
            input.update(cx, |field, cx| field.focus(w, cx));
        }
        let budget = key.starts_with("budget-");
        let height = unit(if budget {
            30.
        } else if key == "mcp-filter" {
            32.
        } else {
            36.
        });
        div().min_w_0().h(height).child(
            crate::ui::form_input(input, self.palette, w, cx)
                .when(budget || key == "mcp-filter", |field| {
                    Styled::h(field, height).text_size(crate::ui::text(12.))
                })
                .readonly(key == "endpoint" && self.settings.draft["provider"] == "bitiful-s4")
                .disabled(disabled)
                .aria_label(title)
                .id(key)
                .accessibility_id(key),
        )
    }

    pub(super) fn pref_check(
        &self,
        path: &'static str,
        label: &'static str,
        detail: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let expected = pref(&self.store.preferences, path).clone();
        let active = expected == true;
        let grouped = path.starts_with("connectionDefaults.");
        let check = SelectionControl::new(path).label(label).checked(active);
        let check = if grouped {
            check
        } else if path.starts_with("overviewShow") {
            check.card(detail).sortable()
        } else {
            check.card(detail)
        };
        div()
            .w_full()
            .flex_none()
            .child(
                check.on_change(cx.listener(move |ws, enabled: &bool, w, cx| {
                    if !ws.settings_current(generation)
                        || pref(&ws.store.preferences, path) != &expected
                    {
                        return;
                    }
                    ws.set_preference(patch(path, json!(enabled)), w, cx);
                })),
            )
            .when(grouped, |d| {
                d.flex()
                    .flex_col()
                    .gap(unit(4.))
                    .px(unit(12.))
                    .pt(unit(10.))
                    .pb(unit(
                        if path == "connectionDefaults.enableResourceMonitoring" {
                            4.
                        } else {
                            10.
                        },
                    ))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!detail.is_empty(), |d| {
                        d.child(
                            hint(self.palette, detail)
                                .ml(unit(22.))
                                .font_weight(FontWeight::NORMAL),
                        )
                    })
            })
    }

    pub(super) fn pref_select(
        &self,
        path: &'static str,
        label: &'static str,
        detail: &'static str,
        choices: Vec<(Value, String)>,
        cx: &Context<Self>,
    ) -> Div {
        self.select_field(path, field_label(self.palette, label), choices, cx)
            .when(!detail.is_empty(), |d| d.child(hint(self.palette, detail)))
    }

    pub(super) fn select_field(
        &self,
        path: &'static str,
        field: Div,
        choices: Vec<(Value, String)>,
        cx: &Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let expected = pref(&self.store.preferences, path).clone();
        field.flex_none().w_full().child(select(
            path,
            expected.clone(),
            choices,
            self.palette,
            cx,
            move |ws, v, w, cx| {
                if !ws.settings_current(generation)
                    || pref(&ws.store.preferences, path) != &expected
                {
                    return;
                }
                ws.set_preference(patch(path, v), w, cx);
            },
        ))
    }
}
