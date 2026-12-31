mod custom;
mod server;
mod workspace;
use super::*;
use gpui_kit::InputEvent;
use gpui_kit::component::WindowExt;
use std::time::Duration;

#[test]
#[ignore = "requires Windows GPUI renderer, writes isolated native dialog previews"]
fn dialog_previews() {
    let (store, root) = fixture();
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.run(move |cx| {
        let mut options = crate::initialize(cx, &store);
        cx.set_global(PreviewDialogs);
        options.show = false;
        options.focus = false;
        let opening = gpui_kit::open_window(options, cx, move |w, cx| {
            cx.new(|cx| Workspace::new(store, w, cx))
        });
        cx.spawn(async move |cx| {
            let (window, view) = opening.await.unwrap();
            let settle = Duration::from_millis(265);
            window
                .update(cx, |_, w, _| w.resize(size(px(1200.), px(780.))))
                .unwrap();
            {
                let variant = std::env::var("FILETERM_PREVIEW_VARIANT").unwrap_or_else(|_| "dark".into());
                let variant = variant.as_str();
                assert!(matches!(
                    variant,
                    "dark" | "light" | "dark-classic" | "light-classic"
                ));
                let custom_only = std::env::var_os("FILETERM_CUSTOM_PREVIEWS_ONLY").is_some();
                let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(if custom_only { "target/custom-previews" } else { "target/dialog-previews" })
                    .join(variant);
                std::fs::create_dir_all(&dir).unwrap();
                let mut recorded=std::collections::HashSet::new();
                let mut shot = |name: &str, w: &mut Window, cx: &mut App| {
                    assert!(recorded.insert(name.to_owned()), "duplicate preview {name}");
                    eprintln!("{variant}/{name}");
                    w.render_frame(cx);
                    let img = w.render_to_image().unwrap();
                    assert!(img.width() > 300 && img.height() > 150);
                    let file = dir.join(format!("{name}.png"));
                    let region = if w.has_active_dialog(cx) {
                        Some("surface")
                    } else {
                        match name {
                            "ssh-login" | "ssh-keyboard" | "key-passphrase" | "host-verification"
                            | "host-changed" => Some("interaction-card"),
                            "mcp-approval" => Some("approval-card"),
                            id if id.starts_with("tools-") => Some("host-tools-wing"),
                            id if id.starts_with("session-") => Some("session-file-region"),
                            "ai-composer" | "copilot-chat" | "copilot-history" => Some("copilot-panel"),
                            "network-toolbar" | "network-toolbar-hover" => Some("network-toolbar"),
                            _ => None,
                        }
                    };
                    if let Some(id) = region {
                        let bounds = w.find(id).bounds();
                        let pixel = |n| (f32::from(n) * w.scale_factor()).round() as u32;
                        let (x, y) = (pixel(bounds.left()), pixel(bounds.top()));
                        let (right, bottom) = (
                            pixel(bounds.right()).min(img.width()),
                            pixel(bounds.bottom()).min(img.height()),
                        );
                        assert!(right > x + 240 && bottom > y + 24, "{name} {bounds:?}");
                        // A filled header can cover just the top corners despite the container radius.
                        if matches!(name, "ssh-login" | "smb-shares" | "key-import" | "runtime-tunnel" | "bookmarks" | "batch-command" | "mcp-approval") {
                            let near = pixel(px(2.));
                            let inside = pixel(px(10.));
                            for (outer_x, inner_x) in [(x+near, x+inside), (right-1-near, right-1-inside)] {
                                for (outer_y, inner_y) in [(y+near, y+inside), (bottom-1-near, bottom-1-inside)] {
                                    assert_ne!(img.get_pixel(outer_x,outer_y),img.get_pixel(inner_x,inner_y),
                                        "{name} filled corner ({outer_x},{outer_y})");
                                }
                            }
                        }
                        image::imageops::crop_imm(&img, x, y, right - x, bottom - y)
                            .to_image()
                            .save(file)
                            .unwrap();
                    } else {
                        if name.starts_with("server-") {
                            let top=(w.scale_factor()*64.).round() as u32;
                            image::imageops::crop_imm(&img,0,top,img.width(),img.height()-top).to_image().save(file).unwrap();
                        } else if name.starts_with("workspace-") {
                            workspace::save_region(name, &img, &file, w);
                        } else {img.save(file).unwrap();}
                    }
                };
                window.update(cx,|_,w,cx|view.update(cx,|s,cx|{
                            s.navigate(Page::Connections,cx);
                            s.set_preference(json!({"locale":"zhCN","followSystemTheme":false,"theme":if variant.starts_with("dark"){"fileterm-dark"}else{"fileterm-light"},"pillButtons":!variant.ends_with("classic")}),w,cx);
                        })).unwrap();
                cx.background_executor().timer(settle).await;
                if std::env::var_os("FILETERM_COPILOT_PREVIEWS_ONLY").is_some() {
                    window.update(cx, |_, w, cx| {
                        w.resize(size(px(1280.), px(808.)));
                        connected_workspace(&view, w, cx);
                    }).unwrap();
                    cx.background_executor().timer(settle).await;
                    window.update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("material-auto_awesome", cx);
                    }).unwrap();
                    cx.background_executor().timer(settle).await;
                    window.update(cx, |_, w, cx| {
                        Workspace::preview_composer(&view, cx);
                        w.render_frame(cx);
                        w.find("chat-model");
                        shot("ai-composer", w, cx);
                        Workspace::preview_conversation(&view, false, cx);
                        w.render_frame(cx);
                        shot("copilot-chat", w, cx);
                    }).unwrap();
                    assert_eq!(recorded.len(), 2);
                } else if custom_only {
                    custom::record(window,&view,cx,&mut shot).await;
                    assert_eq!(recorded.len(), 17);
                } else {
                let sync_only=std::env::var_os("FILETERM_SYNC_PREVIEWS_ONLY").is_some();
                let regions_only=std::env::var_os("FILETERM_WORKSPACE_PREVIEWS_ONLY").is_some();
                let server_only=std::env::var_os("FILETERM_SERVER_PREVIEWS_ONLY").is_some();
                let host_only=std::env::var_os("FILETERM_HOST_TOOLS_PREVIEWS_ONLY").is_some();
                if !server_only && !regions_only && !host_only {
                for (kind, name, preview_size) in [
                    ("proxy-form", "proxy-profile", None),
                    ("tunnel-form", "tunnel-profile", None),
                    ("command-form", "command-editor", None),
                    ("connection-manager", "connection-manager", Some((1040., 680.))),
                    ("command-manager", "command-manager", Some((1040., 680.))),
                    ("settings", "settings", Some((1040., 680.))),
                    ("file-editor", "file-editor", Some((1164., 764.))),
                    ("editor", "connection-editor", None),
                ] {
                    if sync_only && kind != "settings" { continue; }
                    window
                        .update(cx, |_, w, cx| {
                            view.update(cx, |s, cx| match kind {
                                "editor" => s.edit_profile(None, false, w, cx),
                                "settings" => {s.set_preference(json!({"autoCheckUpdates":true,"updateChannel":"beta","localTerminalShells":{"win32":"pwsh.exe"}}),w,cx); s.open_settings_window(w, cx)},
                                "connection-manager" => s.open_manager_window(Page::Connections, w, cx),
                                "command-manager" => s.open_manager_window(Page::Commands, w, cx),
                                "command-form" => {
                                    s.commands.folders.push(json!({"id":"ops","name":"Operations"}));
                                    s.open_command_form(Some(json!({
                                        "name":"Restart service","parentId":"ops",
                                        "description":"Restart a system service on the remote host.",
                                        "command":"sudo systemctl restart [p#1]"
                                    })),w,cx);
                                }
                                "file-editor" => s.open_file_editor(
                                    None,
                                    "app.yaml".into(),
                                    Ok("server:\n  host: 0.0.0.0\n  port: 8080\n\nlogging:\n  level: info\n".into()),
                                    w,
                                    cx,
                                ),
                                _ => {
                                    s.navigate(Page::Proxies, cx);
                                    s.add_library_item(kind == "tunnel-form", w, cx);
                                }
                            })
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    let child = cx
                        .update(|cx| {
                            let s = view.read(cx);
                            if kind == "editor" {
                                s.editor_window
                            } else {
                                s.forms
                                    .iter()
                                    .find(|f| f.kind == kind)
                                    .and_then(|f| f.handle)
                            }
                        })
                        .unwrap_or_else(|| panic!("missing {kind}"));
                    // Hidden Windows previews need an explicit viewport before the first capture.
                    let viewport = preview_size.map(|(x, y)| size(px(x), px(y)))
                        .unwrap_or(crate::editor_window::EDITOR_SIZE);
                    child.update(cx, |_, w, _| w.resize(viewport)).unwrap();
                    cx.background_executor().timer(settle).await;
                    if !sync_only {
                        child.update(cx, |_, w, cx| shot(name, w, cx)).unwrap();
                    }
                    if kind == "settings" {
                        for tab in ["terminal", "security", "ai", "sync", "updates", "agent"] {
                            if sync_only && tab != "sync" { continue; }
                            child
                                .update(cx, |_, w, cx| {
                                    w.click(format!("settings-{tab}"), cx);
                                    if tab == "sync" {
                                        view.update(cx, |ws, cx| {
                                            ws.preview_sync_config();
                                            cx.notify();
                                        });
                                    }
                                    if matches!(tab,"terminal"|"security"){
                                        view.update(cx,|s,cx|{s.settings.preview_tab(tab,&server::fixture_data());cx.notify();});
                                    }
                                })
                                .unwrap();
                            cx.background_executor().timer(settle).await;
                            child
                                .update(cx, |_, w, cx| {
                                    if tab == "updates" {
                                        w.render_frame(cx);
                                        view.update(cx, |s, cx| s.load_update_fixture(cx));
                                    }
                                    if tab == "ai" {
                                        view.update(cx, |s, cx| s.load_empty_provider_fixture(cx));
                                    }
                                    w.render_frame(cx);
                                    if tab == "sync" {
                                        assert!(w.try_find("cancel-sync").is_none());
                                    }
                                    if tab == "agent" {
                                        crate::settings::agent::previews::capture(&view, w, cx, &mut shot);
                                    } else if !matches!(tab,"terminal"|"sync") {
                                        shot(&format!("settings-{tab}"), w, cx);
                                    }
                                    if matches!(tab, "terminal" | "security" | "ai" | "sync") {
                                        w.dispatch_event(
                                            gpui_kit::ScrollEvent {
                                                position: gpui_kit::point(px(570.), px(312.)),
                                                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                                                    px(0.),
                                                    px(-4000.),
                                                )),
                                                ..Default::default()
                                            }
                                            .to_platform_input(),
                                            cx,
                                        );
                                    }
                                })
                                .unwrap();
                            if matches!(tab, "terminal" | "security" | "ai" | "sync") {
                                cx.background_executor().timer(settle).await;
                                child
                                    .update(cx, |_, w, cx| {
                                        shot(
                                            if tab == "terminal" {
                                                "settings-local-terminal"
                                            } else if tab == "sync" {
                                                "settings-sync"
                                            } else if tab == "ai" {
                                                "settings-ai-actions"
                                            } else {
                                                "settings-security-actions"
                                            },
                                            w,
                                            cx,
                                        )
                                    })
                                    .unwrap();
                            }
                        }
                    }
                    if kind == "editor" {
                        child
                            .update(cx, |_, w, cx| {
                                crate::editor::feedback::capture(&view, w, cx, &mut shot);
                                w.resize(size(px(900.), px(688.)));
                                w.click("editor-section-network", cx);
                            })
                            .unwrap();
                        cx.background_executor().timer(settle).await;
                        child
                            .update(cx, |_, w, cx| shot("connection-network", w, cx))
                            .unwrap();
                    }
                    child
                        .update(cx, |_, w, cx| {
                            view.update(cx, |s, cx| {
                                if kind == "editor" {
                                    s.close_editor(w, cx)
                                } else {
                                    s.close_form(w, cx)
                                }
                            })
                        })
                        .unwrap();
                }
                }
                if !server_only && !regions_only && !host_only && !sync_only {
                window
                    .update(cx, |_, w, cx| {
                        view.update(cx, |s, cx| s.request_close(true, w, cx))
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        shot("close-confirm", w, cx);
                        w.hover("cancel", cx);
                        shot("close-confirm-hover", w, cx);
                        w.hover("ok", cx);
                        shot("close-confirm-danger-hover", w, cx);
                        w.click("cancel", cx);
                    })
                    .unwrap();
                for name in ["connection-import", "key-import", "key-note", "call-detail"] {
                    window.update(cx, |_, w, cx| {
                        view.update(cx, |s, cx| {
                            if name == "connection-import" {
                                s.preview_import(json!({"id":"test","items":[
                                    {"id":"1","type":"ssh","host":"server.example","port":22,"name":"Production","username":"deploy","status":"ready"},
                                    {"id":"2","type":"ssh","host":"staging.example","port":22,"conflictProfileId":"staging-existing","name":"Staging","username":"deploy","status":"ready"},
                                    {"id":"3","type":"ssh","host":"legacy.example","name":"Legacy device","status":"invalid","reason":"Unsupported authentication format","unsupportedFields":["privateKeyPath"]}
                                ]}), w, cx)
                            } else {
                                s.preview_library_dialog(name, w, cx)
                            }
                        })
                    }).unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            assert!(w.has_active_dialog(cx));
                            shot(name, w, cx);
                            w.close_all_dialogs(cx);
                        })
                        .unwrap();
                }
                window.update(cx,|_,_,cx|view.update(cx,|s,cx|{
                            s.navigate(Page::Connections,cx);
                            s.update_status=json!({"state":"available","availableVersion":"3.0.0","updateMode":"release-page","isPortable":true});cx.notify();
                        })).unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("sidebar-update", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        assert!(w.has_active_dialog(cx));
                        shot("portable-update", w, cx);
                        w.click("cancel", cx);
                        view.update(cx, |s, cx| {
                            s.update_status = json!({"state":"idle","updateMode":"in-app"});
                            cx.notify();
                        });
                    })
                    .unwrap();
                for (name,data) in [
                    ("backup-password",serde_json::Value::Null),
                    ("error-dialog",serde_json::Value::Null),
                    ("sudo-password",json!({"kind":"sudo","shellUser":"deploy","host":"server.example","cwd":"/srv/app","command":"systemctl restart fileterm-agent"})),
                    ("sensitive-input",json!({"kind":"config","host":"Production · server.example","path":"/srv/config/credentials.json","field":"username、password、token","format":"JSON 对象","title":"JSON 凭据","multiline":true})),
                    ("sensitive-input-single",json!({"kind":"config","host":"Production · server.example","service":"OpenAI · API Key","fieldKind":"apiKey","title":"API Key"}))
                ] {
                    window.update(cx,|_,w,cx|view.update(cx,|s,cx|match name{
                        "backup-password"=>s.backup_setup(false,w,cx),
                        "error-dialog"=>s.error_details("The renderer could not load this view.".into(),w,cx),
                        _=>{let mut data=data;data["requestId"]=name.into();s.queue_prompt(data,w,cx);}
                    })).unwrap();
                    cx.background_executor().timer(settle).await;
                    window.update(cx,|_,w,cx|{
                        assert!(w.has_active_dialog(cx),"{name}");
                        shot(name,w,cx);
                        view.update(cx,|s,cx|s.end_prompt(name,w,cx));
                        w.close_all_dialogs(cx);
                    }).unwrap();
                }
                for (name, kind) in [
                    ("ssh-login", "credentials"),
                    ("ssh-keyboard", "keyboard-interactive"),
                    ("host-verification", "host-verification"),
                    ("host-changed", "host-verification"),
                    ("key-passphrase", "key-passphrase"),
                ] {
                    window.update(cx,|_,w,cx|view.update(cx,|s,cx|s.request_interaction(json!({
                                "requestId":name,"flowId":"test","kind":kind,"username":"deploy","host":"server.example","port":22,"connectionName":"Production","keyName":"id_ed25519","round":2,"prompts":[{"prompt":"Verification code","echo":false}],
                                "fingerprint":"SHA256:Kj8rWQ...8V0uJw","knownFingerprint":if name=="host-changed"{"SHA256:Previous...Fingerprint"}else{""}
                            }),w,cx))).unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            assert!(w.try_find("interaction-card").is_some());
                            shot(name, w, cx);
                            view.update(cx, |s, cx| s.end_interaction_flow("test", w, cx));
                        })
                        .unwrap();
                }
                window
                    .update(cx, |_, w, cx| {
                        connected_workspace(&view, w, cx);
                        view.update(cx, |s, cx| {
                            s.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                                "1".into();
                            cx.notify();
                        });
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx| {
                    let bounds = w.find("session-file-region").bounds();
                    let from = gpui_kit::point(bounds.center().x, bounds.top());
                    w.drag(from, gpui_kit::point(from.x,bounds.bottom()-px(420.)),cx);
                    w.render_frame(cx);
                }).unwrap();
                for name in ["session-files","session-commands","session-temporary","session-tunnels","session-command-list","session-tunnel-list"] {
                    window.update(cx, |_,w,cx| {
                        match name {
                            "session-commands" => w.click("file-tab-commands",cx),
                            "session-temporary" => w.click(("cmd-folder",0usize),cx),
                            "session-command-list" => {
                                // Switching to Commands reloads the isolated store before rendering.
                                w.click("file-tab-commands",cx);
                                let data: serde_json::Value = serde_json::from_str(include_str!("session_regions.json")).unwrap();
                                view.update(cx, |ws,cx| {
                                    ws.commands.folders = data["folders"].as_array().unwrap().clone();
                                    ws.commands.templates = data["templates"].as_array().unwrap().clone();
                                    ws.sessions.snapshot["previewTunnels"] = data["tunnels"].clone();
                                    cx.notify();
                                });
                                w.render_frame(cx);
                            }
                            "session-tunnels" | "session-tunnel-list" => w.click("file-tab-tunnels",cx),
                            _ => {}
                        }
                    }).unwrap();
                    cx.background_executor().timer(settle).await;
                    window.update(cx,|_,w,cx|{
                        w.render_frame(cx);
                        assert!(w.try_find("workspace-loading").is_none());
                        if name == "session-command-list" { w.find(("cmd-item",1usize)); }
                        if name == "session-tunnel-list" { w.find(("runtime-endpoint",1usize)); }
                        shot(name,w,cx);
                    }).unwrap();
                }
                window.update(cx,|_,w,cx| {
                    w.click("file-tab-files",cx);
                    w.render_frame(cx);
                }).unwrap();
                cx.background_executor().timer(settle).await;
                for name in [
                    "file-conflict",
                    "file-permissions",
                    "new-file",
                    "rename-file",
                    "delete-confirm",
                    "bookmarks",
                    "bookmarks-saved",
                    "root-access",
                    "smb-credentials",
                    "smb-shares",
                ] {
                    let _panel = window
                        .update(cx, |_, w, cx| {
                            Workspace::preview_file_dialog(&view, name, w, cx)
                        })
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            assert!(w.has_active_dialog(cx), "{name}");
                            shot(name, w, cx);
                            w.close_all_dialogs(cx);
                        })
                        .unwrap();
                }
                window
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("file-tab-tunnels", cx);
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("add-tunnel", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        assert!(w.has_active_dialog(cx));
                        shot("runtime-tunnel", w, cx);
                        w.close_all_dialogs(cx);
                    })
                    .unwrap();
                window
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        w.click("material-auto_awesome", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        Workspace::preview_composer(&view,cx);
                        w.render_frame(cx);
                        assert!(w.try_find("chat-model").is_some());
                        shot("ai-composer", w, cx);
                        w.click("close-copilot", cx);
                    })
                    .unwrap();
                window
                    .update(cx, |_, w, cx| {
                        view.update(cx, |s, cx| {
                            let mut snapshot = crate::session::monitor_fixture();
                            snapshot["workspaceRevision"] =
                                (s.sessions.snapshot["workspaceRevision"].as_u64().unwrap() + 1).into();
                            s.sessions.apply(snapshot, cx);
                            s.sessions.active = Some("terminal-demo".into());
                            cx.notify();
                        });
                        w.render_frame(cx);
                        w.click("network-rates", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        shot("network-toolbar", w, cx);
                        w.hover("socket-refresh", cx);
                        shot("network-toolbar-hover", w, cx);
                    })
                    .unwrap();
                for name in ["batch-command", "batch-history"] {
                    window
                        .update(cx, |_, w, cx| Workspace::preview_batch(&view, name, w, cx))
                        .unwrap();
                    cx.background_executor().timer(settle).await;
                    window
                        .update(cx, |_, w, cx| {
                            assert!(w.has_active_dialog(cx));
                            shot(name, w, cx);
                            w.close_all_dialogs(cx);
                        })
                        .unwrap();
                }
                window.update(cx,|_,w,cx|view.update(cx,|s,cx|{
                            s.queue_approval(json!({"source":"mcp","title":"Read production configuration","summary":"Allow this operation to read a file from the connected server?","details":"cat /srv/config/app.yaml","action":"read_file","requestId":"preview","requiresRiskAcknowledgement":true,"params":{"path":"/srv/config/app.yaml"}}),w,cx);
                        })).unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        w.click("approval-risk",cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_, w, cx| {
                        shot("mcp-approval", w, cx);
                        view.update(cx, |s, cx| {
                            s.approvals.clear();
                            cx.notify();
                        });
                    })
                    .unwrap();
                }
                if !sync_only && !server_only {workspace::record(window, &view, cx, &mut shot).await;}
                if !sync_only && !host_only {server::record(window,&view,cx,&mut shot).await;}
                assert_eq!(recorded.len(), if sync_only {1} else if host_only {18} else if server_only {8} else if regions_only {35} else {99});
                }
            }
            window
                .update(cx, |_, w, cx| {
                    w.remove_window();
                    cx.quit();
                })
                .unwrap();
        }).detach();
    });
    std::fs::remove_dir_all(root).unwrap();
}
