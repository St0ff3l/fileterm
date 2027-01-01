use super::{Sessions, Tab};
use crate::{Page, Workspace, manager::Preview, ui::unit};
use fileterm_lib::commands;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::rc::Rc;

#[derive(PartialEq)]
pub(crate) struct TemporaryTabClose {
    id: String,
    revision: String,
}

pub(crate) struct TabSnapshot {
    pub(super) tabs: Vec<Tab>,
    homes: Vec<String>,
}

impl TabSnapshot {
    // A pending Space release must not follow a slot when tabs move or disappear.
    pub(crate) fn focus_key(&self, index: usize) -> String {
        match &self.tabs[index] {
            Tab::Session(id) => format!("tab-session:{id}"),
            Tab::Monitor(id, page) => format!("tab-monitor:{}:{id}", *page as u8),
            Tab::Home(Page::VersionControl(id)) => format!("tab-version:{id}"),
            Tab::Home(Page::Transfers) => "tab-transfers".into(),
            Tab::Home(_) => {
                let home = self.tabs[..index]
                    .iter()
                    .filter(|t| super::state::ordinary(t))
                    .count();
                format!("tab-local:{}", self.homes[home])
            }
        }
    }

    pub(crate) fn matches(&self, sessions: &mut Sessions) -> bool {
        self.tabs == sessions.order && sessions.home_ids.order(&self.tabs) == self.homes
    }
}

struct Drag {
    order: Rc<TabSnapshot>,
    index: usize,
}

fn hide_managed(tabs: &[Value], id: &str) -> bool {
    let Some(tab) = tabs.iter().find(|t| t["id"] == id) else {
        return false;
    };
    !id.starts_with("temporary-ssh-")
        && tab["profileId"].as_str().is_some_and(|p| !p.is_empty())
        && tab["paneRootTabId"].is_null()
        && tab["isBackground"] != true
        && !matches!(tab["layout"].as_str(), Some("desktop" | "svn"))
        && !matches!(tab["sessionType"].as_str(), Some("rdp" | "vnc" | "svn"))
        && matches!(tab["status"].as_str(), Some("connecting" | "connected"))
        && !tabs.iter().any(|other| {
            other["id"] != id
                && other["paneRootTabId"].is_null()
                && other["profileId"] == tab["profileId"]
        })
}

impl Sessions {
    pub(crate) fn canceled_temporary_tab(&self, id: &str) -> Option<TemporaryTabClose> {
        if !id.starts_with("temporary-ssh-")
            || !self.tabs.iter().any(|tab| {
                tab["id"] == id
                    && tab["profileId"] == id
                    && tab["sessionType"] == "ssh"
                    && tab["paneRoot"].is_null()
                    && tab["paneRootTabId"].is_null()
                    && tab["isBackground"] != true
            })
        {
            return None;
        }
        let session = &self.snapshot["sessions"][id];
        let revision = session["aiSessionRevision"].as_str()?.parse::<u64>().ok()?;
        (session["profileId"] == id && session["connected"] == false).then(|| TemporaryTabClose {
            id: id.to_owned(),
            revision: revision.to_string(),
        })
    }

    pub(crate) fn tab_snapshot(&mut self) -> Rc<TabSnapshot> {
        Rc::new(TabSnapshot {
            tabs: self.order.clone(),
            homes: self.home_ids.order(&self.order).to_vec(),
        })
    }

    pub(super) fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
        self.home_ids.move_tab(&self.order, from, to);
        let tab = self.order.remove(from);
        self.order.insert(to, tab);
        if self.home == from {
            self.home = to;
        } else if from < self.home && self.home <= to {
            self.home -= 1;
        } else if to <= self.home && self.home < from {
            self.home += 1;
        }
    }

    pub(super) fn neighbor(&self, grouped: bool, removed_session: Option<&str>) -> Option<usize> {
        let visible = if grouped {
            self.group_tabs(true)
        } else {
            self.visible_tabs(false)
        };
        let at = visible.iter().position(|&i| i == self.selected())?;
        visible[at + 1..]
            .iter()
            .chain(visible[..at].iter().rev())
            .copied()
            .find(|&i| match &self.order[i] {
                Tab::Session(key) | Tab::Monitor(key, _) => Some(key.as_str()) != removed_session,
                Tab::Home(_) => true,
            })
    }
}

