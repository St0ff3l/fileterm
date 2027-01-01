use super::{Action, LocalTerminal};
use crate::{
    tabs::Tab,
    visual::{open_workspace, run_until},
};
use fileterm_lib::AppError;
use serde_json::{Value, json};
use std::time::Duration;

fn snapshot(revision: u64, active: &str, ids: &[&str]) -> Value {
    json!({"workspaceRevision": revision, "activeTabId": active, "sessions": {},
           "tabs": ids.iter().map(|id| json!({"id": id,"profileId":id,"sessionType":"ssh","status":"connected"})).collect::<Vec<_>>()})
}

#[gpui_kit::test]
fn pending_profile_is_scoped_to_one_id_and_releases_on_failure(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let (send, recv) = tokio::sync::oneshot::channel::<()>();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.run_snapshot(
                async move {
                    recv.await.unwrap();
                    Err(AppError::Command("expected failure".into()))
                },
                Action::ReplaceHome,
                Some("a".into()),
                w,
                cx,
            );
            ws.open_profile("a".into(), w, cx);
            ws.run_snapshot(
                async { panic!("duplicate background request reached the runtime") },
                Action::Update,
                Some("a".into()),
                w,
                cx,
            );
            ws.run_snapshot(
                async { Ok(snapshot(8, "b", &["b"])) },
                Action::ReplaceHome,
                Some("b".into()),
                w,
                cx,
            );
            assert_eq!(ws.sessions.pending_opens, 2);
        })
    });
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 1
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.sessions.active.as_deref(), Some("b"));
        assert!(ws.sessions.connecting_profiles.contains("a"));
        assert!(!ws.sessions.connecting_profiles.contains("b"));
    });
    send.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(ws.sessions.connecting_profiles.is_empty());
            assert!(ws.error.as_ref().unwrap().contains("expected failure"));
            ws.run_snapshot(
                async { Ok(snapshot(9, "a", &["b", "a"])) },
                Action::ReplaceHome,
                Some("a".into()),
                w,
                cx,
            );
            assert_eq!(ws.sessions.pending_opens, 1);
        })
    });
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).sessions.active.as_deref(), Some("a"));
        assert!(view.read(cx).error.is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn late_snapshot_does_not_displace_newer_open_or_another_home(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let (send, recv) = tokio::sync::oneshot::channel::<()>();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.run_snapshot(
                async move {
                    recv.await.unwrap();
                    Ok(snapshot(5, "a", &["a"]))
                },
                Action::ReplaceHome,
                Some("a".into()),
                w,
                cx,
            );
            ws.run_snapshot(
                async { Ok(snapshot(6, "b", &["a", "b"])) },
                Action::ReplaceHome,
                Some("b".into()),
                w,
                cx,
            );
            ws.new_home(cx);
            assert_eq!(ws.sessions.pending_opens, 2);
        })
    });
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 1
    });
    send.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| {
        let s = &view.read(cx).sessions;
        assert_eq!(s.active.as_deref(), Some("b"));
        assert_eq!(s.tabs.len(), 2);
        assert_eq!(
            s.order.iter().filter(|t| matches!(t, Tab::Home(_))).count(),
            1
        );
        assert!(s.connecting_profiles.is_empty());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn independent_requests_can_start_but_locked_workspace_blocks_all(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    // The parked runtime lets us check admission without launching a terminal or network task.
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.open_profile("first".into(), w, cx);
            ws.open_profile("first".into(), w, cx);
            ws.open_profile("second".into(), w, cx);
            ws.local_terminal(w, cx);
            ws.local_terminal(w, cx);
            ws.attach_background("bg".into(), w, cx);
            assert_eq!(ws.sessions.pending_opens, 5);
            ws.store.locked = true;
            ws.local_terminal(w, cx);
            ws.open_profile("blocked".into(), w, cx);
            ws.attach_background("blocked".into(), w, cx);
            assert_eq!(ws.sessions.pending_opens, 5);
            assert!(!ws.sessions.connecting_profiles.contains("blocked"));
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn terminal_launch_uses_the_pty_id_even_when_another_tab_became_active(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.submit_snapshot(
                async {
                    let mut snapshot = snapshot(3, "other", &["pty", "other"]);
                    snapshot["tabs"][0]["sessionType"] = "local".into();
                    Ok((
                        snapshot,
                        Some(LocalTerminal {
                            id: "pty".into(),
                            command: None,
                        }),
                    ))
                },
                Action::ReplaceHome,
                None,
                w,
                cx,
            );
        })
    });
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| assert_eq!(view.read(cx).sessions.active.as_deref(), Some("pty")));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn failed_activation_restores_the_previous_selection_unless_superseded(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    for superseded in [false, true] {
        let (send, recv) = tokio::sync::oneshot::channel::<()>();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.apply(snapshot(2, "a", &["a", "b", "c"]), cx);
                ws.sessions.active = Some("a".into());
                ws.run_snapshot(
                    async move {
                        recv.await.unwrap();
                        Err(AppError::Command("activation failed".into()))
                    },
                    Action::Select("b".into()),
                    None,
                    w,
                    cx,
                );
                assert_eq!(ws.sessions.active.as_deref(), Some("b"));
                if superseded {
                    ws.run_snapshot(
                        async { Ok(snapshot(3, "c", &["a", "b", "c"])) },
                        Action::Select("c".into()),
                        None,
                        w,
                        cx,
                    );
                }
            })
        });
        send.send(()).unwrap();
        run_until(&view, cx, Duration::from_secs(4), |_, cx| {
            view.read(cx).sessions.pending_opens == 0
        });
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert_eq!(
                ws.sessions.active.as_deref(),
                Some(if superseded { "c" } else { "a" })
            );
            assert!(ws.error.as_ref().unwrap().contains("activation failed"));
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn desktop_connection_blocks_reentry_until_error(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let (finish, pending) = tokio::sync::oneshot::channel::<()>();
    let id = "terminal-demo";
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            let index = ws.sessions.tabs.iter().position(|t| t["id"] == id).unwrap();
            ws.sessions.tabs[index]["sessionType"] = "vnc".into();
            ws.sessions.desktop_settings.entry(id.into()).or_default();
            ws.sessions.tabs[index]["status"] = "connecting".into();
            ws.desktop_connection_task(id, std::future::pending(), w, cx);
            assert!(!ws.sessions.desktop_settings[id].connection_busy);
            ws.sessions.tabs[index]["status"] = "connected".into();
            ws.desktop_connection_task(
                id,
                async move {
                    pending.await.unwrap();
                    Err(AppError::Command("connection failed".into()))
                },
                w,
                cx,
            );
            assert!(ws.sessions.desktop_settings[id].connection_busy);
            let (send, recv) = tokio::sync::oneshot::channel::<()>();
            ws.desktop_connection_task(
                id,
                async move {
                    let _ = recv.await;
                    Err(AppError::Command("duplicate".into()))
                },
                w,
                cx,
            );
            assert!(send.is_closed());
            assert_eq!(ws.sessions.pending_opens, 0);
        })
    });
    finish.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        !view.read(cx).sessions.desktop_settings[id].connection_busy
    });
    cx.update(|_, cx| {
        assert!(view.read(cx).error.is_none());
        assert!(
            view.read(cx).sessions.desktop_settings[id]
                .connection_error
                .as_deref()
                .is_some_and(|e| e.contains("connection failed"))
        )
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_open_updates_the_transfer_summary_before_completion(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = open_workspace(cx);
    let (finish, rx) = tokio::sync::oneshot::channel::<()>();
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        assert_eq!(w.find("session-transfers").label(), Some("0 个任务运行中"));
        view.update(cx, |ws, cx| {
            ws.run_snapshot(
                async move {
                    rx.await.unwrap();
                    Err(AppError::Command("fixture error".into()))
                },
                Action::Update,
                Some("other".into()),
                w,
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|w, _| {
        assert_eq!(w.find("session-transfers").label(), Some("更新中..."));
    });
    finish.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        !view.read(cx).sessions.connecting_profiles.contains("other")
    });
    cx.run_until_parked();
    cx.update(|w, _| {
        assert_eq!(w.find("session-transfers").label(), Some("0 个任务运行中"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders a background connection's transfer summary with Metal"]
fn background_connection_transfer_preview() {
    use crate::visual::region_previews::render_regions;
    use gpui_kit::{px, size, test::TestWindowExt};
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, _| w.resize(size(px(1280.), px(820.))))
            .unwrap();
        app.simulate_window_scale_factor_change(main, 1.25);
        app.update_window(main, |_, w, cx| {
            crate::visual::connected_workspace(view, w, cx);
            view.update(cx, |ws, cx| {
                ws.run_snapshot(
                    std::future::pending(),
                    Action::Update,
                    Some("other".into()),
                    w,
                    cx,
                );
            });
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("session-transfers").label(), Some("更新中..."));
            let bounds = w.find("transfer-strip").bounds();
            let scaled = |n| (f32::from(n) * 1.25).round() as u32;
            let (left, top) = (scaled(bounds.left()), scaled(bounds.top()));
            image::imageops::crop_imm(
                &w.render_to_image().unwrap(),
                left,
                top,
                scaled(bounds.right()) - left,
                scaled(bounds.bottom()) - top,
            )
            .to_image()
            .save(dir.join("workspace-background-pending.png"))
            .unwrap();
        })
        .unwrap();
    }));
}

#[gpui_kit::test]
fn background_actions_keep_transfer_summary_busy_until_all_finish(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = open_workspace(cx);
    let (first, first_rx) = tokio::sync::oneshot::channel::<()>();
    let (second, second_rx) = tokio::sync::oneshot::channel::<()>();
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            let snapshot = ws.sessions.snapshot.clone();
            ws.busy_snapshot(
                async move {
                    first_rx.await.unwrap();
                    Err(AppError::Command("first failed".into()))
                },
                w,
                cx,
            );
            ws.busy_snapshot(
                async move {
                    second_rx.await.unwrap();
                    Ok(snapshot)
                },
                w,
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|w, _| assert_eq!(w.find("session-transfers").label(), Some("更新中...")));
    first.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx)
            .error
            .as_ref()
            .is_some_and(|e| e.contains("first failed"))
    });
    cx.run_until_parked();
    cx.update(|w, _| assert_eq!(w.find("session-transfers").label(), Some("更新中...")));
    second.send(()).unwrap();
    run_until(&view, cx, Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_updates == 0
    });
    cx.run_until_parked();
    cx.update(|w, _| assert_eq!(w.find("session-transfers").label(), Some("0 个任务运行中")));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.snapshot_task(std::future::pending(), false, w, cx)
        });
    });
    cx.run_until_parked();
    cx.update(|w, _| assert_eq!(w.find("session-transfers").label(), Some("0 个任务运行中")));
    std::fs::remove_dir_all(root).unwrap();
}
