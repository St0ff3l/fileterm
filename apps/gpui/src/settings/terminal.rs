//! Terminal interaction preferences take effect immediately. The executable
//! field is a draft and is only persisted by the explicit Save button.
use super::{controls::*, *};
use crate::ui::PanelButton as _;
use gpui_kit::component::Disableable;

pub(super) const PLATFORM: &str = if cfg!(windows) {
    "win32"
} else if cfg!(target_os = "macos") {
    "darwin"
} else {
    "linux"
};

fn shell_options(rows: &Value) -> Vec<(Value, String)> {
    let mut seen = std::collections::HashSet::new();
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let shell = v["shell"].as_str()?.trim();
            if shell.is_empty() || !seen.insert(shell) {
                return None;
            }
            let label = v["label"].as_str().unwrap_or(shell);
            let path = v["path"].as_str().unwrap_or(shell);
            Some((json!(shell), format!("{label} · {path}")))
        })
        .collect()
}
fn parse_lines(raw: &str) -> Option<u32> {
    let raw = raw.trim();
    if raw.bytes().all(|b| b.is_ascii_digit()) {
        raw.parse().ok()
    } else {
        None
    }
}

impl Workspace {
    pub(super) fn history_enter(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.settings.fields.get("history-limit") else {
            return;
        };
        let field = input.read(cx);
        if self.settings.tab != "terminal"
            || self.store.locked
            || self.store.preferences["terminalInteraction"]["unlimitedScrollback"] == true
            || !field.focus_handle(cx).is_focused(w)
        {
            return;
        }
        if parse_lines(&field.value()).is_some() {
            // Blur owns the write. Invalid Enter keeps the draft focused for repair.
            w.blur(cx);
        } else {
            self.settings.feedback = Some(
                tr(
                    self.zh,
                    "回看行数须为 0 到 4294967295 之间的整数。",
                    "Enter a whole number from 0 to 4294967295.",
                )
                .into(),
            );
            cx.notify();
        }
    }

