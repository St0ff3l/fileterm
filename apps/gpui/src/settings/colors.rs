use super::*;
use crate::ui::PanelButton as _;
use crate::ui::presets;
use crate::ui::unit;
use gpui_kit::component::{
    Colorize,
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
};

// Order and labels follow interface-settings-panel.tsx and ANSI_COLOR_LABELS.
const FIELDS: [(&str, &str, &str); 51] = [
    ("accent", "主要颜色", "Primary color"),
    ("semanticColors/secondary", "次要颜色", "Secondary color"),
    ("surface", "界面背景", "Interface background"),
    (
        "surfaceSecondary",
        "界面次要背景",
        "Secondary interface background",
    ),
    (
        "surfaceSidebar",
        "侧栏与工具栏背景",
        "Sidebar and toolbar background",
    ),
    (
        "surfaceInput",
        "输入框与按钮背景",
        "Input and button background",
    ),
    (
        "surfaceContextMenu",
        "自绘菜单背景",
        "Custom menu background",
    ),
    (
        "surfaceElevated",
        "控件与浮层背景",
        "Controls and overlay background",
    ),
    ("ink", "文本主要颜色", "Primary text"),
    (
        "semanticColors/textSecondary",
        "文本次要颜色",
        "Secondary text",
    ),
    (
        "semanticColors/total",
        "总连接数颜色",
        "Total connections color",
    ),
    ("semanticColors/telnet", "Telnet 颜色", "Telnet color"),
    ("semanticColors/ftp", "FTP 颜色", "FTP color"),
    (
        "semanticColors/networkRx",
        "网络下行颜色",
        "Network download color",
    ),
    (
        "semanticColors/networkTx",
        "网络上行颜色",
        "Network upload color",
    ),
    ("semanticColors/info", "信息颜色", "Info color"),
    ("semanticColors/warning", "警告颜色", "Warning color"),
    ("semanticColors/error", "错误颜色", "Error color"),
    ("semanticColors/success", "成功颜色", "Success color"),
    (
        "semanticColors/primaryAction",
        "主要操作颜色",
        "Primary action color",
    ),
    (
        "semanticColors/dangerAction",
        "危险操作颜色",
        "Danger action color",
    ),
    ("semanticColors/diffAdded", "新增内容", "Diff added"),
    ("semanticColors/diffRemoved", "删除内容", "Diff removed"),
    ("semanticColors/skill", "技能颜色", "Skill color"),
    ("semanticColors/keyword", "关键字颜色", "Keyword color"),
    ("terminal/background", "终端背景", "Terminal background"),
    ("terminal/foreground", "终端前景", "Terminal foreground"),
    ("terminal/cursor", "终端光标", "Terminal cursor"),
    ("terminal/cursorAccent", "光标对比色", "Cursor accent"),
    (
        "terminal/selectionBackground",
        "终端选区",
        "Terminal selection",
    ),
    ("terminal/selectionForeground", "选区文字", "Selection text"),
    (
        "terminal/search/matchBackground",
        "搜索匹配",
        "Search match",
    ),
    (
        "terminal/search/activeMatchBackground",
        "当前匹配",
        "Active match",
    ),
    (
        "terminal/search/activeMatchText",
        "当前匹配文字",
        "Active match text",
    ),
    (
        "terminal/search/activeMatchBorder",
        "当前匹配边框",
        "Active match border",
    ),
    ("terminal/ansi/black", "Black", "Black"),
    ("terminal/ansi/red", "Red", "Red"),
    ("terminal/ansi/green", "Green", "Green"),
    ("terminal/ansi/yellow", "Yellow", "Yellow"),
    ("terminal/ansi/blue", "Blue", "Blue"),
    ("terminal/ansi/magenta", "Magenta", "Magenta"),
    ("terminal/ansi/cyan", "Cyan", "Cyan"),
    ("terminal/ansi/white", "White", "White"),
    ("terminal/ansi/brightBlack", "Bright Black", "Bright Black"),
    ("terminal/ansi/brightRed", "Bright Red", "Bright Red"),
    ("terminal/ansi/brightGreen", "Bright Green", "Bright Green"),
    (
        "terminal/ansi/brightYellow",
        "Bright Yellow",
        "Bright Yellow",
    ),
    ("terminal/ansi/brightBlue", "Bright Blue", "Bright Blue"),
    (
        "terminal/ansi/brightMagenta",
        "Bright Magenta",
        "Bright Magenta",
    ),
    ("terminal/ansi/brightCyan", "Bright Cyan", "Bright Cyan"),
    ("terminal/ansi/brightWhite", "Bright White", "Bright White"),
];

