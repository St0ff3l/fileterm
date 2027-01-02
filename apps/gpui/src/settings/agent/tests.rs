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
    assert!(!matches_filter(
        &json!({"type":"serial","devicePath":"COM4"}),
        "com4"
    ));
    assert_eq!(masked(&json!({"type":"ssh","host":"  "})), "SSH");
    let mut setup =
        json!({"clients":[{"id":"demo","available":false,"label":"Demo","launchCommand":"demo"}]});
    assert!(client_launch(&setup, "demo").is_none());
    setup["clients"][0]["available"] = true.into();
    assert!(client_launch(&setup, "other").is_none());
    assert_eq!(client_launch(&setup, "demo").unwrap().command, "demo");
    setup["clients"][0]["launchCommand"] = "demo\nother".into();
    assert!(client_launch(&setup, "demo").is_none());
    setup["clients"][0]["launchCommand"] = "demo\r".into();
    assert!(client_launch(&setup, "demo").is_none());
}

#[gpui_kit::test]
fn client_discovery_cancel_scope_and_isolated_preferences(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.page=Page::Settings;
            ws.store.profiles=vec![json!({"id":"a","name":"One","type":"ssh","host":"a.invalid","port":22})];
            fileterm_lib::storage::write_json_array(&ws.store.app, "profiles.json", &ws.store.profiles).unwrap();
            ws.settings.select("agent");
            ws.set_preference(json!({"mcpAgent":{"connectionScope":"selected-connections","allowedProfileIds":[],"operationPolicy":"read-only"}}),w,cx);
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx,|ws,cx|{
            let old=ws.settings.pending["agent"];
            ws.toggle_agent_profile("a",true,w,cx);
            ws.choose_agent("operationPolicy","basic-safe-operations".into(),w,cx);
            assert_eq!(ws.store.preferences["mcpAgent"]["allowedProfileIds"],json!([]));
            assert_eq!(ws.store.preferences["mcpAgent"]["operationPolicy"],"read-only");
            ws.agent_loaded(old,None,cx);
            assert!(ws.settings.draft["setup"].is_null());
            assert!(ws.settings.draft["message"].is_string());
            ws.load_agent(cx);
            let retry=ws.settings.pending["agent"];
            ws.agent_loaded(old,Some((json!({"clients":[],"filetermCommand":"late"}),json!([]))),cx);
            assert_eq!(ws.settings.pending["agent"],retry);
            let profiles = json!(ws.store.profiles);
            ws.agent_loaded(retry,Some((json!({"clients":[{"id":"demo","label":"demo","available":false,"setupText":"sample"}],"filetermCommand":"example"}),profiles)),cx);
            assert!(ws.settings.draft["message"].is_null());
            ws.toggle_agent_profile("gone",true,w,cx);
            ws.toggle_agent_profile("a",true,w,cx);
            ws.toggle_agent_profile("a",true,w,cx);
            assert_eq!(ws.store.preferences["mcpAgent"]["allowedProfileIds"],json!(["a"]));
        });
        w.render_frame(cx);
        let all = w.find(("agent-scope",0usize)).bounds();
        let selected = w.find(("agent-scope",1usize)).bounds();
        assert_eq!(all.origin.y,selected.origin.y);
        assert!(selected.origin.x > all.origin.x);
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
            ws.agent_loaded(pending,Some((json!({"clients":[],"filetermCommand":"obsolete"}),json!([]))),cx);
            assert!(ws.settings.draft.is_null());
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[test]
fn registration_targets_this_binary_and_leaves_tauri_entries_alone() {
    let setup = fileterm_lib::commands::gpui_mcp_agent_setup().unwrap();
    let executable = std::env::current_exe().unwrap();
    assert!(
        setup
            .fileterm_command
            .contains(executable.file_name().unwrap().to_str().unwrap())
    );
    let executable = executable.to_string_lossy();
    let config = |name: &str| {
        setup
            .clients
            .iter()
            .find(|client| client.id == name)
            .unwrap()
            .setup_text
            .as_str()
    };
    assert!(config("claude-code").starts_with("claude mcp add-json --scope user fileterm-gpui "));
    assert!(config("codex-cli").starts_with("[mcp_servers.fileterm-gpui]\ncommand = "));
    assert!(config("dsh").contains("\n        serverName: fileterm-gpui\n"));
    let opencode: serde_json::Value = serde_json::from_str(config("opencode")).unwrap();
    assert_eq!(
        opencode["mcp"]["servers"]["fileterm-gpui"]["command"],
        json!([executable, "mcp"])
    );
    let agy: serde_json::Value = serde_json::from_str(config("agy")).unwrap();
    assert_eq!(
        agy["mcpServers"]["fileterm-gpui"]["command"],
        executable.as_ref()
    );
}

