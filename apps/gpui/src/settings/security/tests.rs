use super::{Change, Mutation, SecuritySettings, duration, message, mutation};
use crate::{Page, visual::open_workspace};
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use serde_json::json;

fn flags() -> SecuritySettings {
    SecuritySettings {
        lock_enabled: true,
        idle_lock_minutes: 90,
        has_lock_password: true,
        has_backup_password: true,
    }
}

#[test]
fn passwords_are_separate_even_on_removal_and_timeout_changes() {
    let draft = json!(flags());
    let to_strings = |a: [&str; 3]| a.map(str::to_owned);
    let save = |kind, values| match mutation(kind, &draft, to_strings(values), false).unwrap() {
        Mutation::Save(v) => v,
        _ => panic!("save expected"),
    };
    let idle = save(Change::Master, [""; 3]);
    assert_eq!(idle.idle_lock_minutes, Some(90));
    assert!(idle.lock_password.is_none() && idle.backup_password.is_none());
    assert_eq!(duration(90, false), "1 hour 30 minutes");
    let master = save(Change::Master, ["old", "四个汉字", "四个汉字"]);
    assert_eq!(master.lock_password.as_deref(), Some("四个汉字"));
    assert!(master.backup_password.is_none());
    let backup = save(Change::Backup, ["old", "ExampleZ", "ExampleZ"]);
    assert!(backup.lock_enabled.is_none() && backup.lock_password.is_none());
    assert_eq!(backup.current_backup_password.as_deref(), Some("old"));
    let clear = save(Change::Remove, ["old", "", ""]);
    assert_eq!(clear.clear_lock_password, Some(true));
    assert_eq!(clear.idle_lock_minutes, Some(0));
    assert_eq!(clear.lock_enabled, Some(false));
    assert!(clear.clear_backup_password.is_none());
    assert!(matches!(
        mutation(Change::Reset, &draft, Default::default(), true),
        Ok(Mutation::ResetBackup)
    ));
    for (kind, values) in [
        (Change::Master, ["", "abcd", "abcd"]),
        (Change::Master, ["old", "a", "a"]),
        (Change::Master, ["old", "abcd", ""]),
        (Change::Master, ["old", "abcd", "abcc"]),
        (Change::Backup, ["old", "aaaaaaaa", "aaaaaaaa"]),
        (Change::Backup, ["old", "shortA", "shortA"]),
        (Change::Backup, ["", "ExampleZ", "ExampleZ"]),
        (Change::Remove, [""; 3]),
    ] {
        assert!(mutation(kind, &draft, to_strings(values), false).is_err());
    }
    assert!(
        mutation(
            Change::Master,
            &draft,
            ["old".into(), "🪴".repeat(2049), "🪴".repeat(2049)],
            true
        )
        .is_err()
    );
    let mut new = json!({"hasLockPassword":false,"hasBackupPassword":false,"lockEnabled":true,"idleLockMinutes":0});
    for kind in [
        Change::Master,
        Change::Remove,
        Change::Reset,
        Change::Backup,
    ] {
        assert!(mutation(kind, &new, Default::default(), true).is_err());
    }
    new["idleLockMinutes"] = json!(-1);
    assert!(mutation(Change::Master, &new, to_strings(["", "abcd", "abcd"]), true).is_err());
    assert!(!message("http://synthetic.invalid/my-field", false).contains("my-field"));
}

