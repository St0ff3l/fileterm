use super::*;
use crate::visual::region_previews::scroll;
use gpui_kit::{px, size};

pub(crate) fn capture(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    editor: AnyWindowHandle,
    mut shot: impl FnMut(&str, &mut Window, &mut App),
) {
    let data: Value = serde_json::from_str(include_str!("../../visual/auth_regions.json")).unwrap();
    let (profiles, original) = app.update(|cx| {
        view.update(cx, |ws, _| {
            (
                std::mem::take(&mut ws.store.profiles),
                ws.editor.as_ref().unwrap().form.clone(),
            )
        })
    });
    for scene in data["scenes"].as_array().unwrap() {
        let name = scene.as_str().unwrap();
        let kind = name.split('-').nth(1).unwrap();
        let state = name.rsplit('-').next().unwrap();
        let mut profile = data["base"].clone();
        profile["type"] = kind.into();
        profile
            .as_object_mut()
            .unwrap()
            .extend(data[kind].as_object().unwrap().clone());
        let bounds = if state == "narrow" {
            size(px(660.), px(680.))
        } else {
            crate::editor_window::EDITOR_SIZE
        };
        app.update_window(editor, |_, w, _| w.resize(bounds))
            .unwrap();
        app.simulate_window_scale_factor_change(editor, 1.25);
        app.run_until_parked();
        app.update_window(editor, |_, w, cx| {
            w.blur(cx);
            view.update(cx, |ws, cx| {
                let e = ws.editor.as_mut().unwrap();
                e.form = saved_form(&profile, &e.defaults);
                e.editing = Some(("preview".into(), kind.into()));
                e.section = "general";
                e.feedback = None;
                e.pin_clearing = false;
                e.revision = storage::new_id("draft");
                ws.store.profiles = vec![profile];
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            scroll(w, cx, px(1800.));
        })
        .unwrap();
        app.run_until_parked();
        let mut step = |action: &dyn Fn(&mut Window, &mut App)| {
            app.update_window(editor, |_, w, cx| {
                w.render_frame(cx);
                action(w, cx);
            })
            .unwrap();
            app.run_until_parked();
        };
        let advanced = kind == "rdp" && !matches!(state, "general" | "clear");
        if advanced {
            step(&|w, cx| w.click("editor-section-advanced", cx));
            if state != "pin" {
                step(&|w, cx| w.click("forget-fingerprint", cx));
                if state != "reset" {
                    let index = match state {
                        "nla" => 1usize,
                        "tls" => 2,
                        "prompt" => 3,
                        "standard" | "login" => 4,
                        _ => panic!("Unknown RDP mode {name}"),
                    };
                    step(&|w, cx| w.click("editor-select-rdpMode", cx));
                    step(&|w, cx| w.click(("dropdown-option", index), cx));
                    if matches!(state, "prompt" | "login") {
                        step(&|w, cx| w.click("editor-section-general", cx));
                    }
                }
            }
        }
        if !advanced || state == "prompt" {
            step(&|w, cx| scroll(w, cx, px(-1800.)));
        }
        if kind == "ssh" && matches!(state, "clear" | "undo" | "reveal") {
            step(&|w, cx| {
                let y = w.find("editor-input-password").bounds().top();
                scroll(w, cx, px(170.) - y);
            });
        }
        match state {
            "reset" if kind == "sftp" => step(&|w, cx| w.click("verify-host-again", cx)),
            "reset" | "busy" if kind == "ssh" => {
                // Keep the gallery side-effect free. The persistence test clicks
                // the same action against a real, isolated profile store.
                step(&|_, cx| {
                    view.update(cx, |ws, cx| {
                        let e = ws.editor.as_mut().unwrap();
                        e.form["trustedHostFingerprint"] = "".into();
                        e.pin_clearing = state == "busy";
                        cx.notify();
                    })
                });
            }
            "clear" | "undo" | "otp" => {
                let id = if state == "otp" {
                    "clear-otpSecret"
                } else {
                    "clear-password"
                };
                step(&|w, cx| w.click(id, cx));
                if state == "undo" {
                    step(&|w, cx| w.click(id, cx));
                }
            }
            "reveal" => {
                step(&|w, cx| w.click("editor-input-password", cx));
                step(&|w, cx| w.input("example-only", cx));
                step(&|w, cx| w.click("editor-eye-password", cx));
            }
            "clipboard" => step(&|w, cx| w.click("desktopClipboard", cx)),
            _ => {}
        }
        if state != "reveal" {
            step(&|w, cx| w.blur(cx));
        }
        if state == "hover" {
            step(&|w, cx| w.hover("verify-host-again", cx));
        }
        app.advance_clock(Duration::from_millis(300));
        app.update_window(editor, |_, w, cx| {
            w.render_frame(cx);
            let ws = view.read(cx);
            let e = ws.editor.as_ref().unwrap();
            match state {
                "pin" | "narrow" | "hover" => assert!(e.pin(&ws.store.profiles).is_some()),
                "reset" | "busy" => assert!(e.pin(&ws.store.profiles).is_none()),
                "login" | "standard" => assert_eq!(e.form["rdpStandardSecurity"], true),
                "clear" => assert_eq!(e.form.get("password"), Some(&Value::Null)),
                "undo" => assert_eq!(e.form["password"], ""),
                "otp" => assert_eq!(e.form.get("otpSecret"), Some(&Value::Null)),
                "reveal" => assert_eq!(e.form["password"], "example-only"),
                "clipboard" => assert_eq!(e.form["desktopClipboard"], true),
                "prompt" => assert_eq!(e.form["rdpPromptForLogin"], true),
                "tls" | "nla" => assert_eq!(super::super::options::rdp_mode(&e.form), state),
                _ => {}
            }
            shot(name, w, cx);
        })
        .unwrap();
    }
    app.update_window(editor, |_, w, cx| {
        w.blur(cx);
        view.update(cx, |ws, cx| {
            ws.store.profiles = profiles;
            let e = ws.editor.as_mut().unwrap();
            e.form = original;
            e.editing = None;
            e.section = "general";
            e.pin_clearing = false;
            e.revision = storage::new_id("draft");
            cx.notify();
        });
        w.render_frame(cx);
        scroll(w, cx, px(1800.));
    })
    .unwrap();
}
