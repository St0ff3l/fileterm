//! Shared command surface for the server inspector, host tree and topology.
//! An action captures the session it was offered for and is revalidated on use.
use super::super::actions::{DesktopProtocol, RowAction};
use crate::ui::PanelButton as _;
use crate::{Page, Workspace, summary, tr, ui::unit};
use gpui_kit::{
    ClipboardItem, Context, Div, Window,
    component::{Disableable, menu::PopupMenu},
    div,
    prelude::*,
};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Connect,
    Disconnect,
    Activate,
    Edit,
    Copy,
    RemoveNode,
    DeleteProfile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    profile: String,
    desktop: Option<DesktopProtocol>,
    connected: Option<String>,
    pending: Option<String>,
    remembered: Option<String>,
}
impl Target {
    fn for_profile<'a>(
        profile: &Value,
        tabs: impl IntoIterator<Item = &'a Value>,
        sessions: &Value,
        preferred: [Option<&str>; 2],
    ) -> Self {
        let id = profile["id"].as_str().unwrap_or_default();
        let mut online = Vec::new();
        let mut pending = None;
        for tab in tabs
            .into_iter()
            .filter(|t| t["profileId"] == id && t["sessionType"] != "local")
        {
            let Some(key) = tab["id"].as_str() else {
                continue;
            };
            let session = &sessions[key];
            if session["profileId"]
                .as_str()
                .is_some_and(|source| source != id)
            {
                continue;
            }
            if session["connected"] == true {
                online.push(key);
            } else if tab["status"] == "connecting" && pending.is_none() {
                pending = Some(key.to_owned());
            }
        }
        let connected = online.first().map(|s| s.to_string());
        let remembered = preferred
            .into_iter()
            .flatten()
            .find(|id| online.contains(id))
            .map(str::to_owned)
            .or_else(|| connected.clone());
        Self {
            profile: id.to_string(),
            desktop: DesktopProtocol::from_kind(profile["type"].as_str().unwrap_or_default()),
            connected,
            pending,
            remembered,
        }
    }
    fn buttons(
        &self,
        zh: bool,
        include_desktop_connect: bool,
    ) -> Vec<(Action, &'static str, bool)> {
        let mut buttons = vec![];
        if self.connected.is_some() {
            buttons.push((Action::Disconnect, tr(zh, "断开", "Disconnect"), true));
        } else if self.desktop.is_none() || include_desktop_connect {
            buttons.push((
                Action::Connect,
                if self.pending.is_some() {
                    tr(zh, "连接中", "Connecting")
                } else {
                    tr(zh, "连接", "Connect")
                },
                self.pending.is_none(),
            ));
        }
        buttons.push((
            Action::Activate,
            match self.desktop {
                Some(DesktopProtocol::Svn) => tr(zh, "仓库", "Repository"),
                Some(_) => tr(zh, "桌面", "Desktop"),
                None => tr(zh, "终端", "Terminal"),
            },
            self.desktop.is_some() || self.connected.is_some(),
        ));
        buttons.push((Action::Edit, tr(zh, "编辑", "Edit"), true));
        buttons
    }
}

impl Workspace {
    fn server_target(&self, id: &str) -> Option<Target> {
        let profile = self.store.profiles.iter().find(|p| p["id"] == id)?;
        Some(Target::for_profile(
            profile,
            self.sessions.server_tabs(),
            &self.sessions.snapshot["sessions"],
            [self.recent_host(id), self.sessions.active.as_deref()],
        ))
    }