#[gpui_kit::test]
fn copy_original_config_and_switch_to_jsonl(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx| {
        cx.set_global(super::AgentHost{cli_supported:true,launch:None});
        let config = "[mcp_servers.fileterm-gpui]\ncommand = \"A  B\"\nargs = [\"mcp\"]";
        view.update(cx, |ws,cx|{
            ws.page = Page::Settings;
            ws.settings.select("agent");
            ws.settings.draft=json!({"loaded":true,"setup":{"clients":[{"id":"codex-cli","label":"Codex CLI","setupText":config,"available":false}],"filetermCommand":"'A  B'"}});
            cx.notify();
        });
        w.render_frame(cx);
        w.scroll("agent-matrix-header",ScrollDelta::Pixels(point(px(0.),px(-1100.))),cx);
        w.render_frame(cx);
        let code=w.find("agent-copy-codex-cli-code").bounds();
        assert!(code.size.height<=crate::ui::unit(34.));
        w.click("agent-mcp",cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some("'A  B' mcp"));
        w.click("agent-copy-codex-cli", cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some(config));
        let notice = view.read(cx).settings.draft["message"].clone();
        assert!(notice.is_string() && view.read(cx).settings.feedback.is_none());
        w.click("agent-cli-tab",cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).settings.draft["cli"],true);
        assert_eq!(view.read(cx).settings.draft["message"],notice);
        w.click("agent-skill",cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some(super::SKILL));
        w.click("agent-jsonl",cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some("'A  B' cli --jsonl"));
        w.click("agent-help",cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some("'A  B' cli --help"));
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn reentering_agent_ignores_the_previous_library_and_launches_only_the_detected_command(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{ScrollDelta, point, px};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        cx.set_global(super::AgentHost {
            cli_supported: true,
            launch: Some(|ws, request, _, _| {
                assert_eq!(request.client_id, "dsh");
                assert_eq!(request.command, "dsh web");
                assert!(ws.settings.draft["message"].is_null());
                ws.settings.draft["launched"] = true.into();
            }),
        });
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.settings.select("agent");
            cx.notify();
        });
        w.render_frame(cx);
        let stale = view.read(cx).settings.pending["agent"];
        view.update(cx, |ws, cx| {
            ws.settings.select("language");
            ws.settings.select("agent");
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let fresh = ws.settings.pending["agent"];
            assert_ne!(stale.generation, fresh.generation);
            ws.agent_loaded(stale, None, cx);
            assert_eq!(ws.settings.pending["agent"], fresh);
            let setup = json!({
                "filetermCommand": "example",
                "clients": [{
                    "id":"dsh", "label":"Demo", "command":"dsh", "available":true,
                    "launchCommand":"dsh web", "setupText":"example\n  configuration"
                }]
            });
            ws.agent_loaded(
                fresh,
                Some((setup, json!([{"id":"new","name":"Demo","type":"ssh"}]))),
                cx,
            );
            assert_eq!(ws.agent_library()[0]["id"], "new");
            assert!(!ws.store.profiles.iter().any(|p| p["id"] == "new"));
        });
        w.render_frame(cx);
        w.scroll(
            "agent-matrix-header",
            ScrollDelta::Pixels(point(px(0.), px(-1100.))),
            cx,
        );
        w.render_frame(cx);
        w.click("agent-copy-dsh", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("example\n  configuration")
        );
        assert!(view.read(cx).settings.draft["launched"].is_null());
        w.click("agent-launch-dsh", cx);
        assert_eq!(view.read(cx).settings.draft["launched"], true);
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}

#[gpui_kit::test]
fn profile_click_preserves_a_concurrent_grant_and_rejects_deleted_target(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.page = Page::Settings;
            ws.store.profiles = vec![
                json!({"id":"a","name":"First","type":"ssh","host":"a.invalid","port":22}),
                json!({"id":"b","name":"Second","type":"ssh","host":"b.invalid","port":22}),
            ];
            fileterm_lib::storage::write_json_array(&ws.store.app, "profiles.json", &ws.store.profiles).unwrap();
            ws.settings.select("agent");
            ws.set_preference(json!({"mcpAgent":{"connectionScope":"selected-connections","allowedProfileIds":[]}}), w, cx);
            cx.notify();
        });
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let ticket = ws.settings.pending["agent"];
            ws.agent_loaded(ticket, Some((json!({"clients":[],"filetermCommand":"fileterm"}), json!(ws.store.profiles))), cx);
        });
        w.render_frame(cx);
        w.click(("agent-profile", 0usize), cx);
        w.render_frame(cx);
        view.update(cx, |ws, _| {
            let app = ws.store.app.clone();
            let prefs = fileterm_lib::commands::app_get_ui_preferences(app.clone()).unwrap();
            assert_eq!(prefs.mcp_agent.allowed_profile_ids, ["a"]);
            fileterm_lib::commands::app_set_ui_preferences(app, serde_json::from_value(json!({"mcpAgent":{"allowedProfileChange":{"profileId":"b","allowed":true}}})).unwrap()).unwrap();
        });
        w.click(("agent-profile", 0usize), cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            let app = ws.store.app.clone();
            let prefs = fileterm_lib::commands::app_get_ui_preferences(app.clone()).unwrap();
            assert_eq!(prefs.mcp_agent.allowed_profile_ids, ["b"]);
            fileterm_lib::services::profile_ops::delete_profile(&app, "a").unwrap();
            ws.toggle_agent_profile("a", true, w, cx);
            let prefs = fileterm_lib::commands::app_get_ui_preferences(app).unwrap();
            assert_eq!(prefs.mcp_agent.allowed_profile_ids, ["b"]);
            assert!(ws.settings.draft["message"].is_string());
        });
    });
    cx.run_until_parked();
    crate::settings::tests::cleanup(root);
}
