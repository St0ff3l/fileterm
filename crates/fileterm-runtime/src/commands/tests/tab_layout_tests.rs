use super::create_tab_layout;

#[tokio::test]
async fn svn_uses_a_dedicated_desktop_tab_and_cannot_run_in_web() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use crate::services::workspace::{ConnectionCapabilities, WorkspaceState};

    let root = std::env::temp_dir().join(format!("fileterm-svn-web-{}", uuid::Uuid::new_v4()));
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let input = serde_json::json!({
        "name":"Sample", "type":"svn", "remotePath":"file:///repos/sample"
    });
    assert_eq!(create_tab_layout(&input), "svn");
    assert!(!super::supports_split_panes("svn"));
    let capabilities = ConnectionCapabilities::for_profile(&input);
    assert!(!capabilities.terminal && !capabilities.files && !capabilities.shell_integration);
    let saved = crate::services::profile_ops::create_profile(&app, input.clone()).unwrap();
    let id = saved["id"].as_str().unwrap().to_string();
    let error = super::app_test_connection(app.clone(), "main".into(), Some(id.clone()), input)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("SVN requires FileTerm desktop"));
    let error = super::app_open_profile(app.clone(), id).await.unwrap_err();
    assert!(error
        .to_string()
        .contains("SVN requires a visible desktop tab"));
    assert!(app.state::<WorkspaceState>().tabs.read().await.is_empty());
    let tab = serde_json::from_value(serde_json::json!({
        "id": "tab", "profileId": "saved", "sessionType": "svn",
        "layout": "svn", "title": "Sample", "status": "connected"
    }))
    .unwrap();
    app.state::<WorkspaceState>().tabs.write().await.push(tab);
    let error = super::app_hide_session_to_background(app.clone(), "tab".into())
        .await
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("SVN tabs must stay in the foreground"));
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn network_device_ssh_profiles_start_with_terminal_only_layout() {
    assert_eq!(
        create_tab_layout(&serde_json::json!({
            "type": "ssh",
            "deviceMode": "network-device"
        })),
        "terminal-only"
    );
    assert_eq!(
        create_tab_layout(&serde_json::json!({ "type": "ssh" })),
        "terminal-file"
    );
}
