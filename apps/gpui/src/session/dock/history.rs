use super::{Dock, Entry, Workspace, commands, panels::panel_shell, tr, unit};
use gpui_kit::{prelude::*, *};

impl Dock {
    pub(super) fn matches(&self, cx: &App) -> Vec<&Entry> {
        let query = self.filter.read(cx).value().to_lowercase();
        self.history
            .iter()
            .filter(|entry| {
                query.trim().is_empty() || entry.command.to_lowercase().contains(&query)
            })
            .collect()
    }

    pub(super) fn select_history(&mut self, index: usize) {
        self.row = index;
        self.token = 0;
        self.scroll.scroll_to_item(index);
    }

    fn insert_token(&mut self, token: &str, w: &mut Window, cx: &mut Context<Workspace>) {
        self.panel = None;
        self.input.update(cx, |s, cx| {
            let prev = s.value();
            let next = if prev.trim().is_empty() {
                token.to_owned()
            } else {
                format!("{} {token}", prev.trim())
            };
            s.set_value(next, w, cx);
        });
    }

    pub(super) fn history_key(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> bool {
        if !matches!(key, "up" | "down" | "left" | "right" | "enter" | "return") {
            return false;
        }
        let entries = self.matches(cx);
        let n = entries.len();
        if n == 0 {
            return true;
        }
        let row = self.row.min(n - 1);
        let tokens = entries[row].command.split_whitespace().collect::<Vec<_>>();
        let count = tokens.len();
        match key {
            "up" => self.select_history((row + n - 1) % n),
            "down" => self.select_history((row + 1) % n),
            "left" if count > 0 => self.token = (self.token + count - 1) % count,
            "right" if count > 0 => self.token = (self.token + 1) % count,
            "enter" | "return" => {
                if let Some(word) = tokens.get(self.token).map(|s| s.to_string()) {
                    self.insert_token(&word, w, cx);
                }
            }
            _ => {}
        }
        true
    }
}

impl Workspace {
    fn remove_history(&mut self, command: Option<&str>, cx: &mut Context<Self>) {
        let Some(dock) = self.dock_mut() else { return };
        let expected = dock.history.clone();
        let mut next = expected.clone();
        next.retain(|entry| command.is_some_and(|cmd| cmd != entry.command));
        let profile = dock.profile.clone();
        self.save_history(profile, expected, next, false, cx);
    }

    pub(super) fn save_history(
        &mut self,
        profile: String,
        expected: Vec<Entry>,
        next: Vec<Entry>,
        after_send: bool,
        cx: &mut Context<Self>,
    ) {
        let result = commands::app_compare_and_set_terminal_command_history(
            self.store.app.clone(),
            profile.clone(),
            expected,
            next.clone(),
        )
        .and_then(|saved| {
            if saved {
                Ok((next, false))
            } else {
                commands::app_get_terminal_command_history(self.store.app.clone(), profile.clone())
                    .map(|current| (current, true))
            }
        });
        let (next, conflict) = match result {
            Ok(result) => result,
            Err(e) => {
                let error = if after_send {
                    format!(
                        "{} {e}",
                        tr(
                            self.zh,
                            "命令已发送，但无法保存历史。",
                            "Command sent, but history could not be saved."
                        )
                    )
                } else {
                    e.to_string()
                };
                self.show_error(error, cx);
                return;
            }
        };
        // All open panes must see deletions before any one of them saves again.
        for dock in self
            .sessions
            .docks
            .values_mut()
            .filter(|d| d.profile == profile)
        {
            dock.history.clone_from(&next);
            dock.select_history(dock.row.min(dock.matches(cx).len().saturating_sub(1)));
        }
        if conflict {
            self.show_error(
                if after_send {
                    tr(
                        self.zh,
                        "命令已发送，但历史已更改，本次记录未保存。",
                        "Command sent, but history changed and this entry was not saved.",
                    )
                } else {
                    tr(
                        self.zh,
                        "历史已更改，请重试操作。",
                        "History changed. Please retry.",
                    )
                }
                .into(),
                cx,
            );
        } else {
            cx.notify();
        }
    }

