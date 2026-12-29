use super::*;
use chrono::{Local, TimeZone};
use fileterm_lib::commands::TerminalCommandHistoryEntry as Entry;
use gpui_kit::component::WindowExt;

const LIMIT: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub command: String,
    pub at: u64,
    pub append: bool,
}

impl Item {
    pub(super) fn date(&self) -> String {
        let Ok(stamp) = i64::try_from(self.at) else {
            return String::new();
        };
        let Some(time) = Local.timestamp_millis_opt(stamp).single() else {
            return String::new();
        };
        time.format(if time.date_naive() == Local::now().date_naive() {
            "%H:%M"
        } else {
            "%Y/%m/%d"
        })
        .to_string()
    }
}

#[derive(Clone)]
pub(super) struct History {
    pub items: Vec<Item>,
    pub index: Option<usize>,
    pub editing: bool,
    read_failed: bool,
}

impl History {
    pub(super) fn load(ws: &Workspace, profile: &str) -> Self {
        let result = if profile.is_empty() {
            Ok(vec![])
        } else {
            commands::app_get_terminal_command_history(ws.store.app.clone(), profile.into())
        };
        let read_failed = result.is_err();
        let items = result
            .unwrap_or_default()
            .into_iter()
            .map(|entry| Item {
                command: entry.command,
                at: entry.created_at,
                append: true,
            })
            .collect();
        Self {
            items,
            index: None,
            editing: true,
            read_failed,
        }
    }
    pub(super) fn selected(&self) -> Option<&Item> {
        self.items.get(self.index?)
    }
    fn add(&mut self, command: String, append: bool, replace: bool) {
        let old = replace.then(|| self.selected().cloned()).flatten();
        self.items
            .retain(|item| item.command != command && Some(item) != old.as_ref());
        self.items.insert(
            0,
            Item {
                command,
                append,
                at: Local::now().timestamp_millis().max(0) as u64,
            },
        );
        self.items.truncate(LIMIT);
        self.index = replace.then_some(0);
        self.editing = !replace;
    }
    fn store(&self, ws: &Workspace, profile: &str, previous: &History) -> Result<(), String> {
        if profile.is_empty() {
            return Ok(());
        }
        let current =
            commands::app_get_terminal_command_history(ws.store.app.clone(), profile.into())
                .map_err(|e| e.to_string())?;
        if self.read_failed
            || !current
                .iter()
                .map(|v| (&v.command, v.created_at))
                .eq(previous.items.iter().map(|v| (&v.command, v.at)))
        {
            return Err(tr(
                ws.zh,
                "历史已更改，请重新打开命令面板。",
                "History changed. Reopen the command panel.",
            )
            .into());
        }
        let items = self
            .items
            .iter()
            .map(|v| Entry {
                command: v.command.clone(),
                created_at: v.at,
            })
            .collect();
        commands::app_set_terminal_command_history(ws.store.app.clone(), profile.into(), items)
            .map_err(|e| e.to_string())
    }
}

impl Center {
    fn commit_history(&mut self, next: History, cx: &mut Context<Self>) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return false;
        };
        let ws = owner.read(cx);
        if !self.current(ws) {
            return false;
        }
        let result = next.store(ws, &self.source.profile, &self.history);
        cx.notify();
        if let Err(error) = result {
            self.message = Some(Err(error));
            return false;
        }
        self.history = next;
        true
    }
    pub(super) fn sent_history(&mut self, value: String, append: bool, cx: &mut Context<Self>) {
        let mut history = self.history.clone();
        history.add(value, append, false);
        self.commit_history(history, cx);
    }
    pub(super) fn save_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self.temporary.read(cx).value().trim().to_owned();
        if !self.temporary_mode() || value.is_empty() || self.busy.is_some() {
            return;
        }
        let mut history = self.history.clone();
        history.add(value, self.append, true);
        if self.commit_history(history, cx) {
            self.set_history(Some(0), w, cx);
        }
    }
    pub(super) fn set_history(
        &mut self,
        index: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || !self.temporary_mode() {
            return;
        }
        let item = index.and_then(|i| self.history.items.get(i));
        self.history.index = index.filter(|_| item.is_some());
        self.history.editing = item.is_none();
        self.append = item.is_none_or(|v| v.append);
        self.message = None;
        let text = item.map(|v| v.command.clone()).unwrap_or_default();
        self.temporary.update(cx, |input, cx| {
            input.set_value(text, w, cx);
            if self.history.editing {
                input.focus(w, cx);
            }
        });
        cx.notify();
    }
    pub(super) fn remove_history(
        &mut self,
        index: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || !self.temporary_mode() {
            return;
        }
        let mut next = self.history.clone();
        let deselect = match index {
            Some(i) if i < next.items.len() => {
                next.items.remove(i);
                if let Some(n) = next.index
                    && n > i
                {
                    next.index = Some(n - 1);
                }
                self.history.index == Some(i)
            }
            None => {
                next.items.clear();
                true
            }
            _ => return,
        };
        if self.commit_history(next, cx) && deselect {
            self.set_history(None, w, cx);
        }
    }
    pub(super) fn confirm_clear(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.history.items.is_empty() || self.busy.is_some() {
            return;
        }
        let owner = cx.weak_entity();
        let expected = self.history.items.clone();
        let source = self.source.clone();
        let zh = self.zh;
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let owner = owner.clone();
            let expected = expected.clone();
            let source = source.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "清空临时命令历史？", "Clear temporary command history?"),
                Some(tr(
                    zh,
                    "这会移除此连接的全部历史记录。",
                    "This removes all history for this connection.",
                )),
            )
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_text(tr(zh, "清空", "Clear"))
            .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
            .on_ok(move |_, w, cx| {
                let _ = owner.update(cx, |center, cx| {
                    if center.source == source && center.history.items == expected {
                        center.remove_history(None, w, cx);
                    }
                });
                true
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::History;
    #[test]
    fn history_replaces_selected_row_deduplicates_and_caps_at_forty() {
        let mut history = History {
            items: vec![],
            index: None,
            editing: true,
            read_failed: false,
        };
        for n in 0..42 {
            history.add(format!("example {n}"), true, false);
        }
        assert_eq!(history.items.len(), 40);
        history.index = Some(1);
        history.add("example 41".into(), false, true);
        assert_eq!(history.items.len(), 39);
        assert!(!history.selected().unwrap().append);
        assert!(history.items.iter().all(|v| v.command != "example 40"));
    }
}