fn hex(input: &str) -> Option<String> {
    let value = input.trim();
    let digits = value.strip_prefix('#')?;
    (matches!(digits.len(), 3 | 4 | 6 | 8) && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| value.to_ascii_uppercase())
}

fn patch_color(prefs: &Value, mode: &str, path: &str, value: &str) -> Option<Value> {
    let value = hex(value)?;
    let mut config = presets::resolve(prefs, presets::selected(prefs), mode);
    let mut dst = &mut config["theme"];
    for part in path.split('/') {
        dst = &mut dst[part];
    }
    if dst.as_str().is_some_and(|v| v.eq_ignore_ascii_case(&value)) {
        return None;
    }
    *dst = value.into();
    config["codeThemeId"] = "custom".into();
    let base = config["baseThemeId"].as_str().unwrap_or("fileterm");
    Some(json!({"theme":format!("{base}-{mode}"),"themeConfig":config}))
}

struct FieldState {
    picker: Entity<ColorPickerState>,
    input: Entity<InputState>,
    saved: String,
}

#[derive(IntoElement)]
struct ColorField {
    path: &'static str,
    label: &'static str,
    value: String,
    owner: WeakEntity<Workspace>,
    epoch: u64,
}
impl RenderOnce for ColorField {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let Self {
            path,
            label,
            value,
            owner,
            epoch,
        } = self;
        let color = Hsla::from(Rgba::try_from(value.as_str()).unwrap_or_else(|_| rgb(0)));
        let state = w.use_keyed_state(
            SharedString::from(format!("color:{epoch}:{path}")),
            cx,
            |w, cx: &mut Context<FieldState>| {
                let input = cx.new(|cx| InputState::new(w, cx).default_value(value.clone()));
                let picker = cx.new(|cx| ColorPickerState::new(w, cx).default_value(color));
                let apply = move |next: &str, w: &mut Window, cx: &mut App| {
                    let _ = owner.update(cx, |ws, cx| {
                        if !ws.theme_current(epoch) {
                            return;
                        }
                        let mode = if ws.palette.dark { "dark" } else { "light" };
                        if let Some(update) = patch_color(&ws.store.preferences, mode, path, next) {
                            ws.set_preference(update, w, cx);
                        }
                    });
                };
                let pick = apply.clone();
                cx.subscribe_in(&picker, w, move |_, _, event, w, cx| {
                    if let ColorPickerEvent::Change(Some(c)) = event {
                        pick(&c.to_hex(), w, cx)
                    }
                })
                .detach();
                cx.subscribe_in(&input, w, move |state, field, event, w, cx| {
                    let draft = field.read(cx).value().to_string();
                    match event {
                        InputEvent::Change if draft != state.saved => apply(&draft, w, cx),
                        InputEvent::Blur if draft != state.saved => {
                            field.update(cx, |s, cx| s.set_value(state.saved.clone(), w, cx))
                        }
                        _ => {}
                    }
                })
                .detach();
                FieldState {
                    picker,
                    input,
                    saved: value.clone(),
                }
            },
        );
        let (input, picker) = state.update(cx, |s, cx| {
            if s.saved != value {
                s.saved = value.clone();
                s.picker
                    .update(cx, |picker, cx| picker.set_value(color, w, cx));
                if s.input.read(cx).value().as_ref() != value {
                    s.input
                        .update(cx, |field, cx| field.set_value(value, w, cx));
                }
            }
            (s.input.clone(), s.picker.clone())
        });
        div()
            .flex()
            .items_center()
            .min_w(unit(190.))
            .flex_1()
            .h(unit(36.))
            .pl(unit(10.))
            .pr(unit(8.))
            .gap(unit(6.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .rounded(unit(7.))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_color(p.faint)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(crate::ui::text(11.))
                    .child(label),
            )
            .child(
                ColorPicker::new(&picker)
                    .small()
                    .size(unit(24.))
                    .rounded_full()
                    .accessibility_label(label)
                    .accessibility_id(format!("color-{path}")),
            )
            .child(
                div().w(unit(76.)).child(
                    crate::ui::embedded_input(&input)
                        .small()
                        .px_0()
                        .text_size(crate::ui::text(11.))
                        .aria_label(format!("{label} HEX"))
                        .accessibility_id(format!("hex-{path}")),
                ),
            )
    }
}

