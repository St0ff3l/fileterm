use super::model::{Operation, SyncState, feedback, input, provider, public, validate};
use crate::{Page, visual::open_workspace};
use fileterm_lib::commands;
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use serde_json::json;

#[test]
fn provider_defaults_and_explicit_plaintext_options_only() {
    let mut s3 = json!({"endpoint":"https://object.invalid","bucket":"example","allowInvalidCertificates":true,"remotePath":"test/backup.json","secretAccessKey":"do-not-echo"});
    assert!(!provider(&mut s3, "other"));
    assert!(provider(&mut s3, "cloudflare-r2"));
    assert_eq!(s3["region"], "auto");
    assert_eq!(s3["pathStyleAccessEnabled"], true);
    assert_eq!(s3["allowInvalidCertificates"], false);
    assert!(provider(&mut s3, "custom"));
    assert_eq!(s3["region"], "us-east-1");
    assert!(provider(&mut s3, "bitiful-s4"));
    assert_eq!(s3["region"], "cn-east-1");
    assert_eq!(s3["endpoint"], "https://s3.bitiful.net");
    assert_eq!(s3["pathStyleAccessEnabled"], false);
    let payload = input(true, &s3, |k| {
        (k == "password").then(|| "different".to_string())
    });
    assert!(payload.get("secretAccessKey").is_none() && payload.get("password").is_none());
    assert!(validate(true, &payload, false).is_ok());
    let mut dav = json!({"url":"http://dav.invalid","password":"not-read","remotePath":"workspace.json","enabled":true});
    assert!(validate(false, &dav, false).is_err());
    dav["allowInsecureTls"] = true.into();
    assert!(validate(false, &dav, false).is_ok());
    let safe = public(dav.clone()).unwrap();
    assert!(safe.get("password").is_none());
    let payload = input(false, &dav, |k| (k == "password").then(String::new));
    assert!(payload.get("password").is_none());
    dav["url"] = "https://name@dav.invalid".into();
    assert!(validate(false, &dav, false).is_err());
    dav["url"] = "https://dav.invalid".into();
    dav["remotePath"] = "dir/../test".into();
    assert!(validate(false, &dav, false).is_err());
    let summary = json!({"replaced":7,"updated":2,"sshKeysUpdated":3});
    let overwrite = feedback(Operation::ReplaceLocal, &summary, false);
    assert!(overwrite.contains("replaced 7") && overwrite.contains("updated 3"));
    assert!(feedback(Operation::MergeLocal, &summary, true).contains("更新 2"));
    for op in [Operation::MergeCloud, Operation::MergeLocal] {
        assert!(feedback(op, &json!({"targetChanged": true}), false).contains("previous target"));
    }
    let state = SyncState::default();
    assert_eq!(state.mode(false), Operation::ReplaceCloud);
    assert_eq!(state.mode(true), Operation::MergeLocal);
    let result = feedback(
        Operation::MergeLocal,
        &json!({"imported":2,"updated":3,"sshKeysImported":1,"legacyPlaintext":true,"message":"untrusted"}),
        false,
    );
    assert!(
        result.contains("added 2") && result.contains("Legacy") && !result.contains("untrusted")
    );
}

