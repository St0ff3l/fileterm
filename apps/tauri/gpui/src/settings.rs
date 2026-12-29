use crate::{Page, Workspace, palette_for, tr};
use fileterm_lib::commands;
use gpui_kit::{
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        scroll::ScrollableElement,
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};

impl Workspace {
    pub(crate) fn set_preference(&mut self, patch: Value, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let result = serde_json::from_value(patch)
            .map_err(|e| e.to_string())
            .and_then(|input| {
                commands::app_set_ui_preferences(self.store.app.clone(), input)
                    .map_err(|e| e.to_string())
            })
            .and_then(|prefs| serde_json::to_value(prefs).map_err(|e| e.to_string()));
        match result {
            Ok(value) => {
                self.store.preferences = value;
                let zh = self.store.preferences["locale"] != "enUS";
                if self.zh != zh {
                    self.zh = zh;
                    self.manager.set_locale(Page::Connections, w, cx, zh);
                    self.commands.controls.set_locale(Page::Commands, w, cx, zh);
                    self.library.set_locale(w, cx, zh);
                    self.password.update(cx, |input, cx| {
                        input.set_placeholder(tr(zh, "锁屏密码", "Lock password"), w, cx)
                    });
                }
                self.palette = palette_for(&self.store.preferences, w);
                self.palette.install(cx);
                cx.notify();
            }
            Err(error) => self.show_error(error, cx),
        }
    }

    pub fn settings(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let heading = |label: &'static str| {
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .pt_3()
                .pb_2()
                .border_b_1()
                .border_color(p.border)
                .child(label)
        };
        let option = |key: &'static str, label: &'static str| {
            Checkbox::new(key)
                .checked(self.store.preferences[key] == true)
                .label(label)
                .on_click(cx.listener(move |this, value: &bool, w, cx| {
                    this.set_preference(json!({(key):value}), w, cx)
                }))
        };
        let choices = |key: &'static str, options: Vec<(&'static str, &'static str)>| {
            div()
                .flex()
                .gap_2()
                .flex_wrap()
                .children(options.into_iter().map(|(name, label)| {
                    let selected = self.store.preferences[key] == name;
                    Button::new(name)
                        .small()
                        .label(label)
                        .when(selected, |d| d.primary())
                        .on_click(cx.listener(move |this, _, w, cx| {
                            let mut patch = json!({(key):name});
                            if key == "theme" {
                                patch["followSystemTheme"] = false.into();
                            }
                            this.set_preference(patch, w, cx);
                        }))
                }))
        };
        div()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px_8()
                    .py_6()
                    .gap_4()
                    .child(heading(tr(zh, "外观与主题", "Appearance and theme")))
                    .child(choices(
                        "theme",
                        vec![
                            ("fileterm-dark", "FileTerm Dark"),
                            ("fileterm-light", "FileTerm Light"),
                            ("codex-dark", "Codex Dark"),
                            ("codex-light", "Codex Light"),
                        ],
                    ))
                    .child(option(
                        "followSystemTheme",
                        tr(zh, "跟随系统主题", "Follow system theme"),
                    ))
                    .child(option(
                        "compactTabBar",
                        tr(zh, "紧凑标签栏", "Compact tab bar"),
                    ))
                    .child(heading(tr(zh, "语言", "Language")))
                    .child(choices(
                        "locale",
                        vec![("zhCN", "简体中文"), ("enUS", "English")],
                    ))
                    .child(heading(tr(zh, "概览内容", "Overview content")))
                    .child(option(
                        "overviewShowStats",
                        tr(zh, "连接统计", "Connection statistics"),
                    ))
                    .child(option(
                        "overviewShowRecent",
                        tr(zh, "最近使用", "Recent Connections"),
                    ))
                    .child(option(
                        "overviewShowAllConnections",
                        tr(zh, "所有连接", "All Connections"),
                    ))
                    .child(option(
                        "overviewShowQuickActions",
                        tr(zh, "快速操作", "Quick Actions"),
                    ))
                    .child(heading(tr(zh, "连接", "Connections")))
                    .child(option(
                        "maskConnectionAddresses",
                        tr(zh, "隐藏连接地址", "Mask connection addresses"),
                    )),
            )
            .overflow_y_scrollbar()
    }
}
