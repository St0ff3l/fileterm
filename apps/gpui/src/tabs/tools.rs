use super::{Page, Tab, Workspace, state};
use gpui_kit::Context;

impl Workspace {
    // Opening a tool from the sidebar can consume the active home. Clicking an
    // existing tab only switches to it via switch_tab, bypassing this path.
    pub(crate) fn open_tool_tab(&mut self, page: Page, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        let local = match page {
            Page::Transfers => true,
            Page::VersionControl(i) => !self.sessions.version_targets.contains_key(&i),
            _ => return,
        };
        let s = &self.sessions;
        let target = Tab::Home(page);
        let existing = s.order.contains(&target);
        if local
            && s.active.is_none()
            && s.order.get(s.home).is_some_and(state::ordinary)
            && (!existing || page == Page::Transfers)
            && !self.server_mode()
        {
            let index = self.sessions.home;
            if existing {
                // The single transfer board keeps its position, endpoints and
                // filters even if the consumed home was to its left.
                self.remove_local_tab(index);
            } else {
                let s = &mut self.sessions;
                s.home_ids.remove(&s.order, index);
                s.order[index] = target;
            }
            self.sessions.tool_home_origins.insert(page);
        }
        self.navigate(page, cx);
        self.entrance = Default::default();
    }

    pub(crate) fn tool_from_home(&self, page: Page) -> bool {
        !self.server_mode()
            && self.sessions.tool_home_origins.contains(&page)
            && !matches!(page, Page::VersionControl(i) if self.sessions.version_targets.contains_key(&i))
    }

    pub(crate) fn return_tool_home(&mut self, cx: &mut Context<Self>) {
        let page = self.page;
        let index = self.sessions.home;
        if !self.can_navigate()
            || self.sessions.active.is_some()
            || self.sessions.order.get(index) != Some(&Tab::Home(page))
            || !self.tool_from_home(page)
        {
            return;
        }
        self.forget_tool(page);
        let s = &mut self.sessions;
        // Replacing a tool in the middle must insert the new identity at that
        // exact home ordinal, leaving every following tab's layout intact.
        s.home_ids.insert(&s.order, index);
        s.order[index] = Tab::Home(Page::Overview);
        self.navigate(Page::Overview, cx);
        self.entrance = crate::motion::Entrance::home();
    }

    pub(super) fn forget_tool(&mut self, page: Page) {
        match page {
            Page::Transfers => {
                self.clear_transfer_board();
                // Locking also drops the board, but only closing the tab or
                // returning home should discard its original remote endpoint.
                self.sessions.transfer_source = None;
                self.sessions.transfer_initial_path = None;
            }
            Page::VersionControl(i) => {
                self.sessions.versions.remove(&format!("vc:{i}"));
                self.sessions.version_targets.remove(&i);
            }
            _ => return,
        }
        self.sessions.tool_home_origins.remove(&page);
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, Tab};
    use crate::visual::open_workspace;
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    use std::collections::HashMap;

