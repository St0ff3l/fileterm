use super::*;

fn task(id: &str, status: &str, resumable: bool, cleanup_pending: bool) -> TransferTask {
    serde_json::from_value(serde_json::json!({
        "id": id, "direction": "download", "name": id, "progress": 0,
        "status": status, "resumable": resumable, "cleanupPending": cleanup_pending
    }))
    .unwrap()
}

#[test]
fn journal_history_limit_never_evicts_unfinished_or_recoverable_work() {
    let mut tasks = vec![
        task("active", "running", false, false),
        task("paused", "paused", true, false),
        task("retry", "failed", true, false),
        task("cleanup", "canceled", false, true),
    ];
    for index in 0..JOURNAL_MAX_TASKS + 1 {
        let mut completed = task(&format!("done-{index}"), "done", false, false);
        completed.updated_at = Some(1000 + index as u64);
        tasks.push(completed);
    }
    let kept = select_journal_tasks(&tasks, JOURNAL_MAX_TASKS);
    assert_eq!(kept.len(), JOURNAL_MAX_TASKS);
    assert_eq!(
        kept[..4]
            .iter()
            .map(|task| task.id.as_str())
            .collect::<Vec<_>>(),
        vec!["active", "paused", "retry", "cleanup"]
    );
    let required_only = select_journal_tasks(&tasks, 1);
    assert_eq!(required_only.len(), 4);
}

#[test]
fn live_history_releases_completed_manifests_but_retains_recovery_data() {
    let manifest = TransferManifest {
        storage: ManifestStorage::New,
        version: 1,
        directories: vec!["keep-directory".into()],
        files: vec![serde_json::from_value(serde_json::json!({
            "relativePath": "file", "sourcePath": "/source/file",
            "destinationPath": "/target/file", "partialPath": "/target/file.fileterm-part",
            "sourceIdentity": {"size": 10}, "status": "done", "transferredBytes": 10
        }))
        .unwrap()],
    };
    let mut tasks = vec![
        task("active", "running", false, false),
        task("paused", "paused", true, false),
        task("retry", "failed", true, false),
        task("cleanup", "canceled", false, true),
    ];
    for task in &mut tasks {
        task.manifest = Some(manifest.clone());
    }
    for index in 0..5000 {
        let mut completed = task(&format!("done-{index}"), "done", false, false);
        completed.updated_at = Some(index);
        completed.manifest = Some(manifest.clone());
        tasks.push(completed);
        prune_transfer_history(&mut tasks);
        assert!(tasks.len() <= JOURNAL_MAX_TASKS);
    }
    for task in &tasks[..4] {
        assert_eq!(task.manifest.as_ref().unwrap().files.len(), 1);
        assert_eq!(task.manifest.as_ref().unwrap().directories.len(), 1);
    }
    for task in &tasks[4..] {
        let manifest = task.manifest.as_ref().unwrap();
        assert_eq!(manifest.files.capacity(), 0);
        assert_eq!(manifest.directories.capacity(), 0);
    }
    assert_eq!(tasks[4].id, "done-4804");
    assert_eq!(tasks.last().unwrap().id, "done-4999");
    let mut protected = (0..250)
        .map(|index| task(&index.to_string(), "paused", true, false))
        .collect();
    prune_transfer_history(&mut protected);
    assert_eq!(protected.len(), 250);
    let mut oversized = Vec::with_capacity(50_000);
    oversized.push(task("done", "done", false, false));
    prune_transfer_history(&mut oversized);
    assert!(oversized.capacity() <= JOURNAL_MAX_TASKS * 2);
}

