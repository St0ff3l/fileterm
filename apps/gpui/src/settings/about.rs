use super::{controls::*, *};

const CATEGORIES: [(&str, &str, &str); 15] = [
    ("app", "应用与窗口", "App & windows"),
    ("workspace", "工作区", "Workspace"),
    ("connection", "连接与协议", "Connections & protocols"),
    (
        "desktop",
        "远程桌面（RDP / VNC）",
        "Remote desktop (RDP / VNC)",
    ),
    ("terminal", "终端", "Terminal"),
    ("monitoring", "资源监控", "Resource monitoring"),
    ("performance", "性能与卡顿", "Performance & stalls"),
    ("files", "文件管理", "File management"),
    ("transfer", "文件传输", "File transfers"),
    ("storage", "配置存储", "Configuration storage"),
    ("security", "安全", "Security"),
    ("updates", "应用更新", "App updates"),
    ("integration", "AI、MCP 与备份", "AI, MCP & backups"),
    ("logging", "日志系统", "Logging system"),
    ("other", "其他诊断", "Other diagnostics"),
];
const FONT: &str =
    include_str!("../../../tauri/src/renderer/assets/fonts/text/harmonyos-sans/LICENSE.txt");
const BUNDLED: &str = include_str!("../../../../THIRD_PARTY_NOTICES.md");
const FIG: &str = include_str!("../../../../THIRD-PARTY-NOTICES.md");
const THEMES: &str = include_str!("../../../../docs/quality/iterm2-color-scheme-attribution.md");
const OPENCC: &str = include_str!("../file_editor/dictionaries/NOTICE");