#[gpui_kit::test]
fn drafts_read_back_independently_and_backup_requires_a_current_confirmation(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1280.), gpui_kit::px(900.)));
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.page=Page::Settings;
            ws.settings.select("sync");
            let app=ws.store.app.clone();
            // Empty synthetic credentials. The setters persist local JSON only.
            commands::app_set_webdav_sync_config(app.clone(),json!({"enabled":true,"url":"https://dav.invalid","remotePath":"one.json"})).unwrap();
            commands::app_set_s3_backup_config(app,json!({"provider":"custom","enabled":false,"endpoint":"https://object.invalid","region":"us-east-1","bucket":"synthetic","remotePath":"two.json"})).unwrap();
            cx.notify();
        });
        w.render_frame(cx);
        let url=w.find("dav-url").bounds();
        let path=w.find("dav-remotePath").bounds();
        assert_eq!(url.top(),path.top());
        assert_eq!(url.left(),w.find("dav-username").bounds().left());
        assert_eq!(path.left(),w.find("dav-password").bounds().left());
        assert!(w.try_find("cancel-sync").is_none());
        let upload=w.find("upload").bounds();
        let download=w.find("download").bounds();
        assert_eq!(upload.top(),download.top());
        assert_eq!(upload.size.height,gpui_kit::px(32.));
        assert!(upload.right()<download.left());
        assert!(w.find("sync-security").bounds().size.width<upload.size.width);
        assert!(view.read(cx).sync_ready(cx));
        view.update(cx,|ws,cx|ws.sync_confirm(Operation::ReplaceCloud,w,cx));
        w.render_frame(cx);
        w.click("cancel",cx);
        assert!(!w.has_active_dialog(cx));
        view.update(cx,|ws,cx|{
            assert!(!ws.settings.pending());
            ws.settings.fields["password"].update(cx,|f,cx|f.set_value("draft-only",w,cx));
            assert!(!ws.sync_ready(cx));
            ws.start_sync(Operation::MergeLocal,w,cx);
            assert!(!ws.settings.pending());
        });
        w.render_frame(cx);
        w.click("S3",cx);
        w.render_frame(cx);
        view.update(cx,|ws,cx|{
            assert_eq!(ws.sync_input(cx)["remotePath"],"two.json");
            assert!(ws.sync_input(cx).get("password").is_none());
            ws.choose_s3_provider("cloudflare-r2",cx);
            assert_eq!(ws.sync_input(cx)["region"],"auto");
            ws.choose_s3_provider("bitiful-s4",cx);
            assert_eq!(ws.sync_input(cx)["endpoint"],"https://s3.bitiful.net");
        });
        w.render_frame(cx);
        w.click("WebDAV",cx);
        w.render_frame(cx);
        view.update(cx,|ws,cx|{
            assert_eq!(ws.sync_input(cx)["password"],"draft-only");
            assert_eq!(ws.sync_input(cx)["remotePath"],"one.json");
            ws.start_sync(Operation::Test,w,cx);
            let test=ws.settings.pending["sync"];
            ws.start_sync(Operation::Save,w,cx);
            assert_eq!(ws.settings.pending["sync"],test);
            ws.sync_reply(test,false,Operation::Test,Err("401: draft-only".into()),w,cx);
            assert!(!ws.settings.feedback.as_ref().unwrap().contains("draft-only"));
            ws.start_sync(Operation::Save,w,cx);
            let save=ws.settings.pending["sync"];
            ws.sync_reply(save,false,Operation::Save,Err("BACKUP_CONFIG_CONFLICT".into()),w,cx);
            assert_eq!(ws.sync_input(cx)["password"],"draft-only");
            assert_eq!(ws.settings.feedback.as_deref(),Some(super::model::failure("BACKUP_CONFIG_CONFLICT",ws.zh)));
            ws.start_sync(Operation::Save,w,cx);
            let save=ws.settings.pending["sync"];
            let echo=ws.sync_input(cx);
            ws.sync_reply(save,false,Operation::Save,Ok(echo),w,cx);
            assert!(!ws.settings.fields.contains_key("password"));
            assert!(ws.settings.draft.get("password").is_none());
            assert!(ws.sync_ready(cx));
            ws.start_sync(Operation::MergeCloud,w,cx);
            assert!(!ws.settings.pending());
            ws.start_sync(Operation::ReplaceCloud,w,cx);
            let live=ws.settings.pending["sync"];
            ws.sync_reply(test,false,Operation::Test,Ok(json!({})),w,cx);
            assert_eq!(ws.settings.pending["sync"],live);
            ws.sync_reply(live,false,Operation::ReplaceCloud,Err("SECURITY_BACKUP_PASSWORD_REQUIRED".into()),w,cx);
            assert_eq!(ws.settings.tab,"security");
            assert!(ws.settings.focus_backup);
            assert!(ws.settings.fields.is_empty());
        });
        w.render_frame(cx);
        assert!(w.try_find("backupPassword").is_some());
        assert!(!w.has_active_dialog(cx));
        view.update(cx,|ws,cx|{
            ws.settings.select("sync");
            assert!(ws.read_sync_config());
            ws.start_sync(Operation::Test,w,cx);
            let ticket=ws.settings.pending["sync"];
            ws.settings.select("ai");
            ws.settings.feedback=Some("keep".into());
            ws.sync_reply(ticket,false,Operation::Test,Err("SECURITY_BACKUP_PASSWORD_REQUIRED".into()),w,cx);
            assert_eq!(ws.settings.tab,"ai");
            assert_eq!(ws.settings.feedback.as_deref(),Some("keep"));
            assert!(ws.settings.pending.is_empty());
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[cfg(windows)]
impl crate::Workspace {
    pub(crate) fn preview_sync_config(&mut self) {
        self.forget_sync_inputs();
        self.settings.sync.saved = json!({
            "enabled":true, "url":"https://dav.example.invalid",
            "remotePath":"fileterm-connections.json","lastSyncedAt":"2026-08-19T15:09:53Z"
        });
        self.settings.draft = self.settings.sync.saved.clone();
    }
}

#[gpui_kit::test]
fn restore_failure_retry_and_missing_password_route(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::Focusable;
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1040.), gpui_kit::px(680.)));
    for s3 in [false, true] {
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.page = Page::Settings;
                ws.settings.select("sync");
                ws.settings.sync.s3 = s3;
                let op = Operation::MergeLocal;
                let first = ws.settings.begin(op.key()).unwrap();
                ws.sync_reply(
                    first,
                    s3,
                    op,
                    Err("command error: 备份主密码无效或备份包已损坏。".into()),
                    w,
                    cx,
                );
                assert_eq!(ws.settings.tab, "sync");
                assert_eq!(
                    ws.settings.feedback.as_deref(),
                    Some(super::model::failure(
                        "备份主密码无效或备份包已损坏。",
                        ws.zh
                    ))
                );
                assert_ne!(
                    ws.settings.feedback.as_deref(),
                    Some(super::model::failure("network", ws.zh))
                );
                let retry = ws.settings.begin(op.key()).unwrap();
                ws.sync_reply(
                    first,
                    s3,
                    op,
                    Err("SECURITY_BACKUP_PASSWORD_REQUIRED".into()),
                    w,
                    cx,
                );
                assert_eq!(ws.settings.pending["sync"], retry);
                ws.sync_reply(
                    retry,
                    s3,
                    op,
                    Err("SECURITY_BACKUP_PASSWORD_REQUIRED".into()),
                    w,
                    cx,
                );
                assert_eq!(ws.settings.tab, "security");
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(
                view.read(cx).settings.fields["backupPassword"]
                    .focus_handle(cx)
                    .is_focused(w)
            );
            let field = w.find("backupPassword").bounds();
            assert!(
                field.top() > gpui_kit::px(0.) && field.bottom() <= w.viewport_size().height,
                "{field:?}"
            );
        });
    }
    crate::settings::tests::cleanup(root);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders backup password recovery with Metal"]
