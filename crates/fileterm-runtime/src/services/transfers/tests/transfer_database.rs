use super::*;
use crate::runtime::StandaloneRuntime;
use crate::storage::TRANSFER_DATABASE;
use rusqlite::Connection;
use serde_json::json;
use std::fs;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("fileterm-sqlite-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        Self(root.canonicalize().unwrap())
    }

    fn app(&self) -> AppHandle {
        AppHandle::from_web(StandaloneRuntime::new(
            self.0.clone(),
            self.0.clone(),
            self.0.clone(),
        ))
    }

    fn legacy(&self, version: u8, tasks: Value) -> Vec<u8> {
        let bytes = serde_json::to_vec(&json!({"version":version,"transfers":tasks})).unwrap();
        fs::write(self.0.join("transfer-journal.json"), &bytes).unwrap();
        bytes
    }

    fn db(&self) -> Connection {
        Connection::open(self.0.join(TRANSFER_DATABASE)).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn folder(root: &Path) -> Value {
    let dir = root.join("documents");
    let file = |name: &str, status: &str, bytes: u64| {
        json!({
            "relativePath": name, "sourcePath": format!("/source/{name}"),
            "destinationPath": dir.join(name), "partialPath": dir.join(format!("{name}.job.fileterm-part")),
            "sourceIdentity":{"size": 6,"modifiedAt": 123.7}, "status": status, "transferredBytes": bytes
        })
    };
    json!({
        "id":"job","direction":"download","name":"documents","status":"running","resumable":true,
        "profileId":"fixture-profile","sessionType":"sftp","endpoint":"fixture-endpoint",
        "fileAccessMode":"user","downloadRoot":root,"tabId":"old-tab","targetType":"folder",
        "sourcePath":"/source","destinationPath":dir,"progress":60.0,"speed":"10 MB/s",
        "transferredBytes":7,"totalBytes":12,"conflictPolicy":"replace",
        "manifest":{"version":1,"directories":[dir],"files":[
            file("done", "done", 6), file("部分", "running", 1)
        ]}
    })
}

#[tokio::test]
async fn old_history_is_imported_once_and_clear_never_resurrects_it() {
    let fixture = Fixture::new();
    let original = fixture.legacy(
        1,
        json!([
            {"id":"old","name":"finished","direction":"upload","status":"done","progress":100},
            {"id":"legacy","name":"old root","direction":"upload","status":"running","progress":7,
             "resumable":true,"fileAccessMode":"root","destinationPath":"/root/old",
             "partialPath":"/tmp/fileterm-root-upload-existing.part"}
        ]),
    );
    let app = fixture.app();
    let tasks = list(&app).await.unwrap();
    assert_eq!(tasks.len(), 2);
    let root_task = task_for(&app, "legacy").await.unwrap();
    assert_eq!(root_task.status, "paused");
    assert_eq!(
        root_task.staging_path.as_deref(),
        Some("/tmp/fileterm-root-upload-existing.part")
    );
    assert_eq!(
        root_task.partial_path.as_deref(),
        Some("/root/old.fileterm-part")
    );
    clear(&app, vec!["old".into(), "legacy".into()])
        .await
        .unwrap();
    assert_eq!(
        fs::read(fixture.0.join("transfer-journal.json")).unwrap(),
        original
    );
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "legacy");
    assert_eq!(tasks[0].staging_path, root_task.staging_path);
}

