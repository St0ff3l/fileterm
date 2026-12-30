use super::{controls::*, *};
use crate::shortcuts::{chord, default_key, format_key, native};
use crate::ui::unit;
use gpui_kit::component::button::ButtonCustomVariant;

fn title(action: &str, zh: bool) -> &'static str {
    match action {
        "newTab" => tr(zh, "新建标签页", "New Tab"),
        "numbers" => tr(zh, "按数字切换标签页", "Select tab by number"),
        "previous" | "anglePrevious" | "cyclePrevious" => tr(zh, "上一个标签页", "Previous tab"),
        "next" | "angleNext" | "cycleNext" => tr(zh, "下一个标签页", "Next tab"),
        "close" => tr(zh, "关闭当前分屏或标签页", "Close active pane or tab"),
        "quit" => tr(zh, "退出应用（需要确认）", "Quit app (with confirmation)"),
        "copy" => tr(zh, "复制", "Copy"),
        "paste" => tr(zh, "粘贴", "Paste"),
        "find" => tr(zh, "查找", "Find"),
        "splitVertical" => tr(zh, "垂直分屏", "Split Vertically"),
        "splitHorizontal" => tr(zh, "水平分屏", "Split Horizontally"),
        "zoomIn" => tr(zh, "终端放大", "Zoom Terminal In"),
        "zoomOut" => tr(zh, "终端缩小", "Zoom Terminal Out"),
        "zoomReset" => tr(zh, "重置终端字号", "Reset Terminal Zoom"),
        _ => "",
    }
}
impl Workspace {
    fn save_binding(&mut self, action: &str, key: String, cx: &mut Context<Self>) {
        if self.store.locked || !self.settings_visible() || self.settings.tab != "shortcuts" {
            return;
        }
        let zh = self.zh;
        self.settings.feedback = match self.shortcuts.model.change(action, key) {
            Err("invalid") => Some(
                tr(
                    zh,
                    "此按键不可用，请尝试其他组合键。",
                    "Unavailable shortcut. Try a different combination.",
                )
                .into(),
            ),
            Err(owner) => {
                let name = title(owner, zh);
                Some(if zh {
                    format!("已用于「{name}」，请换一个组合。")
                } else {
                    format!("Already used for “{name}”. Try another combination.")
                })
            }
            Ok(model) => match model.save(&self.store) {
                Err(_) => Some(
                    tr(
                        zh,
                        "无法保存快捷键设置，请检查本机存储权限。",
                        "Could not save shortcuts. Check local storage permissions.",
                    )
                    .into(),
                ),
                Ok(()) => {
                    self.shortcuts.model = model;
                    self.shortcuts.recording = None;
                    None
                }
            },
        };
        cx.notify();
    }
    pub(crate) fn record_shortcut(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(action) = self.shortcuts.recording else {
            return false;
        };
        if self.store.locked
            || !self.settings_visible()
            || self.settings.tab != "shortcuts"
            || !self.shortcuts.focus.is_focused(w)
        {
            self.shortcuts.recording = None;
            return false;
        }
        let k = &e.keystroke;
        let m = k.modifiers;
        if k.key == "tab" && !m.control && !m.platform && !m.alt {
            return true;
        }
        cx.stop_propagation();
        w.prevent_default();
        if e.is_held || e.prefer_character_input {
            return true;
        }
        match k.key.as_str() {
            "escape" => {
                self.shortcuts.recording = None;
                self.settings.feedback = None;
                cx.notify();
            }
            "backspace" => self.save_binding(
                action,
                if native(action) {
                    default_key(action)
                } else {
                    ""
                }
                .into(),
                cx,
            ),
            "control" | "alt" | "shift" | "platform" | "meta" | "altgraph" | "alt-graph" => {}
            _ => self.save_binding(
                action,
                chord(e, action == "numbers").unwrap_or_else(|| "invalid".into()),
                cx,
            ),
        }
        true
    }
    fn binding_button(&self, action: &'static str, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let active = self.shortcuts.recording == Some(action);
        let key = self.shortcuts.model.binding(action);
        let text = if active {
            if action == "numbers" {
                tr(zh, "组合键 + 数字 1–9", "Modifier + 1–9")
            } else {
                tr(zh, "请按下组合键", "Press shortcut")
            }
            .to_owned()
        } else if key.is_empty() {
            tr(zh, "停用", "Disabled").into()
        } else {
            format_key(key)
        };
        let name = title(action, zh);
        let generation = self.settings.generation;
        let button = p
            .action_button(action)
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(p.text)
                    .hover(p.input_focus),
            )
            .when(active, |b| b.track_focus(&self.shortcuts.focus))
            .min_w(unit(136.))
            .h(unit(36.))
            .font_weight(FontWeight::NORMAL)
            .px(unit(10.))
            .rounded(unit(4.))
            .justify_start()
            .border_1()
            .border_color(if active { p.outline } else { p.border })
            .bg(if active { p.input_focus } else { p.input })
            .accessibility_label(format!("{name} · {text}"))
            .aria_selected(active)
            .child(
                div()
                    .min_w(unit(114.))
                    .child(crate::ui::button::Size::Regular.label(text).shortcut()),
            )
            .on_click(cx.listener(move |ws, _, w, cx| {
                if !ws.settings_current(generation) {
                    return;
                }
                ws.shortcuts.recording = (!active).then_some(action);
                ws.settings.feedback = None;
                if !active {
                    ws.settings.shortcut_blur =
                        Some(cx.on_blur(&ws.shortcuts.focus, w, move |ws, _, cx| {
                            if ws.settings_current(generation) {
                                ws.settings.feedback = None;
                                cx.notify();
                            }
                        }));
                    ws.shortcuts.focus.focus(w, cx);
                }
                cx.notify();
            }));
        line()
            .gap(unit(4.))
            .child(button)
            .when(key != default_key(action), |d| {
                d.child(
                    p.icon_button(SharedString::from(format!("reset-{action}")))
                        .ghost()
                        .small()
                        .px(unit(6.))
                        .accessibility_label(format!(
                            "{} · {name}",
                            tr(zh, "恢复默认快捷键", "Restore default shortcut")
                        ))
                        .child(icon("app-rotate-ccw", 14., p.text))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if ws.settings_current(generation) {
                                ws.save_binding(action, default_key(action).into(), cx)
                            }
                        })),
                )
            })
    }
    pub(super) fn shortcut_settings(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tabs=section(p,tr(zh,"标签页","Tabs")).child(tools_hint(w,p,tr(zh,
            "点击按键后按下新组合。Esc 取消，退格键停用，修改仅在本机生效。数字 1–8 按显示顺序选择标签页，9 切换到最后一个。远程桌面捕获键盘时优先接收按键。",
            "Click a shortcut and press a new combination. Esc cancels and Backspace disables it. Changes apply only on this device. Numbers 1–8 select tabs in order and 9 selects the last tab. Remote keyboard capture takes priority.")));
        let keys = if cfg!(target_os = "macos") {
            "⌘Q / ⌘W / ⌘C / ⌘V"
        } else {
            "Alt+F4"
        };
        let terminal=section(p,tr(zh,"终端与窗口","Terminal and window")).child(hint(p,if zh{format!("系统快捷键 {keys} 保持有效，可为对应操作添加另一个组合。")}else{format!("System shortcuts {keys} stay active. You can add another combination for each action.")}).mt(-unit(4.)));
        let group = || {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .mb(unit(12.))
                .border_1()
                .border_color(p.border_default)
                .rounded(unit(8.))
                .overflow_hidden()
        };
        let mut tab_rows = group();
        let mut terminal_rows = group();
        let binding = |a, label| {
            row(p, label, "")
                .flex_wrap()
                .justify_end()
                .px(unit(12.))
                .py(unit(6.))
                .when(a != "cycleNext" && a != "zoomReset", |d| {
                    d.min_h(unit(49.))
                        .border_b_1()
                        .border_color(p.border_default)
                })
                .gap_x(unit(10.))
                .gap_y(unit(6.))
                .child(self.binding_button(a, cx))
        };
        for (action, second, label) in [
            ("newTab", None, title("newTab", zh)),
            ("numbers", None, title("numbers", zh)),
            (
                "anglePrevious",
                Some("angleNext"),
                tr(zh, "用尖括号切换标签页", "Switch tabs with angle brackets"),
            ),
            (
                "previous",
                Some("next"),
                tr(zh, "切换到相邻标签页", "Switch to adjacent tab"),
            ),
            (
                "cycleNext",
                Some("cyclePrevious"),
                tr(zh, "向前 / 向后循环切换", "Cycle forward / backward"),
            ),
        ] {
            if !default_key(action).is_empty() {
                tab_rows = tab_rows.child(
                    binding(action, label)
                        .when_some(second, |d, b| d.child(self.binding_button(b, cx))),
                );
            }
        }
        for action in [
            "close",
            "quit",
            "copy",
            "paste",
            "find",
            "splitVertical",
            "splitHorizontal",
            "zoomIn",
            "zoomOut",
            "zoomReset",
        ] {
            terminal_rows = terminal_rows.child(binding(action, title(action, zh)));
        }
        panel()
            .child(tabs.child(tab_rows))
            .child(terminal.child(terminal_rows))
    }
}
