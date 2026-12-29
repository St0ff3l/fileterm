mod panels;
use super::{Workspace, icon, tr};
use crate::ui::unit;
use fileterm_lib::commands::{self, TerminalCommandHistoryEntry as Entry};
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::{InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use serde_json::Value;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    History,
    Options,
}

#[derive(Default, Copy, Clone, PartialEq)]
enum Scope {
    #[default]
    Current,
    All,
    Selected,
}

pub(super) struct Dock {
    zh: bool,
    profile: String,
    input: Entity<TextareaState>,
    filter: Entity<InputState>,
    history: Vec<Entry>,
    panel: Option<Panel>,
    clear: bool,
    remember: bool,
    scope: Scope,
    selection: Vec<String>,
    busy: bool,
    modifier: Option<Instant>,
}

fn placeholder(zh: bool) -> &'static str {
    if cfg!(target_os = "macos") {
        tr(
            zh,
            "命令输入（Enter 发送，Shift+Enter 换行，双击 Cmd 切换）",
            "Command input (Enter sends, Shift+Enter adds a line, double Cmd toggles)",
        )
    } else {
        tr(
            zh,
            "命令输入（Enter 发送，Shift+Enter 换行，双击 Ctrl 切换）",
            "Command input (Enter sends, Shift+Enter adds a line, double Ctrl toggles)",
        )
    }
}

fn encode(command: &str) -> String {
    let mut data = command.trim().replace("\r\n", "\r").replace('\n', "\r");
    data.push('\r');
    data
}

fn preferences_key(profile: &str) -> String {
    format!("terminal-dock.preferences:{profile}")
}

impl Workspace {
    fn dock_mut(&mut self) -> Option<&mut Dock> {
        let id = self.sessions.pane_id()?.to_owned();
        self.sessions.docks.get_mut(&id)
    }

    fn connection_button(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        if !self.can_navigate() {
            return;
        }
        let app = self.store.app.clone();
        if self.sessions.snapshot["sessions"][&id]["connected"] == true {
            self.snapshot_task(commands::app_disconnect_tab(app, id), false, w, cx);
        } else {
            self.snapshot_task(commands::app_reconnect_tab(app, id), false, w, cx);
        }
    }

