mod menu;
mod order;
use crate::{Page, Sessions, Workspace, session::MonitorPage, tr};
use gpui_kit::{
    Context, KeyDownEvent, Window,
    component::{WindowExt, button::ButtonVariant},
};

#[derive(Clone, PartialEq)]
pub enum Tab {
    Home(Page),
    Session(String),
    Monitor(String, MonitorPage),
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

    pub(crate) fn select_local(&mut self, page: Page) {
        let tab = Tab::Home(page);
        if page == Page::Transfers {
            self.home = self
                .order
                .iter()
                .position(|item| item == &tab)
                .unwrap_or_else(|| {
                    let index = (self.selected() + 1).min(self.order.len());
                    self.transfer_source = self.active.clone();
                    self.order.insert(index, tab);
                    index
                });
        } else {
            if self.transfer_selected() {
                self.home = self
                    .order
                    .iter()
                    .position(|item| matches!(item, Tab::Home(p) if *p != Page::Transfers))
                    .unwrap_or(self.order.len());
            }
            if self.home == self.order.len() {
                self.order.push(tab);
            } else {
                self.order[self.home] = tab;
            }
        }
        self.active = None;
        self.inspector = None;
    }

    pub(crate) fn visible_tabs(&self, server: bool) -> Vec<usize> {
        if !server {
            return (0..self.order.len()).collect();
        }
        let Some(active) = self
            .active
            .as_ref()
            .or_else(|| {
                self.transfer_source
                    .as_ref()
                    .filter(|_| self.transfer_selected())
            })
            .and_then(|id| self.tabs.iter().find(|t| t["id"] == *id))
        else {
            return self
                .order
                .iter()
                .enumerate()
                .filter_map(|(i, tab)| {
                    (*tab == Tab::Home(Page::Transfers)
                        && !self
                            .tabs
                            .iter()
                            .any(|t| t["id"].as_str() == self.transfer_source.as_deref()))
                    .then_some(i)
                })
                .collect();
        };
        let hosts: std::collections::HashSet<_> = self
            .tabs
            .iter()
            .filter(|t| same_host(active, t))
            .filter_map(|t| t["id"].as_str())
            .collect();
        self.order
            .iter()
            .enumerate()
            .filter_map(|(i, tab)| match tab {
                Tab::Session(id) | Tab::Monitor(id, _) if hosts.contains(id.as_str()) => Some(i),
                Tab::Home(Page::Transfers)
                    if self
                        .transfer_source
                        .as_deref()
                        .is_some_and(|id| hosts.contains(id)) =>
                {
                    Some(i)
                }
                _ => None,
            })
            .collect()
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

    pub fn sync_tabs(&mut self) {
        // Keep local home pages between the same sessions when the backend refreshes.
        let has_home = self.home < self.order.len();
        let mut home = self.home;
        let mut next = 0;
        self.order.retain(|tab| {
            let keep = match tab {
                Tab::Home(_) => true,
                Tab::Session(id) | Tab::Monitor(id, _) => self.tabs.iter().any(|t| t["id"] == *id),
            };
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
            } else if !self
                .tabs
                .iter()
                .any(|t| t["id"].as_str() == self.active.as_deref())
            {
                self.active = self
                    .tabs
                    .first()
                    .and_then(|t| t["id"].as_str())
                    .map(str::to_owned);
                self.inspector = None;
            }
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
        if matches!(tab, Tab::Monitor(..)) {
            let selected = self.sessions.selected() == index;
            self.sessions.order.remove(index);
            if self.sessions.home > index {
                self.sessions.home -= 1;
            }
            if selected {
                self.sessions.inspector = None;
                self.sessions.focus.focus(w, cx);
                self.reveal_tab(self.sessions.selected());
            }
            cx.notify();
            return;
        }
        let Tab::Session(id) = tab else {
            if *tab == Tab::Home(Page::Transfers) {
                self.clear_transfer_board();
            }
            let order = &mut self.sessions.order;
            let selected = self.sessions.home == index;
            order.remove(index);
            if order.is_empty() {
                self.navigate(Page::Overview, cx);
                return;
            }
            if selected {
                let home = order
                    .iter()
                    .skip(index)
                    .position(|t| matches!(t, Tab::Home(_)))
                    .map(|n| index + n)
                    .or_else(|| order.iter().rposition(|t| matches!(t, Tab::Home(_))))
                    .unwrap_or(order.len());
                self.sessions.home = home;
                self.page = match order.get(home) {
                    Some(Tab::Home(page)) => *page,
                    _ => Page::Overview,
                };
                if self.sessions.active.is_none() {
                    self.switch_tab(index.min(self.sessions.order.len() - 1), w, cx);
                }
            } else if self.sessions.home > index {
                self.sessions.home -= 1;
            }
            cx.notify();
            return;
        };
        let id = id.clone();
        let tab = self.sessions.tabs.iter().find(|t| t["id"] == id);
        let status = tab.and_then(|t| t["status"].as_str());
        if self.hide_managed(&id) || !matches!(status, Some("connecting" | "connected")) {
            return self.close_visible_session(id, w, cx);
        }
        let zh = self.zh;
        let view = cx.weak_entity();
        let name = tab.and_then(|t| t["title"].as_str()).unwrap_or_default();
        let description = if zh {
            format!("关闭标签页会断开「{name}」的连接，确定关闭吗？")
        } else {
            format!("Closing this tab will disconnect “{name}”. Close it?")
        };
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let id = id.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "关闭标签页", "Close Tab"),
                Some(description.clone()),
            )
            .ok_text(tr(zh, "关闭", "Close"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, w, cx| {
                let _ = view.update(cx, |this, cx| {
                    if this.can_navigate() {
                        this.close_visible_session(id.clone(), w, cx);
                    }
                });
                true
            })
        });
    }

    pub fn tab_shortcut(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() || w.has_active_dialog(cx) {
            return;
        }
        let Some(action) = self.shortcuts.model.action(event) else {
            return;
        };
        if event.is_held && matches!(action, "close" | "quit" | "newTab") {
            cx.stop_propagation();
            return;
        }
        if action == "newTab" {
            self.add_tab(w, cx);
            cx.stop_propagation();
            return;
        }
        if action == "quit" {
            let zh = self.zh;
            let view = cx.weak_entity();
            w.open_alert_dialog(cx, move |dialog, _, cx| {
                let view = view.clone();
                crate::ui::confirm::action(
                    dialog,
                    cx,
                    tr(zh, "退出应用", "Exit App"),
                    Some(tr(
                        zh,
                        "确定要退出 FileTerm 吗？",
                        "Are you sure you want to quit FileTerm?",
                    )),
                )
                .ok_text(tr(zh, "退出", "Exit"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if ws.allow_main_close(cx) {
                            w.remove_window();
                        }
                    });
                    true
                })
            });
            cx.stop_propagation();
            return;
        }
        let index = self.sessions.selected();
        let visible = self.sessions.visible_tabs(self.server_mode());
        let Some(pos) = visible.iter().position(|&i| i == index) else {
            return;
        };
        let count = visible.len();
        match action {
            "close" if self.has_split() => self.close_current_pane(w, cx),
            "close" => self.close_tab(index, w, cx),
            "next" | "cycleNext" | "angleNext" => {
                self.switch_tab(visible[(pos + 1) % count], w, cx)
            }
            "previous" | "cyclePrevious" | "anglePrevious" => {
                self.switch_tab(visible[(pos + count - 1) % count], w, cx)
            }
            "numbers" => {
                let Ok(n) = event.keystroke.key.parse::<usize>() else {
                    return;
                };
                if let Some(&target) = visible.get(if n == 9 { count - 1 } else { n - 1 }) {
                    self.switch_tab(target, w, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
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
