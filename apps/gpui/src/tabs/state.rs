use super::{MonitorPage, Page, Sessions, Tab, Workspace, tr};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::Context;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub(crate) const KEY: &str = "main.tab-ui";
const TRANSFER: &str = "file-transfers";

// Only ordinary home tabs lack a stable identity in Tab. Their relative order
// survives backend session refreshes and monitor insertions.
#[derive(Default)]
pub(crate) struct HomeIds {
    ids: Vec<String>,
    next: u64,
    background_requests: HashMap<String, u64>,
    dirty: bool,
}

pub(super) fn ordinary(tab: &Tab) -> bool {
    matches!(tab,Tab::Home(page) if !matches!(page,Page::Transfers|Page::VersionControl(_)))
}

pub(crate) struct OpenOrigin {
    home: String,
    before: std::rc::Rc<super::order::TabSnapshot>,
}

impl Sessions {
    // Version control tabs and homes share the renderer's monotonically
    // increasing nextHomeTabNumber. Zero remains reserved for old fixtures.
    pub(crate) fn next_version_index(&mut self) -> usize {
        self.home_ids.sync(&self.order);
        self.home_ids.dirty = true;
        self.home_ids.take_number() as usize
    }

    pub(crate) fn background_home_ids(&mut self) -> impl Iterator<Item = (usize, &str)> {
        let ids = self.home_ids.order(&self.order);
        self.order
            .iter()
            .enumerate()
            .filter(|(_, tab)| ordinary(tab))
            .zip(ids)
            .filter_map(|((index, tab), id)| {
                matches!(tab, Tab::Home(Page::Background)).then_some((index, id.as_str()))
            })
    }

    pub(super) fn request_background(&mut self) {
        if let Some(id) = self.layout_key().map(str::to_owned) {
            let count = self.home_ids.background_requests.entry(id).or_default();
            *count = count.saturating_add(1);
            self.home_ids.dirty = true;
        }
    }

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
    fn take_number(&mut self) -> u64 {
        let value = self.next;
        self.next += 1;
        value
    }

    pub(super) fn reset_placeholder(&mut self) {
        self.ids = vec!["home-1".into()];
        self.next = self.next.max(2);
        self.background_requests.clear();
        self.dirty = true;
    }

    pub(super) fn insert(&mut self, order: &[Tab], index: usize) {
        self.sync(order);
        let position = order[..index].iter().filter(|t| ordinary(t)).count();
        let id = format!("home-{}", self.take_number());
        self.ids.insert(position, id);
        self.dirty = true;
    }