    fn invoke_server_action(
        &mut self,
        id: &str,
        expected: &Option<Target>,
        action: Action,
        topology: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || self.active_prompt(self.main_window).is_some()
            || self.page
                != if topology {
                    Page::Topology
                } else {
                    Page::Overview
                }
            || self.main_window != w.window_handle()
        {
            return;
        }
        let target = self.server_target(id);
        if target != *expected {
            return;
        }
        if action == Action::RemoveNode {
            if topology && self.topology_removable(id) {
                self.select_topology_node(id.to_owned(), w, cx);
                self.confirm_topology_removal(false, w, cx);
            }
            return;
        }
        if action == Action::Copy {
            let value = self
                .store
                .profiles
                .iter()
                .find(|p| p["id"] == id)
                .map(|p| summary(p, false))
                .or_else(|| topology.then(|| self.topology_proxy_address(id)).flatten());
            if let Some(text) = value.filter(|s| !s.is_empty()) {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }
        let Some(target) = target else {
            return;
        };
        match action {
            Action::Activate => {
                let tab = target.remembered.or(target.desktop.and(target.pending));
                if let Some(tab) = tab {
                    self.activate_session(tab, w, cx);
                } else if target.desktop.is_some() {
                    self.open_profile(id.to_owned(), w, cx);
                }
            }
            Action::Connect if target.connected.is_none() && target.pending.is_none() => {
                self.connect_server(id.to_owned(), w, cx)
            }
            Action::Disconnect => {
                if let Some(tab) = target.connected {
                    if self
                        .sessions
                        .server_tabs()
                        .any(|t| t["id"] == tab && t["isBackground"] == true)
                    {
                        return self.close_session(tab, w, cx);
                    }
                    self.snapshot_task(
                        fileterm_lib::commands::app_disconnect_tab(self.store.app.clone(), tab),
                        false,
                        w,
                        cx,
                    );
                }
            }
            Action::Edit => self.edit_profile(Some(id.to_owned()), false, w, cx),
            Action::DeleteProfile if !topology => {
                self.row_action(Page::Connections, RowAction::Delete, id, w, cx)
            }
            _ => {}
        }
    }

    pub(crate) fn server_actions(&self, id: &str, topology: bool, cx: &Context<Self>) -> Div {
        let mut line = div().flex().flex_wrap().items_center().gap(unit(6.));
        let Some(target) = self.server_target(id) else {
            return line;
        };
        for (action, title, enabled) in target.buttons(self.zh, false) {
            let expected = Some(target.clone());
            let id = target.profile.clone();
            let key = match action {
                Action::Edit => "edit",
                Action::Activate => "activate",
                Action::Disconnect => "disconnect",
                _ => "connect",
            };
            let scope = if topology { "topology" } else { "dashboard" };
            line = line.child(
                self.palette
                    .action_button(format!("{scope}-{key}"))
                    .flex_1()
                    .min_w_0()
                    .rounded(unit(4.))
                    .bg(self.palette.card)
                    .border_1()
                    .border_color(self.palette.border)
                    .child(crate::icon(
                        match action {
                            Action::Edit => "material-edit",
                            Action::Activate => target
                                .desktop
                                .map_or("material-terminal", DesktopProtocol::icon),
                            Action::Disconnect => "material-stop",
                            _ => "material-cloud_sync",
                        },
                        14.,
                        self.palette.text,
                    ))
                    .panel_label(title)
                    .h(unit(32.))
                    .min_w_0()
                    .px(unit(4.))
                    .gap(unit(4.))
                    .disabled(!enabled || self.store.locked)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.invoke_server_action(&id, &expected, action, topology, w, cx)
                    })),
            );
        }
        line
    }

    pub(crate) fn server_menu(
        &self,
        id: &str,
        topology: bool,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let target = self.server_target(id);
        let mut items = target
            .as_ref()
            .map_or_else(Vec::new, |t| t.buttons(self.zh, !topology));
        if target.is_some() || (topology && self.topology_proxy_address(id).is_some()) {
            items.push((Action::Copy, tr(self.zh, "复制地址", "Copy address"), true));
        }
        if topology && self.topology_removable(id) {
            items.push((
                Action::RemoveNode,
                tr(self.zh, "移除节点", "Remove node"),
                true,
            ));
        } else if !topology && target.is_some() {
            items.push((
                Action::DeleteProfile,
                tr(self.zh, "删除连接", "Delete connection"),
                true,
            ));
        }
        let id = id.to_owned();
        let owner = cx.weak_entity();
        move |mut menu, _, _| {
            for &(action, label, enabled) in &items {
                let owner = owner.clone();
                let id = id.clone();
                let target = target.clone();
                let danger = matches!(action, Action::RemoveNode | Action::DeleteProfile);
                if danger || action == Action::Edit {
                    menu = menu.separator();
                }
                menu = menu.item(
                    crate::ui::menu_action(label, danger && enabled)
                        .disabled(!enabled)
                        .on_click(move |_, w, cx| {
                            let _ = owner.update(cx, |ws, cx| {
                                ws.invoke_server_action(&id, &target, action, topology, w, cx)
                            });
                        }),
                );
            }
            menu
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Target};
    use serde_json::json;
    #[gpui_kit::test]
    fn dashboard_connect_stays_on_overview_until_attached(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (owner, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx| {
            owner.update(cx,|ws,cx| {
                ws.set_preference(json!({"workspaceMode":"server-management"}),w,cx);
                ws.store.profiles=vec![json!({"id":"test-host","name":"Test","type":"ssh"})];
                ws.page=crate::Page::Overview;
                cx.notify();
            });
            w.render_frame(cx);
            // The synthetic profile is not persisted, so no real server can be reached.
            w.click("dashboard-connect", cx);
            owner.update(cx, |ws,cx| {
                assert_eq!(ws.sessions.pending_opens, 0);
                let rev = ws.sessions.snapshot["workspaceRevision"].as_u64().unwrap_or(0)+1;
                ws.sessions.apply(json!({
                    "workspaceRevision":rev,
                    "tabs":[
                        {"id":"cli","profileId":"test-host","isBackground":true,"source":"cli"},
                        {"id":"leaf","profileId":"test-host","isBackground":true,"paneRootTabId":"bg"},
                        {"id":"bg","profileId":"test-host","sessionType":"ssh","isBackground":true,"status":"connected"}
                    ],
                    "sessions":{"cli":{"connected":true},"leaf":{"connected":true},"bg":{"connected":true,"profileId":"test-host"}}
                }),cx);
                let target=ws.server_target("test-host").unwrap();
                assert_eq!(target.connected.as_deref(),Some("bg"));
                assert!(ws.sessions.tabs.is_empty() && ws.sessions.active.is_none());
            });
            w.render_frame(cx);
            w.find("dashboard-disconnect");
            w.click("dashboard-activate",cx);
            assert_eq!(owner.read(cx).sessions.pending_opens, 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn server_actions_prioritize_live_sessions_and_guard_replaced_tabs() {
        let tabs = vec![
            json!({"id":"starting","profileId":"p","status":"connecting"}),
            json!({"id":"old","profileId":"p","status":"connected"}),
            json!({"id":"first","profileId":"p"}),
            json!({"id":"recent","profileId":"p"}),
        ];
        let profile = json!({"id":"p","type":"ssh"});
        let sessions = json!({"old":{"connected":true,"profileId":"other"},"first":{"connected":true},"recent":{"connected":true}});
        let active = Target::for_profile(&profile, &tabs, &sessions, [Some("recent"), None]);
        assert_eq!(active.connected.as_deref(), Some("first"));
        assert_eq!(active.remembered.as_deref(), Some("recent"));
        assert_eq!(active.buttons(false, false)[0].0, Action::Disconnect);
        let pending = Target::for_profile(&profile, &tabs, &json!({}), [None, None]);
        assert_ne!(active, pending);
        assert!(!pending.buttons(false, false)[0].2);
        assert!(!pending.buttons(false, false)[1].2);
        let desktop = Target::for_profile(
            &json!({"id":"p","type":"vnc"}),
            &tabs,
            &json!({}),
            [None, None],
        );
        assert_eq!(
            desktop.buttons(false, false)[0],
            (Action::Activate, "Desktop", true)
        );
        assert_eq!(desktop.buttons(false, true)[0].0, Action::Connect);
        let svn = json!({"id":"p","type":"svn"});
        let repository = Target::for_profile(&svn, &tabs, &json!({}), [None, None]);
        assert_ne!(repository, desktop);
        assert_eq!(
            repository.buttons(true, false),
            [
                (Action::Activate, "仓库", true),
                (Action::Edit, "编辑", true)
            ]
        );
        let menu = repository.buttons(false, true);
        assert_eq!(menu[0], (Action::Connect, "Connecting", false));
        assert_eq!(menu[1], (Action::Activate, "Repository", true));
        let online = Target::for_profile(&svn, &tabs, &sessions, [Some("recent"), None]);
        assert_eq!(online.buttons(false, false)[0].0, Action::Disconnect);
        assert_eq!(online.remembered.as_deref(), Some("recent"));
    }
}
