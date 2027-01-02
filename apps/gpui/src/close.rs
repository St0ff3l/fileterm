use crate::{Workspace, tr, ui};
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};

impl Workspace {
    fn has_live_connections(&self) -> bool {
        // The navigation list omits split children and background sessions.
        self.sessions.snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|tab| matches!(tab["status"].as_str(), Some("connected" | "connecting")))
    }

    pub(crate) fn prepare_exit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.prepare_exit_with(w, cx, || Ok(()));
    }

    pub(crate) fn prepare_exit_with(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        commit: impl FnOnce() -> Result<(), String> + 'static,
    ) {
        if self.update_task.is_some() {
            return;
        }
        if self.exit_task.is_some() {
            return;
        }
        let app = self.store.app.clone();
        let locked = self.store.locked;
        let job = self.store.runtime.spawn(async move {
            fileterm_lib::services::transfers::shutdown_checkpoint(&app)
                .await
                .map_err(|e| e.to_string())
        });
        self.exit_task = Some(cx.spawn_in(w, async move |view, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = view.update_in(cx, |ws, w, cx| {
                ws.finish_exit(result, locked, w, cx, commit)
            });
        }));
    }

    fn finish_exit(
        &mut self,
        result: Result<tokio::sync::OwnedMutexGuard<()>, String>,
        locked: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
        commit: impl FnOnce() -> Result<(), String>,
    ) {
        let checkpoint = match result {
            Ok(checkpoint) => checkpoint,
            Err(error) => {
                self.exit_task = None;
                return self.show_error(error, cx);
            }
        };
        // A child can become dirty while transfer checkpoints are being written.
        if locked != self.store.locked || w.has_active_dialog(cx) || !self.allow_main_close(cx) {
            self.exit_task = None;
            return;
        }
        self.exit_checkpoint = Some(checkpoint);
        self.save_geometry(w);
        if let Err(error) = commit() {
            self.exit_checkpoint = None;
            self.exit_task = None;
            return self.show_error(error, cx);
        }
        w.remove_window();
    }

    pub(crate) fn request_close(&self, quit: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.exit_task.is_some() {
            return;
        }
        #[cfg(target_os = "macos")]
        if quit && !w.is_window_active() {
            crate::tray::restore(w, cx);
        }
        #[cfg(any(windows, target_os = "linux"))]
        crate::tray::prepare_close(w, quit, cx);
        self.save_geometry(w);
        if w.has_active_dialog(cx) {
            return;
        }
        if cfg!(target_os = "macos") && !quit && !self.has_live_connections() {
            cx.hide();
            return;
        }
        // Once offered, Review must never become Exit under the pointer.
        let review = std::cell::Cell::new(self.blocking_form(cx).is_some());
        let owner = cx.weak_entity();
        // A redraw on mouse-down must not count as accepting a newly appeared warning.
        let acknowledged = std::rc::Rc::new(std::cell::Cell::new(self.has_live_connections()));
        ui::confirm::open_without_default(
            ("退出确认", "Confirm Exit"),
            w,
            cx,
            move |dialog, title, zh, w, cx| {
                #[cfg(windows)]
                let can_hide = cx.has_global::<crate::tray::Tray>();
                #[cfg(target_os = "linux")]
                let can_hide = crate::tray::can_hide(w, cx);
                #[cfg(not(any(windows, target_os = "linux")))]
                let can_hide = cfg!(target_os = "macos");
                let owner = owner.clone();
                let acknowledged = acknowledged.clone();
                let p = *cx.global::<ui::Palette>();
                let mut body = div().flex().flex_col().gap(ui::unit(8.));
                let (warned, pending, locked) =
                    owner.upgrade().map_or((false, false, false), |view| {
                        let ws = view.read(cx);
                        (
                            ws.has_live_connections(),
                            ws.blocking_form(cx).is_some(),
                            ws.store.locked,
                        )
                    });
                let blocked = review.get() || pending;
                review.set(blocked);
                if warned {
                    let warning = tr(
                        zh,
                        "当前有正在运行的远程连接，退出或关闭窗口可能会中断这些连接。",
                        "There are active remote connections running. Exiting or closing the window may disconnect them.",
                    );
                    body = body.child(
                        div()
                            .id("exit-connections")
                            .test_support()
                            .text_color(p.danger)
                            .child(warning),
                    );
                }
                if pending {
                    let reason = if locked {
                        tr(
                            zh,
                            "有未保存的更改或正在进行的操作。请先解锁并处理，再退出。",
                            "Unlock to review unsaved changes or pending operations before quitting.",
                        )
                    } else {
                        tr(
                            zh,
                            "其他窗口有未保存的更改或正在进行的操作。请先处理，再退出。",
                            "Review unsaved changes or pending operations in the other window before quitting.",
                        )
                    };
                    body = body.child(div().id("exit-pending").test_support().child(reason));
                } else if blocked {
                    body = body.child(tr(
                        zh,
                        "待处理的更改已解决。如需退出，请重新关闭窗口。",
                        "Pending changes are resolved. Close the window again to quit.",
                    ));
                } else if !quit {
                    body = body.child(tr(
                        zh,
                        "请选择如何处理当前窗口：",
                        "Please choose how to handle the window:",
                    ));
                } else if !warned {
                    body = body.child(tr(
                        zh,
                        "确定要退出 FileTerm 吗？",
                        "Are you sure you want to quit FileTerm?",
                    ));
                }
                ui::confirm::action(dialog, cx, title, Some(body))
                    .in_window(w)
                    .cancel_text(tr(zh, "取消", "Cancel"))
                    .when(!quit, |d| {
                        d.extra(
                            ui::confirm::dialog_button(
                                cx,
                                p,
                                if can_hide {
                                    "hide-main"
                                } else {
                                    "minimize-main"
                                },
                                if can_hide {
                                    tr(zh, "最小化到系统托盘", "Minimize to Tray")
                                } else {
                                    tr(zh, "最小化", "Minimize")
                                },
                                ButtonVariant::Primary,
                            )
                            .on_click(move |_, w, cx| {
                                w.close_all_dialogs(cx);
                                if !can_hide {
                                    w.minimize_window();
                                    return;
                                }
                                #[cfg(any(windows, target_os = "linux"))]
                                crate::tray::hide(w, cx);
                                #[cfg(target_os = "macos")]
                                cx.hide();
                            }),
                        )
                    })
                    .ok_text(if !blocked {
                        tr(zh, "直接退出", "Exit App")
                    } else if !pending {
                        tr(zh, "返回", "Back")
                    } else if locked {
                        tr(zh, "返回解锁", "Back to lock screen")
                    } else {
                        tr(zh, "查看窗口", "Review window")
                    })
                    .ok_variant(if blocked {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Danger
                    })
                    .on_ok(move |_, w, cx| {
                        owner
                            .update(cx, |ws, cx| {
                                // A connection can appear between painting the prompt and clicking Exit.
                                if !blocked && !acknowledged.get() && ws.has_live_connections() {
                                    acknowledged.set(true);
                                    cx.notify();
                                    return false;
                                }
                                // A save may finish after the user sees the review action.
                                if ws.allow_main_close(cx) && !blocked {
                                    ws.prepare_exit(w, cx);
                                }
                                true
                            })
                            .unwrap_or(true)
                    })
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};

    #[cfg(any(windows, target_os = "linux"))]
    #[gpui_kit::test]
    fn close_without_tray_offers_minimize_only_for_window_close(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for quit in [false, true] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| ws.request_close(quit, w, cx));
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                assert!(w.try_find("hide-main").is_none());
                assert_eq!(w.try_find("minimize-main").is_some(), !quit);
                w.click("cancel", cx);
            });
            cx.run_until_parked();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn open_exit_tracks_language_and_theme_without_accepting_enter(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.request_close(true, w, cx));
            w.render_frame(cx);
            assert_eq!(w.find("confirmation-title").label(), Some("退出确认"));
            for (locale, theme, title, dark) in [
                ("enUS", "fileterm-light", "Confirm Exit", false),
                ("zhCN", "fileterm-dark", "退出确认", true),
            ] {
                view.update(cx, |ws, cx| {
                    ws.set_preference(
                        serde_json::json!({
                            "locale": locale, "theme": theme, "followSystemTheme": false
                        }),
                        w,
                        cx,
                    )
                });
                w.render_frame(cx);
                assert_eq!(view.read(cx).palette.dark, dark);
                assert_eq!(w.find("confirmation-title").label(), Some(title));
                w.press("enter", cx);
                assert!(w.has_active_dialog(cx));
            }
            w.press("escape", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn exit_warns_for_hidden_connections_and_does_not_stack(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for tab in [
            serde_json::json!({"id":"bg","isBackground":true,"status":"connected"}),
            serde_json::json!({"id":"pane","paneRootTabId":"root","status":"connecting"}),
        ] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.snapshot["tabs"] = serde_json::json!([tab]);
                    assert!(ws.sessions.tabs.is_empty());
                    ws.request_close(true, w, cx);
                    ws.request_close(true, w, cx);
                });
                w.render_frame(cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.try_find("exit-connections").is_some());
                w.press("enter", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                w.press("escape", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn connection_arriving_after_exit_prompt_requires_a_visible_warning(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.request_close(true, w, cx));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("exit-connections").is_none());
            view.update(cx, |ws, _| {
                ws.sessions.snapshot["tabs"] =
                    serde_json::json!([{"id":"late","isBackground":true,"status":"connecting"}]);
            });
            w.click("ok", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(w.try_find("exit-connections").is_some());
            w.click("cancel", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn approved_exit_waits_for_checkpoint_and_removes_main_once(
        app: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(app);
        let committed = std::rc::Rc::new(std::cell::Cell::new(false));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store
                    .runtime
                    .block_on(fileterm_lib::services::transfers::ensure_loaded(
                        &ws.store.app,
                    ))
                    .unwrap();
                let flag = committed.clone();
                ws.prepare_exit_with(w, cx, move || {
                    assert!(!flag.replace(true));
                    Ok(())
                });
                assert!(!committed.get());
                ws.quit_after_editors(w, cx);
                assert!(ws.exit_task.is_some());
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(cx.windows().len(), 1);
            view.read(cx).store.runtime.block_on(async {
                for _ in 0..4 {
                    tokio::task::yield_now().await;
                }
            });
        });
        app.run_until_parked();
        app.update(|cx| assert!(cx.windows().is_empty()));
        assert!(committed.get());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn lock_and_unlock_retire_an_inflight_exit(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let state = ws
                    .store
                    .app
                    .state::<fileterm_lib::services::WorkspaceState>();
                let gate = state.transfer_lifecycle.clone();
                let guard = gate.clone().try_lock_owned().unwrap();
                ws.prepare_exit_with(w, cx, || panic!("stale update committed"));
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.store.locked = false;
                assert!(ws.exit_task.is_none());
                drop(guard);
                ws.store.runtime.block_on(async {
                    fileterm_lib::services::transfers::ensure_loaded(&ws.store.app)
                        .await
                        .unwrap();
                    tokio::task::yield_now().await;
                });
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert_eq!(cx.windows().len(), 1);
            view.update(cx, |ws, cx| {
                assert!(ws.exit_checkpoint.is_none());
                ws.request_close(true, w, cx);
                assert!(w.has_active_dialog(cx));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn checkpoint_failure_and_late_locks_leave_exit_retryable(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.exit_task = Some(gpui_kit::Task::ready(()));
                ws.finish_exit(Err("checkpoint failed".into()), false, w, cx, || {
                    panic!("committed failed checkpoint")
                });
                assert!(ws.exit_task.is_none());
                assert_eq!(ws.error.as_deref(), Some("checkpoint failed"));
                ws.exit_task = Some(gpui_kit::Task::ready(()));
                ws.store.locked = true;
                let gate = ws
                    .store
                    .app
                    .state::<fileterm_lib::services::WorkspaceState>()
                    .transfer_lifecycle
                    .clone();
                ws.finish_exit(
                    Ok(gate.clone().try_lock_owned().unwrap()),
                    false,
                    w,
                    cx,
                    || panic!("committed while locked"),
                );
                assert!(gate.try_lock().is_ok());
                assert!(ws.exit_task.is_none());
                ws.store.locked = false;
                ws.request_close(true, w, cx);
                assert!(w.has_active_dialog(cx));
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(cx.windows().len(), 1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn tray_quit_checks_each_dirty_editor_and_cancel_stops_the_chain(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                for name in ["one.txt", "two.txt"] {
                    ws.open_file_editor(None, name.into(), Ok("draft\r\n".into()), w, cx);
                }
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            for i in 0..2 {
                let child = view.read(cx).forms[i].handle.unwrap();
                child
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("file-ending", cx);
                        w.press("down", cx);
                        w.press("enter", cx);
                        assert!(
                            view.read(cx).forms[i]
                                .document()
                                .unwrap()
                                .read(cx)
                                .dirty(cx)
                        );
                        if i == 0 {
                            view.update(cx, |ws, cx| ws.close_form(w, cx));
                            assert!(w.has_active_dialog(cx));
                        }
                    })
                    .unwrap();
            }
            view.update(cx, |ws, cx| {
                ws.quit_after_editors(w, cx);
                ws.quit_after_editors(w, cx);
            });
        });
        cx.run_until_parked();
        for (count, button) in [(2, "ok"), (1, "cancel")] {
            cx.update(|_, cx| {
                assert_eq!(view.read(cx).forms.len(), count);
                let child = view.read(cx).forms[0].handle.unwrap();
                child
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        assert!(w.has_active_dialog(cx));
                        w.click(button, cx);
                    })
                    .unwrap();
            });
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            assert_eq!(cx.windows().len(), 2);
            assert!(
                view.read(cx).forms[0]
                    .document()
                    .unwrap()
                    .read(cx)
                    .dirty(cx)
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn discard_requires_an_explicit_choice(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_file_editor(None, "/draft.txt".into(), Ok("draft\r\n".into()), w, cx);
            })
        });
        cx.run_until_parked();
        let child = cx.update(|_, cx| view.read(cx).forms[0].handle.unwrap());
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("file-ending", cx);
                    w.press("down", cx);
                    w.press("enter", cx);
                    view.update(cx, |ws, cx| ws.close_form(w, cx));
                })
                .unwrap()
        });
        cx.run_until_parked();
        // Tauri initially focuses Cancel. Reopen after every keyboard dismissal.
        for key in ["enter", "space", "escape"] {
            cx.update(|_, cx| {
                child
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.find("cancel");
                        w.press(key, cx);
                    })
                    .unwrap();
            });
            cx.run_until_parked();
            cx.update(|_, cx| {
                child
                    .update(cx, |_, w, cx| {
                        assert!(!w.has_active_dialog(cx), "{key} should cancel");
                        assert!(
                            view.read(cx).forms[0]
                                .document()
                                .unwrap()
                                .read(cx)
                                .dirty(cx)
                        );
                        view.update(cx, |ws, cx| ws.close_form(w, cx));
                    })
                    .unwrap();
            });
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    assert!(w.has_active_dialog(cx));
                    w.click("ok", cx);
                })
                .unwrap()
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).forms.is_empty());
            assert_eq!(cx.windows().len(), 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn locking_cancels_discard_and_preserves_the_document(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_file_editor(None, "/test.txt".into(), Ok("initial\r\n".into()), w, cx)
            })
        });
        cx.run_until_parked();
        let child = cx.update(|w, cx| {
            let child = view.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("file-ending", cx);
                    w.press("down", cx);
                    w.press("enter", cx);
                    view.update(cx, |ws, cx| ws.close_form(w, cx));
                    assert!(w.has_active_dialog(cx));
                })
                .unwrap();
            view.update(cx, |ws, cx| {
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.focus.focus(w, cx);
            });
            child
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            child
                .update(cx, |_, w, cx| {
                    assert!(!w.has_active_dialog(cx));
                    view.update(cx, |ws, cx| ws.close_form(w, cx));
                    assert!(!w.has_active_dialog(cx));
                    assert!(view.read(cx).blocking_form(cx).is_some());
                })
                .unwrap()
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            use gpui_kit::Focusable;
            let ws = view.read(cx);
            assert!(ws.store.locked);
            assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
            assert_eq!(cx.windows().len(), 2);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn late_document_change_cannot_turn_review_into_exit(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_file_editor(None, "/late.txt".into(), Ok("draft\r\n".into()), w, cx);
            });
        });
        cx.run_until_parked();
        let child = cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.request_close(true, w, cx));
            view.read(cx).forms[0].handle.unwrap()
        });
        cx.run_until_parked();
        for dirty in [true, false] {
            cx.update(|_, cx| {
                child
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        if dirty {
                            w.click("file-ending", cx);
                            w.press("down", cx);
                            w.press("enter", cx);
                        } else {
                            w.press(
                                if cfg!(target_os = "macos") {
                                    "cmd-z"
                                } else {
                                    "ctrl-z"
                                },
                                cx,
                            );
                        }
                    })
                    .unwrap();
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert_eq!(view.read(cx).blocking_form(cx).is_some(), dirty);
                w.render_frame(cx);
                assert_eq!(w.try_find("exit-pending").is_some(), dirty);
                if !dirty {
                    w.click("ok", cx);
                }
            });
        }
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert_eq!(cx.windows().len(), 2);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn reviewing_dirty_document_never_quits(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.open_file_editor(None, "/test.txt".into(), Ok("initial\r\n".into()), w, cx)
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let child = view.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("file-ending", cx);
                    w.press("down", cx);
                    w.press("enter", cx);
                })
                .unwrap();
            view.update(cx, |ws, cx| {
                assert!(ws.blocking_form(cx).is_some());
                ws.request_close(true, w, cx);
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("exit-pending").is_some());
            w.click("ok", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert!(view.read(cx).blocking_form(cx).is_some());
            assert_eq!(cx.windows().len(), 2);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