    fn sync(&mut self, order: &[Tab]) {
        let count = order.iter().filter(|t| ordinary(t)).count();
        self.ids.truncate(count);
        self.next = self.next.max(1);
        while self.ids.len() < count {
            let id = format!("home-{}", self.take_number());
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
            let id = self
                .ids
                .remove(order[..index].iter().filter(|t| ordinary(t)).count());
            self.background_requests.remove(&id);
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
    pub(super) fn restore_local(&mut self, state: &Value) -> Page {
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        let mut requests = HashMap::new();
        let mut transfer = None;
        let mut next = state["nextHomeTabNumber"]
            .as_u64()
            .filter(|n| *n <= u32::MAX as u64)
            .unwrap_or(1)
            .max(1);
        for tab in state["localTabs"].as_array().into_iter().flatten() {
            let Some(id) = tab["id"].as_str() else {
                continue;
            };
            if !tab["title"].is_string() || seen.contains(id) {
                continue;
            }
            match tab["kind"].as_str() {
                Some("home") => {
                    let Some(n) = id.strip_prefix("home-").and_then(|n| n.parse::<u32>().ok())
                    else {
                        continue;
                    };
                    if let Some(request) = tab.get("backgroundSessionsRequest") {
                        let Some(value) = request.as_u64() else {
                            continue;
                        };
                        requests.insert(id.to_owned(), value);
                    }
                    next = next.max(u64::from(n) + 1);
                }
                Some("transfers")
                    if id == TRANSFER
                        && tab.get("initialTabId").is_none_or(Value::is_string)
                        && tab.get("initialPath").is_none_or(Value::is_string)
                        && tab.get("fromHome").is_none_or(Value::is_boolean) =>
                {
                    transfer = Some(tab);
                }
                _ => continue,
            }
            seen.insert(id);
            ids.push(id);
        }
        if ids.is_empty() {
            // A window containing only transient tools still keeps its counter.
            ids.push("home-1");
            seen.insert("home-1");
            next = next.max(2);
        }
        let mut sorted = Vec::new();
        for key in state["tabOrder"].as_array().into_iter().flatten() {
            if let Some(id) = key.as_str().and_then(|k| k.strip_prefix("home:"))
                && seen.remove(id)
            {
                sorted.push(id);
            }
        }
        // As in resolveFallbackHomeTabId, prefer the last explicitly ordered
        // home before falling back to a home missing from the stored order.
        let fallback = sorted.iter().rposition(|id| *id != TRANSFER);
        sorted.extend(ids.into_iter().filter(|id| seen.remove(id)));
        let active = state["activeLocalTabId"].as_str();
        self.home = sorted
            .iter()
            .position(|id| Some(*id) == active)
            .or(fallback)
            .or_else(|| sorted.iter().rposition(|id| *id != TRANSFER))
            .unwrap_or(0);
        self.tool_home_origins.clear();
        if transfer.is_some_and(|t| t["fromHome"] == true) {
            self.tool_home_origins.insert(Page::Transfers);
        }
        self.transfer_source = transfer
            .and_then(|t| t["initialTabId"].as_str())
            .map(str::to_owned);
        self.transfer_initial_path = transfer
            .and_then(|t| t["initialPath"].as_str())
            .map(str::to_owned);
        self.home_ids.background_requests = requests;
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
                } else if self.home_ids.background_requests.contains_key(id) {
                    Page::Background
                } else {
                    Page::Overview
                })
            })
            .collect();
        match self.order[self.home] {
            Tab::Home(page) => page,
            _ => Page::Overview,
        }
    }

    pub(super) fn tab_state(&mut self, zh: bool, collapsed: &HashMap<String, bool>) -> Value {
        self.home_ids.sync(&self.order);
        let mut ids = self.home_ids.ids.iter();
        let mut local = Vec::new();
        let mut order = Vec::new();
        let mut active = None;
        let selected = self.selected();
        for (index, tab) in self.order.iter().enumerate() {
            let entry = match tab {
                Tab::Session(id) => {
                    order.push(format!("session:{id}"));
                    continue;
                }
                Tab::Home(Page::VersionControl(_)) => continue,
                Tab::Home(Page::Transfers) => {
                    let mut entry =
                        json!({"id":TRANSFER,"kind":"transfers","title":Page::Transfers.title(zh)});
                    if let Some(id) = &self.transfer_source {
                        entry["initialTabId"] = id.as_str().into();
                    }
                    if let Some(path) = &self.transfer_initial_path {
                        entry["initialPath"] = path.as_str().into();
                    }
                    if self.tool_home_origins.contains(&Page::Transfers) {
                        entry["fromHome"] = true.into();
                    }
                    entry
                }
                Tab::Home(_) => {
                    let id = ids.next().unwrap();
                    let mut entry =
                        json!({"id":id,"kind":"home","title":tr(zh,"新建标签","New Tab")});
                    if let Some(request) = self.home_ids.background_requests.get(id) {
                        entry["backgroundSessionsRequest"] = (*request).into();
                    }
                    entry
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
        Some("rdp" | "vnc" | "svn") => true,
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
            if matches!(self.page, Page::Transfers | Page::Background) {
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
    fn restart_preserves_all_home_identities_and_transfer_order(cx: &mut gpui_kit::TestAppContext) {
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
            assert!(s.active.is_none());
            assert_eq!(s.transfer_source.as_deref(),Some("expired"));
            assert!(s.order == [Tab::Home(Page::Overview), Tab::Home(Page::Transfers), Tab::Home(Page::Overview)]);
            ws.new_home(cx);
            ws.new_home(cx);
            ws.switch_tab(3, w, cx);
            let s = &mut ws.sessions;
            let saved = s.tab_state(false, &HashMap::new());
            assert_eq!(s.order.len(), 5);
            assert_eq!(saved["tabOrder"], json!(["home:home-2", "home:file-transfers", "home:home-9", "home:home-10", "home:home-11"]));
            assert_eq!(saved["localTabs"].as_array().unwrap().len(), 5);
            assert_eq!(saved["activeLocalTabId"], "home-10");
            assert_eq!(saved["nextHomeTabNumber"], 12);
            assert!(s.restore_local(&saved) == Page::Overview);
            assert_eq!(s.home, 3);
            assert_eq!(s.tab_state(false, &HashMap::new()), saved);
            s.reorder(3, 0);
            assert_eq!(s.home, 0);
            ws.close_tab(0, w, cx);
            assert_eq!(ws.sessions.layout_key(), Some("home-2"));
            assert_eq!(ws.sessions.tab_state(false,&HashMap::new())["tabOrder"], json!(["home:home-2","home:file-transfers","home:home-9","home:home-11"]));
        }));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn all_new_tabs_survive_restart_with_the_same_active_id(cx: &mut gpui_kit::TestAppContext) {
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
                let expected: Vec<_> = (1..=9).map(|n| format!("home:home-{n}")).collect();
                assert_eq!(saved["tabOrder"], json!(expected));
                assert_eq!(saved["activeLocalTabId"], "home-9");
                assert!(s.restore_local(&saved) == Page::Overview);
                assert!(s.order == vec![Tab::Home(Page::Overview); 9]);
                assert_eq!(s.home, 8);
                assert_eq!(s.layout_key(), Some("home-9"));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn transient_version_tabs_and_process_requests_are_never_persisted(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![json!({"id":"ssh","title":"demo"})];
                s.sync_tabs();
                s.active = Some("ssh".into());
                ws.show_monitor(MonitorPage::Processes, Some(12345), w, cx);
                let s = &mut ws.sessions;
                let saved = s.tab_state(false, &HashMap::new());
                assert_eq!(saved["activeLocalTabId"], "processes-ssh");
                assert_eq!(saved["localTabs"][1]["view"], "processes");
                assert_eq!(saved["localTabs"][1]["sessionTabId"], "ssh");
                assert!(saved["localTabs"][1].get("processRequest").is_none());
                assert!(!saved.to_string().contains("12345"));
                s.select_local(Page::VersionControl(0));
                s.select_local(Page::VersionControl(1));
                let saved = s.tab_state(false, &HashMap::new());
                assert!(saved["activeLocalTabId"].is_null());
                assert_eq!(
                    saved["tabOrder"],
                    json!(["home:home-1", "session:ssh", "home:processes-ssh"])
                );
                assert_eq!(saved["localTabs"].as_array().unwrap().len(), 2);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn restored_background_request_follows_identity_and_invalid_transfer_is_ignored(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                let state = json!({
                    "localTabs":[
                        {"kind":"home","id":"home-1","title":"New Tab","backgroundSessionsRequest":1},
                        {"kind":"home","id":"home-2","title":"New Tab"},
                        {"kind":"home","id":"home-2","title":"Duplicate"},
                        {"kind":"home","id":"home-3","title":"Invalid","backgroundSessionsRequest":"bad"},
                        {"kind":"transfers","id":"file-transfers","title":"Invalid","initialTabId":{}}
                    ],
                    "activeLocalTabId":"expired",
                    "tabOrder":["home:home-1"]
                });
                assert!(s.restore_local(&state)==Page::Background);
                assert!(s.order==[Tab::Home(Page::Background),Tab::Home(Page::Overview)]);
                s.request_background();
                s.reorder(0,1);
                let saved = s.tab_state(false,&HashMap::new());
                assert_eq!(saved["activeLocalTabId"],"home-1");
                assert!(saved["localTabs"][0].get("backgroundSessionsRequest").is_none());
                assert_eq!(saved["localTabs"][1]["backgroundSessionsRequest"],2);
                assert!(s.restore_local(&saved)==Page::Background);
                assert_eq!(s.home,1);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn background_filters_can_follow_their_own_home_across_drags(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                s.order = vec![
                    Tab::Home(Page::Background),
                    Tab::Home(Page::Transfers),
                    Tab::Home(Page::Overview),
                    Tab::Home(Page::VersionControl(0)),
                    Tab::Home(Page::Background),
                ];
                assert_eq!(
                    s.background_home_ids().collect::<Vec<_>>(),
                    [(0, "home-1"), (4, "home-3")]
                );
                s.reorder(4, 0);
                assert_eq!(
                    s.background_home_ids().collect::<Vec<_>>(),
                    [(0, "home-3"), (1, "home-1")]
                );
                ws.remove_local_tab(1);
                assert_eq!(
                    ws.sessions.background_home_ids().collect::<Vec<_>>(),
                    [(0, "home-3")]
                );
            })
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
