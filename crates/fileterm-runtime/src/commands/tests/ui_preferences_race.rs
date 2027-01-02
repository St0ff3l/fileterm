use crate::commands::{app_get_ui_preferences, app_set_ui_preferences};
use crate::runtime::{AppHandle, StandaloneRuntime};
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_preference_patches_preserve_unrelated_authorization_fields() {
    let root = std::env::temp_dir().join(format!(
        "fileterm-preferences-race-{}",
        uuid::Uuid::new_v4()
    ));
    let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let mut events = runtime.subscribe_events();
    let app = AppHandle::from_web(runtime);
    for _ in 0..20 {
        app_set_ui_preferences(app.clone(), serde_json::from_value(serde_json::json!({
            "mcpAgent": {"connectionScope":"all-saved-connections", "operationPolicy":"read-only"}
        })).unwrap()).unwrap();
        let start = Arc::new(Barrier::new(3));
        let workers: Vec<_> = [
            serde_json::json!({"mcpAgent":{"connectionScope":"selected-connections"}}),
            serde_json::json!({"mcpAgent":{"operationPolicy":"basic-safe-operations"}}),
        ]
        .into_iter()
        .map(|patch| {
            let app = app.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                app_set_ui_preferences(app, serde_json::from_value(patch).unwrap())
            })
        })
        .collect();
        start.wait();
        for worker in workers {
            worker.join().unwrap().unwrap();
        }
        let value = serde_json::to_value(app_get_ui_preferences(app.clone()).unwrap()).unwrap();
        assert_eq!(value["mcpAgent"]["connectionScope"], "selected-connections");
        assert_eq!(
            value["mcpAgent"]["operationPolicy"],
            "basic-safe-operations"
        );
        let mut last = None;
        while let Ok(event) = events.try_recv() {
            if event.event == "app:ui-preferences-changed" {
                last = Some(event.payload);
            }
        }
        assert_eq!(last.unwrap()["mcpAgent"], value["mcpAgent"]);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn deleting_profile_and_changing_policy_keep_both_updates() {
    let root = std::env::temp_dir().join(format!(
        "fileterm-preferences-delete-{}",
        uuid::Uuid::new_v4()
    ));
    let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let mut events = runtime.subscribe_events();
    let app = AppHandle::from_web(runtime);
    for _ in 0..20 {
        app_set_ui_preferences(app.clone(), serde_json::from_value(serde_json::json!({
            "mcpAgent": {"allowedProfileIds":["removed", "retained"], "operationPolicy":"read-only"}
        })).unwrap()).unwrap();
        let start = Arc::new(Barrier::new(3));
        let delete_app = app.clone();
        let delete_start = start.clone();
        let delete = std::thread::spawn(move || {
            delete_start.wait();
            crate::commands::clear_deleted_profile_from_mcp_policy(&delete_app, "removed")
        });
        let change_app = app.clone();
        let change_start = start.clone();
        let change = std::thread::spawn(move || {
            change_start.wait();
            app_set_ui_preferences(
                change_app,
                serde_json::from_value(serde_json::json!({
                    "mcpAgent": {"operationPolicy":"basic-safe-operations"}
                }))
                .unwrap(),
            )
        });
        start.wait();
        delete.join().unwrap().unwrap();
        change.join().unwrap().unwrap();
        let value = serde_json::to_value(app_get_ui_preferences(app.clone()).unwrap()).unwrap();
        assert_eq!(
            value["mcpAgent"]["allowedProfileIds"],
            serde_json::json!(["retained"])
        );
        assert_eq!(
            value["mcpAgent"]["operationPolicy"],
            "basic-safe-operations"
        );
        let mut last = None;
        while let Ok(event) = events.try_recv() {
            if event.event == "app:ui-preferences-changed" {
                last = Some(event.payload);
            }
        }
        assert_eq!(last.unwrap()["mcpAgent"], value["mcpAgent"]);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn separate_processes_preserve_distinct_preference_updates() {
    const TEST_NAME: &str =
        "commands::ui_preferences_race::separate_processes_preserve_distinct_preference_updates";
    if let Ok(root) = std::env::var("FILETERM_PREF_RACE_ROOT") {
        let root = std::path::PathBuf::from(root);
        let role = std::env::var("FILETERM_PREF_RACE_ROLE").unwrap();
        std::fs::write(root.join(format!("ready-{role}")), "").unwrap();
        let start = std::time::Instant::now();
        while !root.join("start").exists() {
            assert!(start.elapsed() < std::time::Duration::from_secs(20));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let app = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root));
        let patch = if role == "scope" {
            serde_json::json!({"mcpAgent":{"connectionScope":"selected-connections"}})
        } else {
            serde_json::json!({"mcpAgent":{"operationPolicy":"basic-safe-operations"}})
        };
        for _ in 0..20 {
            app_set_ui_preferences(app.clone(), serde_json::from_value(patch.clone()).unwrap())
                .unwrap();
        }
        return;
    }
    let root = std::env::temp_dir().join(format!(
        "fileterm-preferences-process-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let binary = std::env::current_exe().unwrap();
    let mut children: Vec<_> = ["scope", "policy"]
        .into_iter()
        .map(|role| {
            std::process::Command::new(&binary)
                .args(["--exact", TEST_NAME])
                .env("FILETERM_PREF_RACE_ROOT", &root)
                .env("FILETERM_PREF_RACE_ROLE", role)
                .spawn()
                .unwrap()
        })
        .collect();
    let start = std::time::Instant::now();
    while !(root.join("ready-scope").exists() && root.join("ready-policy").exists()) {
        assert!(start.elapsed() < std::time::Duration::from_secs(20));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::fs::write(root.join("start"), "").unwrap();
    for child in &mut children {
        assert!(child.wait().unwrap().success());
    }
    let value = serde_json::to_value(app_get_ui_preferences(app).unwrap()).unwrap();
    assert_eq!(value["mcpAgent"]["connectionScope"], "selected-connections");
    assert_eq!(
        value["mcpAgent"]["operationPolicy"],
        "basic-safe-operations"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn independent_profile_toggles_merge_and_deleted_profiles_cannot_be_reauthorized() {
    let root =
        std::env::temp_dir().join(format!("fileterm-agent-profiles-{}", uuid::Uuid::new_v4()));
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let profiles = [
        serde_json::json!({"id":"a","name":"A","type":"ssh"}),
        serde_json::json!({"id":"b","name":"B","type":"ssh"}),
    ];
    crate::storage::write_json_array(&app, "profiles.json", &profiles).unwrap();
    app_set_ui_preferences(app.clone(), serde_json::from_value(serde_json::json!({"mcpAgent":{"connectionScope":"selected-connections","allowedProfileIds":[]}})).unwrap()).unwrap();
    let start = Arc::new(Barrier::new(3));
    let workers: Vec<_> = ["a", "b"].into_iter().map(|id| {
        let app = app.clone();
        let start = start.clone();
        std::thread::spawn(move || {
            start.wait();
            app_set_ui_preferences(app, serde_json::from_value(serde_json::json!({"mcpAgent":{"allowedProfileChange":{"profileId":id,"allowed":true}}})).unwrap()).unwrap();
        })
    }).collect();
    start.wait();
    for worker in workers {
        worker.join().unwrap();
    }
    let mut ids = app_get_ui_preferences(app.clone())
        .unwrap()
        .mcp_agent
        .allowed_profile_ids;
    ids.sort();
    assert_eq!(ids, ["a", "b"]);
    crate::services::profile_ops::delete_profile(&app, "a").unwrap();
    crate::commands::clear_deleted_profile_from_mcp_policy(&app, "a").unwrap();
    assert!(app_set_ui_preferences(app.clone(), serde_json::from_value(serde_json::json!({"mcpAgent":{"allowedProfileChange":{"profileId":"a","allowed":true}}})).unwrap()).is_err());
    assert_eq!(
        app_get_ui_preferences(app)
            .unwrap()
            .mcp_agent
            .allowed_profile_ids,
        ["b"]
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn deleting_and_authorizing_the_same_profile_never_leaves_a_stale_grant() {
    let root = std::env::temp_dir().join(format!(
        "fileterm-agent-delete-race-{}",
        uuid::Uuid::new_v4()
    ));
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    for _ in 0..20 {
        crate::storage::write_json_array(
            &app,
            "profiles.json",
            &[serde_json::json!({"id":"a","name":"A","type":"ssh"})],
        )
        .unwrap();
        app_set_ui_preferences(app.clone(), serde_json::from_value(serde_json::json!({"mcpAgent":{"connectionScope":"selected-connections","allowedProfileIds":[]}})).unwrap()).unwrap();
        let start = Arc::new(Barrier::new(3));
        let delete_app = app.clone();
        let delete_start = start.clone();
        let delete = std::thread::spawn(move || {
            delete_start.wait();
            crate::services::profile_ops::delete_profile(&delete_app, "a").unwrap();
            crate::commands::clear_deleted_profile_from_mcp_policy(&delete_app, "a").unwrap();
        });
        let grant_app = app.clone();
        let grant_start = start.clone();
        let grant = std::thread::spawn(move || {
            grant_start.wait();
            app_set_ui_preferences(grant_app, serde_json::from_value(serde_json::json!({"mcpAgent":{"allowedProfileChange":{"profileId":"a","allowed":true}}})).unwrap())
        });
        start.wait();
        delete.join().unwrap();
        let _ = grant.join().unwrap();
        assert!(!app_get_ui_preferences(app.clone())
            .unwrap()
            .mcp_agent
            .allowed_profile_ids
            .contains(&"a".to_string()));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn agent_profile_delta_rejects_invalid_or_ambiguous_requests() {
    let root = std::env::temp_dir().join(format!(
        "fileterm-agent-validation-{}",
        uuid::Uuid::new_v4()
    ));
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    crate::storage::write_json_array(
        &app,
        "profiles.json",
        &[serde_json::json!({"id":"a","name":"A","type":"ssh"})],
    )
    .unwrap();
    for patch in [
        serde_json::json!({"mcpAgent":{"allowedProfileChange":{"profileId":" a","allowed":true}}}),
        serde_json::json!({"mcpAgent":{"allowedProfileChange":{"profileId":"missing","allowed":true}}}),
        serde_json::json!({"mcpAgent":{"allowedProfileIds":[],"allowedProfileChange":{"profileId":"a","allowed":true}}}),
        serde_json::json!({"mcpAgent":{"connectionScope":"all-saved-connections","allowedProfileChange":{"profileId":"a","allowed":true}}}),
    ] {
        assert!(
            app_set_ui_preferences(app.clone(), serde_json::from_value(patch).unwrap()).is_err()
        );
    }
    let prefs = app_get_ui_preferences(app).unwrap();
    assert_eq!(prefs.mcp_agent.connection_scope, "selected-connections");
    assert!(prefs.mcp_agent.allowed_profile_ids.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