    pub(super) fn history_panel(&self, dock: &Dock, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let entries = dock.matches(cx);
        let focused = dock.filter.read(cx).focus_handle(cx).is_focused(w);
        let mut rows = div()
            .id("dock-history-list")
            .track_scroll(&dock.scroll)
            .max_h(unit(180.))
            .overflow_y_scroll();
        if entries.is_empty() {
            rows = rows.child(
                div()
                    .w_full()
                    .py(unit(8.))
                    .text_center()
                    .text_size(crate::ui::text(11.))
                    .text_color(p.muted)
                    .child(tr(zh, "还没有发送历史", "No command history yet")),
            );
        }
        let row_count = entries.len();
        for (i, entry) in entries.into_iter().enumerate() {
            let active = i == dock.row;
            let text = entry.command.clone();
            let mut code = div()
                .flex()
                .flex_1()
                .min_w_0()
                .gap(unit(4.))
                .when(active, |d| d.flex_wrap())
                .text_size(crate::ui::text(11.))
                .font(crate::ui::mono(cx));
            if active {
                for (j, word) in text.split_whitespace().enumerate() {
                    let word = word.to_owned();
                    code = code.child(
                        div()
                            .id(("history-token", j))
                            .test_support()
                            .flex_none()
                            .max_w_full()
                            .whitespace_normal()
                            .border_1()
                            .border_color(p.border.opacity(0.))
                            .px(unit(6.))
                            .py(unit(1.))
                            .rounded(unit(4.))
                            .bg(p.text.opacity(0.06))
                            .when(j != dock.token, |d| {
                                d.hover(move |s| s.bg(p.text.opacity(0.15)).border_color(p.border))
                            })
                            .when(j == dock.token, |d| {
                                d.bg(p.active)
                                    .border_color(p.border_strong)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(word.clone())
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                cx.stop_propagation();
                                if let Some(dock) = ws.dock_mut() {
                                    dock.insert_token(&word, w, cx);
                                    ws.sessions.focus.focus(w, cx);
                                    cx.notify();
                                }
                            })),
                    );
                }
            } else {
                code = code.child(div().truncate().child(text.clone()));
            }
            let time = chrono::DateTime::from_timestamp_millis(entry.created_at as i64)
                .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
                .unwrap_or_default();
            let mut actions = div()
                .absolute()
                .right_0()
                .flex()
                .gap(unit(4.))
                .invisible()
                .group_hover("history-entry", |s| s.visible());
            for (action, label) in [
                ("app-play", tr(zh, "发送", "Send")),
                ("app-copy", tr(zh, "复制", "Copy")),
                ("app-trash", tr(zh, "清空", "Clear")),
            ] {
                let cmd = text.clone();
                actions = actions.child(
                    p.flat_button((action, i), cx)
                        .w(unit(20.))
                        .h(unit(20.))
                        .p_0()
                        .rounded(unit(6.))
                        .text_color(p.faint)
                        .map(crate::ui::button_tip(label))
                        .child(crate::ui::inherited_icon(
                            action,
                            if action == "app-copy" { 15. } else { 16. },
                        ))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            cx.stop_propagation();
                            match action {
                                "app-play" => ws.submit_command(Some(&cmd), w, cx),
                                "app-copy" => {
                                    if let Some(dock) = ws.dock_mut() {
                                        dock.panel = None;
                                        dock.input.update(cx, |s, cx| {
                                            s.set_value(cmd.clone(), w, cx);
                                            s.focus(w, cx);
                                        });
                                        cx.notify();
                                    }
                                }
                                _ => ws.remove_history(Some(&cmd), cx),
                            }
                        })),
                );
            }
            rows = rows.child(
                div()
                    .id(("history-row", i))
                    .test_support()
                    .group("history-entry")
                    .flex()
                    .items_center()
                    .gap(unit(12.))
                    .min_h(unit(24.))
                    .py(unit(4.))
                    .px(unit(12.))
                    .cursor_pointer()
                    .when(i + 1 < row_count, |d| d.border_b_1().border_color(p.border))
                    .hover(move |s| s.bg(p.hover))
                    .when(active, |d| d.bg(p.hover))
                    .child(code)
                    .child(
                        div()
                            .relative()
                            .flex()
                            .justify_end()
                            .items_center()
                            .w(unit(90.))
                            .h(unit(24.))
                            .flex_none()
                            .child(
                                div()
                                    .text_size(crate::ui::text(10.))
                                    .text_color(p.muted)
                                    .group_hover("history-entry", |s| s.invisible())
                                    .child(time),
                            )
                            .child(actions),
                    )
                    .on_click(cx.listener(move |ws, e: &ClickEvent, w, cx| {
                        if e.click_count() == 2 {
                            ws.submit_command(Some(&text), w, cx);
                        } else if let Some(dock) = ws.dock_mut() {
                            dock.select_history(i);
                            cx.notify();
                        }
                    })),
            );
        }
        panel_shell(p)
            .border_color(p.border_default.opacity(0.76))
            .w(unit(480.))
            .max_w((w.viewport_size().width - unit(40.)).max(unit(0.)))
            .pt(unit(8.))
            .gap_0()
            .px_0()
            .child(rows)
            .child(
                div()
                    .px(unit(12.))
                    .mt(unit(4.))
                    .pt(unit(8.))
                    .pb(unit(4.))
                    .border_t_1()
                    .border_color(p.border)
                    .text_size(crate::ui::text(10.))
                    .text_color(p.muted)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(tr(
                        zh,
                        "按左右方向键选择字段，Enter 插入",
                        "Use left/right to select a token, press Enter to insert",
                    ))
                    .child(
                        p.flat_button("clear-history", cx)
                            .flex_none()
                            .h(unit(20.))
                            .px(unit(6.))
                            .rounded(unit(4.))
                            .bg(p.hover)
                            .border_1()
                            .border_color(p.border_default)
                            .text_color(p.muted)
                            .child(div().text_size(crate::ui::text(10.)).child(tr(
                                zh,
                                "清空列表",
                                "Clear list",
                            )))
                            .on_click(cx.listener(|ws, _, _, cx| ws.remove_history(None, cx))),
                    ),
            )
            .child(
                div().px(unit(12.)).mt(unit(6.)).child(
                    crate::ui::compact_input(&dock.filter, p, w, cx, 26.)
                        .px(unit(8.))
                        .py_0()
                        .rounded(unit(6.))
                        .bg(p
                            .panel
                            .blend(p.text.opacity(if focused { 0.08 } else { 0.06 })))
                        .when(!focused, |d| d.border_color(p.border_default))
                        .text_size(crate::ui::text(11.))
                        .aria_label(tr(zh, "搜索历史命令", "Search command history")),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Entry;
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders the history conflict with Metal"]
    fn history_conflict_region_preview() {
        use crate::visual::region_previews::{capture, render_regions};
        use gpui_kit::test::TestWindowExt;
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            app.update_window(main, |_, w, cx| {
                crate::visual::connected_workspace(view, w, cx);
                w.click("dock-history", cx);
                view.update(cx, |ws, cx| {
                    let profile = ws.dock_mut().unwrap().profile.clone();
                    super::commands::app_set_terminal_command_history(
                        ws.store.app.clone(),
                        profile,
                        vec![Entry {
                            command: "另一窗口的命令".into(),
                            created_at: 1,
                        }],
                    )
                    .unwrap();
                    ws.remove_history(None, cx);
                    assert!(
                        ws.error
                            .as_ref()
                            .is_some_and(|error| error.contains("历史已更改"))
                    );
                });
                capture(dir, "workspace-history-conflict", w, cx);
            })
            .unwrap();
        }));
    }

    #[gpui_kit::test]
    fn stale_dock_cannot_clear_newer_command_history(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let profile = ws.dock_mut().unwrap().profile.clone();
                let newer = Entry {
                    command: "from another panel".into(),
                    created_at: 1,
                };
                super::commands::app_set_terminal_command_history(
                    ws.store.app.clone(),
                    profile.clone(),
                    vec![newer],
                )
                .unwrap();
                ws.remove_history(None, cx);
                let stored = super::commands::app_get_terminal_command_history(
                    ws.store.app.clone(),
                    profile,
                )
                .unwrap();
                assert_eq!(stored.len(), 1);
                assert_eq!(stored[0].command, "from another panel");
                assert_eq!(
                    ws.dock_mut().unwrap().history[0].command,
                    "from another panel"
                );
                assert!(ws.error.is_some());
                let profile = ws.dock_mut().unwrap().profile.clone();
                let expected = ws.dock_mut().unwrap().history.clone();
                let newest = Entry {
                    command: "newer still".into(),
                    created_at: 2,
                };
                super::commands::app_set_terminal_command_history(
                    ws.store.app.clone(),
                    profile.clone(),
                    vec![newest],
                )
                .unwrap();
                ws.save_history(profile.clone(), expected.clone(), expected, true, cx);
                assert!(ws.error.as_ref().unwrap().contains("命令已发送"));
                let stored = super::commands::app_get_terminal_command_history(
                    ws.store.app.clone(),
                    profile,
                )
                .unwrap();
                assert_eq!(stored[0].command, "newer still");
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn history_navigation_only_inserts_selected_token(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let dock = ws.dock_mut().unwrap();
                dock.history = ["alpha beta", "hello  中文"]
                    .into_iter()
                    .map(|cmd| Entry {
                        command: cmd.into(),
                        created_at: 0,
                    })
                    .collect();
                let history = dock.history.clone();
                let profile = dock.profile.clone();
                super::commands::app_set_terminal_command_history(
                    ws.store.app.clone(),
                    profile,
                    history,
                )
                .unwrap();
                let dock = ws.dock_mut().unwrap();
                dock.input
                    .update(cx, |s, cx| s.set_value("  draft  ", w, cx));
                cx.notify();
            });
            w.render_frame(cx);
            w.click("dock-history", cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("up left enter");
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let dock = ws.dock_mut().unwrap();
                assert_eq!(dock.input.read(cx).value().as_ref(), "draft 中文");
                assert!(dock.panel.is_none() && !dock.busy);
            });
            w.render_frame(cx);
            w.click("dock-history", cx);
            w.render_frame(cx);
            w.click(("history-token", 1usize), cx);
            view.update(cx, |ws, cx| {
                assert_eq!(
                    ws.dock_mut().unwrap().input.read(cx).value().as_ref(),
                    "draft 中文 beta"
                );
                ws.sessions.snapshot["sessions"]["other"] = serde_json::json!({"profileId":"id0"});
                let _ = ws.terminal_dock("other", false, false, w, cx);
                ws.remove_history(Some("alpha beta"), cx);
                assert_eq!(ws.sessions.docks["other"].history[0].command, "hello  中文");
                assert_eq!(ws.dock_mut().unwrap().history.len(), 1);
                ws.remove_history(None, cx);
                assert!(ws.dock_mut().unwrap().history.is_empty());
                assert!(ws.sessions.docks["other"].history.is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui_kit::test]
    fn active_history_wraps_and_keeps_last_token_clickable(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let dock = ws.dock_mut().unwrap();
                dock.history = vec![
                    Entry {
                        command: format!("{}尾部", "segment ".repeat(9)),
                        created_at: 0
                    };
                    2
                ];
                cx.notify();
            });
            w.render_frame(cx);
            w.click("dock-history", cx);
            w.render_frame(cx);
            assert_eq!(
                w.find((
                    "input",
                    view.read(cx).sessions.docks["terminal-demo"]
                        .filter
                        .entity_id()
                ))
                .bounds()
                .size
                .height,
                super::unit(26.)
            );
            let first = w.find(("history-token", 0usize)).bounds();
            let last = w.find(("history-token", 9usize)).bounds();
            let row = w.find(("history-row", 0usize)).bounds();
            let inactive = w.find(("history-row", 1usize)).bounds();
            assert!(last.top() >= first.bottom() && last.bottom() <= row.bottom());
            assert!(
                row.size.height > inactive.size.height
                    && last.right() < row.right() - super::unit(90.)
            );
            w.click(("history-token", 9usize), cx);
            assert_eq!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .input
                    .read(cx)
                    .value()
                    .as_ref(),
                "尾部"
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