#[test]
fn journal_missing_corrupt_and_backup_recovery_are_distinct() {
    let root = std::env::temp_dir().join(format!("fileterm-journal-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("journal.json");
    let backup = root.join("journal.bak");
    let read = || {
        read_legacy_journal(&path, Some(&backup), None)
            .map(|snapshot| snapshot.map(|s| s.tasks).unwrap_or_default())
    };
    assert!(read().unwrap().is_empty());
    std::fs::write(&path, b"truncated").unwrap();
    assert!(read().is_err());
    std::fs::write(&backup, b"also truncated").unwrap();
    assert!(read().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"truncated");
    let journal = TransferJournal {
        version: JOURNAL_VERSION,
        transfers: vec![task("recover", "running", true, false)],
    };
    std::fs::write(&backup, serde_json::to_vec(&journal).unwrap()).unwrap();
    let recovered = read().unwrap();
    assert_eq!(recovered[0].id, "recover");
    assert_eq!(recovered[0].status, "paused");
    std::fs::write(
        &path,
        serde_json::to_vec(&TransferJournal {
            version: 1,
            transfers: vec![task("legacy", "paused", true, false)],
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(read().unwrap()[0].id, "legacy");
    std::fs::write(
        &path,
        serde_json::to_vec(&TransferJournal {
            version: JOURNAL_VERSION + 1,
            transfers: vec![],
        })
        .unwrap(),
    )
    .unwrap();
    assert!(read().unwrap_err().to_string().contains("版本"));
    std::fs::write(&path, br#"{"version":4,"transfers":[{"newField":true}]}"#).unwrap();
    assert!(read().unwrap_err().to_string().contains("版本"));
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn resume_skips_incompatible_tabs_and_prefers_original() {
    use crate::services::workspace::{ConnectionCapabilities, WorkspaceTab, WorkspaceTabStatus};
    use serde_json::json;
    let root = std::env::temp_dir();
    let runtime = crate::runtime::StandaloneRuntime::new(root.clone(), root.clone(), root);
    let app = AppHandle::from_web(runtime.clone());
    let workspace = &runtime.workspace;
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    for (id, mode) in [("first", "root"), ("second", "user"), ("third", "user")] {
        workspace.tabs.write().await.push(WorkspaceTab {
            id: id.into(),
            profile_id: "fixture-profile".into(),
            session_type: "sftp".into(),
            title: "Fixture".into(),
            layout: "file-only".into(),
            status: WorkspaceTabStatus::Connected,
            is_background: false,
            source: None,
            pane_root: None,
            pane_root_tab_id: None,
        });
        let mut session: crate::services::SessionSnapshot = serde_json::from_value(json!({
        "profileId": "fixture-profile", "aiSessionRevision": "1", "accessHost": "fixture:22", "summary": "Fixture",
        "terminalTranscript": "", "remotePath": "/", "followShellCwd": false, "remoteFilesLoading": false,
        "remoteFiles": [], "fileAccessMode": mode, "hasReusableSudoAuth": false, "connected": true,
        "capabilities": ConnectionCapabilities::for_session_type("sftp")
    })).unwrap();
        session.transfer_endpoint = Some("fixture-endpoint".into());
        workspace.sessions.write().await.insert(id.into(), session);

        workspace
            .workers
            .write()
            .await
            .insert(id.into(), tx.clone());
    }
    for (preferred, expected) in [("first", "second"), ("third", "third")] {
        assert_eq!(
            find_refreshable_tab(
                &app,
                "fixture-profile",
                Some("user"),
                "fixture-endpoint",
                Some(preferred)
            )
            .await
            .as_deref(),
            Some(expected)
        );
    }
    assert!(
        find_refreshable_tab(&app, "fixture-profile", Some("user"), "other", None)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn failed_copy_journal_write_releases_target() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let runtime = crate::runtime::StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
    let app = AppHandle::from_web(runtime.clone());
    ensure_loaded(&app).await.unwrap();
    let path = root.join(crate::storage::TRANSFER_DATABASE);
    std::fs::rename(&path, root.join("held.db")).unwrap();
    std::fs::create_dir(&path).unwrap();
    let mut copy = task("copy", "queued", true, false);
    copy.direction = "copy".into();
    copy.destination_path = Some("/target".into());
    assert!(insert_and_start_transfer(&app, copy).await.is_err());
    assert!(runtime.workspace.transfers.read().await.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
