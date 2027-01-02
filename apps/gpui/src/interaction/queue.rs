use super::{Interaction, Workspace, text};
use gpui_kit::{Context, Window};

fn flow_id(item: &Interaction) -> &str {
    match text(&item.request, "flowId") {
        "" => text(&item.request, "tabId"),
        flow => flow,
    }
}

impl Workspace {
    pub(crate) fn active_prompt(&self, owner: gpui_kit::AnyWindowHandle) -> Option<&Interaction> {
        self.interactions.iter().find(|i| i.owner == owner)
    }

    pub(crate) fn interaction_owner(
        &self,
        payload: &serde_json::Value,
    ) -> Option<gpui_kit::AnyWindowHandle> {
        if let Some(flow) = payload.as_str() {
            return self
                .interactions
                .iter()
                .find(|i| flow_id(i) == flow)
                .map(|i| i.owner);
        }
        if text(payload, "tabId").starts_with("connection-test-") {
            // A late test challenge must not become a workspace login after the form closes.
            let editor = self.editor.as_ref()?;
            if editor.test_id.as_deref() != Some(text(payload, "tabId")) {
                return None;
            }
            return Some(self.editor_window.unwrap_or(self.main_window));
        }
        Some(self.main_window)
    }

    // Each window owns a contiguous range, each flow a contiguous group within it.
    pub(super) fn enqueue_interaction(
        &mut self,
        item: Interaction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = window.window_handle();
        debug_assert_eq!(item.owner, owner);
        let last = self.interactions.iter().rposition(|i| i.owner == owner);
        if last.is_none() && !self.store.locked {
            item.focus(window, cx);
        }
        let index = self
            .interactions
            .iter()
            .rposition(|i| i.owner == owner && flow_id(i) == flow_id(&item))
            .or(last)
            .map_or(self.interactions.len(), |pos| pos + 1);
        self.interactions.insert(index, item);
        cx.notify();
    }

    pub(crate) fn end_interaction_flow(
        &mut self,
        flow: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_interactions(|i| flow_id(i) == flow, window, cx);
    }

    pub(crate) fn end_test_interactions(
        &mut self,
        test_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_interactions(|item| item.belongs_to_test(test_id), window, cx);
    }