impl Workspace {
    pub(super) fn log_settings(&self, width: f32, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let generation = self.settings.generation;
        let folder = section(p, tr(zh, "日志目录", "Logs folder"))
            .gap(unit(12.))
            .child(
                line()
                    .flex_wrap()
                    .justify_between()
                    .gap_y(unit(8.))
                    .px(unit(14.))
                    .py(unit(10.))
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(8.))
                    .bg(p.card)
                    .child(
                        hint(
                            p,
                            tr(
                                zh,
                                "查看应用运行、连接错误和崩溃的本地日志。",
                                "View local logs for app activity, connection errors and crashes.",
                            ),
                        )
                        .text_color(p.muted)
                        .line_height(crate::ui::text(18.)),
                    )
                    .child(
                        p.action_button("open-log-folder")
                            .rounded(unit(4.))
                            .h(unit(32.))
                            .child(icon("material-folder_open", 16., p.text))
                            .child(
                                div()
                                    .text_size(crate::ui::text(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(tr(zh, "打开日志目录", "Open logs folder")),
                            )
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if !ws.settings_current(generation)
                                    || ws.settings.tab != "logs"
                                    || cfg!(test)
                                {
                                    return;
                                }
                                let path = fileterm_lib::storage::state_path(&ws.store.app)
                                    .ok()
                                    .map(|v| v.with_file_name("logs"));
                                if let Some(path) = path
                                    && std::fs::create_dir_all(&path).is_ok()
                                {
                                    cx.open_with_system(&path)
                                } else {
                                    ws.show_error(
                                        tr(
                                            ws.zh,
                                            "无法打开日志目录。",
                                            "Could not open logs folder.",
                                        )
                                        .into(),
                                        cx,
                                    )
                                }
                            })),
                    ),
            );
        let mut card = |id: ElementId,
                        key: &'static str,
                        label: &'static str,
                        detail: Option<&'static str>| {
            let basic = key == "basicLoggingEnabled";
            let prefs = &self.store.preferences;
            let checked = if basic {
                prefs[key] != false
            } else {
                prefs["diagnosticLogCategories"][key] == true
            };
            let change = cx.listener(move |ws, v: &bool, w, cx| {
                if ws.settings_current(generation) && ws.settings.tab == "logs" {
                    let patch = if basic {
                        json!({(key):v})
                    } else {
                        json!({"diagnosticLogCategories":{(key):v}})
                    };
                    ws.set_preference(patch, w, cx)
                }
            });
            crate::ui::selection::SelectionControl::new(id)
                .label(label)
                .checked(checked)
                .into_checkbox(w, cx, change)
                .w_full()
                .min_w_0()
                .min_h(unit(40.))
                .flex_row_reverse()
                .items_center()
                .gap(unit(12.))
                .px(unit(12.))
                .py(unit(8.))
                .border_1()
                .border_color(if checked { p.border_default } else { p.border })
                .rounded(unit(6.))
                .bg(p.card)
                .hover(move |d| d.bg(p.hover).border_color(p.border_default))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(4.))
                        .child(
                            div()
                                .text_size(crate::ui::text(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(crate::ui::text(16.8))
                                .text_color(if checked { p.text } else { p.muted })
                                .child(label),
                        )
                        .when_some(detail, |d, text| d.child(hint(p, text))),
                )
        };
        let basic = card(
            "basicLoggingEnabled".into(),
            "basicLoggingEnabled",
            tr(zh, "基础日志", "Basic logging"),
            Some(tr(
                zh,
                "默认开启，记录启动退出、连接结果等基本运行信息；详细诊断分类独立设置。",
                "Enabled by default. Records startup, exit and connection results. Detailed diagnostics are configured separately.",
            )),
        );
        let mut grid = div()
            .grid()
            .grid_cols(if width <= 420. {
                1
            } else if width <= 660. {
                2
            } else {
                3
            })
            .gap(unit(8.))
            .min_w_0()
            .flex_none();
        for (i, (key, ch, en)) in CATEGORIES.into_iter().enumerate() {
            grid = grid.child(card(("log-category", i).into(), key, tr(zh, ch, en), None));
        }
        let categories=section(p,tr(zh,"日志记录","Logging")).gap(unit(12.))
            .child(basic)
            .child(div().flex().flex_col().gap(unit(4.)).mb(unit(2.))
                .child(hint(p,tr(zh,"所有详细诊断默认关闭，排查问题时再按类别开启。","Detailed diagnostics are off by default. Enable categories as needed for troubleshooting.")).text_color(p.muted))
                .child(hint(p,tr(zh,"警告、错误和崩溃记录始终保留。修改立即生效，会话内容日志单独设置。","Warnings, errors and crashes are always retained. Changes apply immediately. Session content has separate controls."))))
            .child(grid)
            .child(hint(p,tr(zh,"仅打开排查所需的分类，复现问题后及时关闭。","Enable only the categories needed for troubleshooting. Disable them after reproducing the issue.")));
        panel().child(folder).child(categories)
    }

    fn notice(
        &self,
        key: &'static str,
        title: &'static str,
        parts: &[&'static str],
        cx: &Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let expanded = self.settings.draft[key] == true;
        let p = self.palette;
        let mut content = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(unit(8.))
            .border_t_1()
            .border_color(p.border)
            .pt(unit(6.))
            .child(
                Button::new(key)
                    .ghost()
                    .w_full()
                    .justify_start()
                    .h_auto()
                    .p_0()
                    .accessibility_label(title)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .w_full()
                            .min_w_0()
                            .py(unit(3.))
                            .child(icon(
                                if expanded {
                                    "app-chevron-down"
                                } else {
                                    "app-chevron-right"
                                },
                                14.,
                                p.muted,
                            ))
                            .child(
                                div()
                                    .id(format!("notice-title-{key}"))
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_size(crate::ui::text(12.))
                                    .line_height(crate::ui::text(19.2))
                                    .text_color(p.muted)
                                    .child(title)
                                    .test_support(),
                            ),
                    )
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.settings_current(generation) && ws.settings.tab == "about" {
                            ws.settings.draft[key] = (!expanded).into();
                            cx.notify();
                        }
                    })),
            );
        if expanded {
            for &part in parts {
                content = content.child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .text_size(crate::ui::text(12.))
                        .line_height(crate::ui::text(19.2))
                        .child(part),
                );
            }
        }
        content
    }

    pub(super) fn about_settings(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let card = || {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .min_w_0()
                .rounded(unit(8.))
                .border_1()
                .border_color(p.border)
                .bg(p.card)
        };
        let project = || card().gap(unit(10.)).px(unit(14.)).py(unit(12.));
        let mut info = card();
        for (i, (key, value)) in [
            (
                tr(zh, "应用版本", "Version"),
                format!("v{}", self.store.version()),
            ),
            (tr(zh, "运行环境", "Runtime"), String::from("GPUI")),
            (
                tr(zh, "平台", "Platform"),
                format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            info = info.child(
                line()
                    .flex_wrap()
                    .justify_between()
                    .gap_y(unit(4.))
                    .px(unit(14.))
                    .py(unit(10.))
                    .line_height(crate::ui::text(15.6))
                    .when(i > 0, |d| d.border_t_1().border_color(p.border))
                    .child(div().text_color(p.muted).child(key))
                    .child(
                        div()
                            .min_w_0()
                            .font_family(crate::ui::code_family(&self.store.preferences))
                            .child(value),
                    ),
            );
        }
        let app = section(p, tr(zh, "关于 FileTerm", "About FileTerm"))
            .gap(unit(12.))
            .child(info);
        let font = section(p,tr(zh,"界面字体","Interface font")).gap(unit(12.)).child(project()
            .child(div().font_weight(FontWeight::MEDIUM).line_height(crate::ui::text(20.8)).child(tr(zh,"FileTerm 在 Windows、Linux 和 Web 上默认使用鸿蒙黑体（HarmonyOS Sans）。\nCopyright 2021 Huawei Device Co., Ltd.","FileTerm uses HarmonyOS Sans by default on Windows, Linux and the web.\nCopyright 2021 Huawei Device Co., Ltd.")))
            .child(self.notice("font-license","HarmonyOS Sans Fonts License Agreement",&[FONT],cx)));
        let mut projects = project().gap(unit(12.));
        for (label, links) in [
            (
                tr(zh, "原生界面", "Native interface"),
                &[
                    ("GPUI", "https://github.com/zed-industries/zed"),
                    (
                        "GPUI Component",
                        "https://github.com/longbridge/gpui-component",
                    ),
                    ("FileTerm", "https://github.com/St0ff3l/fileterm"),
                ][..],
            ),
            (
                tr(zh, "原版界面", "Original interface"),
                &[
                    ("Tauri", "https://tauri.app/"),
                    ("React", "https://react.dev/"),
                    ("xterm.js", "https://xtermjs.org/"),
                    (
                        "Monaco Editor",
                        "https://microsoft.github.io/monaco-editor/",
                    ),
                ][..],
            ),
            (
                tr(zh, "连接与传输", "Connections and transfers"),
                &[
                    ("russh", "https://github.com/warp-tech/russh"),
                    ("russh-sftp", "https://github.com/AspectUnk/russh-sftp"),
                    ("suppaftp", "https://github.com/veeso/suppaftp"),
                    ("keepawake", "https://github.com/segevfiner/keepawake-rs"),
                ][..],
            ),
            (
                tr(zh, "资源", "Assets"),
                &[
                    (
                        "Fig Autocomplete Specs",
                        "https://github.com/withfig/autocomplete",
                    ),
                    (
                        "Material Symbols",
                        "https://github.com/google/material-design-icons",
                    ),
                    ("Codicons", "https://github.com/microsoft/vscode-codicons"),
                    (
                        "iTerm2-Color-Schemes",
                        "https://github.com/mbadolato/iTerm2-Color-Schemes",
                    ),
                    ("opencc-js", "https://github.com/nk2028/opencc-js"),
                ][..],
            ),
        ] {
            projects = projects.child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(unit(3.))
                    .child(
                        hint(p, label)
                            .text_color(p.muted)
                            .line_height(crate::ui::text(18.)),
                    )
                    .child(
                        line()
                            .flex_wrap()
                            .gap_x(unit(16.))
                            .gap_y(unit(4.))
                            .children(links.iter().map(|&(name, url)| {
                                Button::new(name)
                                    .ghost()
                                    .p_0()
                                    .h_auto()
                                    .accessibility_label(name)
                                    .child(
                                        div()
                                            .underline()
                                            .line_height(crate::ui::text(20.8))
                                            .text_size(crate::ui::text(13.))
                                            .child(name),
                                    )
                                    .on_click(move |_, _, cx| {
                                        if !cfg!(test) {
                                            cx.open_url(url)
                                        }
                                    })
                            })),
                    ),
            );
        }
        panel().child(app).child(font).child(
            section(p, tr(zh, "开源致谢", "Open source acknowledgements"))
                .gap(unit(12.))
                .child(projects.child(self.notice(
                    "bundled-notices",
                    tr(zh, "开源许可与致谢", "Licenses and acknowledgements"),
                    &[BUNDLED, FIG, THEMES, OPENCC],
                    cx,
                ))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{BUNDLED, CATEGORIES, FIG, FONT, OPENCC, Page, THEMES, commands, json};
    #[gpui_kit::test]
    fn diagnostic_preferences_are_independent_and_notices_are_local(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.page=Page::Settings;
            ws.settings.select("logs");
            ws.collapsed=true;
            ws.set_preference(json!({"basicLoggingEnabled":false,"diagnosticLogCategories":{"app":false,"security":true}}),w,cx);
        });
    });
        use gpui_kit::{px, size};
        for (width, columns) in [(600., 1usize), (880., 2), (1280., 3)] {
            cx.simulate_resize(size(px(width), px(820.)));
            cx.update(|w, cx| {
                w.render_frame(cx);
                let first = w.find(("log-category", 0usize)).bounds();
                assert_eq!(first.size.height, px(40.));
                let last = w.find(("log-category", columns - 1)).bounds();
                assert_eq!(first.top(), last.top());
                let next = w.find(("log-category", columns)).bounds();
                assert_eq!(next.left(), first.left());
                assert_eq!(next.top(), first.bottom() + px(8.));
            });
        }
        cx.update(|w, cx| {
            w.click(("log-category", 0usize), cx);
            view.update(cx, |ws, cx| {
                let prefs = json!(commands::app_get_ui_preferences(ws.store.app.clone()).unwrap());
                for (key, _, _) in CATEGORIES {
                    assert!(prefs["diagnosticLogCategories"][key].is_boolean(), "{key}");
                }
                assert_eq!(prefs["basicLoggingEnabled"], false);
                assert_eq!(prefs["diagnosticLogCategories"]["app"], true);
                assert_eq!(prefs["diagnosticLogCategories"]["security"], true);
                ws.settings.select("about");
                cx.notify();
            });
            w.render_frame(cx);
            let offset = w.find("notice-title-font-license").bounds().left()
                - w.find("font-license").bounds().left();
            assert!((offset - px(20.)).abs() <= px(1.), "{offset:?}");
            w.click("font-license", cx);
            assert_eq!(view.read(cx).settings.draft["font-license"], true);
            for notice in [FONT, BUNDLED, FIG, THEMES, OPENCC] {
                assert!(!notice.trim().is_empty());
            }
        });
        cx.run_until_parked();
        crate::settings::tests::cleanup(root);
    }
}
