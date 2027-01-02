use crate::commands::prepare_command_template;
use crate::runtime::{AppHandle, StandaloneRuntime};
use serde_json::json;

#[test]
fn sparse_template_values_are_indexed_and_stale_templates_rejected() {
    let root =
        std::env::temp_dir().join(format!("fileterm-command-sparse-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let template = "echo [p#3] [p#1] [p#1000000000] [p#3] [p#0]";
    crate::storage::write_json_array(
        &app,
        "commands.json",
        &[
            json!({"id":"cmd", "command":template}),
            json!({"id":"empty", "command":"[p#3]"}),
        ],
    )
    .unwrap();
    let options = json!({"expectedTemplate":template,"parameterValues":{"1":"one","3":"$three [p#1]","1000000000":"big"},"appendCarriageReturn":false});
    let (rendered, append) = prepare_command_template(&app, "cmd", &[], Some(&options)).unwrap();
    assert_eq!(rendered, "echo $three [p#1] one big $three [p#1] ");
    assert!(!append);
    let legacy = prepare_command_template(&app, "cmd", &["old".into()], None).unwrap();
    assert_eq!(legacy.0, "echo  old   ");
    assert!(
        prepare_command_template(
            &app,
            "cmd",
            &[],
            Some(&json!({"expectedTemplate":"changed", "parameterValues":{}}))
        )
        .is_err()
    );
    assert!(
        prepare_command_template(&app, "cmd", &[], Some(&json!({"parameterValues":{"3":5}})))
            .is_err()
    );
    assert!(
        prepare_command_template(&app, "empty", &[], Some(&json!({"parameterValues":{}}))).is_err()
    );
    assert_eq!(
        prepare_command_template(&app, "empty", &[], None)
            .unwrap()
            .0,
        ""
    );
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn template_send_rejects_a_reconnected_target_and_writes_the_resolved_text() {
    use crate::commands::app_execute_command_template;
    use crate::services::{WorkspaceTab, WorkspaceTabStatus, workspace::WorkspaceState};
    use tokio::sync::mpsc;
    let root =
        std::env::temp_dir().join(format!("fileterm-command-target-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let template = "echo [p#3] [p#1]";
    crate::storage::write_json_array(
        &app,
        "commands.json",
        &[json!({"id":"cmd", "command":template})],
    )
    .unwrap();
    let state = app.state::<WorkspaceState>();
    state.tabs.write().await.push(WorkspaceTab {
        id: "tab".into(),
        profile_id: "profile".into(),
        session_type: "ssh".into(),
        title: "Server".into(),
        layout: "terminal-file".into(),
        status: WorkspaceTabStatus::Connected,
        is_background: false,
        source: None,
        pane_root: None,
        pane_root_tab_id: None,
    });
    let (tx, mut rx) = mpsc::unbounded_channel();
    state.terminal_inputs.write().await.insert("tab".into(), tx);
    state.touch_ai_session_revision("tab").await;
    let options = |revision: &str| json!({"expectedTemplate":template,"parameterValues":{"1":"one","3":"three"},"sessionRevision":revision,"appendCarriageReturn":false});
    assert!(
        app_execute_command_template(
            app.clone(),
            "tab".into(),
            "cmd".into(),
            None,
            Some(options("0"))
        )
        .await
        .is_err()
    );
    assert!(rx.try_recv().is_err());
    let (result, ()) = tokio::join!(
        app_execute_command_template(
            app.clone(),
            "tab".into(),
            "cmd".into(),
            None,
            Some(options("1"))
        ),
        async {
            let mut line = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(line.as_str(), "echo three one");
            line.write_receipts.pop().unwrap().send(Ok(())).unwrap();
        }
    );
    assert_eq!(result.unwrap()["renderedCommand"], "echo three one");
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}
