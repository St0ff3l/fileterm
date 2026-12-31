use super::{MonitorPage, Page, Sessions, Tab, Workspace, tr};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::Context;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const KEY: &str = "main.tab-ui";
const TRANSFER: &str = "file-transfers";

// Only ordinary home tabs lack a stable identity in Tab. Their relative order
// survives backend session refreshes and monitor insertions.
#[derive(Default)]
pub(crate) struct HomeIds {
    ids: Vec<String>,
    next: u64,
    dirty: bool,
}

fn ordinary(tab: &Tab) -> bool {
    matches!(tab,Tab::Home(page) if !matches!(page,Page::Transfers|Page::VersionControl(_)))
}

pub(crate) struct OpenOrigin {
    home: String,
    before: std::rc::Rc<super::order::TabSnapshot>,
}

impl Sessions {
    pub(crate) fn open_origin(&mut self) -> Option<OpenOrigin> {
        if self.active.is_some() || !self.order.get(self.home).is_some_and(ordinary) {
            return None;
        }
        Some(OpenOrigin {
            home: self.layout_key()?.to_owned(),
            before: self.tab_snapshot(),
        })
    }

    pub(super) fn layout_key(&mut self) -> Option<&str> {
        if let Some(id) = &self.active {
            return Some(id);
        }
        self.home_ids.sync(&self.order);
        if matches!(
            self.order.get(self.home),
            Some(Tab::Home(Page::VersionControl(_)))
        ) {
            return None;
        }
        if self.transfer_selected() {
            return Some(TRANSFER);
        }
        let index = self
            .order
            .get(..self.home)?
            .iter()
            .filter(|t| ordinary(t))
            .count();
        self.home_ids.ids.get(index).map(String::as_str)
    }

    pub(super) fn layout_open(&self, id: &str) -> bool {
        self.home_ids.ids.iter().any(|key| key == id)
            || self.order.iter().any(|tab| match tab {
                Tab::Session(key) => key == id,
                Tab::Home(Page::Transfers) => id == TRANSFER,
                _ => false,
            })
    }
}

impl HomeIds {
    fn sync(&mut self, order: &[Tab]) {
        let count = order.iter().filter(|t| ordinary(t)).count();
        self.ids.truncate(count);
        self.next = self.next.max(1);
        while self.ids.len() < count {
            let id = format!("home-{}", self.next);
            self.next += 1;
            self.ids.push(id);
        }
    }
    pub(super) fn order(&mut self, tabs: &[Tab]) -> &[String] {
        self.sync(tabs);
        &self.ids
    }
    pub(super) fn remove(&mut self, order: &[Tab], index: usize) {
        if ordinary(&order[index]) {
            self.sync(order);
            self.ids
                .remove(order[..index].iter().filter(|t| ordinary(t)).count());
            self.dirty = true;
        }
    }
    pub(super) fn move_tab(&mut self, order: &[Tab], from: usize, to: usize) {
        if !ordinary(&order[from]) {
            return;
        }
        self.sync(order);
        let before = |n| order[..n].iter().filter(|t| ordinary(t)).count();
        let id = self.ids.remove(before(from));
        self.ids.insert(
            if from < to {
                before(to + 1) - 1
            } else {
                before(to)
            },
            id,
        );
        self.dirty = true;
    }
}

