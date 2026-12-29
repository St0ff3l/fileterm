use crate::{Page, Sessions, Workspace, tr};
use gpui_kit::{
    Context, Keystroke, Modifiers, Window,
    component::{WindowExt, button::ButtonVariant},
};

#[derive(Clone, PartialEq)]
pub enum Tab {
    Home(Page),
    Session(String),
}

impl Sessions {
    pub fn selected(&self) -> usize {
        self.active
            .as_ref()
            .and_then(|id| {
                self.order
                    .iter()
                    .position(|t| matches!(t, Tab::Session(key) if key == id))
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
                Tab::Session(id) => self.tabs.iter().any(|t| t["id"] == *id),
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
            }
        }
    }
}

impl Workspace {
    pub fn new_home(&mut self, cx: &mut Context<Self>) {
        if self.can_navigate() {
            self.sessions.home = self.sessions.order.len();
            self.sessions.order.push(Tab::Home(Page::Overview));
            self.sessions.tab_scroll.scroll_to_item(self.sessions.home);
            self.navigate(Page::Overview, cx);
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
            }
            Some(Tab::Session(id)) => self.activate_session(id, w, cx),
            None => return,
        }
        self.sessions.tab_scroll.scroll_to_item(index);
    }

    pub fn close_tab(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        let Some(tab) = self.sessions.order.get(index) else {
            return;
        };
        let Tab::Session(id) = tab else {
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
        if !matches!(status, Some("connecting" | "connected")) {
            return self.close_session(id, w, cx);
        }
        let zh = self.zh;
        let view = cx.weak_entity();
        let name = tab.and_then(|t| t["title"].as_str()).unwrap_or_default();
        let description = if zh {
            format!("关闭标签页会断开「{name}」的连接，确定关闭吗？")
        } else {
            format!("Closing this tab will disconnect “{name}”. Close it?")
        };
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let id = id.clone();
            dialog
                .confirm()
                .title(tr(zh, "关闭标签页", "Close Tab"))
                .description(description.clone())
                .ok_text(tr(zh, "关闭", "Close"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.can_navigate() {
                            this.close_session(id.clone(), w, cx);
                        }
                    });
                    true
                })
        });
    }

    pub fn tab_shortcut(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) {
        let mods = key.modifiers;
        if mods == Modifiers::default() || !self.can_navigate() || w.has_active_dialog(cx) {
            return;
        }
        let mac = cfg!(target_os = "macos");
        let action = if mac {
            Modifiers::command()
        } else {
            Modifiers::control_shift()
        };
        let number = if mac {
            Modifiers::command()
        } else if cfg!(target_os = "windows") {
            Modifiers::alt()
        } else {
            Modifiers::control()
        };
        let index = self.sessions.selected();
        let count = self.sessions.order.len();
        match key.key.as_str() {
            "t" if mods == action => self.new_home(cx),
            "w" if mods == action => self.close_tab(index, w, cx),
            "tab" if mods == Modifiers::control() => self.switch_tab((index + 1) % count, w, cx),
            "tab" if mods == Modifiers::control_shift() => {
                self.switch_tab((index + count - 1) % count, w, cx)
            }
            "pageup" if !mac && mods == Modifiers::control() => {
                self.switch_tab((index + count - 1) % count, w, cx)
            }
            "pagedown" if !mac && mods == Modifiers::control() => {
                self.switch_tab((index + 1) % count, w, cx)
            }
            "left" if mac && mods == (Modifiers::command() | Modifiers::alt()) => {
                self.switch_tab((index + count - 1) % count, w, cx)
            }
            "right" if mac && mods == (Modifiers::command() | Modifiers::alt()) => {
                self.switch_tab((index + 1) % count, w, cx)
            }
            digit if mods == number && matches!(digit.parse::<usize>(), Ok(1..=9)) => {
                self.switch_tab(digit.parse::<usize>().unwrap() - 1, w, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}
