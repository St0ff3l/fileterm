mod failed;
mod layout;
mod menu;
mod order;
pub(crate) mod state;
mod tools;
use crate::{Page, Sessions, Workspace, session::MonitorPage, tr};
use gpui_kit::{
    Context, EntityInputHandler, KeyDownEvent, Window,
    component::{WindowExt, button::ButtonVariant},
};

// A reconnect or split can replace the sessions behind an unchanged tab ID.
fn close_revisions(
    sessions: &Sessions,
    root: &str,
) -> std::collections::BTreeMap<String, Option<String>> {
    let snapshot = &sessions.snapshot;
    snapshot["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["id"] == root || t["paneRootTabId"] == root)
        .filter_map(|t| {
            let id = t["id"].as_str()?;
            Some((
                id.to_owned(),
                snapshot["sessions"][id]["aiSessionRevision"]
                    .as_str()
                    .map(str::to_owned),
            ))
        })
        .collect()
}

#[derive(Clone, PartialEq)]
pub enum Tab {
    Home(Page),
    Session(String),
    Monitor(String, MonitorPage),
}

pub(crate) fn session_title(tab: Option<&serde_json::Value>, zh: bool) -> &str {
    let title = tab.and_then(|t| t["title"].as_str()).unwrap_or_default();
    if tab.is_some_and(|t| t["sessionType"] == "local") && matches!(title, "" | "Local Terminal") {
        tr(zh, "本地终端", "Local Terminal")
    } else if title.is_empty() {
        tr(zh, "新建标签", "New Tab")
    } else {
        title
    }
}

fn same_host(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    if a["sessionType"] == "local" || b["sessionType"] == "local" {
        return a["sessionType"] == b["sessionType"];
    }
    if a["profileId"].as_str().is_some_and(|id| !id.is_empty()) {
        a["profileId"] == b["profileId"]
    } else {
        a["id"].is_string() && a["id"] == b["id"]
    }
}

impl Sessions {
    fn transfer_selected(&self) -> bool {
        self.order.get(self.home) == Some(&Tab::Home(Page::Transfers))
    }

    // Return the previous page of the destination home tab. Transfers live in a separate tab.
    pub(crate) fn select_local(&mut self, page: Page) -> Page {
        self.activation_request += 1;
        let mut previous = page;
        let tab = Tab::Home(page);
        if matches!(page, Page::Transfers | Page::VersionControl(_)) {
            self.home = self
                .order
                .iter()
                .position(|item| item == &tab)
                .unwrap_or_else(|| {
                    let index = (self.selected() + 1).min(self.order.len());
                    if page == Page::Transfers {
                        self.transfer_source = self.active.clone();
                        self.transfer_initial_path = self.active.as_deref().and_then(|id| {
                            self.snapshot["sessions"][id]["remotePath"]
                                .as_str()
                                .map(str::to_owned)
                        });
                    }
                    self.order.insert(index, tab);
                    index
                });
        } else {
            if self.transfer_selected()
                || matches!(
                    self.order.get(self.home),
                    Some(Tab::Home(Page::VersionControl(_)))
                )
            {
                self.home = self
                    .order
                    .iter()
                    .position(state::ordinary)
                    .unwrap_or(self.order.len());
            }
            if self.home == self.order.len() {
                self.order.push(tab);
            } else {
                if let Tab::Home(current) = self.order[self.home] {
                    previous = current;
                }
                self.order[self.home] = tab;
            }
        }
        self.line_paste = None;
        self.active = None;
        self.inspector = None;
        previous
    }

    fn tab_source<'a>(&'a self, tab: &'a Tab) -> Option<&'a str> {
        match tab {
            Tab::Session(id) | Tab::Monitor(id, _) => Some(id),
            Tab::Home(Page::Transfers) => self.transfer_source.as_deref(),
            Tab::Home(Page::VersionControl(index)) => {
                self.version_targets.get(index).map(|(id, _)| id.as_str())
            }
            Tab::Home(_) => None,
        }
    }

    // The rail hides ordinary homes, but they still participate in close
    // navigation for a local tool that belongs to the home group.
    fn group_tabs(&self, include_home: bool) -> Vec<usize> {
        let selected = self.order.get(self.selected());
        if !include_home && selected.is_none_or(state::ordinary) {
            return self
                .order
                .iter()
                .enumerate()
                .filter_map(|(i, tab)| {
                    matches!(tab, Tab::Home(Page::VersionControl(_))).then_some(i)
                })
                .collect();
        }
        let sessions: std::collections::HashMap<_, _> = self
            .tabs
            .iter()
            .filter_map(|t| Some((t["id"].as_str()?, t)))
            .collect();
        let source = |tab: &Tab| {
            self.tab_source(tab)
                .and_then(|id| sessions.get(id).copied())
        };
        let active = selected.and_then(source);
        self.order
            .iter()
            .enumerate()
            .filter_map(|(i, tab)| match (active, source(tab)) {
                (Some(a), Some(b)) if same_host(a, b) => Some(i),
                (None, None) if include_home || !state::ordinary(tab) => Some(i),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn visible_tabs(&self, server: bool) -> Vec<usize> {
        if server {
            self.group_tabs(false)
        } else {
            (0..self.order.len()).collect()
        }
    }

    pub fn selected(&self) -> usize {
        self.active
            .as_ref()
            .and_then(|id| {
                self.order.iter().position(|t| match (t, &self.inspector) {
                    (Tab::Session(key), None) => key == id,
                    (Tab::Monitor(key, page), Some(active)) => key == id && *page == active.page,
                    _ => false,
                })
            })
            .unwrap_or(self.home)
    }

    #[cfg(test)]
    pub(crate) fn sync_tabs(&mut self) {
        self.sync_snapshot_tabs(None);
    }

    pub(crate) fn sync_snapshot_tabs(&mut self, preferred: Option<&str>) {
        // Keep local home pages between the same sessions when the backend refreshes.
        let has_home = self.home < self.order.len();
        let mut home = self.home;
        let mut next = 0;
        self.order.retain(|tab| {
            let keep = match tab {
                Tab::Home(_) => true,
                Tab::Session(id) | Tab::Monitor(id, _) => self.tabs.iter().any(|t| t["id"] == *id),
            };
            if !keep && let Tab::Session(id) = tab {
                self.entrance.forget(id);
            }
            if !keep && next < self.home {
                home -= 1;
            }
            next += 1;
            keep
        });
        self.home = home;
        for id in self.tabs.iter().filter_map(|t| t["id"].as_str()) {
            if !self
                .order
                .iter()
                .any(|t| matches!(t, Tab::Session(key) if key == id))
            {
                self.order.push(Tab::Session(id.into()));
            }
        }
        if !has_home {
            self.home = self.order.len();
            if self.order.is_empty() {
                self.order.push(Tab::Home(Page::Overview));
            }
        }
        // Explicit close actions have already selected a neighbour. A remote
        // close can remove the selection without going through that path.
        let visible = |id: &str| self.tabs.iter().any(|tab| tab["id"] == id);
        if (!has_home || self.active.is_some()) && !self.active.as_deref().is_some_and(visible) {
            self.active = preferred
                .filter(|id| visible(id))
                .map(str::to_owned)
                .or_else(|| {
                    self.order.iter().rev().find_map(|tab| match tab {
                        Tab::Session(id) => Some(id.clone()),
                        _ => None,
                    })
                });
            self.inspector = None;
        }
    }
}

impl Workspace {
    pub(crate) fn add_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.server_mode() {
            return self.new_home(cx);
        }
        let Some(tab) = self
            .sessions
            .active
            .as_ref()
            .and_then(|id| self.sessions.tabs.iter().find(|t| t["id"] == *id))
        else {
            return self.local_terminal(w, cx);
        };
        if tab["sessionType"] == "local" {
            self.local_terminal(w, cx)
        } else if let Some(profile) = tab["profileId"].as_str().filter(|p| {
            !p.is_empty()
                && !tab["id"]
                    .as_str()
                    .unwrap_or_default()
                    .starts_with("temporary-ssh-")
        }) {
            self.open_profile(profile.into(), w, cx)
        } else {
            self.navigate(Page::Overview, cx)
        }
    }

    pub fn new_home(&mut self, cx: &mut Context<Self>) {
        if self.can_navigate() {
            self.sessions.home = self.sessions.order.len();
            self.sessions.order.push(Tab::Home(Page::Overview));
            self.reveal_tab(self.sessions.home);
            self.navigate(Page::Overview, cx);
            self.entrance = crate::motion::Entrance::home();
        }
    }

    pub fn switch_tab(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        match self.sessions.order.get(index).cloned() {
            Some(Tab::Home(page)) => {
                self.sessions.home = index;
                self.navigate(page, cx);
                self.entrance = Default::default();
            }
            Some(Tab::Session(id)) => self.activate_session(id, w, cx),
            Some(Tab::Monitor(id, page)) => {
                if index == self.sessions.selected() {
                    return;
                }
                if self.sessions.active.as_ref() != Some(&id) {
                    self.activate_session(id, w, cx);
                }
                self.show_monitor(page, None, w, cx);
            }
            None => return,
        }
        self.reveal_tab(index);
    }

    pub fn close_tab(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        let Some(tab) = self.sessions.order.get(index) else {
            return;
        };
        let Tab::Session(id) = tab else {
            if self.server_mode() && state::ordinary(tab) {
                return;
            }
            // Resolve the host group before removing the transfer source or inspector.
            let selected = self.sessions.selected() == index;
            let next = if selected {
                self.sessions
                    .neighbor(self.server_mode(), None)
                    .map(|i| if i > index { i - 1 } else { i })
            } else {
                None
            };
            self.remove_local_tab(index);
            if selected {
                self.sessions.inspector = None;
                if let Some(next) = next {
                    if matches!(&self.sessions.order[next], Tab::Session(id) if self.sessions.active.as_ref() == Some(id))
                    {
                        self.sessions.focus.focus(w, cx);
                        self.reveal_tab(next);
                    } else {
                        self.switch_tab(next, w, cx);
                    }
                } else {
                    self.activate_home_after_close(w, cx);
                }
            }
            cx.notify();
            return;
        };
        self.close_session_tab(id.clone(), false, w, cx);
    }

    fn activate_home_after_close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // The manager owns an existing home even when its strip is hidden.
        // Switching back to it should keep the current management page.
        if self.server_mode()
            && let Some(home) = self.sessions.order.iter().position(state::ordinary)
        {
            self.switch_tab(home, w, cx);
        } else {
            self.navigate(Page::Overview, cx);
        }
    }

    // Batch closes select their destination once, without activating intermediate tabs.
    fn remove_local_tab(&mut self, index: usize) {
        debug_assert!(!matches!(self.sessions.order[index], Tab::Session(_)));
        if let Tab::Home(page) = self.sessions.order[index] {
            self.forget_tool(page);
        }
        self.sessions.home_ids.remove(&self.sessions.order, index);
        let order = &mut self.sessions.order;
        order.remove(index);
        if order.is_empty() {
            // closeHomeTabs restores the default placeholder, while the
            // explicit Back to Home action always allocates a fresh identity.
            self.sessions.home_ids.reset_placeholder();
            order.push(Tab::Home(Page::Overview));
        }
        if self.sessions.home == index {
            let home = order
                .iter()
                .enumerate()
                .skip(index)
                .find(|(_, t)| matches!(t, Tab::Home(_)))
                .map(|(i, _)| i)
                .or_else(|| order.iter().rposition(|t| matches!(t, Tab::Home(_))))
                .unwrap_or(order.len());
            self.sessions.home = home;
            if self.page == Page::Settings {
                self.settings.clear_secrets();
            }
            self.page = match order.get(home) {
                Some(Tab::Home(page)) => *page,
                _ => Page::Overview,
            };
        } else if self.sessions.home > index {
            self.sessions.home -= 1;
        }
    }

    fn close_session_tab(
        &mut self,
        id: String,
        last_shortcut: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.sessions.tabs.iter().find(|t| t["id"] == id);
        let status = tab.and_then(|t| t["status"].as_str());
        if !matches!(status, Some("connecting" | "connected")) {
            return self.close_visible_session(id, w, cx);
        }
        let zh = self.zh;
        let view = cx.weak_entity();
        let revisions = std::rc::Rc::new(close_revisions(&self.sessions, &id));
        let name = session_title(tab, zh);
        let (title, description) = if status == Some("connecting") {
            (
                tr(zh, "连接尚未完成", "Connection Still Starting"),
                if zh {
                    format!("“{name}” 仍在连接中。现在关闭会中断这次连接，确定继续吗？")
                } else {
                    format!(
                        r#""{name}" is still connecting. Closing it now will interrupt that connection. Continue?"#
                    )
                },
            )
        } else if last_shortcut {
            (
                tr(zh, "关闭当前连接", "Close Current Connection"),
                if zh {
                    format!(
                        "“{name}” 是当前最后一个活跃连接。关闭后会先退回首页新标签页，确定继续吗？"
                    )
                } else {
                    format!(
                        r#""{name}" is the last active connection. Closing it will return you to a new home tab first. Continue?"#
                    )
                },
            )
        } else {
            (
                tr(zh, "关闭活跃连接", "Close Active Connection"),
                if zh {
                    format!("“{name}” 当前仍处于活跃状态。现在关闭会中断这次连接，确定继续吗？")
                } else {
                    format!(
                        r#""{name}" is still active. Closing it now will interrupt that connection. Continue?"#
                    )
                },
            )
        };
        crate::ui::confirm::open_without_default(title, w, cx, move |dialog, title, w, cx| {
            let view = view.clone();
            let id = id.clone();
            let revisions = revisions.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(description.clone()))
                .in_window(w)
                .ok_text(tr(zh, "关闭标签页", "Close Tab"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.can_navigate() && *revisions == close_revisions(&this.sessions, &id)
                        {
                            this.close_visible_session(id.clone(), w, cx);
                        }
                    });
                    true
                })
        });
    }

    pub(crate) fn close_active_item(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() || w.has_active_dialog(cx) {
            return;
        }
        if self.sessions.host_tools_open {
            return self.toggle_host_tools(w, cx);
        }
        let index = self.sessions.selected();
        if self.sessions.pending_opens != 0 {
            return;
        }
        match self.sessions.order.get(index) {
            Some(Tab::Monitor(..) | Tab::Home(Page::Transfers | Page::VersionControl(_))) => {
                self.close_tab(index, w, cx)
            }
            Some(Tab::Home(_))
                if self.server_mode()
                    || self.sessions.visible_tabs(self.server_mode()).len() <= 1 =>
            {
                self.request_close(false, w, cx)
            }
            Some(Tab::Home(_)) => self.close_tab(index, w, cx),
            Some(Tab::Session(_)) if self.has_split() => self.close_current_pane(w, cx),
            Some(Tab::Session(id)) => {
                let last = self.sessions.tabs.len() == 1;
                self.close_session_tab(id.clone(), last, w, cx);
            }
            None => self.request_close(!self.server_mode(), w, cx),
        }
    }

    pub fn tab_shortcut(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if w.default_prevented() || !self.can_navigate() || w.has_active_dialog(cx) {
            return;
        }
        let Some(action) = self.shortcuts.model.action(event) else {
            return;
        };
        // Window capture runs before terminal_key can defer to the IME.
        if self.marked_text_range(w, cx).is_some() {
            return;
        }
        if matches!(action, "close" | "quit" | "newTab") {
            w.prevent_default();
            cx.stop_propagation();
            if event.is_held {
                return;
            }
        }
        if action == "newTab" {
            self.add_tab(w, cx);
            return;
        }
        if action == "quit" {
            self.request_close(true, w, cx);
            return;
        }
        if action == "close" {
            return self.close_active_item(w, cx);
        }
        let index = self.sessions.selected();
        let visible = self.sessions.visible_tabs(self.server_mode());
        let count = visible.len();
        if count == 0 {
            return;
        }
        let pos = visible.iter().position(|&i| i == index);
        let target = match action {
            "next" | "cycleNext" | "angleNext" => pos.map_or(0, |p| (p + 1) % count),
            "previous" | "cyclePrevious" | "anglePrevious" => {
                pos.map_or(count - 1, |p| (p + count - 1) % count)
            }
            "numbers" => match event.keystroke.key.parse::<usize>() {
                Ok(9) => count - 1,
                Ok(n @ 1..=8) => n - 1,
                _ => return,
            },
            _ => return,
        };
        w.prevent_default();
        cx.stop_propagation();
        if let Some(&target) = visible.get(target)
            && target != index
        {
            self.switch_tab(target, w, cx);
        }
    }
}