    #[gpui_kit::test]
    fn home_tools_replace_in_place_and_return_with_a_fresh_identity(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                let left = Tab::Session("server".into());
                let right = Tab::Session("other".into());
                s.order = vec![left.clone(), Tab::Home(Page::Overview), right.clone()];
                s.home = 1;
                let vc = Page::VersionControl(s.next_version_index());
                assert_eq!(vc, Page::VersionControl(2));
                ws.open_tool_tab(vc, cx);
                assert!(ws.tool_from_home(vc));
                assert!(ws.sessions.order == [left.clone(), Tab::Home(vc), right.clone()]);
                assert_eq!(ws.sessions.selected(), 1);
                ws.return_tool_home(cx);
                assert_eq!(ws.page, Page::Overview);
                assert_eq!(ws.sessions.home, 1);
                assert_eq!(ws.sessions.layout_key(), Some("home-3"));
                assert!(!ws.tool_from_home(vc));

                ws.open_tool_tab(Page::Transfers, cx);
                assert!(ws.tool_from_home(Page::Transfers));
                assert!(ws.sessions.transfer_source.is_none());
                assert!(ws.sessions.transfer_initial_path.is_none());
                ws.new_home(cx);
                assert_eq!(ws.sessions.layout_key(), Some("home-4"));
                ws.open_tool_tab(Page::Transfers, cx);
                assert!(
                    ws.sessions.order == [left.clone(), Tab::Home(Page::Transfers), right.clone()]
                );
                assert_eq!(ws.sessions.home, 1);
                ws.return_tool_home(cx);
                assert_eq!(ws.sessions.layout_key(), Some("home-5"));
                assert!(ws.sessions.order == [left, Tab::Home(Page::Overview), right]);
                assert!(ws.sessions.tool_home_origins.is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn switching_to_an_existing_transfer_does_not_consume_home_or_rebind_the_source(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![json!({"id":"a"}), json!({"id":"b"})];
                s.snapshot =
                    json!({"sessions":{"a":{"remotePath":"/srv"},"b":{"remotePath":"/tmp"}}});
                s.sync_tabs();
                s.active = Some("a".into());
                ws.open_tool_tab(Page::Transfers, cx);
                assert_eq!(ws.sessions.home, 2);
                assert!(!ws.tool_from_home(Page::Transfers));
                ws.return_tool_home(cx);
                assert_eq!(ws.page, Page::Transfers);
                ws.switch_tab(0, w, cx);
                ws.switch_tab(2, w, cx);
                assert_eq!(ws.sessions.order.len(), 4);
                assert!(!ws.tool_from_home(Page::Transfers));

                ws.sessions.active = Some("b".into());
                ws.open_tool_tab(Page::Transfers, cx);
                assert_eq!(ws.sessions.home, 2);
                ws.switch_tab(0, w, cx);
                ws.open_tool_tab(Page::Transfers, cx);
                assert!(ws.tool_from_home(Page::Transfers));
                let s = &mut ws.sessions;
                assert_eq!(s.home, 1);
                assert_eq!(s.transfer_source.as_deref(), Some("a"));
                assert_eq!(s.transfer_initial_path.as_deref(), Some("/srv"));
                assert_eq!(s.visible_tabs(true), [0, 1]);
                let saved = s.tab_state(false, &HashMap::new());
                assert_eq!(
                    saved["tabOrder"],
                    json!(["session:a", "home:file-transfers", "session:b"])
                );
                assert_eq!(saved["localTabs"][0]["fromHome"], true);
                assert_eq!(saved["localTabs"][0]["initialTabId"], "a");
                assert_eq!(saved["localTabs"][0]["initialPath"], "/srv");
                s.tabs.clear();
                assert_eq!(s.restore_local(&saved), Page::Transfers);
                assert_eq!(s.transfer_source.as_deref(), Some("a"));
                assert_eq!(s.transfer_initial_path.as_deref(), Some("/srv"));
                assert!(ws.tool_from_home(Page::Transfers));
                ws.return_tool_home(cx);
                assert!(ws.sessions.transfer_source.is_none());
                assert!(ws.sessions.transfer_initial_path.is_none());
                assert!(!ws.tool_from_home(Page::Transfers));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn management_home_and_remote_tools_stay_separate_and_keep_their_group(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.preferences["workspaceMode"] = "server-management".into();
                let vc = Page::VersionControl(ws.sessions.next_version_index());
                ws.open_tool_tab(vc, cx);
                assert!(!ws.tool_from_home(vc));
                ws.switch_tab(0, w, cx);
                ws.open_tool_tab(Page::Transfers, cx);
                assert!(!ws.tool_from_home(Page::Transfers));
                ws.return_tool_home(cx);
                assert!(
                    ws.sessions.order
                        == [
                            Tab::Home(Page::Overview),
                            Tab::Home(Page::Transfers),
                            Tab::Home(vc)
                        ]
                );
                assert_eq!(ws.sessions.selected(), 1);
                let s = &mut ws.sessions;
                s.tabs = vec![json!({"id":"ssh","profileId":"p"})];
                s.sync_tabs();
                let mut versions = Vec::new();
                for _ in 0..2 {
                    ws.sessions.active = Some("ssh".into());
                    let index = ws.sessions.next_version_index();
                    ws.sessions
                        .version_targets
                        .insert(index, ("ssh".into(), "revision".into()));
                    let page = Page::VersionControl(index);
                    ws.open_tool_tab(page, cx);
                    assert!(!ws.tool_from_home(page));
                    versions.push(index);
                }
                assert_eq!(versions, [3, 4]);
                assert_eq!(ws.sessions.visible_tabs(true), [3, 4, 5]);
                ws.close_tab(5, w, cx);
                assert!(!ws.sessions.version_targets.contains_key(&3));
                assert!(ws.sessions.version_targets.contains_key(&4));
                assert_eq!(ws.sessions.selected(), 4);
                assert_eq!(ws.sessions.next_version_index(), 5);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn returning_in_the_middle_preserves_siblings_and_rejects_stale_actions(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.new_home(cx);
                ws.switch_tab(1, w, cx);
                let tool = Page::VersionControl(ws.sessions.next_version_index());
                ws.open_tool_tab(tool, cx);
                ws.store.preferences["workspaceMode"] = "server-management".into();
                assert!(!ws.tool_from_home(tool));
                ws.return_tool_home(cx);
                assert_eq!(ws.page, tool);
                ws.store.preferences["workspaceMode"] = "standard".into();
                ws.switch_tab(2, w, cx);
                ws.return_tool_home(cx);
                assert_eq!(ws.sessions.layout_key(), Some("home-3"));
                ws.switch_tab(1, w, cx);
                ws.return_tool_home(cx);
                assert_eq!(ws.sessions.layout_key(), Some("home-5"));
                let saved = ws.sessions.tab_state(false, &HashMap::new());
                assert_eq!(
                    saved["tabOrder"],
                    json!(["home:home-1", "home:home-5", "home:home-3"])
                );
                ws.open_tool_tab(Page::Transfers, cx);
                ws.close_tab(1, w, cx);
                assert_eq!(ws.sessions.layout_key(), Some("home-3"));
                assert!(ws.sessions.tool_home_origins.is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn batch_removal_forgets_discarded_tools_and_closing_last_restores_the_placeholder(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_version(None, String::new(), w, cx);
                ws.new_home(cx);
                ws.open_tool_tab(Page::Transfers, cx);
                ws.new_home(cx);
                ws.open_version(None, String::new(), w, cx);
                let remote = ws.sessions.next_version_index();
                ws.sessions
                    .version_targets
                    .insert(remote, ("host".into(), "revision".into()));
                ws.open_tool_tab(Page::VersionControl(remote), cx);
                assert_eq!(ws.sessions.order.len(), 4);
                assert_eq!(ws.sessions.versions.len(), 2);
                ws.switch_tab(0, w, cx);
                for i in (1..ws.sessions.order.len()).rev() {
                    ws.remove_local_tab(i);
                }
                assert!(ws.sessions.version_targets.is_empty());
                assert_eq!(ws.sessions.versions.len(), 1);
                assert!(ws.sessions.versions.contains_key("vc:2"));
                assert_eq!(ws.sessions.tool_home_origins.len(), 1);
                assert!(ws.tool_from_home(Page::VersionControl(2)));
                ws.close_tab(0, w, cx);
                assert!(ws.sessions.versions.is_empty());
                assert!(ws.sessions.tool_home_origins.is_empty());
                assert_eq!(ws.sessions.layout_key(), Some("home-1"));
                assert_eq!(ws.sessions.next_version_index(), 7);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn monitor_transfer_uses_the_host_but_inserts_after_the_monitor(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::session::MonitorPage;
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.apply(
                    json!({
                        "workspaceRevision": 1,
                        "tabs": [{"id":"a"},{"id":"b"}],
                        "sessions": {"a":{"remotePath":"/path with spaces"}}
                    }),
                    cx,
                );
                ws.sessions.active = Some("a".into());
                ws.show_monitor(MonitorPage::System, None, w, cx);
                ws.open_tool_tab(Page::Transfers, cx);
                assert_eq!(ws.sessions.selected(), 3);
                assert_eq!(ws.sessions.transfer_source.as_deref(), Some("a"));
                assert_eq!(
                    ws.sessions.transfer_initial_path.as_deref(),
                    Some("/path with spaces")
                );
                assert!(ws.sessions.order[2] == Tab::Monitor("a".into(), MonitorPage::System));
                assert!(ws.sessions.order[4] == Tab::Session("b".into()));
                assert!(!ws.tool_from_home(Page::Transfers));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn management_transfers_keep_the_host_rail_and_have_no_home_action(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::{px, size};
        let (view, cx, root) = open_workspace(cx);
        cx.simulate_resize(size(px(1280.), px(820.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.preferences["workspaceMode"] = "server-management".into();
                ws.open_tool_tab(Page::Transfers, cx);
            });
            w.render_frame(cx);
            let rail = w.find("nav").bounds();
            assert!(rail.size.width > px(0.));
            assert!(w.find("transfer-title").bounds().left() >= rail.right());
            assert!(w.try_find("sidebar-app-transfer").is_none());
            assert!(w.try_find("tool-back-home").is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn locking_keeps_the_remote_transfer_binding_and_blocks_stale_back(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let s = &mut ws.sessions;
                s.tabs = vec![json!({"id":"a","sessionType":"ssh","status":"closed"})];
                s.snapshot = json!({"sessions":{"a":{"remotePath":"/srv"}}});
                s.sync_tabs();
                s.active = Some("a".into());
                ws.open_tool_tab(Page::Transfers, cx);
                ws.switch_tab(0, w, cx);
                ws.open_tool_tab(Page::Transfers, cx);
                assert!(ws.tool_from_home(Page::Transfers));
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                ws.sessions.transfer_queue = true;
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.return_tool_home(cx);
                assert!(ws.store.locked);
                assert!(!ws.sessions.transfer_queue);
                assert_eq!(ws.page, Page::Transfers);
                assert_eq!(ws.sessions.transfer_source.as_deref(), Some("a"));
                assert_eq!(ws.sessions.transfer_initial_path.as_deref(), Some("/srv"));
                assert!(ws.tool_from_home(Page::Transfers));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn transient_version_tabs_leave_only_their_counter_on_restart(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                let tab = Page::VersionControl(ws.sessions.next_version_index());
                ws.open_tool_tab(tab, cx);
                let s = &mut ws.sessions;
                let saved = s.tab_state(false, &HashMap::new());
                assert_eq!(saved["localTabs"], json!([]));
                assert_eq!(saved["tabOrder"], json!([]));
                assert_eq!(saved["nextHomeTabNumber"], 3);
                assert_eq!(s.restore_local(&saved), Page::Overview);
                assert!(s.tool_home_origins.is_empty());
                assert_eq!(s.next_version_index(), 3);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