impl Sessions {
    fn restore_local(&mut self, state: &Value) -> Page {
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        let mut next = state["nextHomeTabNumber"]
            .as_u64()
            .filter(|n| *n <= u32::MAX as u64)
            .unwrap_or(1)
            .max(1);
        for tab in state["localTabs"].as_array().into_iter().flatten() {
            let Some(id) = tab["id"].as_str() else {
                continue;
            };
            if !tab["title"].is_string() {
                continue;
            }
            match tab["kind"].as_str() {
                Some("home") => {
                    let Some(n) = id.strip_prefix("home-").and_then(|n| n.parse::<u32>().ok())
                    else {
                        continue;
                    };
                    next = next.max(u64::from(n) + 1);
                }
                Some("transfers") if id == TRANSFER => {}
                _ => continue,
            }
            if seen.insert(id) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Page::Overview;
        }
        let mut sorted = Vec::new();
        for key in state["tabOrder"].as_array().into_iter().flatten() {
            if let Some(id) = key.as_str().and_then(|k| k.strip_prefix("home:"))
                && seen.remove(id)
            {
                sorted.push(id);
            }
        }
        sorted.extend(ids.into_iter().filter(|id| seen.remove(id)));
        // Older snapshots stored every New Tab, all of which reopen as Overview.
        let active = state["activeLocalTabId"].as_str();
        let home = active
            .filter(|id| *id != TRANSFER && sorted.contains(id))
            .or_else(|| sorted.iter().copied().find(|id| *id != TRANSFER));
        sorted.retain(|id| *id == TRANSFER || Some(*id) == home);
        self.home = sorted
            .iter()
            .position(|id| Some(*id) == active)
            .or_else(|| sorted.iter().rposition(|id| *id != TRANSFER))
            .unwrap_or(0);
        self.home_ids.ids = sorted
            .iter()
            .filter(|id| **id != TRANSFER)
            .map(|id| id.to_string())
            .collect();
        self.home_ids.next = next;
        self.order = sorted
            .into_iter()
            .map(|id| {
                Tab::Home(if id == TRANSFER {
                    Page::Transfers
                } else {
                    Page::Overview
                })
            })
            .collect();
        if self.transfer_selected() {
            Page::Transfers
        } else {
            Page::Overview
        }
    }

    fn tab_state(&mut self, zh: bool, collapsed: &HashMap<String, bool>) -> Value {
        self.home_ids.sync(&self.order);
        let mut ids = self.home_ids.ids.iter();
        let mut local = Vec::new();
        let mut order = Vec::new();
        let mut active = None;
        let selected = self.selected();
        let home = if self.order.get(selected).is_some_and(ordinary) {
            Some(selected)
        } else {
            self.order.iter().position(ordinary)
        };
        for (index, tab) in self.order.iter().enumerate() {
            let entry = match tab {
                Tab::Session(id) => {
                    order.push(format!("session:{id}"));
                    continue;
                }
                Tab::Home(Page::VersionControl(_)) => continue,
                Tab::Home(Page::Transfers) => {
                    json!({"id":TRANSFER,"kind":"transfers","title":Page::Transfers.title(zh)})
                }
                Tab::Home(_) => {
                    let id = ids.next().unwrap();
                    if Some(index) != home {
                        continue;
                    }
                    json!({"id":id,"kind":"home","title":tr(zh,"新建标签","New Tab")})
                }
                Tab::Monitor(id, page) => {
                    let source = self
                        .tabs
                        .iter()
                        .find(|t| t["id"] == *id)
                        .and_then(|t| t["title"].as_str())
                        .unwrap_or_default();
                    let view = match page {
                        MonitorPage::System => "system",
                        MonitorPage::Processes => "processes",
                        MonitorPage::Network => "network",
                    };
                    let mut data = json!({"id":format!("{view}-{id}"),"kind":"system","title":format!("{} · {source}",page.title(zh)),"sessionTabId":id,"sourceTabTitle":source});
                    if view != "system" {
                        data["view"] = view.into();
                    }
                    data
                }
            };
            let id = entry["id"].as_str().unwrap();
            order.push(format!("home:{id}"));
            if selected == index {
                active = Some(id.to_owned());
            }
            local.push(entry);
        }
        json!({
            "localTabs":local,
            "activeLocalTabId":active,
            "nextHomeTabNumber":self.home_ids.next,
            "tabOrder":order,
            "systemSidebarCollapsedByTabId":collapsed
        })
    }
}

fn sidebar_default(store: &crate::Store, tab: &Value) -> bool {
    match tab["sessionType"].as_str() {
        Some("rdp" | "vnc") => true,
        Some(kind @ ("ssh" | "sftp" | "ftp")) => store
            .profiles
            .iter()
            .find(|profile| profile["id"] == tab["profileId"])
            .and_then(|profile| profile["transferSidebarCollapsedByDefault"].as_bool())
            .unwrap_or_else(|| {
                kind != "ssh" && store.preferences["transferSidebarCollapsedByDefault"] == true
            }),
        _ => false,
    }
}

impl Workspace {
    pub(crate) fn replace_open_home(&mut self, origin: OpenOrigin, id: &str) {
        let tab = Tab::Session(id.to_owned());
        // A reconnect can activate an existing tab. A new session may already have
        // arrived via an event before the command's snapshot returns.
        if origin.before.tabs.contains(&tab) {
            return;
        }
        let s = &mut self.sessions;
        let Some(index) = s
            .home_ids
            .order(&s.order)
            .iter()
            .position(|key| *key == origin.home)
        else {
            return;
        };
        let Some((home, _)) = s
            .order
            .iter()
            .enumerate()
            .filter(|(_, t)| ordinary(t))
            .nth(index)
        else {
            return;
        };
        let Some(session) = s.order.iter().position(|t| t == &tab) else {
            return;
        };
        s.reorder(session, home);
        self.remove_local_tab(if session < home { home - 1 } else { home + 1 });
    }

