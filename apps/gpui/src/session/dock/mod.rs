mod focus;
mod history;
mod panels;
use super::{
    Workspace, icon,
    terminal::connection::{Source, reconnecting},
    tr,
};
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
use std::time::{SystemTime, UNIX_EPOCH};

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
    pub(super) input: Entity<TextareaState>,
    filter: Entity<InputState>,
    history: Vec<Entry>,
    row: usize,
    token: usize,
    scroll: ScrollHandle,
    panel: Option<Panel>,
    clear: bool,
    remember: bool,
    scope: Scope,
    selection: Vec<String>,
    busy: bool,
    pub(super) feedback: Option<Task<()>>,
    showing_feedback: bool,
    modifier: focus::ModifierTap,
}

impl Dock {
    pub(super) fn suggestions(&self, profile: &str) -> Vec<String> {
        if self.profile != profile || self.panel.is_some() {
            return vec![];
        }
        self.history.iter().map(|e| e.command.clone()).collect()
    }
    pub(super) fn retain_targets(&mut self, tabs: &[Value], snapshot: &Value) {
        self.selection.retain(|id| {
            snapshot["sessions"][id]["connected"] == true
                && tabs
                    .iter()
                    .any(|tab| tab["id"] == *id && tab["sessionType"] == "ssh")
        });
    }

    fn set_scope(&mut self, scope: Scope) {
        self.scope = scope;
        if scope != Scope::Selected {
            self.selection.clear();
        }
    }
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

