use super::*;
use gpui_kit::test::TestWindowExt;
use rules::{Source, resolve};
use serde_json::json;

fn direct() -> Value {
    json!({"mode":"fixed","route":{"type":"direct"}})
}
fn policy() -> Value {
    json!({"default":direct(),"servers":{"untouched":direct()},"tags":{},"extension":{"keep":true}})
}
fn event(id: u64) -> Value {
    json!({"id":id,"profileId":"connected","route":{"type":"direct"},"stage":"probe","observedAt":100,"elapsedMs":42})
}

#[test]
fn manual_tag_conflict_global_and_single_server_policy_are_independent() {
    let mut p = policy();
    let mut profile = json!({"tags":["b","a"]});
    assert_eq!(resolve(&profile, &p, None).0, Source::Global);
    p["tags"]["b"] = json!({"priority":9,"rule":direct()});
    p["tags"]["a"] = p["tags"]["b"].clone();
    assert_eq!(resolve(&profile, &p, None).0, Source::Tag("a"));
    p["tags"]["b"]["rule"]["route"] = json!({"type":"proxy","proxyId":"other"});
    assert_eq!(resolve(&profile, &p, None).0, Source::Conflict);
    p["tags"]["b"]["priority"] = json!(11);
    assert_eq!(resolve(&profile, &p, None).0, Source::Tag("b"));
    profile["proxyProfileId"] = json!("manual");
    assert_eq!(resolve(&profile, &p, None).0, Source::Manual);
    let next = rules::change(&p, "sample", &direct()).unwrap();
    assert_eq!(resolve(&profile, &next, Some("sample")).0, Source::Server);
    assert_eq!(
        rules::change(&next, "sample", &Value::Null),
        Some(p.clone())
    );
    for invalid in [
        json!({"mode":"new"}),
        json!({"mode":"preferred","fallback":[]}),
        json!({"mode":"auto","routes":[{"type":"direct"},{"type":"direct"}]}),
    ] {
        assert!(rules::change(&p, "sample", &invalid).is_none());
    }
}

#[test]
fn duplicate_activity_and_invalid_snapshots_do_not_destroy_saved_rules() {
    let mut state = State::default();
    assert!(
        state
            .apply(Action::Read, json!({"policy":policy()}), false)
            .is_ok()
    );
    for id in 0..180 {
        state.push(&event(id));
    }
    state.push(&event(179));
    assert_eq!(state.activity.len(), 160);
    assert_eq!(state.activity[0]["id"], 179);
    assert_eq!(state.activity[159]["id"], 20);
    assert!(
        state
            .apply(Action::Read, json!({"policy":null}), false)
            .is_err()
    );
    assert_eq!(state.policy, policy());
}

fn service(_: AppHandle, action: Request) -> Reply {
    Box::pin(async move {
        match action {
            Request::Read => Ok(json!({"policy":policy(),"activity":[event(1)]})),
            Request::Save {
                expected,
                policy: next,
            } => {
                assert_eq!(expected, policy());
                assert_eq!(next["extension"], expected["extension"]);
                assert_eq!(next["servers"]["untouched"], direct());
                assert_eq!(next["servers"]["connected"]["mode"], "preferred");
                Ok(json!({"policy":next,"activity":[]}))
            }
            Request::Probe { profile_id } => {
                assert_eq!(profile_id, "connected");
                Ok(json!({"policy":policy(),"activity":[event(4)]}))
            }
        }
    })
}

#[gpui_kit::test]
fn lock_drops_pending_policy_result_but_preserves_the_unsaved_route(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles.push(json!({
                "id": "sample", "name": "fixture", "type": "ssh",
                "host": "example.invalid", "port": 22, "authType": "password"
            }));
            ws.edit_profile(Some("sample".into()), false, w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.section = "network";
            e.routing.policy = policy();
            e.routing.draft = Some(direct());
            e.routing.pending = Some("ticket".into());
            e.routing.push(&event(9));
            ws.store.locked = true;
            cx.notify();
        });
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_ref().unwrap();
            assert!(e.routing.activity.is_empty() && !e.routing.busy());
            assert!(e.routing.changed && e.route_pending());
            ws.store.locked = false;
            cx.notify();
        });
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            let e = ws.editor.as_mut().unwrap();
            assert!(!e.finish_policy(
                "ticket",
                Some("sample"),
                Action::Save,
                Ok(json!({"policy":policy()})),
                false
            ));
            assert_eq!(e.routing.draft, Some(direct()));
            assert!(matches!(
                e.route_request(Action::Save),
                Some(Request::Save{expected,..}) if expected == policy()
            ));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn saved_route_edit_reorders_and_rejects_stale_callbacks(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w,cx|{
        cx.set_global(RouteService(service));
        view.update(cx,|ws,cx|{
            ws.store.profiles.push(json!({"id":"connected","name":"fixture","type":"ssh","host":"example.invalid","port":22,"authType":"password"}));
            ws.edit_profile(Some("connected".into()),false,w,cx);
            ws.editor.as_mut().unwrap().proxies=vec![json!({"id":"proxy","name":"Synthetic","type":"socks5"})];
        });
        w.render_frame(cx);
        w.click("editor-section-network",cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("editor-route-save").is_some());
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert!(e.routing_ready() && e.current_rule().is_null());
            e.change("routeMode", "preferred".into());
            e.change("route0", "direct".into());
            e.change("route1", "direct".into());
            assert_eq!(candidates(e.current_rule()).len(), 1);
            e.change("route1", "proxy:proxy".into());
            e.adjust(1, -1);
            assert_eq!(e.current_rule()["primary"]["proxyId"], "proxy");
            assert!(e.payload(false).unwrap().get("sshRouteRule").is_none());
            e.routing.pending = Some("active".into());
            let draft = e.routing.draft.clone();
            assert!(!e.finish_policy("old", Some("connected"), Action::Save, Ok(json!({})), false));
            assert!(e.routing.busy() && e.route_request(Action::Read).is_none());
            assert!(e.finish_policy(
                "active",
                Some("connected"),
                Action::Save,
                Err("conflict".into()),
                false
            ));
            assert_eq!(e.routing.draft, draft);
            assert!(e.routing.feedback.as_ref().unwrap().is_err());
            ws.editor_route_event("ssh-route:policy-changed", &Value::Null, cx);
            assert!(ws.editor.as_ref().unwrap().routing.changed);
            ws.run_route(Action::Save, cx);
            assert!(ws.editor.as_ref().unwrap().routing.busy());
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert!(!e.routing.busy() && !e.route_pending());
            assert_eq!(e.base_rule()["primary"]["proxyId"], "proxy");
            let mut foreign = event(3);
            foreign["profileId"] = json!("other");
            ws.editor_route_event("ssh-route:activity", &foreign, cx);
            ws.editor_route_event("ssh-route:activity", &event(2), cx);
            assert_eq!(ws.editor.as_ref().unwrap().routing.activity.len(), 2);
            ws.run_route(Action::Probe, cx);
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_mut().unwrap();
            assert_eq!(e.routing.activity[0]["id"], 4);
            assert_eq!(e.base_rule()["primary"]["proxyId"], "proxy");
            e.adjust(0, 0);
            e.adjust(0, 0);
            assert!(e.current_rule().is_null());
            assert!(e.route_request(Action::Save).is_some());
            ws.store.locked = true;
            ws.run_route(Action::Save, cx);
            assert!(!ws.editor.as_ref().unwrap().routing.busy());
        });
    });
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}