    pub(crate) fn restore_tab_state(&mut self, cx: &mut Context<Self>) {
        let raw = match app_get_ui_state_item(self.store.app.clone(), KEY.into()) {
            Ok(raw) => raw,
            Err(e) => {
                eprintln!("FileTerm tab state: {e}");
                return;
            }
        };
        let mut collapsed = HashMap::new();
        if let Some(state) = raw.and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            if let Some(map) = state["systemSidebarCollapsedByTabId"].as_object() {
                collapsed.extend(
                    map.iter()
                        .filter_map(|(id, v)| Some((id.clone(), v.as_bool()?))),
                );
            }
            self.page = self.sessions.restore_local(&state);
            self.reveal_tab(self.sessions.home);
            if self.page == Page::Transfers {
                self.load_library(cx);
            }
        }
        self.sessions.home_ids.sync(&self.sessions.order);
        let mut last = self.sessions.order.clone();
        let mut selected = self.sessions.selected();
        let mut zh = self.zh;
        let mut previous = None;
        let mut previous_collapsed = false;
        cx.observe_self(move |ws, _| {
            let s = &mut ws.sessions;
            if ws.store.locked {
                return;
            }
            let changed = s.active != previous;
            let toggled = !changed && s.sidebar_collapsed != previous_collapsed;
            if changed {
                s.sidebar_collapsed = s.active.as_ref().is_some_and(|id| {
                    collapsed.get(id).copied().unwrap_or_else(|| {
                        s.tabs
                            .iter()
                            .find(|t| t["id"] == *id)
                            .is_some_and(|tab| sidebar_default(&ws.store, tab))
                    })
                });
                previous.clone_from(&s.active);
            } else if toggled && let Some(id) = s.active.as_ref() {
                collapsed.insert(id.clone(), s.sidebar_collapsed);
            }
            previous_collapsed = s.sidebar_collapsed;
            if !changed
                && !toggled
                && !s.home_ids.dirty
                && selected == s.selected()
                && zh == ws.zh
                && last == s.order
            {
                return;
            }
            collapsed.retain(|id, _| s.tabs.iter().any(|t| t["id"] == *id));
            let state = s.tab_state(ws.zh, &collapsed);
            if let Err(e) =
                app_set_ui_state_item(ws.store.app.clone(), KEY.into(), state.to_string())
            {
                eprintln!("FileTerm tab state: {e}");
            }
            s.home_ids.dirty = false;
            last.clone_from(&s.order);
            selected = s.selected();
            zh = ws.zh;
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn first_connection_reuses_home_until_the_last_session_closes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let pending = ws.sessions.open_origin().unwrap();
                ws.sessions.tabs = vec![json!({"id":"ssh"})];
                ws.sessions.sync_tabs();
                ws.replace_open_home(pending, "ssh");
                ws.finish_open(Some("ssh".into()), w, cx);
                assert!(ws.sessions.order == [Tab::Session("ssh".into())]);
                assert_eq!(ws.sessions.home, 1);
                ws.sessions.tabs.clear();
                ws.sessions.sync_tabs();
                assert!(ws.sessions.order == [Tab::Home(Page::Overview)]);
                assert_eq!(ws.sessions.home, 0);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn opening_replaces_only_the_originating_home(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                s.order = vec![
                    Tab::Home(Page::Overview),
                    Tab::Home(Page::Connections),
                    Tab::Home(Page::Transfers),
                ];
                s.home = 1;
                let pending = s.open_origin().unwrap();
                s.reorder(1, 0);
                s.tabs = vec![json!({"id":"ssh"})];
                s.sync_tabs();
                ws.replace_open_home(pending, "ssh");
                let s = &mut ws.sessions;
                assert_eq!(
                    s.tab_state(false, &HashMap::new())["tabOrder"],
                    json!(["session:ssh", "home:home-1", "home:file-transfers"])
                );
                assert_eq!(s.home, 1);
                let reconnect = s.open_origin().unwrap();
                ws.replace_open_home(reconnect, "ssh");
                assert_eq!(ws.sessions.order.len(), 3);
                let closed = ws.sessions.open_origin().unwrap();
                ws.remove_local_tab(1);
                assert!(ws.sessions.open_origin().is_none());
                ws.sessions.tabs.push(json!({"id":"local"}));
                ws.sessions.sync_tabs();
                ws.replace_open_home(closed, "local");
                assert_eq!(ws.sessions.order.len(), 3);
                assert!(ws.sessions.order[1] == Tab::Home(Page::Transfers));
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn restart_collapses_legacy_home_tabs_and_keeps_transfers(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|view.update(cx,|ws,cx|{
            let state=json!({
                "localTabs":[
                    {"kind":"home","id":"home-9","title":"New Tab"},
                    {"kind":"home","id":"home-2","title":"New Tab"},
                    {"kind":"transfers","id":"file-transfers","title":"File transfer","initialTabId":"expired"},
                    {"kind":"system","id":"system-expired","title":"Old host","sessionTabId":"expired"}
                ],
                "activeLocalTabId":"file-transfers",
                "nextHomeTabNumber":3,
                "tabOrder":["session:expired","home:home-2","home:file-transfers","home:home-2","home:system-expired"]
            });
            let s=&mut ws.sessions;
            assert!(s.restore_local(&state)==Page::Transfers);
            assert_eq!(s.home,1);
            assert!(s.active.is_none() && s.transfer_source.is_none());
            assert!(s.order == [Tab::Home(Page::Overview), Tab::Home(Page::Transfers)]);
            ws.new_home(cx);
            ws.new_home(cx);
            ws.switch_tab(2, w, cx);
            let s = &mut ws.sessions;
            let saved = s.tab_state(false, &HashMap::new());
            assert_eq!(s.order.len(), 4);
            assert_eq!(saved["tabOrder"], json!(["home:file-transfers", "home:home-10"]));
            assert_eq!(saved["localTabs"].as_array().unwrap().len(), 2);
            assert_eq!(saved["activeLocalTabId"], "home-10");
            assert_eq!(saved["nextHomeTabNumber"], 12);
            assert!(s.restore_local(&saved) == Page::Overview);
            assert_eq!(s.home, 1);
            assert!(s.order == [Tab::Home(Page::Transfers), Tab::Home(Page::Overview)]);
            s.reorder(1, 0);
            assert_eq!(s.home, 0);
            ws.close_tab(0, w, cx);
            assert!(ws.sessions.transfer_selected());
        }));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn extra_new_tabs_only_live_until_restart(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                for _ in 0..8 {
                    ws.new_home(cx);
                }
                cx.notify();
            });
        });
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let raw = app_get_ui_state_item(ws.store.app.clone(), KEY.into())
                    .unwrap()
                    .unwrap();
                let saved: Value = serde_json::from_str(&raw).unwrap();
                let s = &mut ws.sessions;
                assert_eq!(s.order.len(), 9);
                assert_eq!(saved["tabOrder"], json!(["home:home-9"]));
                assert!(s.restore_local(&saved) == Page::Overview);
                assert!(s.order == [Tab::Home(Page::Overview)]);
                assert_eq!(s.home, 0);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn sidebar_choice_follows_session_across_switches(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let change = |id: &str, toggle: bool, cx: &mut gpui_kit::App| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![
                    json!({"id":"a","sessionType":"ssh"}),
                    json!({"id":"b","sessionType":"rdp"}),
                ];
                s.sync_tabs();
                s.active = Some(id.into());
                if toggle {
                    s.sidebar_collapsed = !s.sidebar_collapsed;
                }
                cx.notify();
            });
        };
        cx.update(|_, cx| change("a", false, cx));
        cx.update(|_, cx| change("a", true, cx));
        cx.update(|_, cx| change("b", false, cx));
        cx.update(|_, cx| {
            assert!(view.read(cx).sessions.sidebar_collapsed);
            change("b", true, cx);
        });
        cx.update(|_, cx| change("a", false, cx));
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.sessions.sidebar_collapsed);
            let raw = app_get_ui_state_item(ws.store.app.clone(), KEY.into())
                .unwrap()
                .unwrap();
            let saved: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(
                saved["systemSidebarCollapsedByTabId"],
                json!({"a":true,"b":false})
            );
            assert!(saved["activeLocalTabId"].is_null());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