#[tokio::test]
async fn migrates_backup_with_copy_endpoints_and_never_reimports_an_empty_database() {
    let fixture = Fixture::new();
    let backup = fixture.legacy(
        2,
        json!([{
            "id":"copy","direction":"copy","name":"file","status":"failed","progress":35,
            "resumable":true,"profileId":"target","conflictPolicy":"skip","copySource":{
                "profileId":"source","tabId":"s","name":"A","targetName":"B",
                "sourceEndpoint":"server-a","targetEndpoint":"server-b","replaceExisting":false
            },"manifest":{"version":1,"directories":[],"files":[{
                "relativePath":"foo","sourcePath":"/foo","destinationPath":"/bar",
                "partialPath":"/bar.copy.fileterm-part","sourceIdentity":{"size":9},
                "status":"running","transferredBytes":3
            }]}
        }]),
    );
    fs::write(fixture.0.join("transfer-journal.json.bak"), &backup).unwrap();
    fs::write(fixture.0.join("transfer-journal.json"), b"partial").unwrap();
    ensure_loaded(&fixture.app()).await.unwrap();
    let app = fixture.app();
    let copy = task_for(&app, "copy").await.unwrap();
    let endpoints = copy.copy_source.unwrap();
    assert_eq!(endpoints.source_endpoint, "server-a");
    assert_eq!(endpoints.target_endpoint, "server-b");
    assert_eq!(copy.conflict_policy, Some(TransferConflictPolicy::Skip));
    let entry = &copy.manifest.as_ref().unwrap().files[0];
    assert_eq!(entry.partial_path, "/bar.copy.fileterm-part");
    assert_eq!(entry.transferred_bytes, 3);
    patch_task(
        &app,
        "copy",
        |t| {
            t.status = "done".into();
            t.resumable = false;
        },
        PatchDelivery::PersistedEvent,
    )
    .await
    .unwrap();
    clear(&app, vec!["copy".into()]).await.unwrap();
    assert!(list(&fixture.app()).await.unwrap().is_empty());
    assert_eq!(
        fixture
            .db()
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn rollback_is_retryable_and_neither_corruption_nor_future_schemas_reset_data() {
    let fixture = Fixture::new();
    let app = fixture.app();
    let job = folder(&fixture.0);
    let original = fixture.legacy(3, json!([job, job]));
    assert!(list(&app).await.is_err());
    assert_eq!(
        fixture
            .db()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        fs::read(fixture.0.join("transfer-journal.json")).unwrap(),
        original
    );
    fs::write(fixture.0.join("transfer-journal.json"), b"{").unwrap();
    assert!(list(&app).await.is_err());
    fixture.legacy(4, json!([job]));
    assert!(list(&app).await.is_err());
    fixture.legacy(3, json!([job]));
    assert_eq!(list(&app).await.unwrap().len(), 1);
    fixture
        .db()
        .execute_batch("PRAGMA user_version=100")
        .unwrap();
    assert!(list(&fixture.app()).await.is_err());
    assert_eq!(
        fixture
            .db()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        100
    );
    fs::write(fixture.0.join(TRANSFER_DATABASE), b"damaged database").unwrap();
    assert!(list(&fixture.app()).await.is_err());
    assert_eq!(
        fs::read(fixture.0.join(TRANSFER_DATABASE)).unwrap(),
        b"damaged database"
    );
}

#[tokio::test]
async fn only_changed_entries_are_written_and_failed_batches_are_retryable() {
    let fixture = Fixture::new();
    let mut job = folder(&fixture.0);
    let files = job["manifest"]["files"].as_array_mut().unwrap();
    for i in files.len()..10_000 {
        let mut entry = files[0].clone();
        entry["relativePath"] = json!(format!("item-{i}"));
        entry["sourcePath"] = json!(format!("/source/item-{i}"));
        entry["destinationPath"] = json!(fixture.0.join(format!("documents/item-{i}")));
        entry["partialPath"] = json!(fixture
            .0
            .join(format!("documents/item-{i}.job.fileterm-part")));
        files.push(entry);
    }
    job["totalBytes"] = json!(60_000);
    fixture.legacy(3, json!([job]));
    let app = fixture.app();
    ensure_loaded(&app).await.unwrap();
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let tasks = state.transfers.read().await;
    assert!(matches!(
        tasks[0].manifest.as_ref().unwrap().storage,
        ManifestStorage::Deferred { files: 10_000, .. }
    ));
    drop(tasks);
    let mut manifest = task_for(&app, "job").await.unwrap().manifest.unwrap();
    assert_eq!(manifest.files.len(), 10_000);
    let stale = fixture.app();
    ensure_loaded(&stale).await.unwrap();
    let db = fixture.db();
    db.execute_batch("
        CREATE TRIGGER reject_replacement BEFORE DELETE ON files BEGIN SELECT RAISE(ABORT,'replace'); END;
        CREATE TRIGGER reject_untouched BEFORE UPDATE ON files WHEN old.position<>1 BEGIN SELECT RAISE(ABORT,'unchanged'); END;
    ").unwrap();
    manifest.files[1].transferred_bytes = 4;
    patch_task(
        &app,
        "job",
        |t| sync_directory_manifest(&mut t.manifest, &manifest, Some(1)),
        PatchDelivery::Silent,
    )
    .await
    .unwrap();
    persist(&app).await.unwrap();
    assert!(persist(&stale).await.is_err());
    db.execute_batch("DROP TRIGGER reject_replacement; DROP TRIGGER reject_untouched;
        CREATE TRIGGER fail_next BEFORE UPDATE ON files BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    manifest.files[1].transferred_bytes = 5;
    assert!(patch_task(
        &app,
        "job",
        |t| sync_directory_manifest(&mut t.manifest, &manifest, Some(1)),
        PatchDelivery::PersistedEvent
    )
    .await
    .is_err());
    let read_bytes = || {
        db.query_row(
            "SELECT transferred_bytes FROM files WHERE position=1",
            [],
            |r| r.get::<_, u64>(0),
        )
        .unwrap()
    };
    assert_eq!(read_bytes(), 4);
    db.execute_batch("DROP TRIGGER fail_next;").unwrap();
    persist(&app).await.unwrap();
    assert_eq!(read_bytes(), 5);
    db.execute_batch("DELETE FROM files WHERE position=1;")
        .unwrap();
    assert!(task_for(&fixture.app(), "job").await.is_err());
}

async fn transfer_worker(
    app: &AppHandle,
    endpoint: &str,
) -> tokio::sync::mpsc::Receiver<WorkerCmd> {
    use crate::services::workspace::{
        ConnectionCapabilities, WorkspaceState, WorkspaceTab, WorkspaceTabStatus,
    };
    let state = app.state::<WorkspaceState>();
    state.tabs.write().await.push(WorkspaceTab {
        id: "new-tab".into(),
        profile_id: "fixture-profile".into(),
        session_type: "sftp".into(),
        title: "fixture".into(),
        layout: "file-only".into(),
        status: WorkspaceTabStatus::Connected,
        is_background: false,
        source: None,
        pane_root: None,
        pane_root_tab_id: None,
    });
    let mut session: crate::services::SessionSnapshot = serde_json::from_value(json!({
        "profileId":"fixture-profile","aiSessionRevision":"1","accessHost":"fixture:22",
        "summary":"fixture","terminalTranscript":"","remotePath":"/","followShellCwd":false,
        "remoteFilesLoading":false,"remoteFiles":[],"fileAccessMode":"user","hasReusableSudoAuth":false,
        "connected":true,"capabilities":ConnectionCapabilities::for_session_type("sftp")
    })).unwrap();
    session.transfer_endpoint = Some(endpoint.into());
    state
        .sessions
        .write()
        .await
        .insert("new-tab".into(), session);
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    state.workers.write().await.insert("new-tab".into(), tx);
    rx
}

#[tokio::test]
async fn migrated_downloads_and_upload_use_actual_checkpoints_after_restart() {
    use crate::sessions::TransferFileStat;
    use std::io::Write;
    let fixture = Fixture::new();
    let root = &fixture.0;
    let dir = root.join("documents");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("done"), b"cached").unwrap();
    let partial = dir.join("部分.job.fileterm-part");
    let single = root.join("single.one.fileterm-part");
    let source = root.join("upload");
    fs::write(&partial, b"abc").unwrap();
    fs::write(&single, b"abc").unwrap();
    fs::write(&source, b"abcdef").unwrap();
    let mut directory_task = folder(root);
    directory_task["updatedAt"] = json!(10);
    directory_task["manifest"]["files"][1]["status"] = json!("pending");
    directory_task["manifest"]["files"][1]["transferredBytes"] = json!(0);
    fixture.legacy(3, json!([directory_task]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    // Downgrade and let the old client add a download and upload before upgrading again.
    directory_task["updatedAt"] = json!(20);
    // The application can crash before the first file progress event reaches the journal.
    fixture.legacy(3, json!([directory_task,{
        "id":"one","direction":"download","name":"single","progress":15,"status":"paused",
        "transferredBytes":1,"resumable":true,"sessionType":"sftp","profileId":"fixture-profile",
        "fileAccessMode":"user","endpoint":"fixture-endpoint","downloadRoot":root,
        "sourceIdentity":{"size":6,"modifiedAt":123},"sourcePath":"/source/single",
        "destinationPath":root.join("single"),"partialPath":single
    },{
        "id":"two","direction":"upload","name":"upload","progress":15,"status":"paused",
        "transferredBytes":1,"resumable":true,"sessionType":"sftp","profileId":"fixture-profile",
        "fileAccessMode":"user","endpoint":"fixture-endpoint","sourceIdentity":{"size":6},
        "sourcePath":source,"destinationPath":"/dest","partialPath":"/dest.two.fileterm-part"
    }]));
    let initial = list(&fixture.app()).await.unwrap();
    assert_eq!(initial.len(), 3);
    assert!(initial[0].endpoint.is_none() && initial[0].download_root.is_none());
    assert!(initial[0].manifest.as_ref().unwrap().files.is_empty());
    assert_eq!(fs::read(&partial).unwrap(), b"abc");
    let app = fixture.app();
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let mut rx = transfer_worker(&app, "other-endpoint").await;
    // A cold resume must not wait on the lifecycle lock held by startup cleanup.
    let mismatch = tokio::time::timeout(Duration::from_secs(3), resume(&app, "job".into()))
        .await
        .unwrap()
        .unwrap_err();
    assert!(mismatch.to_string().contains("原传输线路"));
    state
        .sessions
        .write()
        .await
        .get_mut("new-tab")
        .unwrap()
        .transfer_endpoint = Some("fixture-endpoint".into());
    let worker = tokio::spawn(async move {
        let mut downloads = Vec::new();
        let mut uploaded = false;
        let mut committed = false;
        while let Some(command) = rx.recv().await {
            match command {
                WorkerCmd::StatRemoteFile {
                    path, respond_to, ..
                } => {
                    let size = if path == "/dest.two.fileterm-part" && !uploaded {
                        2
                    } else {
                        6
                    };
                    respond_to
                        .send(Ok(Some(TransferFileStat {
                            size,
                            modified_at: Some(123),
                        })))
                        .unwrap();
                }
                WorkerCmd::DownloadRemoteFile {
                    local_path,
                    remote_path,
                    resume_offset,
                    respond_to,
                    ..
                } => {
                    assert_eq!(resume_offset, 3);
                    assert_eq!(fs::read(&local_path).unwrap(), b"abc");
                    fs::OpenOptions::new()
                        .append(true)
                        .open(local_path)
                        .unwrap()
                        .write_all(b"def")
                        .unwrap();
                    downloads.push(remote_path);
                    respond_to.send(Ok(())).unwrap();
                }
                WorkerCmd::UploadLocalFile {
                    remote_path,
                    resume_offset,
                    respond_to,
                    ..
                } => {
                    assert_eq!(resume_offset, 2);
                    assert_eq!(remote_path, "/dest.two.fileterm-part");
                    uploaded = true;
                    respond_to.send(Ok(())).unwrap();
                }
                WorkerCmd::ReplaceRemoteFile {
                    partial_path,
                    destination_path,
                    respond_to,
                    ..
                } => {
                    assert!(uploaded);
                    assert_eq!(partial_path, "/dest.two.fileterm-part");
                    assert_eq!(destination_path, "/dest");
                    committed = true;
                    respond_to.send(Ok(())).unwrap();
                }
                WorkerCmd::ListRemoteFiles { respond_to, .. } => {
                    respond_to.send(Ok(vec![])).unwrap();
                }
                _ => panic!("unexpected transfer command"),
            }
        }
        (downloads, committed)
    });
    for id in ["job", "one", "two"] {
        resume(&app, id.into()).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            while state.transfer_runs.read().await.contains_key(id) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        let finished = task_for(&app, id).await.unwrap();
        assert!(finished.done(), "{id}: {:?}", finished.message);
    }
    state.workers.write().await.remove("new-tab");
    let (downloads, committed) = worker.await.unwrap();
    assert_eq!(downloads, ["/source/部分", "/source/single"]);
    assert!(committed);
    assert_eq!(fs::read(dir.join("done")).unwrap(), b"cached");
    assert_eq!(fs::read(dir.join("部分")).unwrap(), b"abcdef");
    assert_eq!(fs::read(root.join("single")).unwrap(), b"abcdef");
    assert!(!partial.exists() && !single.exists());
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks.iter().all(TransferTask::done));
}

fn completed(id: &str, created: u64) -> Value {
    json!({"id":id, "name":id, "direction":"download", "progress":100,
           "createdAt":created,"updatedAt":created,"status":"done"})
}

#[tokio::test]
async fn repeated_downgrades_add_new_ids_without_restoring_cleared_or_pruned_tasks() {
    let fixture = Fixture::new();
    let a = completed("a", 1);
    let b = completed("b", 2);
    let c = completed("c", 3);
    fixture.legacy(3, json!([a, b]));
    let app = fixture.app();
    clear(&app, vec!["a".into()]).await.unwrap();
    // The old app rewrites a cleared row with a fresh timestamp and omits b.
    let json = fixture.legacy(3, json!([completed("a", 8), c]));
    let next = fixture.app();
    let tasks = list(&next).await.unwrap();
    assert_eq!(
        tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["b", "c"]
    );
    assert_eq!(
        fs::read(fixture.0.join("transfer-journal.json")).unwrap(),
        json
    );
    let rev = || {
        fixture
            .db()
            .query_row("SELECT revision FROM journal", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    let revision = rev();
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 2);
    assert_eq!(revision, rev());
    clear(&next, vec!["b".into(), "c".into()]).await.unwrap();
    fixture.legacy(3, json!([]));
    assert!(list(&fixture.app()).await.unwrap().is_empty());
    fixture.legacy(3, json!([a, b, c, completed("d", 4)]));
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "d");

    let all: Vec<_> = (0..=JOURNAL_MAX_TASKS)
        .map(|i| completed(&format!("batch-{i}"), i as u64 + 10))
        .collect();
    fixture.legacy(3, json!(all));
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), JOURNAL_MAX_TASKS);
    assert!(!tasks.iter().any(|t| t.id == "batch-0"));
    fixture.legacy(
        3,
        json!([completed("batch-0", 9_999), completed("d", 10_000)]),
    );
    let tasks = list(&fixture.app()).await.unwrap();
    assert!(!tasks
        .iter()
        .any(|t| matches!(t.id.as_str(), "batch-0" | "d")));
}

#[tokio::test]
async fn upgrading_a_v1_database_only_adds_provably_new_missing_ids() {
    let fixture = Fixture::new();
    fixture.legacy(3, json!([completed("kept", 2)]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    let db = fixture.db();
    db.execute_batch(
        "DROP TABLE legacy_seen;
         ALTER TABLE journal DROP COLUMN legacy_digest;
         ALTER TABLE journal DROP COLUMN legacy_floor;
         PRAGMA user_version = 1;",
    )
    .unwrap();
    let later = now_ms() + 60_000;
    let mut removed = completed("removed", 1);
    removed["updatedAt"] = json!(later);
    fixture.legacy(3, json!([removed, completed("new", later)]));
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(
        tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["kept", "new"]
    );
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    fixture.legacy(
        3,
        json!([
            completed("removed", later + 1),
            completed("later", later + 2)
        ]),
    );
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(
        tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["kept", "new", "later"]
    );
}

#[tokio::test]
async fn broken_legacy_snapshots_do_not_hide_sqlite_and_failed_imports_retry_atomically() {
    let fixture = Fixture::new();
    let a = completed("a", 1);
    let b = completed("b", 2);
    fixture.legacy(3, json!([a]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    let db = fixture.db();
    let digest = || {
        db.query_row("SELECT legacy_digest FROM journal", [], |r| {
            r.get::<_, Vec<u8>>(0)
        })
        .unwrap()
    };
    let original = digest();
    let candidate = fixture.legacy(3, json!([a, b]));
    fs::write(fixture.0.join("transfer-journal.json.bak"), &candidate).unwrap();
    fs::write(fixture.0.join("transfer-journal.json"), b"{").unwrap();
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    fixture.legacy(4, json!([a, b]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    fixture.legacy(3, json!([b, b]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    assert_eq!(digest(), original);
    db.execute_batch(
        "CREATE TRIGGER fail_import BEFORE INSERT ON tasks WHEN NEW.id='b'
         BEGIN SELECT RAISE(ABORT,'test rollback'); END;",
    )
    .unwrap();
    fixture.legacy(3, json!([a, b]));
    let app = fixture.app();
    assert!(list(&app).await.is_err());
    assert_eq!(digest(), original);
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM legacy_seen WHERE id='b'", [], |r| r
            .get::<_, i64>(
            0
        ))
        .unwrap(),
        0
    );
    db.execute_batch("DROP TRIGGER fail_import;").unwrap();
    assert_eq!(list(&app).await.unwrap().len(), 2);
    assert_ne!(digest(), original);
}

#[tokio::test]
async fn incremental_directory_merge_checks_identity_and_preserves_the_latest_checkpoint() {
    let fixture = Fixture::new();
    let mut job = folder(&fixture.0);
    job["updatedAt"] = json!(100);
    fixture.legacy(3, json!([job]));
    let current = task_for(&fixture.app(), "job").await.unwrap();
    assert_eq!(current.updated_at, Some(100));
    let db = fixture.db();
    db.execute_batch("CREATE TRIGGER reject_replace BEFORE DELETE ON files BEGIN SELECT RAISE(ABORT,'replace'); END;
       CREATE TRIGGER reject_unchanged BEFORE UPDATE ON files WHEN OLD.position=0 BEGIN SELECT RAISE(ABORT,'unchanged'); END;").unwrap();
    job["updatedAt"] = json!(200);
    job["transferredBytes"] = json!(10);
    job["manifest"]["files"][1]["transferredBytes"] = json!(4);
    fixture.legacy(3, json!([job]));
    let current = task_for(&fixture.app(), "job").await.unwrap();
    assert_eq!(current.updated_at, Some(200));
    assert_eq!(current.status, "paused");
    assert_eq!(current.manifest.unwrap().files[1].transferred_bytes, 4);
    let mut stale = job.clone();
    stale["updatedAt"] = json!(120);
    let mut less = job.clone();
    less["updatedAt"] = json!(300);
    less["manifest"]["files"][1]["transferredBytes"] = json!(1);
    let mut wrong_server = job.clone();
    wrong_server["updatedAt"] = json!(310);
    wrong_server["endpoint"] = json!("other");
    let mut wrong_path = job.clone();
    wrong_path["updatedAt"] = json!(320);
    wrong_path["manifest"]["files"][1]["partialPath"] = json!("another.fileterm-part");
    let mut wrong_source = job.clone();
    wrong_source["updatedAt"] = json!(330);
    wrong_source["manifest"]["files"][1]["sourceIdentity"]["size"] = json!(7);
    let mut cleanup = job.clone();
    cleanup["updatedAt"] = json!(340);
    cleanup["cleanupPending"] = json!(true);
    for candidate in [stale, less, wrong_server, wrong_path, wrong_source, cleanup] {
        fixture.legacy(3, json!([candidate]));
        let current = task_for(&fixture.app(), "job").await.unwrap();
        assert_eq!(current.updated_at, Some(200));
        assert_eq!(current.endpoint.as_deref(), Some("fixture-endpoint"));
        assert_eq!(current.manifest.unwrap().files[1].transferred_bytes, 4);
    }
}

#[tokio::test]
async fn conflicting_new_task_waits_for_the_current_target_to_be_released() {
    let fixture = Fixture::new();
    let job = folder(&fixture.0);
    fixture.legacy(3, json!([job]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    let mut other = job.clone();
    other["id"] = json!("other");
    fixture.legacy(3, json!([job, other]));
    let app = fixture.app();
    assert_eq!(list(&app).await.unwrap().len(), 1);
    patch_task(
        &app,
        "job",
        |t| {
            t.status = "done".into();
            t.resumable = false;
        },
        PatchDelivery::PersistedEvent,
    )
    .await
    .unwrap();
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), 2);
    assert!(tasks[0].done());
    assert_eq!(tasks[1].id, "other");
}

#[tokio::test]
async fn old_client_completion_cannot_drop_a_present_download_checkpoint() {
    let fixture = Fixture::new();
    let partial = fixture.0.join("file.single.fileterm-part");
    fs::write(&partial, b"abc").unwrap();
    let mut job = json!({"id":"single", "direction":"download","name":"file","progress":50,
        "status":"paused","resumable":true,"endpoint":"server","updatedAt":10,
        "destinationPath":fixture.0.join("file"),"partialPath":partial,
        "sourceIdentity":{"size":6},"transferredBytes":3});
    fixture.legacy(3, json!([job]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 1);
    job["status"] = json!("done");
    job["resumable"] = json!(false);
    job["progress"] = json!(100);
    job["updatedAt"] = json!(20);
    job["transferredBytes"] = json!(6);
    fixture.legacy(3, json!([job]));
    assert!(list(&fixture.app()).await.unwrap()[0].resumable);
    assert_eq!(fs::read(&partial).unwrap(), b"abc");
    fs::write(fixture.0.join("file"), b"abcdef").unwrap();
    fs::remove_file(&partial).unwrap();
    job["updatedAt"] = json!(30);
    fixture.legacy(3, json!([job]));
    assert!(list(&fixture.app()).await.unwrap()[0].done());
}

#[tokio::test]
async fn a_passive_instance_does_not_interrupt_the_active_writer() {
    let fixture = Fixture::new();
    fixture.legacy(3, json!([folder(&fixture.0)]));
    let writer = fixture.app();
    patch_task(
        &writer,
        "job",
        |task| task.status = "running".into(),
        PatchDelivery::PersistedEvent,
    )
    .await
    .unwrap();
    let reader = fixture.app();
    assert_eq!(list(&reader).await.unwrap()[0].status, "paused");
    clear(&reader, vec!["job".into()]).await.unwrap();
    shutdown(&reader).await.unwrap();
    let db = fixture.db();
    let status = || {
        db.query_row(
            "SELECT json_extract(summary, '$.status') FROM tasks WHERE id='job'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    assert_eq!(status(), "running");
    patch_task(
        &writer,
        "job",
        |task| task.status = "paused".into(),
        PatchDelivery::PersistedEvent,
    )
    .await
    .unwrap();
    assert_eq!(status(), "paused");
    let idle = fixture.app();
    shutdown(&idle).await.unwrap();
    persist(&writer).await.unwrap();
}

#[tokio::test]
async fn idle_shutdown_retries_a_failed_clear_and_retains_its_removal_marker() {
    let fixture = Fixture::new();
    fixture.legacy(3, json!([completed("old", 1)]));
    let app = fixture.app();
    ensure_loaded(&app).await.unwrap();
    let db = fixture.db();
    db.execute_batch(
        "CREATE TRIGGER block_clear BEFORE DELETE ON tasks BEGIN SELECT RAISE(ABORT,'test'); END;",
    )
    .unwrap();
    assert!(clear(&app, vec!["old".into()]).await.is_err());
    db.execute_batch("DROP TRIGGER block_clear;").unwrap();
    shutdown(&app).await.unwrap();
    fixture.legacy(3, json!([completed("old", 10), completed("new", 11)]));
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "new");
}

#[tokio::test]
async fn out_of_range_legacy_integers_do_not_block_existing_or_valid_new_tasks() {
    let fixture = Fixture::new();
    fixture.legacy(3, json!([completed("kept", 1)]));
    ensure_loaded(&fixture.app()).await.unwrap();
    let mut bad = folder(&fixture.0);
    bad["manifest"]["files"][1]["sourceIdentity"]["modifiedAt"] = json!(u64::MAX);
    fixture.legacy(3, json!([bad, completed("new", 2)]));
    let tasks = list(&fixture.app()).await.unwrap();
    assert_eq!(
        tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["kept", "new"]
    );
    fixture.legacy(3, json!([folder(&fixture.0)]));
    assert_eq!(list(&fixture.app()).await.unwrap().len(), 3);
}

#[tokio::test]
async fn quit_checkpoint_retries_failed_writes_and_guards_restart() {
    let fixture = Fixture::new();
    let app = fixture.app();
    ensure_loaded(&app).await.unwrap();
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let partial = fixture.0.join("documents/部分.job.fileterm-part");
    fs::create_dir_all(partial.parent().unwrap()).unwrap();
    fs::write(&partial, b"a").unwrap();
    state
        .transfers
        .write()
        .await
        .push(serde_json::from_value(folder(&fixture.0)).unwrap());
    let db = fixture.db();
    db.execute_batch("CREATE TRIGGER fail_checkpoint BEFORE INSERT ON tasks BEGIN SELECT RAISE(ABORT,'test checkpoint'); END;").unwrap();
    assert!(shutdown_checkpoint(&app).await.is_err());
    assert!(state.transfer_lifecycle.try_lock().is_ok());
    db.execute_batch("DROP TRIGGER fail_checkpoint;").unwrap();
    let guard = shutdown_checkpoint(&app).await.unwrap();
    assert!(state.transfer_lifecycle.try_lock().is_err());
    drop(guard);
    assert!(state.transfer_lifecycle.try_lock().is_ok());
    let restored = list(&fixture.app()).await.unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].status, "paused");
    assert_eq!(restored[0].transferred_bytes, Some(7));
    assert!(restored[0].resumable);
    assert_eq!(fs::read(&partial).unwrap(), b"a");
}

#[tokio::test]
async fn quitting_mid_download_resumes_at_the_flushed_offset_after_restart() {
    use std::io::Write;
    let fixture = Fixture::new();
    let root = &fixture.0;
    let partial = root.join("single.one.fileterm-part");
    fs::write(&partial, b"a").unwrap();
    fixture.legacy(3, json!([{
        "id":"one","direction":"download","name":"single","progress":15,"status":"paused",
        "transferredBytes":1,"resumable":true,"sessionType":"sftp","profileId":"fixture-profile",
        "fileAccessMode":"user","endpoint":"fixture-endpoint","downloadRoot":root,
        "sourceIdentity":{"size":6,"modifiedAt":123},"sourcePath":"/source/single",
        "destinationPath":root.join("single"),"partialPath":partial
    }]));
    for offset in [1, 3] {
        let app = fixture.app();
        let mut rx = transfer_worker(&app, "fixture-endpoint").await;
        let (ready, started) = tokio::sync::oneshot::channel();
        let worker = tokio::spawn(async move {
            while let Some(cmd) = rx.recv().await {
                match cmd {
                    WorkerCmd::StatRemoteFile { respond_to, .. } => {
                        respond_to
                            .send(Ok(Some(crate::sessions::TransferFileStat {
                                size: 6,
                                modified_at: Some(123),
                            })))
                            .unwrap();
                    }
                    WorkerCmd::DownloadRemoteFile {
                        local_path,
                        resume_offset,
                        cancel,
                        respond_to,
                        ..
                    } => {
                        assert_eq!(resume_offset, offset);
                        let mut file = fs::OpenOptions::new()
                            .append(true)
                            .open(local_path)
                            .unwrap();
                        file.write_all(if offset == 1 { b"bc" } else { b"def" })
                            .unwrap();
                        file.sync_all().unwrap();
                        drop(file);
                        ready.send(()).unwrap();
                        if offset == 1 {
                            cancel.cancelled().await;
                        }
                        let _ = respond_to.send(Ok(()));
                        return;
                    }
                    _ => panic!("unexpected command"),
                }
            }
        });
        resume(&app, "one".into()).await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), started)
            .await
            .unwrap()
            .unwrap();
        if offset == 1 {
            let guard = shutdown_checkpoint(&app).await.unwrap();
            assert_eq!(fs::read(&partial).unwrap(), b"abc");
            assert_eq!(task_for(&app, "one").await.unwrap().status, "paused");
            drop(guard);
        }
        worker.await.unwrap();
        let state = app.state::<crate::services::workspace::WorkspaceState>();
        tokio::time::timeout(Duration::from_secs(5), async {
            while !state.transfer_runs.read().await.is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
    assert_eq!(fs::read(root.join("single")).unwrap(), b"abcdef");
    assert!(!partial.exists());
    assert!(task_for(&fixture.app(), "one").await.unwrap().done());
}