    pub(super) fn commit_history_limit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.settings.tab != "terminal"
            || self.store.locked
            || self.store.preferences["terminalInteraction"]["unlimitedScrollback"] == true
        {
            return;
        }
        let Some(input) = self.settings.fields.get("history-limit").cloned() else {
            return;
        };
        let raw = input.read(cx).value().to_string();
        self.settings.feedback = None;
        if let Some(n) = parse_lines(&raw)
            && self.store.preferences["terminalInteraction"]["scrollbackLines"] != n
        {
            self.set_preference(
                patch(
                    &self.store.preferences,
                    "terminalInteraction.scrollbackLines",
                    json!(n),
                ),
                w,
                cx,
            );
        }
        let value = self.store.preferences["terminalInteraction"]["scrollbackLines"]
            .as_u64()
            .unwrap_or(6000)
            .to_string();
        if value != raw {
            input.update(cx, |field, cx| field.set_value(value, w, cx));
        }
        cx.notify();
    }

    fn set_shell_draft(&mut self, value: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.settings.tab != "terminal" || self.store.locked {
            return;
        }
        if let Some(input) = self.settings.fields.get("local-shell") {
            input.update(cx, |field, cx| field.set_value(value, w, cx));
            self.settings.feedback = None;
            cx.notify();
        }
    }

    pub(super) fn save_shell(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.tab != "terminal"
            || !self.settings.fields.contains_key("local-shell")
        {
            return;
        }
        let draft = self.settings.text("local-shell", cx);
        if draft.contains(['\r', '\n', '\0']) {
            self.settings.feedback = Some(
                tr(
                    self.zh,
                    "请输入单个 Shell 可执行文件。",
                    "Enter one shell executable.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        if self.store.preferences["localTerminalShells"][PLATFORM] == draft {
            return;
        }
        let saved = self.persist_preference(
            json!({"localTerminalShells":{(PLATFORM):draft.trim()}}),
            w,
            cx,
        );
        let value = self.store.preferences["localTerminalShells"][PLATFORM]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        self.set_shell_draft(value, w, cx);
        if saved {
            self.settings.feedback =
                Some(tr(self.zh, "本地 Shell 已保存。", "Local shell saved.").into())
        }
        cx.notify();
    }

    fn scan_shells(&mut self, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.tab != "terminal"
            || self.settings.draft["scanning"] == true
        {
            return;
        }
        self.settings.draft["scanning"] = true.into();
        let generation = self.settings.generation;
        if cfg!(test) {
            self.finish_scan(generation, Some(json!([])), cx);
            return;
        }
        let task = self
            .store
            .runtime
            .spawn_blocking(commands::app_list_local_terminal_shells);
        cx.spawn(async move |view, cx| {
            let result = task.await.ok().map(|v| json!(v));
            let _ = view.update(cx, |ws, cx| ws.finish_scan(generation, result, cx));
        })
        .detach();
    }

    fn finish_scan(&mut self, generation: u64, result: Option<Value>, cx: &mut Context<Self>) {
        if !self.settings_current(generation)
            || self.settings.tab != "terminal"
            || self.settings.draft["scanning"] != true
        {
            return;
        }
        self.settings.draft["scanning"] = false.into();
        self.settings.draft["scanError"] = result.is_none().into();
        self.settings.draft["shells"] = result.unwrap_or_else(|| json!([]));
        cx.notify();
    }

    pub(super) fn terminal_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let display_hint = |label| hint(p, label).mt(-unit(4.));
        let display = section(p, tr(zh, "终端显示", "Terminal display"))
            .child(self.pref_select(
                "terminalFontWeight",
                tr(zh, "终端字重", "Terminal font weight"),
                "",
                vec![
                    (json!(400), tr(zh, "常规（400）", "Regular (400)").into()),
                    (json!(500), tr(zh, "中等（500）", "Medium (500)").into()),
                    (json!(600), tr(zh, "半粗（600）", "Semi-bold (600)").into()),
                ],
                cx,
            ).gap(unit(7.)))
            .child(display_hint(tr(zh,"字体偏细时可调高字重。立即应用到所有终端，不改变界面字体或终端字号；实际效果取决于字体支持的字重。","Increase the weight if text looks thin. Applies to all terminals without changing the interface font or terminal size. Results depend on the available font weights.")))
            .child(self.pref_select(
                "terminalLineHeight",
                tr(zh, "终端行高", "Line height"),
                "",
                (100..=150)
                    .step_by(5)
                    .map(|v| {
                        let n = v as f64 / 100.;
                        (json!(n), format!("{n:.2}×"))
                    })
                    .collect(),
                cx,
            ).gap(unit(7.)))
            .child(display_hint(tr(
                    zh,
                    "调整终端行间距，可选 1.00× 到 1.50×。",
                    "Adjust line spacing from 1.00× to 1.50×.",
                )))
            .child(display_hint(tr(zh,"控制终端字号缩放行为，适用于 macOS、Windows 和 Linux。","Control terminal font scaling on macOS, Windows and Linux.")))
            .child(self.pref_select(
                "terminalRenderer",
                tr(zh, "终端渲染器", "Terminal renderer"),
                "",
                vec![
                    (json!("dom"), "DOM".into()),
                    (json!("webgl"), "WebGL".into()),
                ],
                cx,
            ).gap(unit(7.)))
            .child(display_hint(tr(
                zh,
                "供原版终端使用。GPUI 采用原生渲染。",
                "Used by the web terminal. GPUI renders natively.",
            )))
            .child(self.pref_check(
                "terminalZoomLocked",
                tr(zh, "锁定终端缩放", "Lock terminal zoom"),
                tr(zh,"开启后，终端缩放快捷键、菜单操作和触控板手势不会改变字号；关闭后恢复缩放。","Prevent shortcuts, menus and trackpad gestures from changing the terminal font size."),
                cx,
            ));

        let lines = self.store.preferences["terminalInteraction"]["scrollbackLines"]
            .as_u64()
            .unwrap_or(6000)
            .to_string();
        let disabled = self.store.preferences["terminalInteraction"]["unlimitedScrollback"] == true;
        let label = tr(zh, "回看行数", "Scrollback lines");
        let entry = self.field_control("history-limit", label, &lines, false, disabled, w, cx);
        let interaction = section(p, tr(zh, "回看与鼠标操作", "Scrollback and mouse"))
            .child(
                field_label(p, label)
                    .flex_none()
                    .child(entry.w_full())
                    .child(hint(
                        p,
                        tr(
                            zh,
                            "输入 0 关闭回看。按 Enter 或离开输入框保存。",
                            "Set to 0 to disable. Press Enter or leave the field to save.",
                        ),
                    )),
            )
            .child(self.pref_check(
                "terminalInteraction.unlimitedScrollback",
                tr(zh, "不限行数", "Unlimited scrollback"),
                tr(
                    zh,
                    "持续输出会增加内存占用。",
                    "Long-running output increases memory use.",
                ),
                cx,
            ))
            .child(self.pref_check(
                "terminalInteraction.copyOnSelect",
                tr(zh, "选中即复制", "Copy on select"),
                "",
                cx,
            ))
            .child(self.pref_check(
                "terminalInteraction.rightClickPaste",
                tr(zh, "右键粘贴", "Right-click to paste"),
                "",
                cx,
            ));

        if self.settings.draft["shells"].is_null() {
            self.scan_shells(cx)
        }
        let options = shell_options(&self.settings.draft["shells"]);
        let scanning = self.settings.draft["scanning"] == true;
        let saved = self.store.preferences["localTerminalShells"][PLATFORM]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let title = tr(zh, "Shell 可执行文件", "Shell executable");
        let entry = self.settings_input("local-shell", title, &saved, false, w, cx);
        let draft = self.settings.text("local-shell", cx);
        let status = if scanning {
            tr(zh, "正在扫描…", "Scanning…")
        } else if self.settings.draft["scanError"] == true {
            tr(
                zh,
                "扫描失败，请重试或手动输入。",
                "Scan failed. Retry or enter an executable.",
            )
        } else if options.is_empty() {
            tr(
                zh,
                "未检测到 Shell，请手动输入。",
                "No shells detected. Enter one manually.",
            )
        } else {
            tr(
                zh,
                "选择检测到的 Shell，或手动输入。",
                "Choose a detected shell or enter an executable.",
            )
        };
        let mut local = section(p, tr(zh, "本地终端", "Local terminal"))
            .child(self.pref_check(
                "showLocalTerminalCommands",
                tr(zh, "显示本地终端命令", "Show local terminal commands"),
                "",
                cx,
            ))
            .child(hint(p, tr(
                zh,
                "新建本地终端时使用此 Shell。各平台分别保存配置，已打开的终端不受影响。",
                "New local terminals use this shell. Settings are per platform and do not affect open terminals.",
            )))
            .child(
                row(p, tr(zh, "检测本机 Shell", "Detect local shells"), status)
                .border_1().border_color(p.border)
                .rounded(unit(6.)).px(unit(16.)).py(unit(14.))
                .child(
                    p.action_button("rescan-shell")
                        .disabled(scanning)
                        .child(crate::ui::icon("app-refresh",14.,p.muted))
                        .panel_label(tr(zh, "重新检测", "Rescan"))
                        .on_click(cx.listener(|ws, _, _, cx| {
                            ws.scan_shells(cx);
                            cx.notify();
                        })),
                ),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(field_label(p, title).min_w(unit(140.)).child(entry)),
            );
        if !options.is_empty() {
            local = local.child(crate::ui::select::select(
                "detected-shell",
                json!(draft),
                options,
                p,
                cx,
                |ws, v, w, cx| {
                    if let Some(shell) = v.as_str() {
                        ws.set_shell_draft(shell.into(), w, cx)
                    }
                },
            ));
        }
        local = local.child(
            line()
                .flex_wrap()
                .child(
                    p.action_button("shell-reset")
                        .panel_label(tr(zh, "恢复默认", "Restore default"))
                        .on_click(
                            cx.listener(|ws, _, w, cx| ws.set_shell_draft(String::new(), w, cx)),
                        ),
                )
                .child(
                    p.action_button("shell-cancel")
                        .panel_label(tr(zh, "取消", "Cancel"))
                        .disabled(saved == draft)
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            ws.set_shell_draft(saved.clone(), w, cx)
                        })),
                )
                .child(
                    p.action_button("shell-save")
                        .primary()
                        .panel_label(tr(zh, "保存", "Save"))
                        .disabled(self.store.preferences["localTerminalShells"][PLATFORM] == draft)
                        .on_click(cx.listener(|ws, _, w, cx| ws.save_shell(w, cx))),
                ),
        );
        panel().child(display).child(interaction).child(local)
    }
}

