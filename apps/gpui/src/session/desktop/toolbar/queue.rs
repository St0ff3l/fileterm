use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::session::desktop) enum Key {
    Mode,
    Map,
    Rate,
    Scale,
    Layout,
    Graphics,
    Resolution,
    Retina,
    Fullscreen,
    Type,
    Send,
    Receive,
}

impl Action {
    pub(super) fn settings_change(self) -> bool {
        matches!(
            self,
            Self::Map | Self::Retina | Self::Rate(_) | Self::Scale(_) | Self::Graphics(_)
        )
    }
}

impl Workspace {
    pub(super) fn desktop_action(
        &mut self,
        id: &str,
        action: Action,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.sessions.active.as_deref() != Some(id) {
            return;
        }
        let Some(o) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        if o.connection_busy
            && !action.settings_change()
            && !matches!(action, Action::Fullscreen | Action::ReadOnly)
        {
            return;
        }
        let key = match action {
            Action::Mode(_) => Key::Mode,
            Action::Map => Key::Map,
            Action::Rate(_) => Key::Rate,
            Action::Scale(_) => Key::Scale,
            Action::Layout(_) => Key::Layout,
            Action::Graphics(_) => Key::Graphics,
            Action::Resolution(_) | Action::Custom(..) => Key::Resolution,
            Action::Retina => Key::Retina,
            Action::Fullscreen => Key::Fullscreen,
            Action::Type => Key::Type,
            Action::Send => Key::Send,
            Action::Receive => Key::Receive,
            _ => return self.apply_desktop_action(id, action, w, cx),
        };
        if !matches!(key, Key::Fullscreen | Key::Type | Key::Send | Key::Receive) {
            return self.save_display(id, action, key, w, cx);
        }
        if !o.pending.insert(key) {
            return;
        }
        let next = o.next_action();
        let id = id.to_owned();
        let generation = self
            .sessions
            .desktop
            .as_ref()
            .and_then(|d| d.surface.as_ref())
            .map(Surface::generation);
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let turn = next.await;
            let _ = view.update_in(cx, |ws, w, cx| {
                let Some(o) = ws.sessions.desktop_settings.get_mut(&id) else {
                    return;
                };
                if !o.owns_action(&turn) {
                    return;
                }
                o.pending.remove(&key);
                cx.notify();
                if ws.store.locked || ws.sessions.active.as_ref() != Some(&id) {
                    return;
                }
                if key != Key::Fullscreen
                    && (ws.sessions.snapshot["sessions"][&id]["connected"] != true
                        || !ws.sessions.desktop.as_ref().is_some_and(|d| {
                            d.id == id
                                && d.surface.as_ref().is_some_and(|s| {
                                    !s.closed() && Some(s.generation()) == generation
                                })
                        }))
                {
                    return;
                }
                o.connection_error = None;
                ws.apply_desktop_action(&id, action, w, cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Duration, Key};
    const ID: &str = "terminal-demo";

    #[gpui_kit::test]
    fn queued_settings_do_not_follow_a_replaced_profile(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let turn = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                let turn = ws.sessions.desktop_settings[ID]
                    .actions
                    .clone()
                    .try_lock_owned()
                    .unwrap();
                ws.desktop_action(ID, Action::Rate(15), w, cx);
                assert!(
                    ws.sessions.desktop_settings[ID]
                        .pending
                        .contains(&Key::Rate)
                );
                ws.sessions.tabs[0]["profileId"] = "replacement".into();
                turn
            })
        });
        drop(turn);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.sessions.desktop_settings[ID].pending.is_empty());
            assert_ne!(ws.sessions.desktop_settings[ID].rate, 15);
            assert!(ws.error.is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn queued_connection_does_not_follow_replaced_session(cx: &mut gpui_kit::TestAppContext) {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for replacement in ["options", "profile", "revision"] {
            let ran = Arc::new(AtomicBool::new(false));
            let flag = ran.clone();
            let turn = cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.desktop_fixture("rdp", w, cx);
                    ws.sessions.snapshot["sessions"][ID]["aiSessionRevision"] = "old".into();
                    let turn = ws.sessions.desktop_settings[ID]
                        .actions
                        .clone()
                        .try_lock_owned()
                        .unwrap();
                    ws.desktop_connection_task(
                        ID,
                        async move {
                            flag.store(true, Ordering::SeqCst);
                            Err(fileterm_lib::AppError::Command("old connection".into()))
                        },
                        w,
                        cx,
                    );
                    assert!(ws.sessions.desktop_settings[ID].connection_pending);
                    match replacement {
                        "options" => {
                            ws.desktop_fixture("vnc", w, cx);
                            ws.sessions
                                .desktop_settings
                                .get_mut(ID)
                                .unwrap()
                                .connection_pending = true;
                        }
                        "profile" => ws.sessions.tabs[0]["profileId"] = "replacement".into(),
                        "revision" => {
                            ws.sessions.snapshot["sessions"][ID]["aiSessionRevision"] = "new".into()
                        }
                        _ => unreachable!(),
                    }
                    turn
                })
            });
            drop(turn);
            cx.run_until_parked();
            cx.update(|_, cx| {
                let ws = view.read(cx);
                assert!(
                    !ran.load(Ordering::SeqCst),
                    "{replacement} request executed"
                );
                let current = &ws.sessions.desktop_settings[ID];
                assert_eq!(
                    current.connection_pending,
                    replacement == "options",
                    "{replacement}"
                );
                assert!(!current.connection_busy, "{replacement}");
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn queued_actions_deduplicate_and_recheck_lock(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let turn = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                let turn = ws.sessions.desktop_settings[ID]
                    .actions
                    .clone()
                    .try_lock_owned()
                    .unwrap();
                for action in [
                    Action::Fullscreen,
                    Action::Fullscreen,
                    Action::Mode("fit"),
                    Action::Rate(15),
                    Action::Rate(25),
                ] {
                    ws.desktop_action(ID, action, w, cx);
                }
                turn
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                let o = &ws.sessions.desktop_settings[ID];
                assert_eq!(o.pending.len(), 3);
                assert!(o.pending.contains(&Key::Mode) && o.pending.contains(&Key::Rate));
                assert!(!ws.sessions.desktop_fullscreen.expanded);
                ws.store.locked = true;
            })
        });
        drop(turn);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            let o = &ws.sessions.desktop_settings[ID];
            assert!(o.pending.is_empty());
            assert!(o.actions.try_lock().is_ok());
            assert!(!ws.sessions.desktop_fullscreen.expanded);
            assert_eq!(o.rate, 60);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn queued_fullscreen_does_not_follow_a_reused_tab(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let old = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                let old = ws.sessions.desktop_settings[ID]
                    .actions
                    .clone()
                    .try_lock_owned()
                    .unwrap();
                ws.desktop_action(ID, Action::Fullscreen, w, cx);
                ws.desktop_fixture("vnc", w, cx);
                let current = ws.sessions.desktop_settings.get_mut(ID).unwrap();
                current.connection_error = Some("VNC disconnected".into());
                current.pending.insert(Key::Fullscreen);
                old
            })
        });
        drop(old);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            let current = &ws.sessions.desktop_settings[ID];
            assert!(!ws.sessions.desktop_fullscreen.expanded);
            assert!(current.pending.contains(&Key::Fullscreen));
            assert_eq!(
                current.connection_error.as_deref(),
                Some("VNC disconnected")
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn failed_connection_releases_next_fullscreen_once(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (finish, rx) = tokio::sync::oneshot::channel::<()>();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                ws.desktop_connection_task(
                    ID,
                    async move {
                        rx.await.unwrap();
                        Err(fileterm_lib::AppError::Command("reconnect failed".into()))
                    },
                    w,
                    cx,
                );
                assert!(ws.sessions.desktop_settings[ID].connection_busy);
                for _ in 0..2 {
                    ws.desktop_action(ID, Action::Fullscreen, w, cx);
                }
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!view.read(cx).sessions.desktop_fullscreen.expanded));
        finish.send(()).unwrap();
        crate::visual::run_until(&view, cx, Duration::from_secs(4), |_, cx| {
            view.read(cx).sessions.desktop_fullscreen.expanded
        });
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.error.is_none());
            assert!(ws.sessions.desktop_settings[ID].connection_error.is_none());
            assert!(ws.sessions.desktop_settings[ID].pending.is_empty());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
