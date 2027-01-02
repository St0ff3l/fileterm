use super::{
    Action, RELEASES, progress, release,
    routes::{added, latest, remove, route_removal_description},
    status_label,
};
use fileterm_lib::services::updates::RoutePreferences;
use serde_json::json;

#[test]
fn route_inputs_validate_and_report_only_the_latest_channel_and_mode() {
    let route = "https://mirror.example.com";
    assert_eq!(route_removal_description(route, "github", false), route);
    assert!(route_removal_description(route, route, false).contains("all remaining routes"));
    assert!(route_removal_description(route, route, true).contains("其余所有线路"));
    let p = RoutePreferences::default();
    for raw in [
        "http://example.invalid",
        "https://127.0.0.1",
        "https://github.com",
        "https://x.local",
        "https://a.invalid/../b",
        "https://name@a.invalid",
        "https:///site.test",
        "https://site.test?private=1",
    ] {
        assert_eq!(added(p.clone(), raw), Err("invalid"), "{raw}");
    }
    let mut p = added(p, "https://Mirror.invalid/safe/").unwrap();
    assert_eq!(
        added(p.clone(), "https://mirror.invalid/safe"),
        Err("duplicate")
    );
    p.selected = p.custom[0].clone();
    p = remove(p, "https://mirror.invalid/safe");
    assert_eq!(p.selected, "auto");
    let preset = p.builtins[0].clone();
    p = remove(p, &preset);
    assert!(p.builtins.is_empty());
    p = added(p, &preset).unwrap();
    assert_eq!(p.builtins, [preset]);
    for i in 0..12 {
        p = added(p, &format!("https://mirror{i}.invalid")).unwrap();
    }
    assert_eq!(added(p, "https://end.invalid"), Err("limit"));
    let draft = json!({"status":{"routeReport":{"mode":"auto","checkedAt":4,"channel":"stable","routes":[]}},"manual":{"checkedAt":3,"channel":"beta","mode":"auto","routes":[]}});
    assert!(latest(&draft, "auto", &json!("beta")).is_none());
    assert!(latest(&draft, "github", &json!("stable")).is_none());
    assert_eq!(
        latest(&draft, "auto", &json!("stable")).unwrap()["checkedAt"],
        4
    );
}

#[test]
fn release_page_is_constrained_and_download_only_follows_a_check() {
    let mut s = json!({"state":"available","updateMode":"release-page","availableVersion":"v1","releaseUrl":"https://example.invalid/redirect"});
    assert!(!Action::Download.allowed(&s) && !Action::Install.allowed(&s));
    assert_eq!(release(&s), RELEASES);
    s["releaseUrl"] = format!("{RELEASES}/tag/v1.0-beta").into();
    assert!(release(&s).ends_with("v1.0-beta"));
    s["updateMode"] = "in-app".into();
    assert!(Action::Download.allowed(&s));
    s["state"] = "downloading".into();
    s["progress"] = 105.into();
    assert_eq!(progress(&s), 100.);
    assert!(status_label(&s, false, false).contains("100%"));
    assert!(!Action::Install.allowed(&s) && !Action::Check.allowed(&s));
    s["state"] = "downloaded".into();
    assert!(Action::Install.allowed(&s) && !Action::Check.allowed(&s));
}

