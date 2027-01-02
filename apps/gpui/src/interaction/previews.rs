//! Drive the same SSH login and nested key dialog as a workspace, with synthetic metadata.
use super::*;
use crate::visual::region_previews::{park_mouse, scroll};
use gpui_kit::{HeadlessAppContext, px, size, test::TestWindowExt};

struct Login(Entity<Workspace>);
impl Render for Login {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.update(cx, |ws, cx| {
            div()
                .size_full()
                .font(crate::ui::ui_font(&ws.store.preferences))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(20.))
                .bg(ws.palette.bg)
                .when(ws.active_prompt(w.window_handle()).is_some(), |d| {
                    d.child(ws.interaction(w, cx))
                })
        })
    }
}

pub(crate) fn capture(
    app: &mut HeadlessAppContext,
    view: &Entity<Workspace>,
    mut shot: impl FnMut(&str, &mut Window, &mut App),
) {
    let data: Value = serde_json::from_str(include_str!("../visual/login_regions.json")).unwrap();
    for scene in data["scenes"].as_array().unwrap() {
        let name = scene.as_str().unwrap();
        let state = name.strip_prefix("ssh-login-").unwrap_or("");
        let mut request = data["request"].clone();
        if let Some(extra) = data["overrides"][state].as_object() {
            request.as_object_mut().unwrap().extend(extra.clone());
        }
        let bounds = if state == "narrow" {
            size(px(400.), px(480.))
        } else {
            size(px(704.), px(880.))
        };
        let region = app
            .open_window(bounds, |w, cx| {
                let login = cx.new(|cx| {
                    cx.observe(view, |_, _, cx| cx.notify()).detach();
                    Login(view.clone())
                });
                cx.new(|cx| gpui_kit::base::Root::new(login, w, cx))
            })
            .unwrap();
        app.simulate_window_scale_factor_change(region.into(), 1.25);
        app.update_window(region.into(), |_, w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.request_interaction(request, w, cx);
                if state == "busy" {
                    ws.interactions.front_mut().unwrap().busy = true;
                    w.blur(cx);
                }
            });
        })
        .unwrap();
        app.run_until_parked();
        let mut step = |action: &dyn Fn(&mut Window, &mut App)| {
            app.update_window(region.into(), |_, w, cx| {
                w.render_frame(cx);
                action(w, cx);
            })
            .unwrap();
            app.run_until_parked();
        };
        match state {
            "" | "jump" | "target" | "only" | "kubernetes" | "busy" | "missing-user"
            | "missing-password" => {}
            "masked" | "reveal" | "narrow" => {
                if state == "narrow" {
                    step(&|w, cx| scroll(w, cx, px(-750.)));
                }
                step(&|w, cx| w.click("ssh-login-password", cx));
                step(&|w, cx| w.input("demo-only", cx));
                if state == "reveal" {
                    step(&|w, cx| w.click("ssh-login-eye", cx));
                }
            }
            _ => {
                step(&|w, cx| w.click("dropdown-chevron", cx));
                step(&|w, cx| w.click(("dropdown-option", 1usize), cx));
                step(&|_, cx| {
                    view.update(cx, |ws, cx| {
                        assert!(ws.interactions.front().unwrap().wants_key(cx));
                        let keys = if state == "selected" {
                            vec![&data["key"]]
                        } else {
                            vec![]
                        };
                        ws.key_library_changed(&serde_json::json!(keys), cx);
                    })
                });
                match state {
                    "private" | "missing-key" => {}
                    "selected" => {
                        step(&|w, cx| {
                            let keys = view
                                .read(cx)
                                .interactions
                                .front()
                                .unwrap()
                                .keys
                                .as_ref()
                                .unwrap();
                            w.click(format!("form-select-{}", keys.entity_id()), cx);
                        });
                        step(&|w, cx| w.click(("dropdown-option", 1usize), cx));
                    }
                    _ => {
                        step(&|w, cx| w.click("editor-key-new", cx));
                        if !matches!(state, "import" | "jump-import") {
                            step(&|w, cx| w.input("Preview", cx));
                            if state == "text" {
                                step(&|w, cx| w.click("editor-key-text", cx));
                            } else {
                                step(&|w, cx| w.click("editor-key-file", cx));
                                step(&|_, cx| {
                                    view.update(cx, |ws, cx| {
                                        ws.preview_file(&data, state == "duplicate", cx)
                                    })
                                });
                                if !matches!(state, "file" | "duplicate") {
                                    step(&|w, cx| w.click("editor-key-save", cx));
                                    if state != "import-busy" {
                                        step(&|w, cx| {
                                            view.update(cx, |ws, cx| {
                                                ws.preview_login_import(&data, state, w, cx)
                                            })
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if state.starts_with("missing-") {
            step(&|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.answer_interaction("ssh-login-preview", Decision::Submit, w, cx)
                })
            });
            step(&|w, cx| scroll(w, cx, px(-750.)));
        }
        step(&park_mouse);
        app.advance_clock(Duration::from_millis(250));
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            let item = view.read(cx).interactions.front().unwrap();
            let card = w.find("interaction-card").bounds();
            assert!(card.bottom() <= bounds.height - px(24.));
            assert_eq!(
                item.error.is_some(),
                state.starts_with("missing-"),
                "{name}"
            );
            assert_eq!(item.busy, state == "busy");
            assert_eq!(
                item.key_import.is_some(),
                matches!(
                    state,
                    "file"
                        | "import"
                        | "jump-import"
                        | "text"
                        | "duplicate"
                        | "import-busy"
                        | "import-error"
                ),
                "{name}"
            );
            if matches!(state, "selected" | "existing" | "imported") {
                assert_eq!(
                    item.keys
                        .as_ref()
                        .unwrap()
                        .read(cx)
                        .selected_value()
                        .unwrap(),
                    "demo"
                );
            }
            if matches!(state, "masked" | "reveal" | "narrow") {
                let password = item.fields.last().unwrap().1.read(cx);
                assert_eq!(password.value().as_str(), "demo-only");
                assert_eq!(password.presentation().is_masked(), state != "reveal");
            }
            shot(name, w, cx);
            view.update(cx, |ws, cx| ws.remove_interactions(|_| true, w, cx));
            w.remove_window();
        })
        .unwrap();
    }
}

#[test]
#[ignore = "renders login and jump-host prompts with Metal"]
fn mac_region_previews_ssh_login() {
    crate::visual::region_previews::render_regions(Some(|app, view, dir| {
        capture(app, view, |name, w, cx| {
            crate::visual::region_previews::capture(dir, name, w, cx)
        });
    }));
}