fn mac_backup_required_preview() {
    use gpui_kit::{px, size};
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "settings")
                .and_then(|f| f.handle)
                .unwrap()
        });
        app.update_window(child, |_, w, _| w.resize(size(px(1040.), px(680.))))
            .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.settings.select("sync");
                ws.open_backup_security(w, cx);
                let mut data: serde_json::Value =
                    serde_json::from_str(include_str!("../../visual/server_regions.json")).unwrap();
                data["security"]["hasBackupPassword"] = false.into();
                ws.settings.draft = data["security"].clone();
            });
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(std::time::Duration::from_millis(500));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            assert!(w.find("backupPassword").bounds().bottom() <= w.viewport_size().height);
            crate::visual::region_previews::capture(dir, "settings-sync-password", w, cx);
            view.update(cx, |ws, cx| {
                ws.settings.select("sync");
                ws.settings.sync.saved = json!({"enabled":true,"url":"https://dav.example.invalid","remotePath":"fileterm-connections.json"});
                ws.settings.draft = ws.settings.sync.saved.clone();
                ws.start_sync(Operation::ReplaceCloud,w,cx);
                let ticket=ws.settings.pending["sync"];
                ws.sync_reply(ticket,false,Operation::ReplaceCloud,Err("WebDAV ETag 冲突：远端文件已被其他设备修改".into()),w,cx);
                assert!(ws.settings.feedback.as_deref().unwrap().contains("WebDAV ETag 冲突"));
            });
            w.render_frame(cx);
            crate::visual::region_previews::park_mouse(w,cx);
            let reduced=cx.reduce_motion();
            cx.set_reduce_motion(true);
            w.scroll("dav-url",gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.),px(-1000.))),cx);
            crate::visual::region_previews::park_mouse(w,cx);
            w.render_frame(cx);
            assert!(w.try_find("sync-error-bubble").is_some());
            crate::visual::region_previews::capture(dir,"settings-sync-conflict",w,cx);
            w.scroll("dav-url",gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.),px(1000.))),cx);
            cx.set_reduce_motion(reduced);
            view.update(cx,|ws,cx|{
                ws.start_sync(Operation::Test,w,cx);
            });
            w.render_frame(cx);
            w.click("S3",cx);
            view.update(cx,|ws,cx|{
                assert!(ws.settings.sync.s3);
                ws.settings.sync.saved = json!({"provider":"custom","enabled":false,"remotePath":"fileterm-connections.json"});
                ws.settings.draft = ws.settings.sync.saved.clone();
                cx.notify();
            });
        }).unwrap();
        app.run_until_parked();
        app.advance_clock(std::time::Duration::from_millis(500));
        app.update_window(child, |_, w, cx| {
            crate::visual::region_previews::park_mouse(w, cx);
            crate::visual::region_previews::capture(dir, "settings-sync-s3-busy", w, cx);
            view.update(cx, |ws, cx| {
                let test = ws.settings.pending["sync"];
                ws.sync_reply(test, false, Operation::Test, Ok(json!({})), w, cx);
                assert!(ws.settings.feedback.is_none());
            });
        })
        .unwrap();
        for (name, provider) in [
            ("custom", "custom"),
            ("r2", "cloudflare-r2"),
            ("bitiful", "bitiful-s4"),
        ] {
            app.update_window(child, |_, w, cx| {
                w.render_frame(cx);
                view.update(cx, |ws, cx| {
                    if provider != "custom" {
                        ws.choose_s3_provider(provider, cx);
                    } else {
                        ws.settings.draft["allowInvalidCertificates"] = true.into();
                        cx.notify();
                    }
                });
                crate::visual::region_previews::park_mouse(w, cx);
                w.render_frame(cx);
            })
            .unwrap();
            app.run_until_parked();
            app.advance_clock(std::time::Duration::from_millis(500));
            app.update_window(child, |_, w, cx| {
                w.render_frame(cx);
                assert_eq!(
                    w.find("region").bounds().top(),
                    w.find("bucket").bounds().top()
                );
                assert_eq!(
                    w.find("object-path").bounds().top(),
                    w.find("accessKeyId").bounds().top()
                );
                assert_eq!(
                    view.read(cx).settings.draft["allowInvalidCertificates"],
                    provider == "custom"
                );
                crate::visual::region_previews::capture(
                    dir,
                    &format!("settings-sync-s3-{name}"),
                    w,
                    cx,
                );
            })
            .unwrap();
        }
    }));
}

