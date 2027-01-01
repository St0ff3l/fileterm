use crate::Workspace;
use crate::visual::region_previews::{capture, park_mouse, render_regions};
use gpui_kit::{AppContext, Context, Entity, Window, div, prelude::*, px, size};
use gpui_kit::{HeadlessAppContext, test::TestWindowExt};
use std::path::Path;
use std::time::Duration;

struct Toolbar(Entity<Workspace>, bool);
impl Render for Toolbar {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.update(cx, |ws, cx| {
            div()
                .flex()
                .flex_col()
                .size_full()
                .font(crate::ui::ui_font(&ws.store.preferences))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(20.))
                .text_color(ws.palette.text)
                .bg(ws.palette.bg)
                .when(self.1, |el| {
                    el.child(ws.desktop_view("terminal-demo", w, cx))
                })
                .when(!self.1, |el| {
                    // The host window also paints this workspace. Give the toolbar fixture
                    // its own 100% viewport before reading the scale on every render.
                    let d = ws.sessions.desktop.as_ref().unwrap();
                    d.resize.viewport.set(size(px(1024.), px(576.)));
                    if w.scale_factor() == 1.25 {
                        assert_eq!(
                            d.scale_label(&ws.sessions.desktop_settings["terminal-demo"], w)
                                .as_deref(),
                            Some("100%")
                        );
                    }
                    el.child(ws.desktop_toolbar("terminal-demo", &ws.sessions.tabs[0], w, cx))
                })
        })
    }
}

#[test]
#[ignore = "renders desktop popovers with Metal"]
fn mac_region_previews_desktop() {
    render_regions(Some(record));
}

