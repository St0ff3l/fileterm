use crate::{
    Workspace, icon, tr,
    ui::{self, unit},
};
use fileterm_lib::commands;
use gpui_kit::{
    base::A11yDisabledExt,
    component::{WindowExt, tooltip::Tooltip},
    prelude::*,
    *,
};
use serde_json::Value;
use std::time::Duration;

const RELEASES: &str = "https://github.com/St0ff3l/fileterm/releases";

#[derive(Clone, Copy)]
enum UpdateCommand {
    Check,
    Download,
    #[cfg(not(windows))]
    Install,
}

fn should_check(preferences: &Value, status: &Value) -> bool {
    preferences["autoCheckUpdates"] != false
        && matches!(status["state"].as_str(), None | Some("idle"))
}

fn channel(preferences: &Value) -> &'static str {
    if preferences["updateChannel"] == "stable" {
        "stable"
    } else {
        "beta"
    }
}

fn pending_install(status: &Value) -> bool {
    matches!(status["state"].as_str(), Some("downloading" | "downloaded"))
}

fn stale_channel(requested: &str, status: &Value) -> bool {
    !pending_install(status)
        && status["updateChannel"]
            .as_str()
            .is_some_and(|value| value != requested)
}

fn portable_target(status: &Value, requested: &str) -> Option<(String, String)> {
    (status["state"] == "available"
        && status["isPortable"] == true
        && status["updateMode"] != "in-app"
        && !stale_channel(requested, status))
    .then(|| {
        (
            release_url(status).to_owned(),
            status["availableVersion"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )
    })
}

fn watch_channel(
    ws: &Workspace,
    cx: &mut Context<Workspace>,
    mut check: impl FnMut(&Workspace, &mut Context<Workspace>) + 'static,
) {
    // Preferences change only after the shared command has saved them.
    let mut previous = channel(&ws.store.preferences);
    cx.observe_self(move |ws, cx| {
        let current = channel(&ws.store.preferences);
        if previous != current {
            previous = current;
            if !pending_install(&ws.update_status) {
                check(ws, cx);
            }
        }
    })
    .detach();
}
pub fn on_startup(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    watch_channel(ws, cx, |ws, cx| ws.run_update(UpdateCommand::Check, cx));
    ws.refresh_update_status(cx);
    cx.spawn(async move |view, cx| {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let _ = view.update(cx, |ws, cx| {
            if should_check(&ws.store.preferences, &ws.update_status) {
                ws.run_update(UpdateCommand::Check, cx);
            }
        });
    })
    .detach();
}

fn portable_note(zh: bool, version: &str, arch: &str) -> String {
    let Some(filename) = fileterm_lib::services::updates::gpui_portable_filename(version, arch)
    else {
        return tr(
            zh,
            "无法确认适用的 GPUI 便携版，请保留当前版本。",
            "No matching GPUI portable build could be identified. Keep your current version.",
        )
        .into();
    };
    if zh {
        format!(
            "请在发布页查找 {filename}。若没有此文件，请保留当前版本。退出 FileTerm 后再替换程序，并保留 config/ 文件夹。"
        )
    } else {
        format!(
            "Look for {filename} on the release page. If it is missing, keep your current version. Quit FileTerm before replacing the executable and keep the config/ folder."
        )
    }
}

fn release_url(status: &Value) -> &str {
    status["releaseUrl"]
        .as_str()
        .filter(|url| url.starts_with("https://github.com/St0ff3l/fileterm/releases/tag/"))
        .unwrap_or(RELEASES)
}

impl Workspace {
    pub(crate) fn refresh_update_status(&self, cx: &mut Context<Self>) {
        let previous = self.update_status.clone();
        let job = cx
            .background_executor()
            .spawn(commands::app_get_update_status(self.store.app.clone()));
        cx.spawn(async move |view, cx| {
            if let Ok(status) = job.await {
                let _ = view.update(cx, |ws, cx| {
                    if ws.update_status == previous && status != previous {
                        ws.update_status = status;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn run_update(&self, command: UpdateCommand, cx: &mut Context<Self>) {
        let app = self.store.app.clone();
        let requested = channel(&self.store.preferences);
        let job = self.store.runtime.spawn(async move {
            match command {
                UpdateCommand::Check => {
                    let status = commands::app_check_for_updates(app.clone()).await?;
                    // The service coalesces concurrent checks. A channel switch can
                    // join the old request, so check again after that lock is released.
                    if stale_channel(requested, &status)
                        && commands::app_get_ui_preferences(app.clone())?.update_channel
                            == requested
                    {
                        commands::app_check_for_updates(app).await?;
                    }
                    Ok(())
                }
                UpdateCommand::Download => commands::app_download_update(app).await,
                #[cfg(not(windows))]
                UpdateCommand::Install => commands::app_install_update(app).await,
            }
        });
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            if let Err(e) = result {
                let _ = view.update(cx, |ws, cx| ws.show_error(e, cx));
            }
        })
        .detach();
    }

    #[cfg(windows)]
    fn prepare_restart(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.preparing_update || w.window_handle() != self.main_window {
            return;
        }
        self.preparing_update = true;
        let app = self.store.app.clone();
        let job = self
            .store
            .runtime
            .spawn(async move { fileterm_lib::services::updates::prepare_install(&app).await });
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = view.update_in(cx, |ws, w, cx| {
                ws.preparing_update = false;
                let prepared = match result {
                    Ok(p) => p,
                    Err(e) => return ws.show_error(e, cx),
                };
                // Dropping an uncommitted helper cancels staging if the user began editing.
                if ws.store.locked || w.has_active_dialog(cx) || !ws.allow_main_close(cx) {
                    return;
                }
                ws.save_geometry(w);
                prepared.commit();
                w.remove_window();
            });
        })
        .detach();
    }

    fn open_update(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || stale_channel(channel(&self.store.preferences), &self.update_status)
        {
            return;
        }
        let status = &self.update_status;
        match status["state"].as_str() {
            Some("error") => self.run_update(UpdateCommand::Check, cx),
            Some("available") if status["updateMode"] == "in-app" => {
                self.run_update(UpdateCommand::Download, cx)
            }
            Some("downloaded") if status["updateMode"] == "in-app" => {
                if !self.allow_main_close(cx) {
                    self.show_error(
                        tr(
                            self.zh,
                            "请先处理其他窗口中未保存的更改或正在进行的操作，再重启更新。",
                            "Review unsaved changes or pending operations in the other window before restarting to update.",
                        )
                        .into(),
                        cx,
                    );
                    return;
                }
                #[cfg(windows)]
                self.prepare_restart(w, cx);
                #[cfg(not(windows))]
                self.run_update(UpdateCommand::Install, cx)
            }
            Some("available") if status["isPortable"] == true => {
                let zh = self.zh;
                let requested = channel(&self.store.preferences);
                let Some(target) = portable_target(status, requested) else {
                    return;
                };
                let owner = cx.weak_entity();
                let note = portable_note(zh, &target.1, std::env::consts::ARCH);
                w.open_alert_dialog(cx, move |dialog, w, cx| {
                    let target = target.clone();
                    let owner = owner.clone();
                    ui::confirm::action(
                        dialog,
                        cx,
                        tr(
                            zh,
                            "更新 Windows 便携版",
                            "Update the Windows portable build",
                        ),
                        Some(note.clone()),
                    )
                    .in_window(w)
                    .cancel_text(tr(zh, "取消", "Cancel"))
                    .ok_text(tr(zh, "打开下载页面", "Open download page"))
                    .on_ok(move |_, _, cx| {
                        let _ = owner.update(cx, |ws, cx| {
                            if channel(&ws.store.preferences) == requested
                                && portable_target(&ws.update_status, requested).as_ref()
                                    == Some(&target)
                            {
                                ws.open_browser(target.0.clone(), true, cx);
                            }
                        });
                        true
                    })
                });
            }
            Some("available") => self.open_browser(release_url(status).to_owned(), true, cx),
            _ => {}
        }
    }

    pub(crate) fn update_hint(
        &self,
        collapsed: bool,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let status = &self.update_status;
        let p = self.palette;
        let zh = self.zh;
        if stale_channel(channel(&self.store.preferences), status) {
            return None;
        }
        let state = status["state"].as_str()?;
        let (glyph, label, mut title, tone, border) = match state {
            "available" => (
                "material-system_update_alt",
                format!(
                    "{} v{}",
                    tr(zh, "更新", "Update"),
                    status["availableVersion"].as_str().unwrap_or("—")
                ),
                if status["updateMode"] == "in-app" {
                    tr(zh, "下载更新", "Download update")
                } else {
                    tr(zh, "打开下载页面", "Open download page")
                }
                .to_owned(),
                p.highlight,
                p.outline.opacity(0.45),
            ),
            "downloading" => {
                let progress = status["progress"].as_u64().unwrap_or(0).min(100);
                (
                    "material-downloading",
                    format!("{} {progress}%", tr(zh, "下载", "Downloading")),
                    if zh {
                        format!("正在下载更新（{progress}%）…")
                    } else {
                        format!("Downloading update ({progress}%)…")
                    },
                    p.highlight,
                    p.outline.opacity(0.45),
                )
            }
            "downloaded" => {
                let label = tr(zh, "重启并更新", "Restart and update");
                (
                    "material-restart_alt",
                    label.to_owned(),
                    label.to_owned(),
                    p.success,
                    p.success.opacity(0.55),
                )
            }
            "error" => (
                "material-error",
                tr(zh, "重试", "Retry").to_owned(),
                status["message"]
                    .as_str()
                    .unwrap_or(tr(
                        zh,
                        "检查或下载更新失败",
                        "Unable to check for or download the update",
                    ))
                    .to_owned(),
                p.danger,
                p.danger.opacity(0.55),
            ),
            _ => return None,
        };
        let accessible_title = title.clone();
        if let Some(route) = status["updateRoute"].as_str().filter(|r| !r.is_empty()) {
            title.push_str(" · ");
            title.push_str(route);
        }
        Some(
            div()
                .id("sidebar-update")
                .role(Role::Button)
                .aria_label(accessible_title)
                .flex()
                .flex_none()
                .items_center()
                .gap(unit(8.))
                .min_h(unit(32.))
                .when(collapsed, |d| {
                    d.w(unit(32.)).mx_auto().justify_center().rounded_full()
                })
                .when(!collapsed, |d| {
                    d.w_full().px(unit(10.)).py(unit(6.)).rounded(unit(4.))
                })
                .bg(tone.opacity(if state == "downloaded" { 0.11 } else { 0.1 }))
                .border_1()
                .border_color(border)
                .text_color(p.text)
                .text_size(ui::text(12.))
                .child(icon(glyph, 17., tone).size(ui::text(17.)))
                .when(!collapsed, |d| d.child(label))
                .tooltip(move |w, cx| Tooltip::new(title.clone()).build(w, cx))
                .when(state != "downloading", |d| {
                    d.focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .hover(move |d| d.border_color(p.outline).bg(p.highlight.opacity(0.17)))
                        .focus_visible(move |d| {
                            d.shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                    .spread_radius(unit(2.)),
                            ])
                        })
                        .on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.modifiers == Modifiers::default()
                                && matches!(e.keystroke.key.as_str(), "enter" | "space")
                            {
                                cx.stop_propagation();
                                if !e.is_held {
                                    ws.open_update(w, cx);
                                }
                            }
                        }))
                        .on_click(cx.listener(|ws, _, w, cx| ws.open_update(w, cx)))
                })
                .test_support()
                .a11y_disabled(state == "downloading"),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use serde_json::json;

    #[gpui_kit::test]
    fn old_channel_links_disappear_but_verified_install_remains(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
            view.update(cx,|ws,cx|{
                ws.store.preferences["updateChannel"]=json!("stable");
                ws.update_status=json!({"state":"available","updateMode":"release-page","updateChannel":"beta","isPortable":true});
                ws.open_update(w,cx);
                assert!(!w.has_active_dialog(cx));
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("sidebar-update").is_none());
            view.update(cx, |ws, cx| {
                ws.update_status = json!({"state":"error","updateChannel":"beta"});
                assert!(super::stale_channel("stable", &ws.update_status));
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("sidebar-update").is_none());
            for state in ["downloading","downloaded"]{
                view.update(cx,|ws,cx|{
                    ws.update_status=json!({"state":state,"updateMode":"in-app","updateChannel":"beta"});
                    cx.notify();
                });
                w.render_frame(cx);
                assert!(w.try_find("sidebar-update").is_some());
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn channel_switch_requests_one_check_after_save(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = calls.clone();
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.store.preferences["updateChannel"] = json!("beta");
                ws.store.preferences["autoCheckUpdates"] = json!(false);
                super::watch_channel(ws, cx, move |_, _| count.set(count.get() + 1));
            })
        });
        for (channel, state, expected) in [
            ("beta", "idle", 0),
            ("stable", "checking", 1),
            ("stable", "available", 1),
            ("beta", "downloaded", 1),
            ("beta", "idle", 1),
            ("stable", "error", 2),
        ] {
            cx.update(|_, cx| {
                view.update(cx, |ws, cx| {
                    ws.store.preferences["updateChannel"] = json!(channel);
                    ws.update_status = json!({"state":state});
                    cx.notify();
                })
            });
            cx.run_until_parked();
            assert_eq!(calls.get(), expected);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn startup_respects_preferences_and_manual_check() {
        let idle = json!({"state":"idle"});
        assert!(super::should_check(&json!({}), &idle));
        assert!(super::should_check(
            &json!({"autoCheckUpdates":true}),
            &json!(null)
        ));
        assert!(!super::should_check(
            &json!({"autoCheckUpdates":false}),
            &idle
        ));
        for state in ["checking", "available", "not-available", "error"] {
            assert!(!super::should_check(&json!({}), &json!({"state":state})));
        }
    }

    #[gpui_kit::test]
    fn startup_reads_cached_status_without_checking_and_preserves_events(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use fileterm_lib::services::workspace::WorkspaceState;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.store.preferences["autoCheckUpdates"] = json!(false);
                let state = ws.store.app.state::<WorkspaceState>();
                *state.update_status.try_write().unwrap() = Some(json!({
                    "state":"available", "updateMode":"release-page", "updateRoute":"Mirror"
                }));
                super::on_startup(ws, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).update_status["state"], "available");
            assert!(!w.find("sidebar-update").label().unwrap().contains("Mirror"));
            view.update(cx, |ws, cx| {
                ws.update_status = json!(null);
                ws.refresh_update_status(cx);
                ws.update_status = json!({"state":"error"});
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).update_status["state"], "error"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn portable_confirmation_tracks_the_offered_build() {
        let offer = json!({"state":"available","isPortable":true,"updateChannel":"stable","availableVersion":"3.0.0","updateMode":"release-page"});
        let target = super::portable_target(&offer, "stable").unwrap();
        assert!(super::portable_target(&offer, "beta").is_none());
        for (key, value) in [
            ("availableVersion", json!("3.0.1")),
            (
                "releaseUrl",
                json!("https://github.com/St0ff3l/fileterm/releases/tag/v3.0.1"),
            ),
            ("state", json!("checking")),
            ("isPortable", json!(false)),
            ("updateMode", json!("in-app")),
        ] {
            let mut changed = offer.clone();
            changed[key] = value;
            assert_ne!(
                super::portable_target(&changed, "stable").as_ref(),
                Some(&target)
            );
        }
    }

    #[test]
    fn release_links_remain_in_fileterm_releases() {
        let tag = "https://github.com/St0ff3l/fileterm/releases/tag/v3.0.0";
        assert_eq!(super::release_url(&json!({"releaseUrl":tag})), tag);
        for url in ["", "file:///tmp/example", "https://example.com/download"] {
            assert_eq!(
                super::release_url(&json!({"releaseUrl":url})),
                super::RELEASES
            );
        }
    }

    #[gpui_kit::test]
    fn web_fixture_reports_unavailable_browser(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(gpui_kit::size(gpui_kit::px(1522.), gpui_kit::px(1300.)));
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.update_status = json!({"state":"available","updateMode":"release-page"});
                cx.notify();
            })
        });
        for (button, feedback) in [
            ("sidebar-update", "release-error"),
            ("sidebar-material-star", "docs-error"),
            ("quick-docs", "docs-error"),
        ] {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click(button, cx);
                w.render_frame(cx);
                assert!(w.try_find(feedback).is_none());
            });
            for _ in 0..100 {
                cx.run_until_parked();
                if cx.update(|w, cx| {
                    w.render_frame(cx);
                    w.try_find(feedback).is_some()
                }) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            cx.update(|w, _| {
                let alert = w.find(feedback);
                let label = alert.label().unwrap();
                assert!(label.starts_with("Could not open browser: "));
                assert!(label.contains("github.com/St0ff3l/fileterm"));
                assert!(w.try_find("release-error").is_some());
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn restart_waits_for_busy_form(cx: &mut gpui_kit::TestAppContext) {
        use crate::form_window::{Content, FormTitle};
        use gpui_kit::{AppContext, Empty};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.update_status = json!({"state":"downloaded","updateMode":"in-app"});
                ws.open_form(
                    "proxy-form",
                    None,
                    FormTitle::Localized("代理", "Proxy"),
                    w,
                    cx,
                    Box::new(|_, _, cx| Content::Form {
                        footer: None,
                        body: cx.new(|_| Empty).into(),
                        busy: Box::new(|_| true),
                        save: std::rc::Rc::new(|_, _, _| {}),
                    }),
                );
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let child = view.read(cx).forms[0].handle.unwrap();
            child.update(cx, |_, w, cx| w.render_frame(cx)).unwrap();
            w.render_frame(cx);
            w.click("sidebar-update", cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.error.as_deref().unwrap().contains("before restarting"));
            assert_eq!(ws.update_status["state"], "downloaded");
            assert!(ws.blocking_form(cx).is_some());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn signed_update_events_switch_hint_and_disable_progress(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| view.update(cx, |ws, _| ws.zh = false));
        for (state, label) in [
            ("available", "Download update"),
            ("downloading", "Downloading update (62%)…"),
            ("downloaded", "Restart and update"),
        ] {
            cx.update(|_, cx| {
                view.read(cx)
                    .store
                    .app
                    .emit(
                        "app:update-status",
                        json!({
                            "state":state,"updateMode":"in-app","progress":62
                        }),
                    )
                    .unwrap()
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.find("sidebar-update").label().unwrap(), label);
                if state == "downloading" {
                    assert_eq!(w.find("sidebar-update").disabled(), Some(true));
                    w.click("sidebar-update", cx);
                    assert!(!w.has_active_dialog(cx));
                    assert_eq!(view.read(cx).update_status["state"], state);
                }
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manual_update_names_only_the_matching_gpui_build() {
        for (arch, label) in [("x86_64", "x64"), ("aarch64", "arm64")] {
            for zh in [true, false] {
                let note = super::portable_note(zh, "3.0.0-beta.1", arch);
                assert!(note.contains(&format!(
                    "FileTerm-3.0.0-beta.1-windows-{label}-gpui-portable.exe"
                )));
                assert!(note.contains("config/"));
            }
        }
        for (version, arch) in [("3.0.0", "unknown"), ("../other", "x86_64")] {
            assert!(!super::portable_note(false, version, arch).contains(".exe"));
        }
    }

    #[gpui_kit::test]
    fn portable_status_event_opens_prompt_and_cancel_keeps_hint(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_,cx|{
            view.read(cx).store.app.emit("app:update-status",json!({
                "state":"available","availableVersion":"3.0.0","updateMode":"release-page","isPortable":true
            })).unwrap();
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.find("sidebar-update").bounds().size.width > super::unit(32.));
            w.click("sidebar-update", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.collapsed = true;
                cx.notify();
            });
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert_eq!(
                w.find("sidebar-update").bounds().size.width,
                super::unit(32.)
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