#[cfg(test)]
mod tests {
    use super::{PLATFORM, parse_lines, shell_options};
    use crate::Page;
    use gpui_kit::{Focusable, test::TestWindowExt};
    use serde_json::json;
    #[test]
    fn shell_detection_deduplicates_without_losing_path_and_validates_history() {
        let options = shell_options(
            &json!([{"shell":"sh","label":"Shell","path":"sandbox/sh"},{"shell":"sh"},{"shell":""}]),
        );
        assert_eq!(options, vec![(json!("sh"), "Shell · sandbox/sh".into())]);
        for (raw, n) in [("0", 0), (" 4321 ", 4321), ("4294967295", u32::MAX)] {
            assert_eq!(parse_lines(raw), Some(n));
        }
        for raw in ["4294967296", "-1", "1.5", "", "1x"] {
            assert_eq!(parse_lines(raw), None);
        }
    }
    #[gpui_kit::test]
    fn invalid_enter_keeps_scrollback_draft_until_blur(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        // GPUI dispatches Blur only on its active test window.
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let original = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("terminal");
            });
            w.render_frame(cx);
            let weight = w.find("terminalFontWeight").bounds();
            let height = w.find("terminalLineHeight").bounds();
            assert!(height.top() - weight.bottom() >= crate::ui::unit(66.));
            let original = view.read(cx).settings.text("history-limit", cx);
            view.update(cx, |ws, cx| {
                ws.settings.fields["history-limit"].update(cx, |s, cx| {
                    s.set_value("4294967296", w, cx);
                    s.focus(w, cx);
                });
            });
            w.render_frame(cx);
            w.press("enter", cx);
            w.render_frame(cx);
            original
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let ws = view.read(cx);
            assert_eq!(ws.settings.text("history-limit", cx), "4294967296");
            assert!(ws.settings.feedback.is_some());
            assert!(
                ws.settings.fields["history-limit"]
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(w)
            );
            w.blur(cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert_eq!(ws.settings.text("history-limit", cx), original);
            assert!(ws.settings.feedback.is_none());
            assert_eq!(
                ws.store.preferences["terminalInteraction"]["scrollbackLines"].to_string(),
                original
            );
        });
        crate::settings::tests::cleanup(root);
    }

    #[gpui_kit::test]
    fn blur_enter_unlimited_and_shell_drafts_are_isolated(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("terminal");
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                ws.settings.fields["history-limit"].update(cx, |s, cx| {
                    s.set_value("4123", w, cx);
                    s.focus(w, cx);
                });
            });
            w.render_frame(cx);
            w.press("enter", cx);
            w.render_frame(cx);
        });
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(
                    ws.store.preferences["terminalInteraction"]["scrollbackLines"],
                    4123
                );
                ws.settings.fields["history-limit"].update(cx, |s, cx| s.set_value("-3", w, cx));
                ws.commit_history_limit(w, cx);
                assert_eq!(ws.settings.text("history-limit", cx), "4123");
                assert!(ws.settings.feedback.is_none());
                let mut interaction = ws.store.preferences["terminalInteraction"].clone();
                let old_limit = ws.settings.fields["history-limit"].clone();
                interaction["unlimitedScrollback"] = true.into();
                ws.set_preference(json!({"terminalInteraction":interaction}), w, cx);
                assert!(!ws.settings.fields.contains_key("history-limit"));
                old_limit.update(cx, |s, cx| s.set_value("4522", w, cx));
                ws.commit_history_limit(w, cx);
                assert_eq!(
                    ws.store.preferences["terminalInteraction"]["scrollbackLines"],
                    4123
                );
                let old = ws.store.preferences["localTerminalShells"].clone();
                ws.set_shell_draft("fixture-shell".into(), w, cx);
                assert_eq!(ws.store.preferences["localTerminalShells"], old);
                ws.save_shell(w, cx);
                let mut changed = old.clone();
                changed[PLATFORM] = json!("fixture-shell");
                assert_eq!(ws.store.preferences["localTerminalShells"], changed);
                ws.set_shell_draft(String::new(), w, cx);
                ws.save_shell(w, cx);
                assert_eq!(ws.store.preferences["localTerminalShells"], old);
                let generation = ws.settings.generation;
                ws.settings.draft["scanning"] = true.into();
                ws.finish_scan(generation, None, cx);
                assert_eq!(ws.settings.draft["scanError"], true);
                ws.settings.select("connections");
                ws.finish_scan(generation, Some(json!([{"shell":"stale"}])), cx);
                assert!(ws.settings.draft.is_null() && ws.settings.fields.is_empty());
                let prefs =
                    fileterm_lib::commands::app_get_ui_preferences(ws.store.app.clone()).unwrap();
                assert_eq!(json!(prefs)["terminalInteraction"], interaction);
                assert_eq!(json!(prefs)["localTerminalShells"], old);
            });
        });
        crate::settings::tests::cleanup(root);
    }
}
