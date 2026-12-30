use super::{client_launch, masked, matches_filter};
use crate::{Page, visual::open_workspace};
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use serde_json::json;

#[test]
fn launch_is_from_available_client_only_and_targets_are_masked() {
    let profile = json!({"name":"Demo","type":"ssh","host":"service.invalid","port":2201});
    assert_eq!(masked(&profile), "se…id:2201");
    assert_eq!(
        masked(&json!({"type":"serial","devicePath":"COM4"})),
        "COM4"
    );
    assert_eq!(masked(&json!({"host":"主机名"})), "•••名");
    assert!(matches_filter(&profile, " 2201 ") && matches_filter(&profile, "SERVICE"));
    assert!(!matches_filter(&profile, "serial"));
    let mut setup =
        json!({"clients":[{"id":"demo","available":false,"label":"Demo","launchCommand":"demo"}]});
    assert!(client_launch(&setup, "demo").is_none());
    setup["clients"][0]["available"] = true.into();
    assert!(client_launch(&setup, "other").is_none());
    assert_eq!(client_launch(&setup, "demo").unwrap().command, "demo");
    setup["clients"][0]["launchCommand"] = "demo\nother".into();
    assert!(client_launch(&setup, "demo").is_none());
}

#[gpui_kit::test]
fn client_discovery_cancel_scope_and_isolated_preferences(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.page=Page::Settings;
            ws.store.profiles=vec![json!({"id":"a","name":"One","type":"ssh","host":"a.invalid","port":22})];
            ws.settings.select("agent");
            ws.set_preference(json!({"mcpAgent":{"connectionScope":"selected-connections","allowedProfileIds":[],"operationPolicy":"read-only"}}),w,cx);
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx,|ws,cx|{
            let old=ws.settings.pending["agent"];
            ws.agent_loaded(old,None,cx);
            assert!(ws.settings.draft["setup"].is_null());
            ws.load_agent(cx);
            let retry=ws.settings.pending["agent"];
            ws.agent_loaded(old,Some(json!({"clients":[],"filetermCommand":"late"})),cx);
            assert_eq!(ws.settings.pending["agent"],retry);
            ws.agent_loaded(retry,Some(json!({"clients":[{"id":"demo","label":"demo","available":false,"setupText":"sample"}],"filetermCommand":"example"})),cx);
            ws.toggle_agent_profile("gone",true,w,cx);
            ws.toggle_agent_profile("a",true,w,cx);
            ws.toggle_agent_profile("a",true,w,cx);
            assert_eq!(ws.store.preferences["mcpAgent"]["allowedProfileIds"],json!(["a"]));
        });
        w.render_frame(cx);
        let first = w.find(("agent-policy",0usize)).bounds();
        let last = w.find(("agent-policy",2usize)).bounds();
        let header = w.find("agent-matrix-header").bounds();
        assert_eq!(header.size.height, crate::ui::unit(30.));
        assert_eq!(first.origin.y,last.origin.y);
        assert!(last.origin.x > first.origin.x);
        w.click(("agent-policy",2usize),cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.click("cancel",cx);
        assert_eq!(view.read(cx).store.preferences["mcpAgent"]["operationPolicy"],"read-only");
        view.update(cx,|ws,cx|{
            ws.choose_agent("operationPolicy","basic-safe-operations".into(),w,cx);
            let prefs=fileterm_lib::commands::app_get_ui_preferences(ws.store.app.clone()).unwrap();
            assert_eq!(prefs.mcp_agent.operation_policy,"basic-safe-operations");
            assert_eq!(prefs.mcp_agent.allowed_profile_ids,["a"]);
            ws.load_agent(cx);
            let pending=ws.settings.pending["agent"];
            ws.settings.select("language");
            ws.agent_loaded(pending,Some(json!({"clients":[],"filetermCommand":"obsolete"})),cx);
            assert!(ws.settings.draft.is_null());
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}