fn record(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    for name in [
        "desktop-rdp-folders-empty",
        "desktop-rdp-folders",
        "desktop-rdp-folders-busy",
        "desktop-rdp-clipboard",
        "desktop-rdp-clipboard-files",
        "desktop-rdp-clipboard-push",
        "desktop-rdp-clipboard-download",
        "desktop-rdp-screenshot",
        "desktop-rdp-screenshot-busy",
        "desktop-vnc-readonly",
        "desktop-rdp-reconnecting",
        "desktop-rdp-status-connecting",
        "desktop-rdp-status-waiting",
        "desktop-rdp-status-stats",
        "desktop-rdp-stats-standard",
        "desktop-rdp-settings",
        "desktop-rdp-settings-standard",
        "desktop-rdp-settings-readonly",
        "desktop-rdp-settings-graphics",
        "desktop-vnc-settings",
        "desktop-rdp-audio",
        "desktop-rdp-audio-muted",
        "desktop-rdp-audio-zero",
        "desktop-rdp-status-disconnected",
        "desktop-rdp-status-retry",
        "desktop-rdp-status-display",
        "desktop-rdp-status-refused",
        "desktop-rdp-status-certificate",
    ] {
        let screenshot = name.contains("screenshot");
        let folders = name.contains("folders");
        let busy = name.ends_with("reconnecting");
        let status = name.strip_prefix("desktop-rdp-status-");
        let id = "terminal-demo";
        let stats = name.contains("stats");
        let settings = name.contains("settings");
        let audio = name.contains("audio");
        let display = status == Some("display");
        let region = app
            .open_window(
                size(px(1060.), px(if display { 680. } else { 340. })),
                |w, cx| {
                    cx.set_reduce_motion(true);
                    view.update(cx, |ws, cx| {
                        ws.desktop_fixture(if name.contains("vnc") { "vnc" } else { "rdp" }, w, cx);
                        ws.sessions.desktop.as_mut().unwrap().screenshot_busy =
                            screenshot && name.ends_with("busy");
                        if name.ends_with("-standard") {
                            ws.sessions.snapshot["sessions"][id]["rdpStandardSecurity"] =
                                true.into();
                        }
                        if status == Some("waiting") {
                            ws.store.profiles[0]["rdpMonitorLayout"] = "dual".into();
                        }
                        if let Some(state) = status {
                            ws.sessions.desktop.as_mut().unwrap().size = (0, 0);
                            ws.sessions.tabs[0]["status"] = match state {
                                "connecting" => "connecting",
                                "waiting" => "connected",
                                "disconnected" | "display" | "stats" | "retry" => "disconnected",
                                _ => "error",
                            }
                            .into();
                            let session = &mut ws.sessions.snapshot["sessions"][id];
                            session["connected"] = (state == "waiting").into();
                            session["accessHost"] = "demo.example:3389".into();
                            session["summary"] = match state {
                                "refused" => "Remote desktop connect failed: Connection refused",
                                "certificate" => "RDP certificate was not trusted",
                                _ => "Disconnected",
                            }
                            .into();
                        }
                        let o = ws.sessions.desktop_settings.get_mut(id).unwrap();
                        if name.ends_with("-push") {
                            o.pending.insert(super::toolbar::Key::Send);
                        }
                        if settings {
                            o.retina = true;
                            o.map_cmd = true;
                            o.rate = 60;
                        }
                        if audio {
                            o.volume = if name.ends_with("-zero") { 0 } else { 63 };
                            o.muted = name.ends_with("-muted");
                            ws.sessions
                                .desktop
                                .as_ref()
                                .unwrap()
                                .volume_control
                                .as_ref()
                                .unwrap()
                                .sync(o, w, cx);
                        }
                        o.connection_error = (status == Some("retry"))
                            .then(|| "Reconnect failed: Connection refused".into());
                        o.connection_busy = busy;
                        o.sync_clipboard = true;
                        o.read_only = name.ends_with("readonly");
                        let clipboard = &mut ws.sessions.desktop.as_mut().unwrap().clipboard;
                        clipboard.file_busy = name.ends_with("-files");
                        if name.ends_with("-download") {
                            clipboard.download_busy = true;
                            clipboard.preview_files =
                                [("archive.zip", 1 << 30, false), ("Projects", 0, true)]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, (name, size, is_directory))| {
                                        super::native_desktop::RemoteClipboardFile {
                                            index: i as u32,
                                            name: name.into(),
                                            size,
                                            is_directory,
                                        }
                                    })
                                    .collect();
                        }
                    });
                    let scene = cx.new(|_| Toolbar(view.clone(), status.is_some()));
                    cx.new(|cx| gpui_kit::base::Root::new(scene, w, cx))
                },
            )
            .unwrap();
        app.simulate_window_scale_factor_change(region.into(), 1.25);
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            if status == Some("waiting") {
                w.click("desktop-monitor-2", cx);
            }
            if display {
                w.click("desktop-display", cx);
            }
            if settings {
                w.click("desktop-settings", cx);
                w.render_frame(cx);
                if name.ends_with("-graphics") {
                    w.click("desktop-graphics", cx);
                }
            } else if audio {
                w.click("desktop-audio", cx);
            } else if stats {
                w.click("desktop-stats", cx);
            } else if !busy && status.is_none() {
                w.click(
                    if screenshot {
                        "desktop-screenshot"
                    } else if folders {
                        "desktop-shares"
                    } else {
                        "desktop-clipboard"
                    },
                    cx,
                );
                if folders {
                    view.update(cx, |ws, cx| {
                        let items = if name.ends_with("empty") {
                            vec![]
                        } else {
                            vec![
                                fileterm_lib::services::rdp_shared_folders::RdpSharedFolder {
                                    id: "folder".into(),
                                    name: "Projects".into(),
                                    path: "/demo/Projects".into(),
                                    short_name: "Projects".into(),
                                    read_only: true,
                                },
                            ]
                        };
                        ws.sessions.open_shares = Some((id.into(), items));
                        if name.ends_with("busy") {
                            ws.sessions.share_task = Some((
                                id.into(),
                                cx.spawn(async |_, _| std::future::pending().await),
                            ));
                        }
                        cx.notify();
                    });
                }
            }
            park_mouse(w, cx);
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(300));
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            if settings {
                w.find("desktop-settings-retina");
                if name.ends_with("-graphics") {
                    w.find("dropdown-checked");
                }
            } else if audio {
                w.find("desktop-mute");
            } else if stats {
                w.find("desktop-stats-card");
            } else if !busy && status.is_none() {
                w.find(if screenshot {
                    "desktop-screenshot-panel"
                } else if folders {
                    "desktop-share-add"
                } else {
                    "desktop-clipboard-panel"
                });
            }
            if status == Some("retry") {
                w.find("desktop-connection-error");
            }
            if let Some(state) = status {
                w.find(if matches!(state, "waiting" | "connecting") {
                    "desktop-status"
                } else {
                    "desktop-disconnected"
                });
            }
            if status == Some("waiting") {
                assert_eq!(w.find("desktop-monitor-2").selected(), Some(true));
            }
            if display {
                w.find("desktop-resolution-panel");
            }
            capture(dir, name, w, cx);
            if screenshot {
                w.click("desktop-save-png", cx);
            }
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(350));
        app.update_window(region.into(), |_, w, cx| {
            if screenshot {
                w.render_frame(cx);
                assert_eq!(
                    w.try_find("desktop-screenshot-panel").is_some(),
                    name.ends_with("busy")
                );
            }
            w.remove_window();
        })
        .unwrap();
    }
}