    fn submit_command(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        if !self.can_navigate() {
            return;
        }
        let Some(dock) = self.sessions.docks.get(&id) else {
            return;
        };
        let Some(tab) = self.sessions.session_tabs().find(|t| t["id"] == id) else {
            return;
        };
        if dock.busy || tab["sessionType"] != "ssh" || tab["status"] == "connecting" {
            return;
        }
        if self.sessions.snapshot["sessions"][&id]["connected"] != true {
            self.connection_button(w, cx);
            return;
        }
        let value = dock.input.read(cx).value().to_string();
        let command = value.trim().to_string();
        if command.is_empty() {
            return;
        }
        let targets = self
            .sessions
            .session_tabs()
            .filter(|t| {
                t["paneRootTabId"].is_null() || (dock.scope == Scope::Current && t["id"] == id)
            })
            .filter(|t| t["sessionType"] == "ssh")
            .filter_map(|tab| {
                let target = tab["id"].as_str()?;
                let session = &self.sessions.snapshot["sessions"][target];
                let selected = match dock.scope {
                    Scope::Current => target == id,
                    Scope::All => true,
                    Scope::Selected => dock.selection.iter().any(|s| s == target),
                };
                if !selected || session["connected"] != true {
                    return None;
                }
                Some((
                    target.to_owned(),
                    session["aiSessionRevision"].as_str()?.to_owned(),
                ))
            })
            .collect::<Vec<_>>();
        if targets.is_empty() {
            self.show_error(
                tr(self.zh, "没有可用的发送目标", "No available targets").into(),
                cx,
            );
            return;
        }
        let payload = encode(&command);
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(async move {
            let mut errors = vec![];
            for (target, revision) in targets {
                if let Err(e) = commands::app_write_terminal(
                    app.clone(),
                    target,
                    payload.clone(),
                    None,
                    Some(revision),
                )
                .await
                {
                    errors.push(e.to_string());
                }
            }
            if errors.is_empty() {
                Ok(())
            } else {
                Err(errors.join("\n"))
            }
        });
        let dock = self.sessions.docks.get_mut(&id).unwrap();
        dock.busy = true;
        dock.panel = None;
        if !dock.remember {
            dock.scope = Scope::Current;
            dock.selection.clear();
        }
        cx.spawn_in(w, async move |ws, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = ws.update_in(cx, |ws, w, cx| {
                let Some(dock) = ws.sessions.docks.get_mut(&id) else {
                    return;
                };
                dock.busy = false;
                if let Err(e) = result {
                    ws.show_error(e, cx);
                    return;
                }
                if dock.clear && dock.input.read(cx).value().as_ref() == value {
                    dock.input
                        .update(cx, |state, cx| state.set_value("", w, cx));
                }
                dock.history.retain(|entry| entry.command != command);
                dock.history.insert(
                    0,
                    Entry {
                        command,
                        created_at: SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64,
                    },
                );
                dock.history.truncate(40);
                if let Err(e) = commands::app_set_terminal_command_history(
                    ws.store.app.clone(),
                    dock.profile.clone(),
                    dock.history.clone(),
                ) {
                    ws.show_error(e.to_string(), cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn toggle_dock(&mut self, panel: Panel, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.panel = (dock.panel != Some(panel)).then_some(panel);
            if dock.panel == Some(Panel::History) {
                dock.filter.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx)
                });
            }
            cx.notify();
        }
    }

    pub(super) fn terminal_dock(
        &mut self,
        id: &str,
        can_files: bool,
        collapsed: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tab = self.sessions.session_tabs().find(|t| t["id"] == id);
        let disabled = tab.is_none_or(|t| t["sessionType"] != "ssh");
        let connecting = tab.is_some_and(|t| t["status"] == "connecting");
        let session = &self.sessions.snapshot["sessions"][id];
        let connected = session["connected"] == true;
        let profile = session["profileId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let dock = self
            .sessions
            .docks
            .entry(id.to_string())
            .or_insert_with(|| {
                let state = commands::app_get_ui_state_item(
                    self.store.app.clone(),
                    preferences_key(&profile),
                )
                .ok()
                .flatten()
                .and_then(|v| serde_json::from_str::<Value>(&v).ok())
                .unwrap_or_default();
                let history = commands::app_get_terminal_command_history(
                    self.store.app.clone(),
                    profile.clone(),
                )
                .unwrap_or_default();
                let filter = cx.new(|cx| {
                    InputState::new(w, cx).placeholder(tr(
                        zh,
                        "搜索历史命令...",
                        "Search command history...",
                    ))
                });
                cx.subscribe(&filter, |_, _, _: &InputEvent, cx| cx.notify())
                    .detach();
                let input = cx.new(|cx| {
                    TextareaState::new(w, cx)
                        .rows(1)
                        .placeholder(placeholder(zh))
                });
                cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                })
                .detach();
                Dock {
                    zh,
                    profile,
                    history,
                    filter,
                    input,
                    panel: None,
                    clear: state["clearAfterSend"] != false,
                    remember: state["rememberSendTarget"] == true,
                    scope: Scope::Current,
                    selection: Vec::new(),
                    busy: false,
                    modifier: None,
                }
            });
        if dock.zh != zh {
            dock.input
                .update(cx, |s, cx| s.set_placeholder(placeholder(zh), w, cx));
            dock.filter.update(cx, |s, cx| {
                s.set_placeholder(
                    tr(zh, "搜索历史命令...", "Search command history..."),
                    w,
                    cx,
                )
            });
            dock.zh = zh;
        }
        let input = dock.input.clone();
        let panel = dock.panel;
        let scope = match dock.scope {
            Scope::Current => tr(zh, "当前会话", "Current Session"),
            Scope::All => tr(zh, "全部会话", "All Sessions"),
            Scope::Selected => tr(zh, "指定会话", "Selected Sessions"),
        };
        let icon_button = |name: &'static str, title: &'static str, size: f32, color: Hsla| {
            Button::new(name)
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(color)
                        .hover(p.hover),
                )
                .size(unit(24.))
                .p_0()
                .rounded(unit(6.))
                .accessibility_label(title)
                .tooltip(title)
                .child(icon(name, size, color))
        };
        let label_button = |key: &'static str, title: String, which: Panel| {
            let active = panel == Some(which);
            Button::new(key)
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(if active { p.text } else { p.faint })
                        .hover(if active { p.active } else { p.hover })
                        .active(p.active)
                        .hover_foreground(p.text),
                )
                .h(unit(24.))
                .min_w(unit(48.))
                .max_w(unit(150.))
                .px(unit(8.))
                .rounded(unit(6.))
                .aria_selected(active)
                .when(active, |b| {
                    b.bg(p.active).border_1().border_color(p.border_default)
                })
                .child(div().text_size(crate::ui::text(11.)).child(title))
                .on_click(cx.listener(move |ws, _, w, cx| ws.toggle_dock(which, w, cx)))
        };
        let dock = &self.sessions.docks[id];
        let popup = match panel {
            Some(Panel::History) => Some(self.history_panel(dock, cx)),
            Some(Panel::Options) => Some(self.options_panel(dock, cx)),
            None => None,
        };
        let mut row = div()
            .absolute()
            .left(unit(44.))
            .right(unit(20.))
            .bottom(unit(10.))
            .h(unit(30.))
            .flex()
            .items_center()
            .gap(unit(8.))
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(14.))
            .on_modifiers_changed(cx.listener(|ws, event: &ModifiersChangedEvent, w, cx| {
                let pressed = if cfg!(target_os = "macos") {
                    event.modifiers.platform
                } else {
                    event.modifiers.control
                };
                if !pressed || !ws.can_navigate() {
                    return;
                }
                if let Some(dock) = ws.dock_mut() {
                    let now = Instant::now();
                    if dock
                        .modifier
                        .replace(now)
                        .is_some_and(|then| now.duration_since(then).as_millis() < 300)
                    {
                        dock.modifier = None;
                        if dock.input.read(cx).focus_handle(cx).is_focused(w) {
                            ws.sessions.focus.focus(w, cx);
                        } else {
                            dock.input.update(cx, |s, cx| s.focus(w, cx));
                        }
                    }
                }
            }))
            .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                let Some(dock) = ws.dock_mut() else { return };
                if dock.input.read(cx).is_composing() {
                    return;
                }
                if e.keystroke.key == "escape" {
                    if dock.panel.take().is_none() {
                        dock.input.update(cx, |s, cx| s.set_value("", w, cx));
                    }
                    cx.notify();
                } else if e.keystroke.key == "enter"
                    && !e.keystroke.modifiers.shift
                    && dock.input.read(cx).focus_handle(cx).is_focused(w)
                {
                    ws.submit_command(w, cx);
                } else {
                    return;
                }
                w.prevent_default();
                cx.stop_propagation();
            }))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .h_full()
                    .rounded(unit(10.))
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border)
                    .pl(unit(10.))
                    .pr(unit(2.))
                    .gap(unit(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(unit(16.))
                            .overflow_hidden()
                            .when(input.read(cx).value().is_empty(), |d| d.opacity(0.65))
                            .child(
                                Textarea::new(&input)
                                    .xsmall()
                                    .appearance(false)
                                    .bordered(false)
                                    .disabled(disabled || connecting)
                                    .h(unit(16.))
                                    .p_0()
                                    .text_size(crate::ui::text(11.))
                                    .line_height(crate::ui::text(14.))
                                    .font_family(if cfg!(target_os = "windows") {
                                        "Consolas"
                                    } else {
                                        "JetBrains Mono"
                                    })
                                    .aria_label(placeholder(zh))
                                    .accessibility_id("dock-input"),
                            ),
                    )
                    .child(label_button(
                        "dock-history",
                        tr(zh, "历史", "History").into(),
                        Panel::History,
                    ))
                    .child(label_button(
                        "dock-options",
                        format!("{} · {scope}", tr(zh, "选项", "Options")),
                        Panel::Options,
                    ))
                    .child(
                        icon_button(
                            "app-flash",
                            if connected {
                                tr(zh, "断开连接", "Disconnect")
                            } else {
                                tr(zh, "重新连接", "Reconnect")
                            },
                            16.,
                            if connected {
                                p.success
                            } else if connecting {
                                p.warning
                            } else {
                                p.danger
                            },
                        )
                        .disabled(connecting)
                        .on_click(cx.listener(|ws, _, w, cx| ws.connection_button(w, cx))),
                    )
                    .child(
                        icon_button("app-copy", tr(zh, "复制", "Copy"), 15., p.faint).on_click(
                            cx.listener(|ws, _, w, cx| {
                                ws.sessions.focus.focus(w, cx);
                                ws.terminal_copy(cx);
                            }),
                        ),
                    )
                    .child(
                        icon_button("app-paste", tr(zh, "粘贴", "Paste"), 15., p.faint).on_click(
                            cx.listener(|ws, _, w, cx| {
                                ws.sessions.focus.focus(w, cx);
                                ws.terminal_paste(w, cx);
                            }),
                        ),
                    )
                    .child(
                        icon_button("app-search", tr(zh, "查找", "Find"), 16., p.faint)
                            .on_click(cx.listener(|ws, _, w, cx| ws.terminal_find(w, cx))),
                    )
                    .children(popup),
            );
        if can_files {
            let label = if collapsed {
                tr(zh, "显示文件面板", "Show file panel")
            } else {
                tr(zh, "隐藏文件面板", "Hide file panel")
            };
            row = row.child(
                Button::new("file-panel-drawer-toggle")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(p.faint)
                            .hover(p.hover),
                    )
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(10.))
                    .size(unit(30.))
                    .p_0()
                    .aria_selected(collapsed)
                    .accessibility_label(label)
                    .tooltip(label)
                    .child(icon(
                        if collapsed {
                            "app-chevron-up"
                        } else {
                            "app-chevron-down"
                        },
                        15.,
                        p.faint,
                    ))
                    .on_click(cx.listener(|ws, _, _, cx| ws.toggle_files(cx))),
            );
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::encode;
    #[test]
    fn command_line_endings_match_terminal_dock() {
        assert_eq!(
            encode("  echo one\r\necho two\npwd\r  "),
            "echo one\recho two\rpwd\r"
        );
    }
}