#[gpui_kit::test]
fn snapshots_never_install_and_selection_rejects_obsolete_replies(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = crate::Page::Settings;
            ws.settings.select("updates");
            ws.store.preferences["updateChannel"] = "stable".into();
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let status = ws.settings.pending["updates"];
            assert!(
                !ws.update_status_changed(json!({"state":"available","updateChannel":"beta"}), cx)
            );
            assert!(ws.update_status_changed(
                json!({"state":"available","updateMode":"in-app","updateChannel":"stable"}),
                cx
            ));
            ws.update_reply(status, Action::Status, Ok(json!({"state":"idle"})), cx);
            assert_eq!(ws.settings.draft["status"]["state"], "available");
            ws.update_request(Action::Download, cx);
            let download = ws.settings.pending["updates"];
            ws.update_request(Action::Check, cx);
            assert_eq!(ws.settings.pending["updates"], download);
            ws.update_reply(
                download,
                Action::Download,
                Ok(json!({"state":"downloaded","updateMode":"in-app","availableVersion":"1"})),
                cx,
            );
            assert!(!ws.settings.pending());
        });
        w.render_frame(cx);
        w.click("install-update", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.click("cancel", cx);
        view.update(cx, |ws, cx| {
            assert!(!ws.settings.pending());
            ws.update_request(Action::Install, cx);
            let install = ws.settings.pending["updates"];
            ws.update_reply(install, Action::Install, Err("test".into()), cx);
            assert!(ws.settings.feedback.is_some());
            assert_eq!(ws.settings.draft["status"]["state"], "downloaded");
            ws.update_status_changed(json!({"state":"idle","updateMode":"release-page"}), cx);
            ws.change_channel("beta".into(), w, cx);
            assert_eq!(ws.store.preferences["updateChannel"], "beta");
            let check = ws.settings.pending["updates"];
            ws.settings.select("about");
            ws.update_reply(
                check,
                Action::Check,
                Ok(json!({"state":"available","updateChannel":"beta"})),
                cx,
            );
            assert!(ws.settings.draft.is_null());
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

impl crate::Workspace {
    pub(crate) fn load_update_fixture(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let ticket = self.settings.pending["updates"];
        self.update_reply(
            ticket,
            Action::Status,
            Ok(json!({"state":"idle","updateMode":"release-page"})),
            cx,
        );
        assert!(!self.update_busy());
    }
}

#[gpui_kit::test]
fn update_controls_keep_their_width_and_respect_distribution(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = crate::Page::Settings;
            ws.settings.select("updates");
            ws.store.preferences["autoCheckUpdates"] = true.into();
            ws.store.preferences["updateRoutes"] = json!(RoutePreferences::default());
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| ws.load_update_fixture(cx));
        for mode in ["in-app", "release-page"] {
            view.update(cx, |ws, cx| {
                assert!(ws.update_status_changed(json!({"state":"idle","updateMode":mode}), cx))
            });
            w.render_frame(cx);
            let checks = w.find("autoCheckUpdates").bounds();
            assert_eq!(checks.size.width, px(240.));
            assert_eq!(w.find("updateChannel").bounds().left(), checks.left());
            if mode == "in-app" {
                assert_eq!(w.find("route-selected").bounds().left(), checks.left());
            } else {
                assert!(w.try_find("route-selected").is_none());
            }
        }
        for (state, mode, release, download, check) in [
            ("not-available", "release-page", false, false, true),
            ("available", "release-page", true, false, true),
            ("available", "in-app", false, true, true),
            ("downloading", "in-app", false, false, false),
            ("downloaded", "in-app", false, false, false),
            ("idle", "release-page", false, false, true),
        ] {
            view.update(cx, |ws, cx| {
                assert!(ws.update_status_changed(json!({"state":state,"updateMode":mode}), cx))
            });
            w.render_frame(cx);
            for (id, visible) in [
                ("release-page", release),
                ("download-update", download),
                ("check-update", check),
                ("install-update", state == "downloaded"),
            ] {
                assert_eq!(w.try_find(id).is_some(), visible, "{id} for {state}/{mode}");
            }
        }
        w.click("autoCheckUpdates", cx);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("end enter");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).store.preferences["autoCheckUpdates"], false);
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn removing_an_update_route_requires_confirmation_and_preserves_cancelled_choice(
    cx: &mut gpui_kit::TestAppContext,
) {
    use super::RouteProbe;
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        cx.set_global(RouteProbe(|_| Box::pin(async { Ok(json!({})) })));
        view.update(cx, |ws, cx| {
            ws.page = crate::Page::Settings;
            ws.settings.select("updates");
            ws.store.preferences["updateRoutes"] = json!(RoutePreferences::default());
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.load_update_fixture(cx);
            ws.update_status_changed(json!({"state":"idle","updateMode":"in-app"}), cx);
        });
        w.render_frame(cx);
        w.click("remove-route-1", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.click("cancel", cx);
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(
            view.read(cx).store.preferences["updateRoutes"]["builtins"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders update route confirmation with Metal"]
fn update_route_confirmation_preview() {
    use crate::visual::region_previews::{capture, render_regions};
    use gpui_kit::{component::WindowExt, px, size, test::TestWindowExt};
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.update(|cx| cx.set_global(super::RouteProbe(|_| Box::pin(async { Ok(json!({})) }))));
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
            w.render_frame(cx);
            w.click("settings-updates", cx);
            view.update(cx, |ws, cx| {
                ws.store.preferences["updateRoutes"] = json!(RoutePreferences::default());
                ws.load_update_fixture(cx);
                ws.update_status_changed(json!({"state":"idle","updateMode":"in-app"}), cx);
            });
            w.render_frame(cx);
            w.click("remove-route-1", cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            capture(dir, "settings-update-route-remove", w, cx);
        })
        .unwrap();
    }));
}
