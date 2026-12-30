use super::*;
use gpui_kit::component::WindowExt;
use std::time::{Duration, Instant};

fn capture(name: &str, w: &mut Window, cx: &mut App) {
    eprintln!("capture {name}");
    w.render_frame(cx);
    #[cfg(windows)]
    {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/frames");
        std::fs::create_dir_all(&dir).unwrap();
        let image = w.render_to_image().unwrap();
        if matches!(name, "rdp" | "vnc") {
            assert!(image.pixels().filter(|p| p.0[..3] == [25, 49, 75]).count() > 10000);
        }
        if let Some(id) = name.strip_prefix("exit-").filter(|id| *id != "close") {
            let bounds = w.find(id.to_owned()).bounds();
            let at = |n| (f32::from(n) * w.scale_factor()).round() as u32;
            let expected = match id {
                "cancel" => [42, 42, 42],
                "minimize-main" => [25, 92, 185],
                "ok" => [177, 52, 52],
                _ => unreachable!(),
            };
            assert_eq!(
                image
                    .get_pixel(at(bounds.left() + px(6.)), at(bounds.center().y))
                    .0[..3],
                expected,
                "{id}"
            );
        }
        image.save(dir.join(format!("{name}.png"))).unwrap();
    }
    #[cfg(target_os = "linux")]
    linux_frames::capture(w, name);
}

