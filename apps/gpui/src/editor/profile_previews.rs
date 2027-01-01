pub(crate) mod auth;
use super::*;
use gpui_kit::{AnyWindowHandle, App, Entity, HeadlessAppContext, test::TestWindowExt};

pub(crate) fn capture(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    editor: AnyWindowHandle,
    mut shot: impl FnMut(&str, &mut Window, &mut App),
) {
    app.update_window(editor, |_, w, _| w.activate_window())
        .unwrap();
    app.run_until_parked();
    let data: Value = serde_json::from_str(include_str!("../visual/editor_regions.json")).unwrap();
    let (profiles, folders, original) = app.update(|cx| {
        view.update(cx, |ws, _| {
            let tags = serde_json::json!({"id":"tags","type":"ssh","tags":data["tags"]});
            (
                std::mem::replace(&mut ws.store.profiles, vec![tags]),
                std::mem::take(&mut ws.store.folders),
                ws.editor.as_ref().unwrap().form.clone(),
            )
        })
    });
    for scene in data["scenes"].as_array().unwrap() {
        let name = scene.as_str().unwrap();
        app.update_window(editor, |_, w, cx| {
            w.blur(cx);
            view.update(cx, |ws, cx| {
                let e = ws.editor.as_mut().unwrap();
                e.form = original.clone();
                if name == "profile-interface-import" {
                    e.section = "general";
                    e.form["sshNetworkInterface"] = data["binding"].clone();
                }
                if name.starts_with("profile-jump-") {
                    e.section = "general";
                    ws.store.profiles = data["jumpHosts"].as_array().unwrap().clone();
                }
                e.form
                    .as_object_mut()
                    .unwrap()
                    .extend(data["fields"].as_object().unwrap().clone());
                e.drafts.clear();
                e.show_low_resource_help = false;
                if name.starts_with("profile-alias")
                    || matches!(
                        name,
                        "profile-sftp" | "profile-ftp" | "profile-ftp-auth" | "profile-ftps"
                    )
                {
                    // Seed discovery locally so the preview never reads ~/.ssh/config.
                    e.change("protocol", "ssh-config".into());
                    e.endpoints = data["aliases"].as_array().unwrap().clone();
                    e.endpoint_version = "fixture".into();
                }
                e.revision = storage::new_id("draft");
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
        })
        .unwrap();
        app.run_until_parked();
        let mut step = |action: fn(&mut Window, &mut App)| {
            app.update_window(editor, |_, w, cx| {
                w.render_frame(cx);
                action(w, cx);
            })
            .unwrap();
            app.run_until_parked();
        };
        match name {
            "profile-ssh" | "profile-alias" => {}
            "profile-interface-import" => {
                step(|w, cx| w.click("editor-section-network", cx));
                step(|w, _| {
                    w.find("editor-select-adapterId");
                    assert!(w.try_find("editor-adapter-refresh").is_none());
                });
            }
            "profile-jump-route" | "profile-jump-full" => {
                step(|w, cx| w.click("editor-section-network", cx));
                step(|w, cx| w.click("editor-route-jump", cx));
                step(|w, cx| w.click("editor-select-jump0", cx));
                step(|w, cx| w.click(("dropdown-option", 2usize), cx));
                step(|w, cx| w.click("editor-add-jump", cx));
                step(|w, cx| w.click("editor-select-jump1", cx));
                step(|w, cx| {
                    assert!(w.try_find(("dropdown-option", 2usize)).is_none());
                    w.click(("dropdown-option", 1usize), cx);
                });
                step(|w, cx| w.click("jump-up-1", cx));
                if name == "profile-jump-full" {
                    step(|w, cx| w.click("editor-add-jump", cx));
                }
                step(|w, cx| w.blur(cx));
            }
            "profile-tags" | "profile-tagged" => {
                step(|w, cx| w.click("editor-tags-shell", cx));
                step(|w, cx| w.input("pro", cx));
                step(|w, cx| w.press("down", cx));
                step(|w, _| {
                    assert_eq!(w.find(("editor-tag-option", 0usize)).selected(), Some(true))
                });
                if name == "profile-tagged" {
                    step(|w, cx| w.press("enter", cx));
                    step(|w, cx| w.blur(cx));
                    step(|w, _| {
                        w.find(("editor-tag", 0usize));
                    });
                }
            }
            "profile-device" | "profile-vendor" | "profile-auto" => {
                step(|w, cx| w.click("editor-target-network-device", cx));
                if name != "profile-device" {
                    step(|w, cx| w.click("editor-select-networkDeviceVendor", cx));
                    step(|w, cx| w.click(("dropdown-option", 2usize), cx));
                    if name == "profile-auto" {
                        step(|w, cx| w.click("editor-target-auto", cx));
                    }
                }
            }
            "profile-low" => {
                step(|w, cx| w.click("lowResource", cx));
                step(|w, cx| w.click("editor-low-resource-help", cx));
            }
            "profile-paths" => {
                step(|w, cx| w.click("followShellCwd", cx));
                step(|w, cx| crate::visual::region_previews::scroll(w, cx, gpui_kit::px(-164.)));
                step(|w, cx| w.click("editor-input-remotePath", cx));
                step(|w, cx| {
                    w.press("cmd-a", cx);
                    w.input("/srv/data", cx);
                });
            }
            "profile-alias-manual" => {
                step(|w, cx| w.click("editor-input-host", cx));
                step(|w, cx| {
                    w.press("cmd-a", cx);
                    w.input("  gateway  ", cx);
                });
                step(|w, cx| w.blur(cx));
                step(|w, cx| w.render_frame(cx));
            }
            "profile-alias-chosen" | "profile-alias-auth" => {
                step(|w, cx| w.click("ssh-alias-picker", cx));
                step(|w, cx| w.click(("dropdown-option", 1usize), cx));
            }
            "profile-sftp" | "profile-ftp" | "profile-ftp-auth" | "profile-ftps" => {
                step(|w, cx| w.click("editor-select-protocol", cx));
                if name == "profile-sftp" {
                    step(|w, cx| w.click(("dropdown-option", 1usize), cx));
                } else {
                    step(|w, cx| w.click(("dropdown-option", 2usize), cx));
                }
                if name == "profile-ftps" {
                    step(|w, cx| {
                        crate::visual::region_previews::scroll(w, cx, gpui_kit::px(-1600.))
                    });
                    step(|w, cx| w.click("editor-select-securityMode", cx));
                    step(|w, cx| w.click(("dropdown-option", 2usize), cx));
                    step(|w, cx| w.click("editor-select-transferMode", cx));
                    step(|w, cx| w.click(("dropdown-option", 1usize), cx));
                }
            }
            _ => panic!("unknown editor scene {name}"),
        }
        if matches!(
            name,
            "profile-alias-chosen"
                | "profile-alias-auth"
                | "profile-ftps"
                | "profile-ftp"
                | "profile-sftp"
                | "profile-ftp-auth"
                | "profile-vendor"
        ) {
            step(|w, cx| w.blur(cx));
        }
        if name == "profile-ftps" {
            app.update(|cx| {
                view.update(cx, |ws, cx| {
                    let e = ws.editor.as_mut().unwrap();
                    e.change("certificateFingerprint", "01".repeat(32).into());
                    e.change("host", "mirror.example".into());
                    e.revision = storage::new_id("draft");
                    cx.notify();
                });
            });
            app.run_until_parked();
        }
        app.update(|cx| {
            let e = view.read(cx).editor.as_ref().unwrap();
            match name {
                "profile-jump-route" => assert_eq!(
                    e.payload(false).unwrap()["jumpProfileIds"],
                    serde_json::json!(["edge", "relay"])
                ),
                "profile-jump-full" => {
                    assert_eq!(
                        e.form["jumpProfileIds"],
                        serde_json::json!(["edge", "relay", ""])
                    );
                    assert!(e.payload(false).is_err());
                }
                "profile-low" => assert!(e.show_low_resource_help && e.low_resource()),
                "profile-vendor" | "profile-auto" => {
                    assert_eq!(e.form["networkDeviceVendor"], "cisco")
                }
                "profile-paths" => assert_eq!(e.form["remotePath"], "/srv/data"),
                "profile-alias-manual" => assert_eq!(e.form["host"], "gateway"),
                "profile-alias-chosen" | "profile-alias-auth" => assert_eq!(e.form["host"], "demo"),
                "profile-ftps" => {
                    assert_eq!(e.form["securityMode"], "implicit");
                    assert_eq!(e.form["port"], 990);
                    assert_eq!(e.form["transferMode"], "active");
                    assert_eq!(e.form["certificateFingerprint"], "01".repeat(32));
                }
                "profile-ftp-auth" => assert_eq!(e.form["securityMode"], "none"),
                "profile-ftp" | "profile-sftp" => assert_eq!(e.form["type"], &name[8..]),
                _ => {}
            }
        });
        app.advance_clock(Duration::from_millis(300));
        app.update_window(editor, |_, w, cx| shot(name, w, cx))
            .unwrap();
    }
    app.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles = profiles;
            ws.store.folders = folders;
            let e = ws.editor.as_mut().unwrap();
            e.form = original;
            e.section = "general";
            e.drafts.clear();
            e.endpoints.clear();
            e.endpoint_version.clear();
            cx.notify();
        })
    });
}
