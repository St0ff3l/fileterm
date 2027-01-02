use super::{Action, Reply, capabilities::*, model::*};
use crate::{Page, visual::open_workspace};
use fileterm_lib::commands;
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use serde_json::json;

#[test]
fn presets_are_suggestions_and_credentials_have_three_states() {
    let (mut draft, mut form) = from_saved(None, true);
    assert_eq!(presets().len(), 9);
    assert_eq!(CATALOG["defaults"].as_object().unwrap().len(), 3);
    for p in presets() {
        assert!(form.apply_preset(&mut draft, p["id"].as_str().unwrap()));
        assert_eq!(draft["models"], json!([]));
        assert_eq!(draft["isDefault"], true);
        assert_eq!(
            manual(
                draft["name"].as_str().unwrap(),
                draft["baseUrl"].as_str().unwrap()
            ),
            p["allowNoAuth"] == true
        );
    }
    assert!(
        payload(
            draft.clone(),
            String::new(),
            false,
            &[],
            Action::Models,
            false
        )
        .is_ok()
    );
    assert!(
        payload(
            draft.clone(),
            String::new(),
            false,
            &[],
            Action::Save,
            false
        )
        .is_err()
    );
    form.add(&mut draft, "demo");
    let save =
        |s: &str, clear| payload(draft.clone(), s.into(), clear, &[], Action::Save, false).unwrap();
    assert!(save("", false).get("secrets").is_none());
    assert_eq!(save("test", false)["secrets"], json!({"apiKey":"test"}));
    assert_eq!(save("discard", true)["secrets"], json!({"apiKey":null}));
    assert_eq!(
        preview(
            "https://a:b@demo.invalid/v1/?key=x#frag",
            "openai-responses"
        )
        .unwrap(),
        "https://demo.invalid/v1/responses"
    );
    draft["baseUrl"] = "https://example.invalid/v1".into();
    assert!(
        payload(
            draft.clone(),
            String::new(),
            false,
            &[],
            Action::Save,
            false
        )
        .is_err()
    );
}