#[gpui_kit::test]
fn preview_cancel_dedup_and_late_password_replies(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("security");
            assert!(!ws.security_settings_changed(&json!({"hasLockPassword":false}), cx));
            let mut public = json!(flags());
            public["currentLockPassword"] = json!("unexpected");
            assert!(ws.security_settings_changed(&public, cx));
            assert_eq!(ws.settings.draft, json!(flags()));
        });
        w.render_frame(cx);
        w.click("preview-security", cx);
        w.render_frame(cx);
        assert!(w.try_find("preview-field").is_some());
        assert!(w.try_find("session-lock-card").is_some());
        assert!(w.try_find("unlock").is_none());
        w.click("preview-switch", cx);
        w.render_frame(cx);
        assert!(w.try_find("preview-field").is_none());
        w.click("preview-switch", cx);
        w.render_frame(cx);
        w.click("preview-unlock", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert!(!view.read(cx).store.locked);
        view.update(cx, |ws, cx| ws.confirm_reset(Change::Remove, w, cx));
        w.render_frame(cx);
        assert!(w.try_find("remove-current").is_some());
        w.click("cancel", cx);
        assert!(!w.has_active_dialog(cx));
        view.update(cx, |ws, cx| {
            for (name, value) in [
                ("lockPassword", "draft"),
                ("currentBackupPassword", "old"),
                ("backupPassword", "ExampleZ"),
                ("backupRepeat", "ExampleZ"),
            ] {
                ws.settings.fields[name].update(cx, |f, cx| f.set_value(value, w, cx));
            }
            ws.save_security(Change::Backup, None, cx);
            let old = ws.settings.pending["security"];
            ws.save_security(Change::Master, None, cx);
            assert_eq!(ws.settings.pending["security"], old);
            ws.security_reply(old, Change::Backup, Err("synthetic.invalid".into()), cx);
            assert!(!ws.settings.feedback.as_ref().unwrap().contains("synthetic"));
            assert_eq!(ws.settings.text("backupPassword", cx), "ExampleZ");
            ws.save_security(Change::Backup, None, cx);
            let live = ws.settings.pending["security"];
            ws.security_reply(old, Change::Backup, Ok(flags()), cx);
            assert!(ws.settings.pending());
            ws.security_reply(live, Change::Backup, Ok(flags()), cx);
            assert_eq!(ws.settings.text("backupPassword", cx), "");
            assert_eq!(ws.settings.text("lockPassword", cx), "draft");
            ws.save_security(Change::Reset, None, cx);
            let stale = ws.settings.pending["security"];
            ws.settings.select("sync");
            ws.settings.draft = json!({"bucket":"keep"});
            ws.security_reply(stale, Change::Reset, Ok(flags()), cx);
            assert_eq!(ws.settings.draft, json!({"bucket":"keep"}));
            assert!(ws.settings.feedback.is_none() && ws.settings.fields.is_empty());
            ws.settings.select("security");
            ws.settings.draft = json!(flags());
            ws.save_security(Change::Master, None, cx);
            let pending = ws.settings.pending["security"];
            ws.lock(w, cx);
            ws.security_reply(pending, Change::Master, Ok(flags()), cx);
            assert!(ws.store.locked && ws.settings.draft.is_null() && !ws.settings.pending());
            assert!(!ws.security_settings_changed(&json!(flags()), cx));
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn startup_lock_follows_unsaved_master_password(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size};
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("security");
            cx.notify();
        });
        w.render_frame(cx);
        let timeout = w.find("idle-lock").bounds();
        assert_eq!(timeout.size.width, px(180.));
        assert_eq!(
            w.find("save-security").bounds().top(),
            w.find("preview-security").bounds().top()
        );
        w.click("lockEnabled", cx);
        assert_eq!(view.read(cx).settings.draft["lockEnabled"], false);
        let input = view.read(cx).settings.fields["lockPassword"].clone();
        input.update(cx, |s, cx| s.set_value("fixture", w, cx));
        w.render_frame(cx);
        w.click("lockEnabled", cx);
        assert_eq!(view.read(cx).settings.draft["lockEnabled"], true);
        input.update(cx, |s, cx| s.set_value("", w, cx));
        w.render_frame(cx);
        w.click("cancel-lock", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).settings.draft["lockEnabled"], false);
        assert!(!view.read(cx).store.has_lock_password);
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn changing_idle_timeout_restarts_once(cx: &mut gpui_kit::TestAppContext) {
    use std::time::{Duration, Instant};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            let mut settings = flags();
            ws.apply_security_flags(&settings);
            let before = Instant::now() - Duration::from_secs(300);
            ws.last_input = before;
            ws.apply_security_flags(&settings);
            assert_eq!(ws.last_input, before);
            settings.idle_lock_minutes = 3;
            ws.apply_security_flags(&settings);
            assert!(ws.last_input > before);
            let started = ws.last_input;
            ws.apply_security_flags(&settings);
            assert_eq!(ws.last_input, started);
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn destructive_security_actions_wait_for_success_and_retry_in_place(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    for change in [Change::Remove, Change::Reset] {
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.page = Page::Settings;
                ws.settings.select("security");
                ws.settings.draft = json!(flags());
                ws.confirm_reset(change, w, cx);
            });
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        cx.update(|w, cx| {
            w.render_frame(cx);
            if change == Change::Remove {
                w.click("ok", cx);
                assert!(!view.read(cx).settings.pending());
                w.click("remove-current", cx);
                w.input("fixture", cx);
            }
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
            assert!(view.read(cx).settings.pending());
            w.press("escape", cx);
            assert!(w.has_active_dialog(cx));
            view.update(cx, |ws, cx| {
                let ticket = ws.settings.pending["security"];
                ws.security_reply(
                    ticket,
                    change,
                    Err("SECURITY_CURRENT_LOCK_PASSWORD_INVALID".into()),
                    cx,
                );
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(w.try_find("security-reset-error").is_some());
            if change == Change::Remove {
                w.click("remove-current", cx);
                w.input("2", cx);
            }
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            if change == Change::Remove {
                assert!(w.try_find("security-reset-error").is_none());
            }
            w.click("ok", cx);
            view.update(cx, |ws, cx| {
                let ticket = ws.settings.pending["security"];
                let mut next = flags();
                if change == Change::Reset {
                    next.has_backup_password = false;
                } else {
                    next.has_lock_password = false;
                    next.lock_enabled = false;
                    next.idle_lock_minutes = 0;
                }
                ws.security_reply(ticket, change, Ok(next), cx);
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!view.read(cx).settings.pending());
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders security reset confirmation states with Metal"]
fn mac_security_reset_previews() {
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        for change in [Change::Remove, Change::Reset] {
            let id = if change == Change::Remove {
                "remove"
            } else {
                "reset"
            };
            app.update_window(main, |_, w, cx| {
                cx.set_reduce_motion(true);
                view.update(cx, |ws, cx| {
                    ws.page = Page::Settings;
                    ws.settings.select("security");
                    ws.settings.draft = json!(flags());
                    ws.confirm_reset(change, w, cx);
                });
                w.render_frame(cx);
            })
            .unwrap();
            for suffix in ["", "-busy", "-failed"] {
                app.run_until_parked();
                app.advance_clock(std::time::Duration::from_millis(500));
                app.update_window(main, |_, w, cx| {
                    w.render_frame(cx);
                    let bounds = w.find("surface").bounds();
                    let px = |p: gpui_kit::Pixels| (f32::from(p) * 1.25).round() as u32;
                    let (x, y) = (px(bounds.left()), px(bounds.top()));
                    let img = w.render_to_image().unwrap();
                    image::imageops::crop_imm(
                        &img,
                        x,
                        y,
                        px(bounds.right()) - x,
                        px(bounds.bottom()) - y,
                    )
                    .to_image()
                    .save(dir.join(format!("settings-security-{id}{suffix}.png")))
                    .unwrap();
                    match suffix {
                        "" => {
                            if change == Change::Remove {
                                w.input("fixture", cx);
                            }
                        }
                        "-busy" => view.update(cx, |ws, cx| {
                            let ticket = ws.settings.pending["security"];
                            ws.security_reply(
                                ticket,
                                change,
                                Err("SECURITY_CURRENT_LOCK_PASSWORD_INVALID".into()),
                                cx,
                            );
                        }),
                        _ => {
                            assert!(w.try_find("security-reset-error").is_some());
                            w.click("cancel", cx);
                        }
                    }
                })
                .unwrap();
                if suffix.is_empty() {
                    app.run_until_parked();
                    app.update_window(main, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("ok", cx);
                    })
                    .unwrap();
                }
            }
        }
    }));
}

#[gpui_kit::test]
fn password_removal_is_ordered_with_lock(cx: &mut gpui_kit::TestAppContext) {
    use fileterm_lib::commands;
    cx.executor().allow_parking();
    for (lock_first, password) in [(true, "fixture"), (false, "wrong"), (false, "fixture")] {
        let (view, cx, root) = open_workspace(cx);
        let app = cx.update(|_, cx| view.read(cx).store.app.clone());
        let saved = commands::app_set_security_settings(
            app.clone(),
            serde_json::from_value(json!({"lockPassword":"fixture","lockEnabled":true})).unwrap(),
        )
        .unwrap();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.page = Page::Settings;
                ws.settings.select("security");
                ws.apply_security_flags(&saved);
                ws.settings.draft = json!(saved);
                let change = Change::Remove;
                let op = mutation(
                    change,
                    &ws.settings.draft,
                    [password.into(), String::new(), String::new()],
                    false,
                )
                .unwrap();
                let ticket = ws.settings.begin(change.name()).unwrap();
                ws.run_security(ticket, change, op, cx);
                if lock_first {
                    ws.lock(w, cx);
                    assert!(ws.store.locked);
                }
            });
        });
        let retained = lock_first || password == "wrong";
        if !retained {
            // The worker has committed, but the dialog is still waiting for its reply.
            crate::visual::run_until(&view, cx, std::time::Duration::from_secs(10), |_, cx| {
                let settings = &view.read(cx).settings;
                let removal = settings.removal.as_ref().unwrap();
                matches!(*removal.0.lock().unwrap(), super::RemovalState::Removed)
            });
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    assert!(ws.settings.pending());
                    ws.lock(w, cx);
                    assert!(!ws.store.locked && !ws.store.has_lock_password);
                });
            });
        }
        let start = std::time::Instant::now();
        while cx.update(|_, cx| view.read(cx).settings.pending.contains_key("security")) {
            assert!(start.elapsed().as_secs() < 10);
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(400));
        }
        assert_eq!(
            commands::app_verify_security_password(app, "fixture".into()).unwrap(),
            retained
        );
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.store.has_lock_password, retained);
                ws.lock(w, cx);
                assert_eq!(ws.store.locked, retained);
            });
        });
        crate::settings::tests::cleanup(root);
    }
}