#[test]
#[ignore = "isolated native session, run separately from other graphics tests"]
fn workspace_surfaces() {
    #[cfg(target_os = "linux")]
    assert_eq!(std::env::var("FILETERM_TEST_XVFB").as_deref(), Ok("1"));
    let (store, root) = fixture();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            let mut options = crate::initialize(cx, &store);
            options.show = cfg!(target_os = "linux");
            options.focus = false;
            let opening = gpui_kit::open_window(options, cx, move |w, cx| {
                cx.new(|cx| Workspace::new(store, w, cx))
            });
            cx.spawn(async move |cx| {
                let (window, view) = opening.await.unwrap();
                let settle = Duration::from_millis(650);
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        view.update(cx, |ws, cx| ws.request_close(false, w, cx))
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                #[cfg(windows)]
                window
                    .update(cx, |_, w, cx| {
                        for id in ["close", "cancel", "minimize-main", "ok"] {
                            if id != "close" {
                                w.hover(id, cx);
                            }
                            capture(&format!("exit-{id}"), w, cx);
                        }
                    })
                    .unwrap();
                #[cfg(target_os = "linux")]
                for id in ["close", "cancel", "minimize-main", "ok"] {
                    window
                        .update(cx, |_, w, cx| {
                            w.render_frame(cx);
                            if id != "close" {
                                w.hover(id, cx);
                            }
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            if id != "close" {
                                w.hover(id, cx);
                            }
                            capture(&format!("exit-{id}"), w, cx)
                        })
                        .unwrap();
                }
                window.update(cx, |_, w, cx| w.click("cancel", cx)).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx,|_,w,cx|view.update(cx,|ws,cx|ws.request_interaction(serde_json::json!({
                    "requestId":"fixture-login","kind":"credentials","username":"demo","host":"ssh.example.test","port":22,"name":"开发主机"
                }),w,cx))).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx,|_,w,cx|{
                    capture("ssh-login",w,cx);
                    w.press("escape",cx);
                }).unwrap();
                cx.background_executor().timer(settle).await;
                for kind in [
                    "connection-manager",
                    "command-manager",
                    "command-form",
                    "proxy-form",
                    "tunnel-form",
                    "file-editor",
                ] {
                    window
                        .update(cx, |_, w, cx| {
                            view.update(cx, |ws, cx| match kind {
                                "connection-manager" => {
                                    ws.open_manager_window(Page::Connections, w, cx)
                                }
                                "command-manager" => ws.open_manager_window(Page::Commands, w, cx),
                                "command-form" => ws.edit_command(None, w, cx),
                                "file-editor" => ws.open_file_editor(
                                    None,
                                    "demo.rs".into(),
                                    Ok("fn main() {\n    println!(\"你好，FileTerm\");\n}\n"
                                        .into()),
                                    w,
                                    cx,
                                ),
                                _ => {
                                    ws.navigate(Page::Proxies, cx);
                                    ws.add_library_item(kind == "tunnel-form", w, cx);
                                }
                            })
                        })
                        .unwrap();
                    let deadline = Instant::now() + Duration::from_secs(15);
                    let form = loop {
                        if let Some(handle) = cx.update(|cx| {
                            view.read(cx)
                                .forms
                                .iter()
                                .find(|form| form.kind == kind)
                                .and_then(|form| form.handle)
                        }) {
                            break handle;
                        }
                        assert!(Instant::now() < deadline, "missing {kind}");
                        cx.background_executor()
                            .timer(Duration::from_millis(30))
                            .await;
                    };
                    #[cfg(target_os = "linux")]
                    form.update(cx, |_, w, _| {
                        use x11rb::protocol::xproto::ConnectionExt;
                        let (conn, _) = x11rb::connect(None).unwrap();
                        conn.map_window(crate::window_icon::xid(w).unwrap())
                            .unwrap()
                            .check()
                            .unwrap();
                        w.refresh();
                    })
                    .unwrap();
                    cx.background_executor().timer(settle).await;
                    form.update(cx, |_, w, cx| {
                        capture(kind, w, cx);
                        view.update(cx, |ws, cx| ws.close_form(w, cx));
                    })
                    .unwrap();
                }
                view.update(cx, |ws, cx| {
                    ws.navigate(Page::Proxies, cx);
                    ws.library.routes = true;
                    cx.notify();
                });
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| capture("routes", w, cx))
                    .unwrap();
                view.update(cx, |ws, cx| ws.navigate(Page::Keys, cx));
                cx.background_executor().timer(settle).await;
                for (name, folder) in [("key-form", false), ("key-folder", true)] {
                    window
                        .update(cx, |_, w, cx| {
                            view.update(cx, |ws, cx| ws.add_library_item(folder, w, cx))
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            assert_eq!(w.has_active_dialog(cx), !folder, "{name}");
                            capture(name, w, cx);
                            if folder {
                                w.press("escape", cx);
                            } else {
                                w.close_all_dialogs(cx);
                            }
                        })
                        .unwrap();
                }
                window
                    .update(cx, |_, w, cx| connected_workspace(&view, w, cx))
                    .unwrap();
                for (name, tab) in [
                    ("ssh-files", "file-tab-files"),
                    ("ssh-commands", "file-tab-commands"),
                    ("ssh-tunnels", "file-tab-tunnels"),
                    ("sftp-menu", "file-tab-files"),
                ] {
                    window
                        .update(cx, |_, w, cx| {
                            w.click(tab, cx);
                            w.render_frame(cx);
                            if name == "ssh-commands" {
                                assert!(w.try_find("workspace-loading").is_some());
                                capture("ssh-commands-loading", w, cx);
                            }
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    if name == "sftp-menu" {
                        window
                            .update(cx, |_, w, cx| {
                                w.render_frame(cx);
                                w.right_click(("remote-item", 0usize), cx);
                            })
                            .unwrap();
                        cx.background_executor().timer(settle).await;
                    }
                    window
                        .update(cx, |_, w, cx| {
                            if name == "sftp-menu" {
                                w.render_frame(cx);
                                assert!(w.try_find("popup-menu").is_some());
                            }
                            assert!(w.try_find("workspace-loading").is_none());
                            capture(name, w, cx);
                            if name == "sftp-menu" {
                                w.press("escape", cx);
                            }
                        })
                        .unwrap();
                }
                for protocol in ["vnc", "rdp"] {
                    window
                        .update(cx, |_, w, cx| {
                            view.update(cx, |ws, cx| ws.desktop_fixture(protocol, w, cx))
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| capture(protocol, w, cx))
                        .unwrap();
                    for (button, panel) in [
                        ("desktop-display", "desktop-resolution-panel"),
                        ("desktop-type-text", "desktop-text-panel"),
                        ("desktop-clipboard", "desktop-clipboard-panel"),
                    ] {
                        window
                            .update(cx, |_, w, cx| {
                                w.render_frame(cx);
                                w.click(button, cx);
                                w.render_frame(cx);
                            })
                            .unwrap();
                        cx.background_executor().timer(settle).await;
                        window
                            .update(cx, |_, w, cx| {
                                w.render_frame(cx);
                                assert!(w.try_find(panel).is_some(), "{protocol} {panel}");
                                if button == "desktop-display" {
                                    assert!(w.try_find("desktop-retina").is_some());
                                    assert_eq!(
                                        w.try_find("match-local").is_some(),
                                        protocol == "rdp"
                                    );
                                }
                                capture(&format!("{protocol}-{button}"), w, cx);
                                w.click(button, cx);
                                w.render_frame(cx);
                                assert!(w.try_find(panel).is_none(), "still open: {panel}");
                            })
                            .unwrap();
                    }
                }
                window
                    .update(cx, |_, w, cx| {
                        w.remove_window();
                        cx.quit();
                    })
                    .unwrap();
            })
            .detach();
        });
    std::fs::remove_dir_all(root).unwrap();
}