#[test]
fn ordered_models_and_capability_budget_survive_a_local_provider_roundtrip() {
    let (store, root) = crate::visual::fixture();
    let (mut d, mut f) = from_saved(None, true);
    f.apply_preset(&mut d, "ollama-local");
    f.add(&mut d, " vision-test ");
    f.add(&mut d, "unknown");
    f.add(&mut d, "vision-test");
    assert_eq!(d["models"], json!(["vision-test", "unknown"]));
    let mut caps = for_model(&d, "vision-test");
    assert_eq!(caps["inputModalities"], json!(["text", "image"]));
    set_mode(&mut caps, "budget");
    assert!(!set_budget(&mut caps, "low", "NaN"));
    assert!(set_budget(&mut caps, "low", "1500000"));
    assert_eq!(caps["reasoning"]["budgets"]["low"], 1000000);
    assert!(set_budget(&mut caps, "low", ""));
    assert!(caps["reasoning"]["budgets"]["low"].is_null());
    set_budget(&mut caps, "low", "123.7");
    d["modelCapabilities"] = json!({"vision-test":caps,"no-longer-present":{}});
    let order = strings(&d["models"]);
    assert!(reordered(&order, "gone", "unknown", true).is_none());
    d["models"] = json!(reordered(&order, "unknown", "vision-test", false).unwrap());
    let input = payload(d.clone(), "".into(), false, &[], Action::Save, false).unwrap();
    assert!(
        input["provider"]["modelCapabilities"]
            .get("no-longer-present")
            .is_none()
    );
    let saved =
        commands::app_save_ai_provider(store.app.clone(), serde_json::from_value(input).unwrap())
            .unwrap();
    let rows = commands::app_list_ai_providers(store.app.clone()).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].usable && !rows[0].has_api_key && rows[0].is_default);
    assert_eq!(rows[0].models, ["unknown", "vision-test"]);
    let mut legacy = rows[0].clone();
    legacy.model.clear();
    assert_eq!(from_saved(Some(&legacy), false).0["model"], "unknown");
    assert!(payload(d, "".into(), false, &rows, Action::Save, false).is_err());
    let (mut draft, mut form) = from_saved(rows.first(), false);
    assert_eq!(
        draft["modelCapabilities"]["vision-test"]["reasoning"]["budgets"]["low"],
        123
    );
    remove(&mut draft, "vision-test");
    assert_eq!(draft["model"], "unknown");
    assert_eq!(draft["modelCapabilities"], json!({}));
    form.apply_preset(&mut draft, "openai-responses");
    assert_eq!(draft["id"], saved.id);
    assert_eq!(draft["models"], json!([]));
    assert!(
        commands::app_delete_ai_provider(store.app.clone(), saved.id)
            .unwrap()
            .is_empty()
    );
    assert!(
        commands::app_list_ai_providers(store.app.clone())
            .unwrap()
            .is_empty()
    );
    drop(store);
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn manual_model_keyboard_reordering_and_request_lifetime(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let open_manual = |cx: &mut gpui_kit::VisualTestContext| {
        cx.update(|w, cx| {
            w.render_frame(cx);
            let picker = w.find("model-candidate").bounds();
            let kind = w.find("ai-kind").bounds();
            if crate::ui::design(w.viewport_size().width) > 780. {
                assert!(picker.right() < kind.left());
            } else {
                assert_eq!(picker.left(), kind.left());
            }
            w.click("model-candidate", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("dropdown-checked").is_some());
        });
        cx.simulate_keystrokes("home down enter");
        cx.update(|_, cx| assert!(view.read(cx).settings.ai.custom));
    };
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("ai");
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let ticket = ws.settings.pending["ai"];
            ws.provider_reply(ticket, Action::Load, Err("test".into()), cx);
            assert_eq!(ws.settings.draft["loadFailed"], true);
        });
        w.render_frame(cx);
        w.click("load-providers", cx);
        view.update(cx, |ws, cx| {
            let ticket = ws.settings.pending["ai"];
            ws.provider_reply(ticket, Action::Load, Ok(Reply::Providers(vec![], None)), cx);
            ws.apply_preset("ollama-local", cx);
        });
    });
    open_manual(cx);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.input("first", cx);
        w.press("enter", cx);
        assert_eq!(view.read(cx).settings.draft["model"], "first");
    });
    open_manual(cx);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.input("second", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        w.scroll(
            "model-candidate",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-240.))),
            cx,
        );
        w.render_frame(cx);
        w.click("provider-model-second", cx);
        w.press("left", cx);
        assert_eq!(
            view.read(cx).settings.draft["models"],
            json!(["second", "first"])
        );
    });
    open_manual(cx);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.input("discard", cx);
        w.press("escape", cx);
        assert!(!view.read(cx).settings.ai.custom);
        view.update(cx, |ws, cx| {
            ws.provider_action(Action::Models, cx);
            let ticket = ws.settings.pending["ai"];
            ws.provider_action(Action::Test, cx);
            assert_eq!(ticket, ws.settings.pending["ai"]);
            ws.provider_reply(
                ticket,
                Action::Models,
                Ok(Reply::Models(vec![
                    "other".into(),
                    "first".into(),
                    "other".into(),
                ])),
                cx,
            );
            assert_eq!(ws.settings.ai.choices, ["other", "first", "second"]);
            ws.settings.fields["apiKey"]
                .update(cx, |f, cx| f.set_value("secret-in-fixture", w, cx));
            ws.provider_action(Action::Save, cx);
            let save = ws.settings.pending["ai"];
            ws.provider_reply(save, Action::Save, Err("secret-in-fixture".into()), cx);
            assert!(!ws.settings.fields.contains_key("apiKey"));
            assert!(
                !ws.settings
                    .feedback
                    .as_ref()
                    .unwrap()
                    .contains("secret-in-fixture")
            );
            ws.provider_action(Action::Test, cx);
            let testing = ws.settings.pending["ai"];
            ws.provider_reply(
                testing,
                Action::Test,
                Ok(Reply::Test("response".into())),
                cx,
            );
            assert_eq!(ws.settings.feedback.as_deref(), Some("response"));
            ws.provider_action(Action::Test, cx);
            assert_eq!(ws.settings.feedback.as_deref(), Some("response"));
            let testing = ws.settings.pending["ai"];
            ws.settings.select("security");
            ws.provider_reply(testing, Action::Test, Ok(Reply::Test("late".into())), cx);
            assert!(
                ws.settings.draft.is_null()
                    && ws.settings.fields.is_empty()
                    && ws.settings.feedback.is_none()
            );
            assert!(!w.has_active_dialog(cx));
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders provider settings and confirmation with Metal"]
fn mac_region_previews_providers() {
    use crate::visual::region_previews::{capture, park_mouse, render_regions, scroll};
    use fileterm_lib::services::ai::{AiProviderKind, AiProviderSummary};
    use gpui_kit::{px, size};
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| cx.windows()[0]);
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
        app.run_until_parked();
        let child = app.update(|cx| {
            view.read(cx)
                .forms
                .iter()
                .find(|f| f.kind == "settings")
                .unwrap()
                .handle
                .unwrap()
        });
        app.update_window(child, |_, w, cx| {
            w.resize(size(px(1040.), px(680.)));
            view.update(cx, |ws, cx| {
                ws.settings.select("ai");
                cx.notify()
            });
        })
        .unwrap();
        app.simulate_window_scale_factor_change(child, 1.25);
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            let local=view.update(cx, |ws, cx| {
                let ticket = ws.settings.pending["ai"];
                let mut provider = AiProviderSummary {
                    id: "test".into(),
                    name: "Local".into(),
                    kind: AiProviderKind::OpenaiCompatibleChat,
                    model: "first".into(),
                    models: vec!["first".into(), "second".into()],
                    base_url: "https://example.invalid".into(),
                    enabled: true,
                    usable: true,
                    is_default: true,
                    has_api_key: true,
                    allow_no_auth: false,
                    allow_insecure_http: false,
                    model_capabilities: Default::default(),
                };
                let local = provider.clone();
                provider.name="OpenAI Responses".into();
                provider.kind=AiProviderKind::OpenaiResponses;
                provider.base_url="https://api.openai.com/v1".into();
                ws.provider_reply(ticket,Action::Load,Ok(Reply::Providers(vec![provider],None)),cx);
                local
            });
            park_mouse(w,cx);
            w.render_frame(cx);
            let center=|w:&mut gpui_kit::Window,cx:&mut gpui_kit::App,id:&'static str|{
                let rect=w.find(id).bounds();
                scroll(w,cx,px(340.)-rect.center().y);
            };
            center(w,cx,"model-auto");
            assert!(w.try_find("model-manual").is_none());
            capture(dir,"settings-ai-auto",w,cx);
            view.update(cx,|ws,cx|{
                ws.settings.providers=Some(vec![local]);
                ws.select_provider(Some("test"),cx);
                ws.settings.draft["modelCapabilities"]["first"]=json!({"inputModalities":["text","image"],"reasoning":{"mode":"budget","parameter":"thinking-budget","efforts":["low","high"],"budgets":{"low":512,"high":4096}}});
            });
            w.render_frame(cx);
            center(w,cx,"model-manual");
            capture(dir,"settings-ai-budget",w,cx);
            assert_eq!(view.read(cx).settings.text("budget-high",cx),"4096");
            view.update(cx,|ws,cx|{
                ws.settings.fields["budget-low"].update(cx,|s,cx|s.set_value("64.9",w,cx));
            });
            w.render_frame(cx);
            w.click("model-image",cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).settings.draft["modelCapabilities"]["first"]["inputModalities"],json!(["text"]));
            w.click(("model-effort",4usize),cx);
            w.render_frame(cx);
            assert!(!view.read(cx).settings.fields.contains_key("budget-high"));
            w.click("provider-model-second",cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).settings.draft["model"],"second");
            assert!(!view.read(cx).settings.fields.contains_key("budget-low"));
            w.click("provider-model-first",cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).settings.text("budget-low",cx),"64");
            scroll(w,cx,px(4000.));
            view.update(cx,|ws,cx|{
                ws.select_provider(Some("test"),cx);
            });
            park_mouse(w, cx);
            w.render_frame(cx);
            capture(dir, "settings-ai", w, cx);
            scroll(w, cx, px(-4000.));
            capture(dir, "settings-ai-actions", w, cx);
            w.click("clear-provider-key", cx);
            w.render_frame(cx);
            assert!(view.read(cx).settings.ai.clear_key);
            w.click("allowInsecureHttp", cx);
            w.render_frame(cx);
            w.find("ai-http-warning");
            scroll(w, cx, px(-4000.));
            park_mouse(w, cx);
            capture(dir, "settings-ai-clear", w, cx);
            w.click("allowInsecureHttp", cx);
            w.render_frame(cx);
            assert!(w.try_find("ai-http-warning").is_none());
            w.click("clear-provider-key", cx);
            w.render_frame(cx);
            assert!(!view.read(cx).settings.ai.clear_key);
            w.click("test-provider", cx);
            park_mouse(w, cx);
            capture(dir, "settings-ai-testing", w, cx);
            assert_eq!(w.find("save-provider").disabled(), Some(true));
            view.update(cx, |ws, cx| {
                let ticket = ws.settings.pending["ai"];
                ws.provider_reply(
                    ticket,
                    Action::Test,
                    Ok(Reply::Test("连接成功：Provider 已响应测试请求。".into())),
                    cx,
                );
                ws.settings.feedback = None;
            });
            w.render_frame(cx);
            w.click("delete-provider", cx);
            park_mouse(w, cx);
            w.render_frame(cx);
            capture(dir, "settings-ai-delete", w, cx);
            w.click("cancel", cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert!(!view.read(cx).settings.pending());
            w.render_frame(cx);
            w.click("delete-provider", cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(std::time::Duration::from_millis(360));
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
        })
        .unwrap();
        app.run_until_parked();
        let ticket = app
            .update_window(child, |_, w, cx| {
                park_mouse(w, cx);
                w.render_frame(cx);
                capture(dir, "settings-ai-deleting", w, cx);
                let ticket = view.read(cx).settings.pending["ai"];
                w.press("escape", cx);
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                view.update(cx, |ws, cx| {
                    ws.provider_reply(ticket, Action::Delete, Err("failure".into()), cx)
                });
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                ticket
            })
            .unwrap();
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(child, |_, _, cx| {
            view.update(cx, |ws, cx| {
                let retry = ws.settings.pending["ai"];
                assert_ne!(ticket.sequence, retry.sequence);
                ws.provider_reply(
                    retry,
                    Action::Delete,
                    Ok(Reply::Providers(vec![], None)),
                    cx,
                );
            });
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(child, |_, w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert!(view.read(cx).settings.draft["id"].is_null());
        })
        .unwrap();
    }));
}