    pub(super) fn remove_interactions(
        &mut self,
        remove: impl Fn(&Interaction) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = window.window_handle();
        let active = self
            .active_prompt(owner)
            .filter(|i| remove(i))
            .map(|i| (flow_id(i).to_owned(), i.previous.clone()));
        let before = self.interactions.len();
        self.interactions.retain(|i| i.owner != owner || !remove(i));
        if self.interactions.len() != before {
            self.finish_pending_editor_test(cx);
        }
        let Some((flow, previous)) = active else {
            return;
        };
        // Acknowledging or expiring the active request gives the next flow
        // a turn. Removing a queued request leaves the active flow untouched.
        let items = self.interactions.make_contiguous();
        if let Some(start) = items.iter().position(|i| i.owner == owner) {
            let items = &mut items[start..];
            let len = items.iter().take_while(|i| i.owner == owner).count();
            let remaining = items[..len]
                .iter()
                .take_while(|i| flow_id(i) == flow)
                .count();
            items[..len].rotate_left(remaining);
            let next = &mut items[0];
            next.previous = previous;
            if !self.store.locked {
                next.focus(window, cx);
            }
        } else if !self.store.locked {
            if let Some(focus) = previous {
                window.focus(&focus, cx);
            } else if self.editor_window == Some(window.window_handle())
                && let Some(editor) = &self.editor
            {
                editor.focus.focus(window, cx);
            } else if self.sessions.active.is_some() {
                self.sessions.focus.focus(window, cx);
            } else {
                self.focus.focus(window, cx);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Focusable;
    use serde_json::json;

    #[gpui_kit::test]
    fn queued_prompts_preserve_focus_through_lock_and_expiry(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let prompt =
                    |id: &str| json!({"kind":"host-verification", "flowId":id, "requestId":id});
                ws.focus.focus(w, cx);
                ws.request_interaction(prompt("first"), w, cx);
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.request_interaction(prompt("second"), w, cx);
                ws.end_interaction_flow("first", w, cx);
                assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                assert_eq!(
                    ws.interactions.front().unwrap().previous.as_ref(),
                    Some(&ws.focus)
                );
                ws.end_interaction_flow("second", w, cx);
                ws.request_interaction(prompt("third"), w, cx);
                assert!(ws.interactions.front().unwrap().previous.is_none());
                assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                ws.store.locked = false;
                ws.interactions.front().unwrap().focus(w, cx);
                ws.end_interaction_flow("third", w, cx);
                assert!(ws.focus.is_focused(w));
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn rotate_only_after_active_resolution_and_restore_the_original_focus(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.focus.focus(w, cx);
                let prompt = |id: &str, flow: &str| {
                    json!({
                        "kind":"credentials", "requestId":id, "flowId":flow, "tabId":"shared"
                    })
                };
                ws.request_interaction(prompt("a1", "a"), w, cx);
                let focus = w.focused(cx).unwrap();
                assert_ne!(focus, ws.focus);
                for (id, flow) in [
                    ("a2", "a"),
                    ("b1", "b"),
                    ("c1", "c"),
                    ("b2", "b"),
                    ("a3", "a"),
                    ("a1", "a"),
                    ("b3", "b"),
                ] {
                    ws.request_interaction(prompt(id, flow), w, cx);
                }
                assert_eq!(ws.interactions.len(), 7);
                ws.remove_interactions(|i| i.request["requestId"] == "b3", w, cx);
                ws.end_interaction_flow("unknown", w, cx);
                assert!(focus.is_focused(w));
                for expected in ["a1", "b1", "c1", "a2", "b2", "a3"] {
                    let active = ws.interactions.front().unwrap();
                    assert_eq!(active.request["requestId"], expected);
                    assert_eq!(active.previous.as_ref(), Some(&ws.focus));
                    assert_eq!(active.owner, w.window_handle());
                    assert!(active.fields[0].1.read(cx).focus_handle(cx).is_focused(w));
                    ws.remove_interactions(|i| i.request["requestId"] == expected, w, cx);
                }
                assert!(ws.interactions.is_empty());
                assert!(ws.focus.is_focused(w));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn legacy_tab_fallback_is_used_only_for_requests_without_a_flow(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.focus.focus(w, cx);
                for mut request in [
                    json!({"requestId":"legacy","tabId":"t"}),
                    json!({"requestId":"empty","tabId":"t","flowId":""}),
                    json!({"requestId":"another","tabId":"t","flowId":"f"}),
                    json!({"requestId":"other-tab","tabId":"u"}),
                ] {
                    request["kind"] = "host-verification".into();
                    ws.request_interaction(request, w, cx);
                }
                ws.end_interaction_flow("t", w, cx);
                assert_eq!(ws.interactions.len(), 2);
                assert_eq!(ws.interactions[0].request["requestId"], "another");
                ws.end_interaction_flow("u", w, cx);
                assert!(ws.interactions[0].focus.is_focused(w));
                ws.end_interaction_flow("f", w, cx);
                assert!(ws.interactions.is_empty());
                assert!(ws.focus.is_focused(w));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn expiring_busy_or_queued_requests_cannot_dismiss_a_different_login(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64;
                let prompt = |id: &str, flow: &str, expiry: u64| {
                    json!({
                        "kind":"credentials","requestId":id,"flowId":flow,"expiresAt":expiry
                    })
                };
                ws.focus.focus(w, cx);
                ws.request_interaction(prompt("expired", "a", now - 1), w, cx);
                assert!(ws.interactions.is_empty());
                ws.request_interaction(prompt("a1", "a", now + 30_000), w, cx);
                ws.interactions.front_mut().unwrap().busy = true;
                ws.request_interaction(prompt("a2", "a", now + 90_000), w, cx);
                ws.request_interaction(prompt("b1", "b", now + 90_000), w, cx);
                ws.request_interaction(prompt("b2", "b", now + 10_000), w, cx);
            });
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(15));
        cx.run_until_parked();
        cx.update(|w, cx| {
            let ws = view.read(cx);
            assert_eq!(ws.interactions.len(), 3);
            let active = ws.interactions.front().unwrap();
            assert_eq!(active.request["requestId"], "a1");
            assert!(active.busy);
            assert!(active.fields[0].1.read(cx).focus_handle(cx).is_focused(w));
        });
        cx.executor().advance_clock(Duration::from_secs(20));
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.remove_interactions(|i| i.request["requestId"] == "a1", w, cx);
                assert_eq!(ws.interactions.len(), 2);
                let active = ws.interactions.front().unwrap();
                assert_eq!(active.request["requestId"], "b1");
                assert!(!active.busy && active.error.is_none());
                assert!(active.fields[0].1.read(cx).focus_handle(cx).is_focused(w));
            });
        });
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        cx.update(|w, cx| {
            let ws = view.read(cx);
            assert!(ws.interactions.is_empty());
            assert!(ws.focus.is_focused(w));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn delivered_cancel_closes_only_the_original_temporary_tab_and_keeps_next_focus(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::{
            interaction::Decision,
            visual::{open_workspace, run_until},
        };
        use fileterm_lib::{
            commands::get_workspace_snapshot,
            services::{WorkspaceState, workspace::ConnectionCapabilities},
        };
        let (view, cx, root) = open_workspace(cx);
        let id = "temporary-ssh-fixture";
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let snapshot = ws.store.runtime.block_on(async {
                    let state = ws.store.app.state::<WorkspaceState>();
                    let tab = json!({
                        "id":id, "profileId":id, "title":"Fixture", "layout":"terminal-file",
                        "sessionType":"ssh", "status":"connecting"
                    });
                    let session = json!({
                        "profileId":id, "aiSessionRevision":"0", "accessHost":"fixture", "summary":"",
                        "terminalTranscript":"", "remotePath":"/", "followShellCwd":false,
                        "remoteFilesLoading":false, "remoteFiles":[], "fileAccessMode":"user",
                        "hasReusableSudoAuth":false, "connected":false,
                        "capabilities":ConnectionCapabilities::for_session_type("ssh")
                    });
                    state.tabs.write().await.push(serde_json::from_value(tab).unwrap());
                    state.sessions.write().await.insert(id.into(), serde_json::from_value(session).unwrap());
                    *state.active_tab_id.write().await = Some(id.into());
                    state.pending_interactions.write().await.insert("current".into(), tx);
                    get_workspace_snapshot(ws.store.app.clone()).await.unwrap()
                });
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some(id.into());
                assert!(ws.sessions.canceled_temporary_tab(id).is_some());
                for request in ["stale", "current"] {
                    ws.request_interaction(json!({
                        "requestId":request, "flowId":request, "tabId":id,
                        "kind":"credentials", "passwordOnly":true
                    }), w, cx);
                }
                ws.request_interaction(
                    json!({"requestId":"next","tabId":"another","kind":"credentials"}), w, cx
                );
                ws.answer_interaction("stale", Decision::Cancel, w, cx);
            });
        });
        run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
            view.read(cx).interactions.len() == 2
        });
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert!(ws.sessions.canceled_temporary_tab(id).is_some());
                assert_eq!(ws.interactions[0].request["requestId"], "current");
                ws.answer_interaction("current", Decision::Cancel, w, cx);
                assert!(ws.interactions.front().unwrap().busy);
                // The backend can publish flow-ended before the reply arrives.
                ws.end_interaction_flow("current", w, cx);
            });
        });
        run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
            view.read(cx).sessions.tabs.is_empty()
        });
        assert_eq!(
            rx.try_recv().unwrap(),
            json!({"kind":"credentials","canceled":true})
        );
        cx.update(|w, cx| {
            let ws = view.read(cx);
            assert!(ws.error.is_none());
            assert_eq!(ws.interactions.len(), 1);
            let active = ws.interactions.front().unwrap();
            assert_eq!(active.request["requestId"], "next");
            assert!(active.fields[0].1.read(cx).focus_handle(cx).is_focused(w));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[gpui_kit::test]
fn detached_editor_and_main_keep_independent_jump_challenges(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{Focusable, test::TestWindowExt};
    use serde_json::json;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, _| ws.embedded_editor = false);
        w.render_frame(cx);
        w.click("overview-new", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let child = view.read(cx).editor_window.unwrap();
        view.update(cx, |ws, _| {
            ws.editor.as_mut().unwrap().test_id = Some("connection-test-a".into())
        });
        let main = w.window_handle();
        let prompt = |id: &str, flow: &str, tab: &str| {
            json!({
                "requestId":id, "flowId":flow, "tabId":tab, "kind":"credentials",
                "authenticationTarget":"jump-host","passwordOnly":true
            })
        };
        child
            .update(cx, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.request_interaction(prompt("a", "test", "connection-test-a"), w, cx);
                    assert!(ws.can_navigate());
                    ws.close_editor(w, cx);
                    assert_eq!(ws.editor_window, Some(child));
                });
                w.render_frame(cx);
                w.find("interaction-card");
            })
            .unwrap();
        view.update(cx, |ws, cx| {
            let direct = prompt("b", "login", "session");
            assert_eq!(ws.interaction_owner(&direct), Some(main));
            ws.request_interaction(direct, w, cx);
            ws.request_interaction(prompt("c", "login", "session"), w, cx);
            ws.request_interaction(prompt("d", "other", "second"), w, cx);
            assert_eq!(ws.interaction_owner(&json!("test")), Some(child));
            assert_eq!(ws.interaction_owner(&json!("login")), Some(main));
            assert!(!ws.can_navigate());
        });
        w.render_frame(cx);
        w.find("interaction-card");
        child
            .update(cx, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.request_interaction(prompt("e", "test", "connection-test-a"), w, cx);
                    ws.request_interaction(prompt("f", "retry", "connection-test-a"), w, cx);
                    ws.end_interaction_flow("test", w, cx);
                    let next = ws.active_prompt(child).unwrap();
                    assert_eq!(next.request["requestId"], "f");
                    assert!(next.fields[0].1.read(cx).focus_handle(cx).is_focused(w));
                    assert_eq!(ws.active_prompt(main).unwrap().request["requestId"], "b");
                });
            })
            .unwrap();
        view.update(cx, |ws, cx| {
            ws.remove_interactions(|i| i.request["requestId"] == "b", w, cx);
            assert_eq!(ws.active_prompt(main).unwrap().request["requestId"], "d");
            ws.end_interaction_flow("other", w, cx);
            assert_eq!(ws.active_prompt(main).unwrap().request["requestId"], "c");
        });
        child
            .update(cx, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.end_interaction_flow("retry", w, cx);
                    ws.close_editor(w, cx);
                    assert!(ws.editor_window.is_none());
                    assert_eq!(
                        ws.interaction_owner(&prompt("late", "retry", "connection-test-a")),
                        None
                    );
                    assert_eq!(ws.interaction_owner(&json!("retry")), None);
                    assert_eq!(ws.interaction_owner(&json!("login")), Some(main));
                });
            })
            .unwrap();
        view.update(cx, |ws, cx| {
            assert_eq!(ws.active_prompt(main).unwrap().request["requestId"], "c");
            ws.end_interaction_flow("login", w, cx);
            assert!(ws.interactions.is_empty());
            assert!(ws.can_navigate());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn reopened_editor_does_not_receive_a_previous_test_challenge(cx: &mut gpui_kit::TestAppContext) {
    use serde_json::json;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.close_editor(w, cx);
            ws.edit_profile(None, false, w, cx);
            let late =
                json!({"requestId":"old", "tabId":"connection-test-old", "kind":"credentials"});
            assert_eq!(ws.interaction_owner(&late), None);
            ws.editor.as_mut().unwrap().test_id = Some("connection-test-new".into());
            assert_eq!(ws.interaction_owner(&late), None);
            let current =
                json!({"requestId":"new", "tabId":"connection-test-new", "kind":"credentials"});
            assert_eq!(ws.interaction_owner(&current), Some(w.window_handle()));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}