#[cfg(test)]
mod close_tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};

    #[gpui_kit::test]
    fn cycling_one_tab_preserves_page_state(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |ws, _| {
                ws.store.preferences["workspaceMode"] = "standard".into();
                ws.error = Some("pending".into());
            });
            w.render_frame(cx);
            w.press("ctrl-tab", cx);
            w.press("ctrl-tab", cx);
            assert_eq!(ws.read(cx).error.as_deref(), Some("pending"));
            ws.update(cx, |ws, _| {
                ws.sessions
                    .order
                    .push(super::Tab::Home(super::Page::Transfers));
            });
            w.press("ctrl-tab", cx);
            assert_eq!(ws.read(cx).sessions.selected(), 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    const CLOSE: &str = if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-shift-w"
    };

    #[gpui_kit::test]
    fn empty_management_group_restores_its_existing_home(cx: &mut gpui_kit::TestAppContext) {
        use super::{Page, Tab};
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                ws.store.preferences["workspaceMode"] = "server-management".into();
                ws.sessions.order = vec![
                    Tab::Home(Page::Commands),
                    Tab::Home(Page::Overview),
                    Tab::Session("b".into()),
                ];
                ws.sessions.tabs = vec![serde_json::json!({"id":"b"})];
                ws.sessions.home = 1;
                ws.sessions.active = Some("b".into());
                ws.activate_home_after_close(w, cx);
                assert_eq!(ws.sessions.selected(), 0);
                assert_eq!(ws.page, Page::Commands);
                assert_eq!(ws.sessions.order.len(), 3);
                assert!(ws.sessions.active.is_none());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn remote_close_prefers_snapshot_then_last_ui_session(cx: &mut gpui_kit::TestAppContext) {
        use super::{Page, Tab};
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            ws.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                s.tabs = vec![
                    serde_json::json!({"id":"a"}),
                    serde_json::json!({"id":"b"}),
                    serde_json::json!({"id":"c"}),
                ];
                s.order = vec![
                    Tab::Session("a".into()),
                    Tab::Session("gone".into()),
                    Tab::Session("c".into()),
                    Tab::Session("b".into()),
                ];
                s.home = s.order.len();
                s.active = Some("gone".into());
                s.sync_snapshot_tabs(Some("c"));
                assert_eq!(s.active.as_deref(), Some("c"));
                assert_eq!(s.home, 3);
                s.tabs.pop();
                s.sync_snapshot_tabs(Some("hidden"));
                assert_eq!(s.active.as_deref(), Some("b"));
                s.select_local(Page::Overview);
                s.sync_snapshot_tabs(Some("a"));
                assert!(s.active.is_none());
                assert_eq!(s.selected(), 2);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn shortcut_ignores_pending_opens(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.sessions.pending_opens = 1;
            });
            w.render_frame(cx);
            w.press(CLOSE, cx);
            assert_eq!(ws.read(cx).sessions.order.len(), 2);
            ws.update(cx, |ws, _| ws.sessions.pending_opens = 0);
            w.press(CLOSE, cx);
            assert_eq!(ws.read(cx).sessions.order.len(), 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn close_last_home_requests_window_close_in_both_modes(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        // GPUI's TestPlatform cannot hide an idle macOS app. A connected
        // background session takes the warning branch on every platform.
        let cases: &[bool] = if cfg!(target_os = "macos") {
            &[true]
        } else {
            &[false, true]
        };
        for &connected in cases {
            let tabs = if connected {
                serde_json::json!([{"id":"hidden","isBackground":true,"status":"connected"}])
            } else {
                serde_json::json!([])
            };
            for mode in ["standard", "server-management"] {
                cx.update(|w, cx| {
                    ws.update(cx, |ws, _| {
                        ws.store.preferences["workspaceMode"] = mode.into();
                        ws.sessions.snapshot["tabs"] = tabs.clone();
                    });
                    w.render_frame(cx);
                    w.press(CLOSE, cx);
                });
                cx.run_until_parked();
                cx.update(|w, cx| {
                    w.render_frame(cx);
                    assert_eq!(w.find("confirmation-title").label(), Some("退出确认"));
                    assert_eq!(w.try_find("exit-connections").is_some(), connected);
                    w.press("escape", cx);
                });
                cx.run_until_parked();
                cx.update(|w, cx| {
                    assert!(!w.has_active_dialog(cx));
                    assert_eq!(ws.read(cx).sessions.order.len(), 1);
                });
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn closing_local_tabs_keeps_the_visible_neighbor(cx: &mut gpui_kit::TestAppContext) {
        use super::{MonitorPage, Page, Tab};
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&ws, w, cx);
            ws.update(cx, |ws, cx| {
                ws.show_monitor(MonitorPage::System, None, w, cx);
                ws.show_monitor(MonitorPage::Network, None, w, cx);
                ws.switch_tab(2, w, cx);
                ws.close_tab(2, w, cx);
                assert!(matches!(
                    ws.sessions.order[ws.sessions.selected()],
                    Tab::Monitor(_, MonitorPage::Network)
                ));
                ws.close_tab(2, w, cx);
                assert_eq!(ws.sessions.selected(), 1);
                ws.store.preferences["workspaceMode"] = "server-management".into();
                ws.sessions.select_local(Page::Transfers);
                ws.sessions
                    .tabs
                    .push(serde_json::json!({"id":"other","profileId":"other"}));
                ws.sessions.order.push(Tab::Session("other".into()));
                ws.close_tab(2, w, cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("terminal-demo"));
                ws.close_tab(0, w, cx);
                assert!(matches!(ws.sessions.order[0], Tab::Home(Page::Overview)));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn active_tab_close_distinguishes_starting_last_and_mouse(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| crate::visual::connected_workspace(&ws, w, cx));
        for (status, mouse, title) in [
            ("connecting", false, "连接尚未完成"),
            ("connected", false, "关闭当前连接"),
            ("connected", true, "关闭活跃连接"),
        ] {
            cx.update(|w, cx| {
                ws.update(cx, |ws, _| {
                    ws.store.preferences["workspaceMode"] = "server-management".into();
                    ws.sessions.tabs[0]["status"] = status.into();
                });
                w.render_frame(cx);
                if mouse {
                    w.click(("close", 1usize), cx);
                } else {
                    w.press(CLOSE, cx);
                }
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.find("confirmation-title").label(), Some(title));
                w.press("enter", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                w.click("cancel", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert!(!w.has_active_dialog(cx));
                assert_eq!(
                    ws.read(cx).sessions.active.as_deref(),
                    Some("terminal-demo")
                );
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn management_groups_local_and_profile_tabs_but_isolates_temporary_sessions() {
    use serde_json::json;
    let a = json!({"id":"a","profileId":"p"});
    let b = json!({"id":"b","profileId":"p"});
    let local = json!({"id":"l","sessionType":"local","profileId":"p"});
    let temp = json!({"id":"t"});
    assert!(same_host(&a, &b));
    assert!(!same_host(&a, &local));
    assert!(same_host(&local, &json!({"sessionType":"local"})));
    assert!(same_host(&temp, &temp));
    assert!(!same_host(&temp, &json!({"id":"other"})));
}