impl Workspace {
    pub(crate) fn reveal_tab(&self, index: usize) {
        if let Some(pos) = self
            .sessions
            .visible_tabs(self.server_mode())
            .iter()
            .position(|&i| i == index)
        {
            self.sessions.tab_scroll.scroll_to_item(pos);
        }
    }
    pub(crate) fn tab_events(
        &self,
        button: Stateful<Div>,
        index: usize,
        order: Rc<TabSnapshot>,
        label: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let menu = self.tab_menu(index, order.clone(), label.clone(), cx);
        let right = order.clone();
        let middle = order.clone();
        button
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, _, w, cx| {
                    // The parent context menu opens after this event bubbles.
                    if !right.matches(&mut ws.sessions) {
                        cx.stop_propagation();
                        return;
                    }
                    if ws.sessions.selected() != index {
                        ws.switch_tab(index, w, cx);
                    }
                }),
            )
            .on_aux_click(cx.listener(move |ws, event: &ClickEvent, w, cx| {
                if event.is_middle_click() {
                    cx.stop_propagation();
                    if middle.matches(&mut ws.sessions) {
                        ws.close_tab(index, w, cx);
                    }
                }
            }))
            .on_drag(Drag { index, order }, move |_, _, _, cx| {
                cx.new(|_| Preview(label.clone(), p))
            })
            .drag_over::<Drag>(move |style, drag, _, _| {
                if drag.index < index {
                    style.border_r(unit(2.))
                } else if drag.index > index {
                    style.border_l(unit(2.))
                } else {
                    style
                }
                .border_color(p.highlight)
            })
            .on_drop(cx.listener(move |ws, drag: &Drag, _, cx| {
                if !ws.can_navigate() || !drag.order.matches(&mut ws.sessions) {
                    return;
                }
                let visible = ws.sessions.visible_tabs(ws.server_mode());
                if visible.contains(&drag.index) && visible.contains(&index) {
                    ws.sessions.reorder(drag.index, index);
                    ws.reveal_tab(ws.sessions.selected());
                    cx.notify();
                }
            }))
            .test_support()
            .context_menu(menu)
    }

    pub(super) fn hide_managed(&self, id: &str) -> bool {
        self.server_mode()
            && self.sessions.snapshot["tabs"]
                .as_array()
                .is_some_and(|tabs| hide_managed(tabs, id))
    }

    pub(crate) fn close_canceled_temporary_tab(
        &mut self,
        tab: TemporaryTabClose,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.sessions.canceled_temporary_tab(&tab.id).as_ref() != Some(&tab)
        {
            return;
        }
        // A new login may already own focus. Only apply the returned snapshot,
        // and let the runtime recheck the exact tab and revision before closing.
        let expected = std::collections::BTreeMap::from([(tab.id.clone(), Some(tab.revision))]);
        self.snapshot_task(
            commands::app_close_confirmed_tab(self.store.app.clone(), tab.id, expected),
            false,
            w,
            cx,
        );
    }

    pub(super) fn close_visible_session(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hide = self.hide_managed(&id);
        self.leave_visible_session(id, hide, w, cx);
    }

    pub(crate) fn can_hide_external_session(tab: &Value) -> bool {
        tab["id"]
            .as_str()
            .is_some_and(|id| !id.starts_with("temporary-ssh-"))
            && tab["sessionType"] != "svn"
            && matches!(tab["source"].as_str(), Some("cli" | "mcp"))
    }

    pub(crate) fn hide_external_session(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_navigate()
            || !self
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == id && Self::can_hide_external_session(t))
        {
            return;
        }
        // Explicit CLI/MCP detachment uses a different command and destination
        // from hiding a managed host's last session.
        let job = self
            .store
            .runtime
            .spawn(commands::app_detach_session_to_background(
                self.store.app.clone(),
                id.clone(),
            ));
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, _, cx| {
                ws.finish_external_detach(&id, result, cx);
            });
        })
        .detach();
    }

    fn finish_external_detach(
        &mut self,
        id: &str,
        result: Result<Value, String>,
        cx: &mut Context<Self>,
    ) {
        let snapshot = match result {
            Ok(snapshot) => snapshot,
            Err(error) => return self.show_error(error, cx),
        };
        self.sessions.apply(snapshot, cx);
        // A newer event may already have reattached the session. A successful
        // snapshot can either omit the hidden tab or mark it as background.
        if !self.can_navigate() || self.sessions.tabs.iter().any(|tab| tab["id"] == id) {
            return;
        }
        self.sessions.home = self
            .sessions
            .order
            .iter()
            .position(super::state::ordinary)
            .unwrap_or(self.sessions.order.len());
        self.navigate(Page::Background, cx);
        self.sessions.request_background();
    }

    fn leave_visible_session(
        &mut self,
        id: String,
        hide: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sessions.tabs.iter().any(|t| t["id"] == id) {
            return;
        }
        let app = self.store.app.clone();
        let expected = super::close_revisions(&self.sessions, &id);
        let mut activate = None;
        if self.sessions.active.as_ref() == Some(&id) {
            if let Some(index) = self.sessions.neighbor(self.server_mode(), Some(&id)) {
                if let Tab::Session(key) = &self.sessions.order[index] {
                    activate = Some((key.clone(), index));
                } else {
                    self.switch_tab(index, w, cx);
                }
            } else {
                self.activate_home_after_close(w, cx);
            }
        }
        let close = async move {
            if hide {
                commands::app_hide_session_to_background(app, id).await
            } else {
                commands::app_close_confirmed_tab(app, id, expected).await
            }
        };
        if let Some((key, index)) = activate {
            let select = commands::app_activate_tab(self.store.app.clone(), key.clone());
            self.select_snapshot(
                async move {
                    select.await?;
                    close.await
                },
                key,
                w,
                cx,
            );
            self.reveal_tab(index);
        } else {
            self.snapshot_task(close, false, w, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, Tab, hide_managed};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    #[test]
    fn last_group_session_excludes_desktops_temporary_and_duplicate_roots() {
        let tab = json!({"id":"a","profileId":"p","status":"connected"});
        let pane = json!({"id":"b","profileId":"p","paneRootTabId":"a"});
        assert!(hide_managed(&[tab.clone(), pane], "a"));
        assert!(!hide_managed(
            &[
                tab.clone(),
                json!({"id":"b","profileId":"p","isBackground":true})
            ],
            "a"
        ));
        for (key, value) in [
            ("id", "temporary-ssh-1"),
            ("layout", "desktop"),
            ("layout", "svn"),
            ("sessionType", "svn"),
            ("sessionType", "rdp"),
            ("sessionType", "vnc"),
            ("paneRootTabId", "other"),
            ("profileId", ""),
            ("status", "error"),
        ] {
            let mut other = tab.clone();
            other[key] = json!(value);
            assert!(!hide_managed(
                std::slice::from_ref(&other),
                other["id"].as_str().unwrap()
            ));
        }
    }
    #[gpui_kit::test]
    fn grouped_tools_follow_their_source_and_fall_back_to_home(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                s.tabs = vec![
                    json!({"id":"a","profileId":"x"}),
                    json!({"id":"b","profileId":"y"}),
                ];
                s.order = vec![
                    Tab::Home(Page::Overview),
                    Tab::Session("a".into()),
                    Tab::Session("b".into()),
                    Tab::Home(Page::VersionControl(1)),
                    Tab::Home(Page::VersionControl(0)),
                    Tab::Home(Page::Transfers),
                ];
                s.version_targets.insert(1, ("a".into(), "rev".into()));
                s.transfer_source = Some("b".into());
                assert_eq!(s.visible_tabs(true), [3, 4]);
                s.home = 3;
                assert_eq!(s.visible_tabs(true), [1, 3]);
                assert_eq!(s.neighbor(true, None), Some(1));
                assert_eq!(s.neighbor(false, None), Some(4));
                s.home = 4;
                assert_eq!(s.visible_tabs(true), [4]);
                assert_eq!(s.neighbor(true, None), Some(0));
                s.home = 5;
                assert_eq!(s.visible_tabs(true), [2, 5]);
                assert_eq!(s.neighbor(true, None), Some(2));
                s.tabs.pop();
                s.sync_tabs();
                assert_eq!(s.visible_tabs(true), [3, 4]);
                assert_eq!(s.neighbor(true, None), Some(3));
                s.home = 0;
                assert_eq!(s.visible_tabs(true), [2, 3]);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn closing_a_host_from_its_monitor_skips_all_related_tabs(cx: &mut gpui_kit::TestAppContext) {
        use crate::session::MonitorPage;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![
                    json!({"id":"a","profileId":"x"}),
                    json!({"id":"b","profileId":"y"}),
                    json!({"id":"c","profileId":"x"}),
                ];
                s.order = vec![
                    Tab::Home(Page::Overview),
                    Tab::Session("a".into()),
                    Tab::Session("b".into()),
                    Tab::Monitor("a".into(), MonitorPage::System),
                    Tab::Monitor("a".into(), MonitorPage::Processes),
                    Tab::Session("c".into()),
                ];
                s.active = Some("a".into());
                ws.show_monitor(MonitorPage::System, None, w, cx);
                let s = &mut ws.sessions;
                assert_eq!(s.selected(), 3);
                assert_eq!(s.neighbor(false, Some("a")), Some(5));
                assert_eq!(s.neighbor(true, Some("a")), Some(5));
                s.tabs.pop();
                s.sync_tabs();
                assert_eq!(s.neighbor(false, Some("a")), Some(2));
                assert_eq!(s.neighbor(true, Some("a")), None);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn close_activates_the_right_neighbor_before_backend_fallback(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::visual::{open_workspace, run_until};
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                // Seed only tab records. There are no workers or connections.
                let first = ws.store.runtime.block_on(async {
                    let state = ws
                        .store
                        .app
                        .state::<fileterm_lib::services::WorkspaceState>();
                    let fixture: serde_json::Value =
                        serde_json::from_str(include_str!("../session/fixture.json")).unwrap();
                    for id in ["a", "b", "c"] {
                        let mut tab = fixture["tabs"][0].clone();
                        tab["id"] = id.into();
                        state
                            .tabs
                            .write()
                            .await
                            .push(serde_json::from_value(tab).unwrap());
                    }
                    *state.active_tab_id.write().await = Some("a".into());
                    fileterm_lib::commands::get_workspace_snapshot(ws.store.app.clone())
                        .await
                        .unwrap()
                });
                ws.sessions.apply(first, cx);
                ws.sessions.active = Some("a".into());
                ws.close_visible_session("a".into(), w, cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("b"));
                assert_eq!(ws.sessions.pending_opens, 1);
            });
        });
        run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
            view.read(cx).sessions.pending_opens == 0
        });
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.error.is_none(), "{:?}", ws.error);
            assert_eq!(ws.sessions.snapshot["activeTabId"], "b");
            assert_eq!(ws.sessions.active.as_deref(), Some("b"));
            assert!(!ws.sessions.order.contains(&Tab::Session("a".into())));
            assert!(ws.sessions.order.contains(&Tab::Session("c".into())));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn failed_hide_restores_the_previous_monitor(cx: &mut gpui_kit::TestAppContext) {
        use crate::{
            session::MonitorPage,
            visual::{open_workspace, run_until},
        };
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                // Only the view knows these tabs. Hiding a missing runtime
                // target must fail without losing the active inspector.
                ws.sessions.apply(
                    json!({"workspaceRevision":1,"tabs":[{"id":"a"},{"id":"b"}],"sessions":{}}),
                    cx,
                );
                ws.sessions.active = Some("a".into());
                ws.show_monitor(MonitorPage::System, None, w, cx);
                ws.leave_visible_session("a".into(), true, w, cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("b"));
            });
        });
        run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
            view.read(cx).sessions.pending_opens == 0
        });
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.error.is_some());
            assert_eq!(ws.sessions.active.as_deref(), Some("a"));
            assert!(
                ws.sessions.order[ws.sessions.selected()]
                    == Tab::Monitor("a".into(), MonitorPage::System)
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_detach_is_limited_to_reusable_cli_and_mcp_tabs() {
        use crate::Workspace;
        let mut tab = json!({"id":"a","sessionType":"ssh"});
        assert!(!Workspace::can_hide_external_session(&tab));
        for source in ["cli", "mcp"] {
            tab["source"] = source.into();
            assert!(Workspace::can_hide_external_session(&tab));
        }
        tab["sessionType"] = "svn".into();
        assert!(!Workspace::can_hide_external_session(&tab));
        tab["sessionType"] = "ssh".into();
        tab["id"] = "temporary-ssh-a".into();
        assert!(!Workspace::can_hide_external_session(&tab));
    }

    #[gpui_kit::test]
    fn failed_external_detach_keeps_the_view_and_success_creates_a_home(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.apply(json!({"workspaceRevision":1,"tabs":[{"id":"external","source":"mcp"},{"id":"other"}],"sessions":{}}),cx);
                ws.sessions.active = Some("external".into());
                ws.remove_local_tab(0);
                let before = ws.sessions.tab_snapshot();
                ws.finish_external_detach("external",Err("failed".into()),cx);
                assert_eq!(ws.error.as_deref(),Some("failed"));
                assert!(before.matches(&mut ws.sessions));
                assert_eq!(ws.sessions.active.as_deref(),Some("external"));
                ws.finish_external_detach("external", Ok(json!({"workspaceRevision":2,"tabs":[{"id":"other"}],"sessions":{}})),cx);
                assert!(ws.error.is_none());
                assert_eq!(ws.page,Page::Background);
                assert!(ws.sessions.order == [Tab::Session("other".into()),Tab::Home(Page::Background)]);
                assert_eq!(ws.sessions.layout_key(),Some("home-2"));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn external_detach_waits_for_snapshot_and_ignores_stale_reply(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::session::MonitorPage;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let snapshot = |revision: u64, hidden: bool| {
            json!({
                "workspaceRevision":revision,
                "tabs":[{"id":"external","source":"cli","isBackground":hidden},{"id":"other"}],
                "sessions":{}, "transfers":[]
            })
        };
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.apply(snapshot(1, false), cx);
                ws.sessions
                    .order
                    .push(Tab::Monitor("external".into(), MonitorPage::Network));
                ws.sessions.active = Some("external".into());
                ws.finish_external_detach("external", Ok(snapshot(2, true)), cx);
                assert!(ws.page == Page::Background);
                assert!(ws.sessions.active.is_none());
                assert!(
                    ws.sessions.order
                        == [Tab::Home(Page::Background), Tab::Session("other".into())]
                );
                ws.sessions.apply(snapshot(3, false), cx);
                ws.sessions.active = Some("external".into());
                ws.finish_external_detach("external", Ok(snapshot(2, true)), cx);
                assert_eq!(ws.sessions.active.as_deref(), Some("external"));
                assert!(ws.sessions.order.last() == Some(&Tab::Session("external".into())));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn tab_strip_keyboard_selects_and_closes_only_the_focused_tab(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for key in ["enter", "space"] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| ws.new_home(cx));
                w.render_frame(cx);
                assert_eq!(view.read(cx).sessions.selected(), 1);
                w.click(("tab", 0usize), cx);
                w.render_frame(cx);
                assert_eq!(view.read(cx).sessions.selected(), 0);
                let focus = w.focused(cx).unwrap();
                view.update(cx, |ws, cx| ws.switch_tab(1, w, cx));
                w.render_frame(cx);
                assert!(focus.is_focused(w));
                assert_eq!(view.read(cx).sessions.selected(), 1);
                crate::visual::key_phase(w, cx, key, true);
                assert_eq!(view.read(cx).sessions.selected(), 0, "activate {key} down");
                crate::visual::key_phase(w, cx, key, false);
                assert_eq!(view.read(cx).sessions.order.len(), 2);
                w.focus_next(cx);
                w.render_frame(cx);
                assert!(!focus.is_focused(w));
                crate::visual::key_phase(w, cx, key, true);
                let expected = if key == "enter" { 1 } else { 2 };
                assert_eq!(
                    view.read(cx).sessions.order.len(),
                    expected,
                    "close {key} down"
                );
                crate::visual::key_phase(w, cx, key, false);
                assert_eq!(view.read(cx).sessions.order.len(), 1, "close {key} up");
            });
            cx.run_until_parked();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn tab_strip_keyboard_release_never_closes_a_replacement(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.new_home(cx));
            w.render_frame(cx);
            w.click(("tab", 0usize), cx);
            w.render_frame(cx);
            w.focus_next(cx);
            w.render_frame(cx);
            crate::visual::key_phase(w, cx, "space", true);
            let replacement = view.update(cx, |ws, cx| {
                ws.sessions.reorder(0, 1);
                cx.notify();
                ws.sessions.tab_snapshot().homes[0].clone()
            });
            w.render_frame(cx);
            crate::visual::key_phase(w, cx, "space", false);
            view.update(cx, |ws, _| {
                assert!(ws.sessions.tab_snapshot().homes.contains(&replacement));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn context_selects_tab_and_middle_click_waits_for_release(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::MouseButton;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (first, second) = cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.new_home(cx));
            w.render_frame(cx);
            (
                w.find(("tab", 0usize)).bounds().center(),
                w.find(("tab", 1usize)).bounds().center(),
            )
        });
        cx.simulate_mouse_down(first, MouseButton::Right, Default::default());
        cx.simulate_mouse_up(first, MouseButton::Right, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.selected(), 0));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|w, cx| w.render_frame(cx));
        cx.simulate_mouse_down(second, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 2));
        cx.simulate_mouse_up(first, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 2));
        cx.simulate_mouse_down(second, MouseButton::Middle, Default::default());
        cx.simulate_mouse_up(second, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn drag_preserves_active_home_even_for_duplicate_titles(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.new_home(cx);
            });
            w.render_frame(cx);
            let before = view.update(cx, |ws, _| ws.sessions.tab_snapshot());
            w.drag_to(("tab", 2usize), ("tab", 0usize), cx);
            assert_eq!(view.read(cx).sessions.home, 0);
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                assert!(before.tabs == s.order);
                assert!(!before.matches(s));
                s.order = vec![
                    Tab::Home(Page::Overview),
                    Tab::Session("a".into()),
                    Tab::Session("b".into()),
                    Tab::Session("c".into()),
                ];
                s.active = Some("a".into());
                s.tabs = vec![
                    json!({"id":"a","profileId":"x"}),
                    json!({"id":"b","profileId":"y"}),
                    json!({"id":"c","profileId":"x"}),
                ];
                assert_eq!(s.neighbor(true, Some("a")), Some(3));
                assert_eq!(s.neighbor(false, Some("a")), Some(2));
                s.reorder(3, 0);
                assert_eq!(s.home, 1);
                assert_eq!(s.neighbor(true, Some("a")), Some(0));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn temporary_cancel_token_rejects_changed_revision_or_unrelated_tabs(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                let id = "temporary-ssh-example";
                let s = &mut ws.sessions;
                s.apply(
                    json!({
                        "workspaceRevision":4,
                        "tabs":[{"id":id,"sessionType":"ssh","profileId":id}],
                        "sessions":{(id):{"connected":false,"profileId":id,"aiSessionRevision":"3"}}
                    }),
                    cx,
                );
                assert!(s.canceled_temporary_tab("ordinary").is_none());
                let initial = s.canceled_temporary_tab(id).unwrap();
                s.snapshot["sessions"][id]["aiSessionRevision"] = "4".into();
                assert!(s.canceled_temporary_tab(id).as_ref() != Some(&initial));
                s.snapshot["sessions"][id]["connected"] = true.into();
                assert!(s.canceled_temporary_tab(id).is_none());
                s.snapshot["sessions"][id]["connected"] = false.into();
                for (k, v) in [
                    ("isBackground", json!(true)),
                    ("paneRoot", json!({})),
                    ("paneRootTabId", json!("owner")),
                    ("sessionType", json!("local")),
                    ("profileId", json!("another")),
                ] {
                    let prev = s.tabs[0][k].take();
                    s.tabs[0][k] = v;
                    assert!(s.canceled_temporary_tab(id).is_none(), "{k}");
                    s.tabs[0][k] = prev;
                }
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