impl Workspace {
    pub(super) fn color_groups(&self, terminal: bool, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mode = if p.dark { "dark" } else { "light" };
        let prefs = &self.store.preferences;
        let config = presets::resolve(prefs, presets::selected(prefs), mode);
        let groups = [
            (0..15, tr(zh, "基础颜色", "Base colors")),
            (15..21, tr(zh, "状态颜色", "Status colors")),
            (21..25, tr(zh, "代码语义色", "Code semantics")),
            (25..35, tr(zh, "终端颜色", "Terminal colors")),
            (35..43, tr(zh, "ANSI 普通色", "ANSI normal")),
            (43..51, tr(zh, "ANSI 亮色", "ANSI bright")),
        ];
        let mut body = div().flex().flex_col().gap(unit(12.)).min_w_0();
        for (range, title) in groups {
            if (range.start >= 25) != terminal {
                continue;
            }
            let disclosure = match range.start {
                21 => Some(0),
                35 => Some(1),
                _ => None,
            };
            if let Some(i) = disclosure {
                let open = self.settings.color_sections[i];
                body = body.child(
                    p.action_button(("toggle-colors", i))
                        .ghost()
                        .self_start()
                        .child(icon(
                            if open {
                                "app-chevron-down"
                            } else {
                                "app-chevron-right"
                            },
                            14.,
                            p.muted,
                        ))
                        .panel_label(if i == 1 {
                            tr(zh, "ANSI 颜色", "ANSI colors")
                        } else {
                            title
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.settings.color_sections[i] = !open;
                            cx.notify()
                        })),
                );
            }
            if (range.start == 21 && !self.settings.color_sections[0])
                || (range.start >= 35 && !self.settings.color_sections[1])
            {
                continue;
            }
            if range.start != 21 {
                body = body.child(div().font_weight(FontWeight::SEMIBOLD).child(title));
            }
            let mut grid = div().flex().flex_wrap().gap(unit(10.)).min_w_0();
            for &(path, cn, en) in &FIELDS[range] {
                let fallback = match path {
                    "surfaceSidebar" => p.sidebar,
                    "surfaceInput" => p.input,
                    "surfaceContextMenu" => p.context_menu,
                    "semanticColors/primaryAction" => p.accent,
                    "semanticColors/dangerAction" => p.danger_action,
                    _ => p.bg,
                };
                let value = config["theme"]
                    .pointer(&format!("/{path}"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| fallback.to_hex());
                grid = grid.child(ColorField {
                    path,
                    label: tr(zh, cn, en),
                    value,
                    owner: cx.weak_entity(),
                    epoch: self.settings.theme_epoch,
                });
            }
            body = body.child(grid);
        }
        body
    }
}