    fn submit_command(&mut self, recalled: Option<&str>, w: &mut Window, cx: &mut Context<Self>) {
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
        if dock.busy
            || self
                .sessions
                .screens
                .get(&id)
                .is_some_and(|s| s.connection_pending)
            || tab["sessionType"] != "ssh"
            || tab["status"] == "connecting"
        {
            return;
        }
        if self.sessions.snapshot["sessions"][&id]["connected"] != true {
            if recalled.is_none() {
                self.change_connection(Source::Dock, cx);
            }
            return;
        }
        let value = dock.input.read(cx).value().to_string();
        let command = recalled.unwrap_or(&value).trim().to_string();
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
            dock.set_scope(Scope::Current);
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
                let expected = dock.history.clone();
                let mut history = expected.clone();
                history.retain(|entry| entry.command != command);
                history.insert(
                    0,
                    Entry {
                        command,
                        created_at: SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64,
                    },
                );
                history.truncate(40);
                let profile = dock.profile.clone();
                ws.save_history(profile, expected, history, true, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn toggle_dock(&mut self, panel: Panel, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.panel = (dock.panel != Some(panel)).then_some(panel);
            if dock.panel == Some(Panel::History) {
                dock.select_history(0);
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
        let pending = self
            .sessions
            .screens
            .get(id)
            .is_some_and(|s| s.connection_pending);
        let connecting = tab.is_some_and(|t| t["status"] == "connecting");
        let session = &self.sessions.snapshot["sessions"][id];
        let connected = session["connected"] == true;
        let profile = session["profileId"]
            .as_str()
            .or_else(|| tab.and_then(|t| t["profileId"].as_str()))
            .unwrap_or_default()
            .to_owned();
        if self
            .sessions
            .docks
            .get(id)
            .is_some_and(|dock| dock.profile != profile)
        {
            self.sessions.docks.remove(id);
        }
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
                cx.subscribe(&filter, |ws, field, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change)
                        && let Some(dock) = ws.dock_mut()
                        && dock.filter == field
                    {
                        let last = dock.matches(cx).len().saturating_sub(1);
                        dock.select_history(dock.row.min(last));
                    }
                    cx.notify()
                })
                .detach();
                let input = cx.new(|cx| {
                    TextareaState::new(w, cx)
                        .rows(1)
                        .submit_on_enter(true)
                        .soft_wrap(false)
                        .placeholder(placeholder(zh))
                });
                cx.subscribe_in(
                    &input,
                    w,
                    |ws, field, event: &InputEvent, w, cx| match event {
                        InputEvent::PressEnter { shift: false, .. }
                            if ws.dock_mut().is_some_and(|dock| {
                                dock.input == *field && dock.panel != Some(Panel::History)
                            }) && !field.read(cx).is_composing() =>
                        {
                            ws.submit_command(None, w, cx);
                        }
                        InputEvent::Change => cx.notify(),
                        _ => {}
                    },
                )
                .detach();
                Dock {
                    zh,
                    profile,
                    history,
                    row: 0,
                    token: 0,
                    scroll: ScrollHandle::new(),
                    filter,
                    input,
                    panel: None,
                    clear: state["clearAfterSend"] != false,
                    remember: state["rememberSendTarget"] == true,
                    scope: Scope::Current,
                    selection: Vec::new(),
                    busy: false,
                    feedback: None,
                    showing_feedback: false,
                    modifier: Default::default(),
                }
            });
        let feedback = connecting || dock.feedback.is_some();
        if dock.zh != zh || feedback != dock.showing_feedback {
            dock.showing_feedback = feedback;
            dock.input.update(cx, |s, cx| {
                s.set_placeholder(
                    if feedback {
                        reconnecting(zh)
                    } else {
                        placeholder(zh)
                    },
                    w,
                    cx,
                )
            });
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
        let dock = &self.sessions.docks[id];
        let scope = self.dock_summary(dock);
        let (areas, popup) = panel
            .map(|panel| {
                let areas = panels::PanelBounds::default();
                let popup = match panel {
                    Panel::History => self.history_panel(dock, w, cx),
                    Panel::Options => self.options_panel(dock, areas.clone(), w, cx),
                };
                let popup = areas.track(popup, false);
                (areas, popup)
            })
            .unzip();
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
                .map(crate::ui::button_tip(title))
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
                .accessibility_label(title.clone())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::ui::text(11.))
                        .child(title),
                )
                .on_click(cx.listener(move |ws, _, w, cx| ws.toggle_dock(which, w, cx)))
        };
        let mut row = div()
            .when_some(areas, |row, areas| {
                let owner = id.to_owned();
                row.on_mouse_down_out(cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
                    if !areas.contains(event.position)
                        && let Some(dock) = ws.sessions.docks.get_mut(&owner)
                        && dock.panel.take().is_some()
                    {
                        cx.notify();
                    }
                }))
            })
            .absolute()
            .left(unit(44.))
            .right(unit(20.))
            .bottom(unit(10.))
            .min_h(unit(30.))
            .flex()
            .items_center()
            .gap(unit(8.))
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(14.))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .min_h(unit(30.))
                    .flex_wrap()
                    .py(unit(2.))
                    .rounded(unit(10.))
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border)
                    .pl(unit(10.))
                    .pr(unit(2.))
                    .gap_x(unit(8.))
                    .gap_y(unit(4.))
                    .child(
                        div()
                            .id("dock-field")
                            .test_support()
                            .flex_grow(1.)
                            .flex_shrink_0()
                            .w(unit(144.))
                            .max_w_full()
                            .min_w_0()
                            .h(unit(24.))
                            .overflow_hidden()
                            .when(input.read(cx).value().is_empty(), |d| d.opacity(0.65))
                            .child(
                                Textarea::new(&input)
                                    .xsmall()
                                    .appearance(false)
                                    .bordered(false)
                                    .disabled(disabled || connecting)
                                    .h(unit(24.))
                                    .p(unit(4.))
                                    .text_size(crate::ui::text(11.))
                                    .line_height(crate::ui::text(14.))
                                    .font(crate::ui::mono(cx))
                                    .aria_label(placeholder(zh))
                                    .accessibility_id("dock-input"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .ml_auto()
                            .max_w_full()
                            .gap(unit(4.))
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
                                .disabled(connecting || pending)
                                .on_click(cx.listener(
                                    |ws, _, _, cx| ws.change_connection(Source::Button, cx),
                                )),
                            )
                            .child(
                                icon_button("app-copy", tr(zh, "复制", "Copy"), 15., p.faint)
                                    .on_click(cx.listener(|ws, _, w, cx| {
                                        ws.sessions.focus.focus(w, cx);
                                        ws.terminal_copy(cx);
                                    })),
                            )
                            .child(
                                icon_button("app-paste", tr(zh, "粘贴", "Paste"), 15., p.faint)
                                    .on_click(cx.listener(|ws, _, w, cx| {
                                        ws.sessions.focus.focus(w, cx);
                                        ws.terminal_paste(w, cx);
                                    })),
                            )
                            .child(
                                icon_button("app-search", tr(zh, "查找", "Find"), 16., p.faint)
                                    .on_click(
                                        cx.listener(|ws, _, w, cx| ws.toggle_terminal_find(w, cx)),
                                    ),
                            ),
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
                    .map(crate::ui::button_tip(label))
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
    #[gpui_kit::test]
    fn dock_enter_writes_to_the_active_ssh_queue(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext;
        use gpui_kit::test::TestWindowExt;
        let (mut store, root) = crate::visual::fixture();
        // Drive the fake SSH queue on the GPUI test scheduler's thread.
        store.runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        cx.update(gpui_kit::init);
        let mut view = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let ws = cx.new(|cx| super::Workspace::new(store, w, cx));
            view = Some(ws.clone());
            gpui_kit::base::Root::new(ws, w, cx)
        });
        let view = view.unwrap();
        cx.simulate_accessibility_activation();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let id = "terminal-demo";
                ws.sessions.snapshot["sessions"][id]["aiSessionRevision"] = "0".into();
                let tab = serde_json::from_value(ws.sessions.snapshot["tabs"][0].clone()).unwrap();
                let state = ws
                    .store
                    .app
                    .state::<fileterm_lib::services::WorkspaceState>();
                state.tabs.try_write().unwrap().push(tab);
                state
                    .terminal_inputs
                    .try_write()
                    .unwrap()
                    .insert(id.into(), tx);
                cx.notify();
            });
            w.render_frame(cx);
            w.click("dock-field", cx);
            w.input("echo test", cx);
            w.render_frame(cx);
            assert_eq!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .input
                    .read(cx)
                    .value()
                    .as_ref(),
                "echo test"
            );
        });
        cx.simulate_keystrokes("shift-enter");
        cx.update(|_, cx| {
            let ws = view.read(cx);
            let dock = &ws.sessions.docks["terminal-demo"];
            assert_eq!(dock.input.read(cx).value().as_ref(), "echo test\n");
            assert!(!dock.busy);
        });
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| {
            let ws = view.read(cx);
            let input = ws
                .store
                .runtime
                .block_on(async {
                    tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv()).await
                })
                .expect("Enter must reach the SSH queue")
                .unwrap();
            assert_eq!(*input, "echo test\r");
            assert!(rx.try_recv().is_err());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn narrow_dock_wraps_actions_below_input(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{px, size, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            let field = w.find("dock-field").bounds();
            assert_eq!(field.size.height, px(24.));
            assert!(field.right() <= w.find("dock-history").bounds().left());
        });
        cx.simulate_resize(size(px(680.), px(640.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let field = w.find("dock-field").bounds();
            let actions = w.find("dock-history").bounds();
            assert!(field.bottom() <= actions.top(), "{field:?} {actions:?}");
            w.click("dock-history", cx);
            w.render_frame(cx);
            assert!(w.find("clear-history").bounds().bottom() <= field.top());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
