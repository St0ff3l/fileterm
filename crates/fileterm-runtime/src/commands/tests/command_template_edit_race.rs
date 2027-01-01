use crate::commands::app_update_command_template_checked;
use crate::runtime::{AppHandle, StandaloneRuntime};
use serde_json::json;

#[tokio::test]
async fn concurrent_template_edits_accept_only_one_snapshot() {
    let root = std::env::temp_dir().join(format!("fileterm-command-edit-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let original = json!({"id":"cmd", "type":"command-template", "name":"Example", "command":"original", "order":1, "appendCarriageReturn":true});
    let mut stored = original.clone();
    stored["order"] = json!(1.0);
    crate::storage::write_json_array(&app, "commands.json", &[stored]).unwrap();
    let input = |command| json!({"name":"Example", "command":command, "order":1, "appendCarriageReturn":true});
    let (first, second) = tokio::join!(
        app_update_command_template_checked(
            app.clone(),
            "cmd".into(),
            input("first"),
            original.clone()
        ),
        app_update_command_template_checked(
            app.clone(),
            "cmd".into(),
            input("second"),
            original.clone()
        ),
    );
    assert_ne!(first.is_ok(), second.is_ok());
    let saved = crate::storage::read_json_array(&app, "commands.json").unwrap();
    assert!(["first", "second"].contains(&saved[0]["command"].as_str().unwrap()));
    let current = saved[0].clone();
    assert!(app_update_command_template_checked(
        app.clone(),
        "cmd".into(),
        json!({"name":"Example", "command":"wrong folder", "parentId":"removed"}),
        current.clone()
    )
    .await
    .is_err());
    assert_eq!(
        crate::storage::read_json_array(&app, "commands.json").unwrap()[0],
        current
    );
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}