impl Workspace {
    pub(super) fn save_theme(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || self.settings.tab != "interface" {
            return;
        }
        let name = self.settings.text("theme-name", cx);
        let name = name.trim();
        let prefs = &self.store.preferences;
        let mut themes = prefs["customThemes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let existing = self.settings.editing_theme.as_deref();
        let updating = existing.is_some();
        let id = existing
            .map(str::to_owned)
            .unwrap_or_else(|| fileterm_lib::storage::new_id("theme"));
        if name.is_empty() || name.len() > 128 {
            self.show_error(
                tr(
                    self.zh,
                    "请填写主题名称（最多 128 字节）。",
                    "Enter a theme name (up to 128 bytes).",
                )
                .into(),
                cx,
            );
            return;
        }
        if existing.is_some() && !themes.iter().any(|item| item["id"] == id) {
            self.show_error(
                tr(
                    self.zh,
                    "主题已删除，请重新选择。",
                    "This theme was removed. Select a preset again.",
                )
                .into(),
                cx,
            );
            return;
        }
        if existing.is_none() && themes.len() >= 64 {
            self.show_error(
                tr(
                    self.zh,
                    "最多可保存 64 个主题",
                    "You can save up to 64 themes",
                )
                .into(),
                cx,
            );
            return;
        }
        let mode = if self.palette.dark { "dark" } else { "light" };
        let mut config = presets::resolve(prefs, presets::selected(prefs), mode);
        config["codeThemeId"] = "custom".into();
        let mut variants = json!({});
        for variant in ["dark", "light"] {
            let mut value = if mode == variant {
                config.clone()
            } else if let Some(id) = existing {
                theme::saved_config(prefs, id, variant).unwrap_or_else(|| {
                    presets::resolve(&json!({"themeConfig":config}), "custom", variant)
                })
            } else {
                presets::resolve(&json!({"themeConfig":config}), "custom", variant)
            };
            value["theme"]["fonts"] = config["theme"]["fonts"].clone();
            variants[variant] = value;
        }
        let saved = json!({"id":id,"name":name,"config":config,"variants":variants});
        if let Some(index) = themes.iter().position(|t| t["id"] == id) {
            themes[index] = saved
        } else {
            themes.push(saved)
        }
        let base = config["baseThemeId"].as_str().unwrap_or("fileterm");
        let success = self.persist_preference(
            json!({"theme":format!("{base}-{mode}"),"themeConfig":config,"customThemes":themes}),
            w,
            cx,
        );
        if success
            && self.store.preferences["customThemes"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v["id"] == id))
        {
            self.settings.field_conflicts.remove("theme-name");
            self.settings.editing_theme = Some(id);
            self.settings.theme_epoch += 1;
            self.settings.feedback = Some(
                if updating {
                    tr(self.zh, "自定义主题已更新。", "Custom theme updated.")
                } else {
                    tr(self.zh, "自定义主题已保存。", "Custom theme saved.")
                }
                .into(),
            );
        }
    }
    pub(super) fn confirm_delete_theme(&self, w: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::{WindowExt, button::ButtonVariant};
        let Some(id) = self.settings.editing_theme.clone() else {
            return;
        };
        let Some(saved) = self.store.preferences["customThemes"]
            .as_array()
            .and_then(|list| list.iter().find(|v| v["id"] == id))
            .cloned()
        else {
            return;
        };
        let zh = self.zh;
        let epoch = self.settings.theme_epoch;
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let id = id.clone();
            let saved = saved.clone();
            let view = view.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "删除主题", "Delete theme"),
                Some(saved["name"].as_str().unwrap_or_default().to_owned()),
            )
            .ok_text(tr(zh, "删除", "Delete"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, w, cx| {
                let _ = view.update(cx, |ws, cx| {
                    if !ws.theme_current(epoch) || ws.settings.editing_theme.as_ref() != Some(&id) {
                        return;
                    }
                    let Some(mut list) = ws.store.preferences["customThemes"].as_array().cloned()
                    else {
                        return;
                    };
                    let Some(index) = list.iter().position(|v| v == &saved) else {
                        return;
                    };
                    list.remove(index);
                    let mut patch = presets::patch(
                        &ws.store.preferences,
                        "fileterm",
                        if ws.palette.dark { "dark" } else { "light" },
                    );
                    patch["customThemes"] = list.into();
                    ws.set_preference(patch, w, cx);
                    if !ws.store.preferences["customThemes"]
                        .as_array()
                        .is_some_and(|v| v.contains(&saved))
                    {
                        ws.settings.editing_theme = None;
                        ws.settings.theme_epoch += 1;
                        ws.settings.fields.remove("theme-name");
                        ws.settings.field_conflicts.remove("theme-name");
                        ws.settings.feedback =
                            Some(tr(ws.zh, "自定义主题已删除。", "Custom theme deleted.").into());
                    }
                });
                true
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{FIELDS, hex, patch_color};
    use serde_json::json;
    #[test]
    fn all_color_fields_update_the_intended_variant() {
        for (path, _, _) in FIELDS {
            let patch = patch_color(&json!({}), "dark", path, " #12ab34 ").unwrap();
            let cfg = &patch["themeConfig"];
            assert_eq!(cfg["codeThemeId"], "custom");
            assert_eq!(
                cfg["theme"].pointer(&format!("/{path}")).unwrap(),
                "#12AB34"
            );
            serde_json::from_value::<fileterm_lib::commands::ThemeConfig>(cfg.clone()).unwrap();
        }
        for invalid in ["#12345", "#fffxxx", "rgb(1,2,3)", "123456"] {
            assert!(hex(invalid).is_none())
        }
    }
    #[gpui_kit::test]
    fn custom_theme_updates_without_duplicating(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(crate::Page::Settings, cx);
                ws.settings.advanced = true;
                ws.settings.color_sections = [true, true];
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                ws.settings.fields["theme-name"]
                    .update(cx, |s, cx| s.set_value("Test Theme", w, cx));
                let update = patch_color(
                    &ws.store.preferences,
                    "dark",
                    "terminal/ansi/red",
                    "#AABBCC",
                )
                .unwrap();
                ws.set_preference(update, w, cx);
                ws.save_theme(w, cx);
                assert!(ws.settings.editing_theme.is_some());
                let update =
                    patch_color(&ws.store.preferences, "dark", "surface", "#102030").unwrap();
                ws.set_preference(update, w, cx);
                ws.save_theme(w, cx);
                let saved = ws.store.preferences["customThemes"].as_array().unwrap();
                assert_eq!(saved.len(), 1);
                assert_eq!(saved[0]["variants"]["dark"]["theme"]["surface"], "#102030");
                assert_ne!(saved[0]["variants"]["light"]["theme"]["surface"], "#102030");
                ws.confirm_delete_theme(w, cx);
            });
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
            assert_eq!(
                view.read(cx).store.preferences["customThemes"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        });
        crate::settings::tests::cleanup(root);
    }
}
