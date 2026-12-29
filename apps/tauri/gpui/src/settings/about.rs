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
    include_str!("../../../src/renderer/assets/fonts/text/harmonyos-sans/LICENSE.txt");
const BUNDLED: &str = include_str!("../../../../../THIRD_PARTY_NOTICES.md");
const FIG: &str = include_str!("../../../../../THIRD-PARTY-NOTICES.md");
const THEMES: &str = include_str!("../../../../../docs/quality/iterm2-color-scheme-attribution.md");
const OPENCC: &str = include_str!("../file_editor/dictionaries/NOTICE");

impl Workspace {
    pub(super) fn log_settings(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let generation = self.settings.generation;
        let folder = section(p, tr(zh, "日志目录", "Logs folder")).child(
            row(
                p,
                tr(zh, "日志文件", "Log files"),
                tr(
                    zh,
                    "按需打开日志目录排查问题，分享前请检查敏感内容。",
                    "Open logs to troubleshoot. Review for sensitive data before sharing.",
                ),
            )
            .child(
                p.action_button("open-log-folder")
                    .label(tr(zh, "打开日志目录", "Open logs folder"))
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
                                tr(ws.zh, "无法打开日志目录。", "Could not open logs folder.")
                                    .into(),
                                cx,
                            )
                        }
                    })),
            ),
        );
        let mut categories=section(p,tr(zh,"日志记录","Logging"))
            .child(self.pref_check("basicLoggingEnabled",tr(zh,"基础日志","Basic logging"),
                tr(zh,"默认记录启动、退出和连接结果。下方诊断分类独立生效。","Record startup, exit and connection results. Diagnostics are independent."),cx))
            .child(hint(p,tr(zh,"警告、错误和崩溃记录始终保留。分类修改立即生效，会话内容单独设置。","Warnings, errors and crashes are always retained. Category changes apply immediately. Session content has separate controls.")));
        for (i, (key, ch, en)) in CATEGORIES.iter().enumerate() {
            let key = *key;
            let label = tr(zh, ch, en);
            let checked = self.store.preferences["diagnosticLogCategories"][key] == true;
            let toggle = gpui_kit::component::checkbox::Checkbox::new(("log-category", i))
                .aria_label(label)
                .checked(checked)
                .on_click(cx.listener(move |ws, v: &bool, w, cx| {
                    if ws.settings_current(generation) && ws.settings.tab == "logs" {
                        ws.set_preference(json!({"diagnosticLogCategories":{(key):v}}), w, cx)
                    }
                }));
            categories = categories.child(row(p, label, "").child(toggle));
        }
        panel().child(folder).child(categories.child(hint(p,tr(zh,"仅打开排查所需的分类，复现问题后及时关闭。","Enable only the categories needed for troubleshooting. Disable them after reproducing the issue."))))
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
        let mut content = div().flex().flex_col().min_w_0().gap(unit(8.)).child(
            row(self.palette, title, "").child(
                self.palette
                    .action_button(key)
                    .label(if expanded {
                        tr(self.zh, "收起", "Collapse")
                    } else {
                        tr(self.zh, "展开", "Expand")
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.settings_current(generation) && ws.settings.tab == "about" {
                            ws.settings.draft[key] = (!expanded).into();
                            cx.notify();
                        }
                    })),
            ),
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
        let app = section(p, tr(zh, "关于 FileTerm", "About FileTerm"))
            .child(
                row(p, tr(zh, "应用版本", "Version"), "")
                    .child(format!("v{}", self.store.version())),
            )
            .child(row(p, tr(zh, "运行环境", "Runtime"), "").child("GPUI"))
            .child(row(p, tr(zh, "平台", "Platform"), "").child(format!(
                "{} ({})",
                std::env::consts::OS,
                std::env::consts::ARCH
            )));
        let font = section(p, tr(zh, "界面字体", "Interface font"))
            .child("HarmonyOS Sans · Copyright 2021 Huawei Device Co., Ltd.")
            .child(self.notice(
                "font-license",
                "HarmonyOS Sans Fonts License Agreement",
                &[FONT],
                cx,
            ));
        let mut projects = section(p, tr(zh, "第三方软件", "Third-party software"));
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
            projects = projects
                .child(hint(p, label))
                .child(
                    line()
                        .flex_wrap()
                        .children(links.iter().map(|&(name, url)| {
                            Button::new(name)
                                .ghost()
                                .label(name)
                                .on_click(move |_, _, cx| {
                                    if !cfg!(test) {
                                        cx.open_url(url)
                                    }
                                })
                        })),
                );
        }
        panel()
            .child(app)
            .child(font)
            .child(projects.child(self.notice(
                "bundled-notices",
                tr(zh, "开源许可与致谢", "Licenses and acknowledgements"),
                &[BUNDLED, FIG, THEMES, OPENCC],
                cx,
            )))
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
            ws.set_preference(json!({"basicLoggingEnabled":false,"diagnosticLogCategories":{"app":false,"security":true}}),w,cx);
        });
        w.render_frame(cx);
        w.click(("log-category",0usize),cx);
        view.update(cx,|ws,cx|{
            let prefs=json!(commands::app_get_ui_preferences(ws.store.app.clone()).unwrap());
            for (key,_,_) in CATEGORIES{assert!(prefs["diagnosticLogCategories"][key].is_boolean(),"{key}");}
            assert_eq!(prefs["basicLoggingEnabled"],false);
            assert_eq!(prefs["diagnosticLogCategories"]["app"],true);
            assert_eq!(prefs["diagnosticLogCategories"]["security"],true);
            ws.settings.select("about");
            cx.notify();
        });
        w.render_frame(cx);
        w.click("font-license",cx);
        assert_eq!(view.read(cx).settings.draft["font-license"],true);
        for notice in [FONT,BUNDLED,FIG,THEMES,OPENCC]{assert!(!notice.trim().is_empty());}
    });
        cx.run_until_parked();
        crate::settings::tests::cleanup(root);
    }
}