#[gpui_kit::test]
fn pending_operations_follow_provider_across_switches(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1040.), gpui_kit::px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("sync");
            ws.settings.sync.saved =
                json!({"enabled":true,"url":"https://dav.invalid","remotePath":"a.json"});
            ws.settings.draft = ws.settings.sync.saved.clone();
            ws.settings.sync.upload_merge = true;
            ws.settings.sync.download_overwrite = true;
            ws.start_sync(Operation::MergeCloud, w, cx);
            assert_eq!(ws.settings.sync_pending_action(), Some("merge-cloud"));
        });
        w.render_frame(cx);
        w.click("S3", cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            assert!(ws.settings.sync.s3 && ws.settings.pending());
            assert!(ws.settings.sync_pending_action().is_none());
            assert!(ws.settings.feedback.is_none());
            let ticket = ws.settings.pending["sync"];
            let original = ws.settings.draft.clone();
            ws.sync_reply(
                ticket,
                false,
                Operation::MergeCloud,
                Err("412 ETag".into()),
                w,
                cx,
            );
            assert_eq!(ws.settings.draft, original);
            assert!(ws.settings.feedback.is_none());
            assert_eq!(ws.settings.sync.mode(true), Operation::ReplaceLocal);
            assert_eq!(ws.settings.sync.mode(false), Operation::MergeCloud);
            ws.settings.fields["secretAccessKey"].update(cx, |s, cx| s.set_value("unsaved", w, cx));
        });
        w.render_frame(cx);
        w.click("WebDAV", cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            assert!(ws.settings.feedback.as_deref().unwrap().contains("ETag"));
            assert!(ws.sync_input(cx).get("secretAccessKey").is_none());
            ws.start_sync(Operation::Save, w, cx);
        });
        w.render_frame(cx);
        w.click("S3", cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let save = ws.settings.pending["sync"];
            ws.sync_reply(
                save,
                false,
                Operation::Save,
                Ok(json!({"enabled":true,"url":"https://dav.invalid","remotePath":"b.json"})),
                w,
                cx,
            );
            assert_eq!(ws.sync_input(cx)["secretAccessKey"], "unsaved");
            ws.settings.switch_sync(false);
            assert_eq!(ws.sync_input(cx)["remotePath"], "b.json");
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn overwrite_confirmation_rechecks_persisted_target(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("sync");
            commands::app_set_webdav_sync_config(
                ws.store.app.clone(),
                json!({"enabled":true,"url":"https://dav.invalid","remotePath":"old.json"}),
            )
            .unwrap();
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            assert!(ws.sync_ready(cx));
            ws.sync_confirm(Operation::ReplaceCloud, w, cx);
            commands::app_set_webdav_sync_config(
                ws.store.app.clone(),
                json!({"enabled":true,"url":"https://dav.invalid","remotePath":"new.json"}),
            )
            .unwrap();
        });
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
        assert!(!w.has_active_dialog(cx));
        let ws = view.read(cx);
        assert!(!ws.settings.pending());
        assert!(ws.settings.feedback.is_some());
        assert_eq!(ws.settings.sync.saved["remotePath"], "old.json");
        assert_eq!(ws.saved_sync_config().unwrap()["remotePath"], "new.json");
    });
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn conflict_feedback_precedes_unlock_and_retry_cancel_refocuses_upload(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(1200.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("sync");
            commands::app_set_webdav_sync_config(
                ws.store.app.clone(),
                json!({"enabled":true,"url":"https://dav.invalid","remotePath":"conflict.json"}),
            )
            .unwrap();
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.start_sync(Operation::ReplaceCloud, w, cx);
            let ticket = ws.settings.pending["sync"];
            ws.present_sync_reply(
                ticket,
                false,
                Operation::ReplaceCloud,
                Err("412 ETag".into()),
                w,
                cx,
            );
            assert!(ws.settings.feedback.as_deref().unwrap().contains("ETag"));
            ws.start_sync(Operation::ReplaceCloud, w, cx);
            assert_eq!(ws.settings.pending["sync"], ticket);
            assert!(ws.settings.release(ticket));
            cx.notify();
        });
        w.render_frame(cx);
        w.click("sync-upload", cx);
        assert!(w.has_active_dialog(cx));
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        let ws = view.read(cx);
        assert!(!ws.settings.pending());
        assert!(ws.settings.sync.transfer_focus.as_ref().unwrap()[0].is_focused(w));
        assert!(ws.settings.feedback.as_deref().unwrap().contains("ETag"));
    });
    crate::settings::tests::cleanup(root);
}
