//! SQLite owns task metadata only. Checkpoint bytes stay beside the destination.
use super::{
    ensure_transfer_target_is_free, interrupt_loaded_task, prune_transfer_history,
    read_legacy_journal, transfer_error, AppError, ManifestStorage, TransferFileIdentity,
    TransferManifest, TransferManifestEntry, TransferTask,
};
use crate::storage::{open_transfer_database, TRANSFER_DATABASE};
use rusqlite::{params, Connection, OpenFlags, Transaction, TransactionBehavior};
use std::{collections::HashSet, path::Path};

const SCHEMA_VERSION: i64 = 2;
const SCHEMA: &str = "
    CREATE TABLE journal (id INTEGER PRIMARY KEY CHECK (id = 1), revision TEXT NOT NULL);
    CREATE TABLE tasks (
        id TEXT PRIMARY KEY NOT NULL, position INTEGER NOT NULL, summary TEXT NOT NULL,
        file_count INTEGER NOT NULL, directory_count INTEGER NOT NULL
    );
    CREATE TABLE directories (
        task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        position INTEGER NOT NULL, path TEXT NOT NULL,
        PRIMARY KEY (task_id, position)
    ) WITHOUT ROWID;
    CREATE TABLE files (
        task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        position INTEGER NOT NULL, relative_path TEXT NOT NULL, source_path TEXT NOT NULL,
        destination_path TEXT NOT NULL, partial_path TEXT NOT NULL, staging_path TEXT,
        source_size INTEGER NOT NULL, modified_at INTEGER,
        status TEXT NOT NULL, transferred_bytes INTEGER NOT NULL,
        PRIMARY KEY (task_id, position)
    ) WITHOUT ROWID;
";

fn open(root: &Path, create: bool) -> Result<Connection, AppError> {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let db = open_transfer_database(root, flags)?;
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;",
    )?;
    Ok(db)
}

fn version(tx: &Transaction<'_>) -> Result<i64, AppError> {
    let version = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if !(0..=SCHEMA_VERSION).contains(&version) {
        return Err(AppError::Storage(format!(
            "不支持的传输数据库版本 {version}，已保留原数据"
        )));
    }
    Ok(version)
}

pub(super) fn load(root: &Path) -> Result<(Vec<TransferTask>, String), AppError> {
    let mut db = open(root, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let schema = version(&tx)?;
    if schema == 0 {
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |row| {
            row.get::<_, bool>(0)
        })? {
            return Err(transfer_error("无法识别传输数据库，已保留原数据"));
        }
        tx.execute_batch(SCHEMA)?;
        tx.execute("INSERT INTO journal VALUES (1, '')", [])?;
    }
    if schema < SCHEMA_VERSION {
        tx.execute_batch(
            "
            ALTER TABLE journal ADD COLUMN legacy_digest BLOB;
            ALTER TABLE journal ADD COLUMN legacy_floor INTEGER;
            CREATE TABLE legacy_seen (id TEXT PRIMARY KEY NOT NULL) WITHOUT ROWID;
        ",
        )?;
        if schema == 1 {
            // V1 has no removal history. A missing ID predating this database may have been cleared.
            let floor = std::fs::metadata(root.join(TRANSFER_DATABASE))
                .and_then(|m| m.created().or_else(|_| m.modified()))
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or_else(|| super::now_ms() as i64, |d| d.as_millis() as i64);
            tx.execute("UPDATE journal SET legacy_floor=? WHERE id=1", [floor])?;
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    let mut revision: String =
        tx.query_row("SELECT revision FROM journal WHERE id=1", [], |r| r.get(0))?;
    let mut tasks = read_tasks(&tx)?;
    let imported = import_legacy(&tx, root, &mut tasks, schema == 0)?;
    // A second instance may only be inspecting a live transfer. Keep its paused view local.
    for task in &mut tasks {
        interrupt_loaded_task(task);
    }
    prune_transfer_history(&mut tasks);
    if schema == 0 || imported {
        revision = write(&tx, &revision, &snapshot(&mut tasks))?;
    }
    tx.commit()?;
    // The transfer list needs headers only. Reload the selected directory on resume or discard.
    for task in &mut tasks {
        if let Some(manifest) = &mut task.manifest {
            if !task.cleanup_pending && matches!(manifest.storage, ManifestStorage::Loaded(_)) {
                manifest.storage = ManifestStorage::Deferred {
                    files: manifest.files.len(),
                    directories: manifest.directories.len(),
                };
                manifest.directories = Vec::new();
                manifest.files = Vec::new();
            }
        }
    }
    Ok((tasks, revision))
}

fn import_legacy(
    tx: &Transaction<'_>,
    root: &Path,
    tasks: &mut Vec<TransferTask>,
    initial: bool,
) -> Result<bool, AppError> {
    let (previous, floor): (Option<Vec<u8>>, Option<u64>) = tx.query_row(
        "SELECT legacy_digest, legacy_floor FROM journal WHERE id=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let backup = root.join("transfer-journal.json.bak");
    let incoming = match read_legacy_journal(
        &root.join("transfer-journal.json"),
        initial.then_some(backup.as_path()),
        previous.as_deref(),
    ) {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return Ok(false),
        Err(error) if initial => return Err(error),
        Err(_) => {
            // An unreadable legacy file must never block resuming the healthy database.
            crate::services::logging::warn_global(
                "transfer",
                "旧传输日志不可用，已保留 SQLite 记录，下次启动时重试",
            );
            return Ok(false);
        }
    };
    let mut changed = false;
    let mut deferred = false;
    let mut remember = tx.prepare("INSERT OR IGNORE INTO legacy_seen VALUES (?)")?;
    for task in incoming.tasks {
        // Legacy numbers are unsigned. One unrepresentable row must not block a healthy database.
        if task.manifest.as_ref().is_some_and(|manifest| {
            manifest.files.iter().any(|entry| {
                entry.source_identity.size > i64::MAX as u64
                    || entry
                        .source_identity
                        .modified_at
                        .is_some_and(|value| value > i64::MAX as u64)
                    || entry.transferred_bytes > i64::MAX as u64
            })
        }) {
            if initial {
                return Err(transfer_error(
                    "旧传输日志中的文件数值超出范围，已保留原记录",
                ));
            }
            crate::services::logging::warn_global(
                "transfer",
                "已跳过文件数值超出范围的旧版传输任务",
            );
            continue;
        }
        if let Some(stored) = tasks.iter_mut().find(|t| t.id == task.id) {
            changed |= merge_progress(tx, stored, task)?;
            continue;
        }
        // Seen IDs survive clear and retention pruning, even after an old client rewrites the file.
        if remember.execute([&task.id])? == 0
            || floor.is_some_and(|time| task.created_at.is_none_or(|created| created <= time))
        {
            continue;
        }
        if !initial
            && (task.resumable || task.cleanup_pending)
            && ensure_transfer_target_is_free(tasks, &task).is_err()
        {
            // Retry after the current task releases its target, without blocking its resume.
            tx.execute("DELETE FROM legacy_seen WHERE id=?", [&task.id])?;
            deferred = true;
            continue;
        }
        tasks.push(task);
        changed = true;
    }
    if !deferred {
        tx.execute(
            "UPDATE journal SET legacy_digest=? WHERE id=1",
            [incoming.digest],
        )?;
    }
    Ok(changed)
}

fn same_transfer(a: &TransferTask, b: &TransferTask) -> bool {
    a.direction == b.direction
        && a.created_at == b.created_at
        && a.profile_id == b.profile_id
        && a.session_type == b.session_type
        && a.endpoint == b.endpoint
        && a.file_access_mode == b.file_access_mode
        && a.download_root == b.download_root
        && a.target_type == b.target_type
        && a.source_path == b.source_path
        && a.destination_path == b.destination_path
        && a.source_identity == b.source_identity
        && a.partial_path == b.partial_path
        && a.staging_path == b.staging_path
        && a.conflict_policy == b.conflict_policy
        && match (&a.copy_source, &b.copy_source) {
            (None, None) => true,
            (Some(x), Some(y)) => {
                x.profile_id == y.profile_id
                    && x.source_endpoint == y.source_endpoint
                    && x.target_endpoint == y.target_endpoint
                    && x.name == y.name
                    && x.target_name == y.target_name
                    && x.replace_existing == y.replace_existing
            }
            _ => false,
        }
}

fn merge_progress(
    tx: &Transaction<'_>,
    stored: &mut TransferTask,
    mut incoming: TransferTask,
) -> Result<bool, AppError> {
    if !stored.resumable
        || stored.done()
        || stored.cleanup_pending
        || incoming.cleanup_pending
        || (!incoming.resumable && !incoming.done())
        || incoming.updated_at <= stored.updated_at.or(stored.created_at)
        || !same_transfer(stored, &incoming)
    {
        return Ok(false);
    }
    if incoming.done() {
        // Do not retire a resumable download while its actual partial still exists.
        if stored.direction == "download" {
            let pending = |path: &str| match std::fs::symlink_metadata(path) {
                Ok(_) => true,
                Err(error) => error.kind() != std::io::ErrorKind::NotFound,
            };
            if stored.partial_path.as_deref().is_some_and(pending) {
                return Ok(false);
            }
            if let Some(current) = &mut stored.manifest {
                load_entries(tx, &stored.id, current)?;
                if current
                    .files
                    .iter()
                    .any(|entry| entry.status != "done" && pending(&entry.partial_path))
                {
                    return Ok(false);
                }
            }
        }
    } else {
        if incoming.transferred_bytes < stored.transferred_bytes {
            return Ok(false);
        }
        match (&mut stored.manifest, &incoming.manifest) {
            (Some(current), Some(next)) => {
                load_entries(tx, &stored.id, current)?;
                if current.version != next.version
                    || current.directories != next.directories
                    || current.files.len() != next.files.len()
                    || !current.files.iter().zip(&next.files).all(|(a, b)| {
                        a.relative_path == b.relative_path
                            && a.source_path == b.source_path
                            && a.destination_path == b.destination_path
                            && a.partial_path == b.partial_path
                            && a.staging_path == b.staging_path
                            && a.source_identity == b.source_identity
                            && (a.status != "done" || b.status == "done")
                            && a.transferred_bytes <= b.transferred_bytes
                    })
                {
                    return Ok(false);
                }
                for (i, entry) in next.files.iter().enumerate() {
                    if current.files[i] != *entry {
                        let file = current.file_mut(i);
                        file.status.clone_from(&entry.status);
                        file.transferred_bytes = entry.transferred_bytes;
                    }
                }
                incoming.manifest = stored.manifest.take();
            }
            (None, None) => {}
            (None, Some(_)) if stored.direction == "copy" => {}
            _ => return Ok(false),
        }
    }
    *stored = incoming;
    Ok(true)
}

fn read_tasks(tx: &Transaction<'_>) -> Result<Vec<TransferTask>, AppError> {
    let mut headers =
        tx.prepare("SELECT id, summary, file_count, directory_count FROM tasks ORDER BY position")?;
    let mut rows = headers.query([])?;
    let mut tasks = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let mut task: TransferTask = serde_json::from_str(&row.get::<_, String>(1)?)
            .map_err(|e| AppError::Serialization(e.to_string()))?;
        let file_count: usize = row.get(2)?;
        let directory_count: usize = row.get(3)?;
        if task.id != id || (task.manifest.is_none() && (file_count != 0 || directory_count != 0)) {
            return Err(transfer_error("传输数据库的任务与清单不匹配"));
        }
        if let Some(manifest) = &mut task.manifest {
            if !manifest.files.is_empty() || !manifest.directories.is_empty() {
                return Err(transfer_error("传输摘要意外包含文件清单"));
            }
            manifest.storage = ManifestStorage::Deferred {
                files: file_count,
                directories: directory_count,
            };
            if task.cleanup_pending {
                load_entries(tx, &id, manifest)?;
            }
        }
        tasks.push(task);
    }
    Ok(tasks)
}

fn load_entries(
    tx: &Transaction<'_>,
    id: &str,
    manifest: &mut TransferManifest,
) -> Result<(), AppError> {
    let ManifestStorage::Deferred {
        files: file_count,
        directories: directory_count,
    } = manifest.storage
    else {
        return Ok(());
    };
    let mut directories =
        tx.prepare("SELECT position, path FROM directories WHERE task_id=? ORDER BY position")?;
    let mut files = tx.prepare(
        "SELECT position, relative_path, source_path, destination_path, partial_path,
         staging_path, source_size, modified_at, status, transferred_bytes
         FROM files WHERE task_id=? ORDER BY position",
    )?;
    let mut dirs = directories.query([id])?;
    while let Some(dir) = dirs.next()? {
        if dir.get::<_, usize>(0)? != manifest.directories.len() {
            return Err(transfer_error("传输数据库中的目录清单不完整"));
        }
        manifest.directories.push(dir.get(1)?);
    }
    let mut entries = files.query([id])?;
    while let Some(entry) = entries.next()? {
        if entry.get::<_, usize>(0)? != manifest.files.len() {
            return Err(transfer_error("传输数据库中的文件清单不完整"));
        }
        manifest.files.push(TransferManifestEntry {
            relative_path: entry.get(1)?,
            source_path: entry.get(2)?,
            destination_path: entry.get(3)?,
            partial_path: entry.get(4)?,
            staging_path: entry.get(5)?,
            source_identity: TransferFileIdentity {
                size: entry.get(6)?,
                modified_at: entry.get(7)?,
            },
            status: entry.get(8)?,
            transferred_bytes: entry.get(9)?,
        });
    }
    if manifest.files.len() != file_count || manifest.directories.len() != directory_count {
        return Err(transfer_error("传输数据库中的清单条目数不符，已保留原数据"));
    }
    manifest.storage = ManifestStorage::Loaded(Default::default());
    Ok(())
}

pub(super) fn load_manifest(
    root: &Path,
    expected: &str,
    id: &str,
    mut manifest: TransferManifest,
) -> Result<TransferManifest, AppError> {
    let mut db = open(root, false)?;
    let tx = db.transaction()?;
    let current: String = tx.query_row("SELECT revision FROM journal WHERE id = 1", [], |r| {
        r.get(0)
    })?;
    if version(&tx)? != SCHEMA_VERSION || current != expected {
        return Err(transfer_error("传输记录已更新，请重启后重试"));
    }
    load_entries(&tx, id, &mut manifest)?;
    tx.commit()?;
    Ok(manifest)
}

pub(super) struct Checkpoint {
    header: TransferTask,
    files: usize,
    directories: usize,
    changes: Changes,
}

enum Changes {
    Replace(TransferManifest),
    Update(Vec<(usize, String, u64)>),
    NoManifest,
}

// Take only dirty rows while holding the runtime lock. Disk I/O happens after releasing it.
pub(super) fn snapshot(tasks: &mut [TransferTask]) -> Vec<Checkpoint> {
    tasks
        .iter_mut()
        .map(|task| {
            let mut checkpoint = Checkpoint {
                header: task.summary(),
                files: 0,
                directories: 0,
                changes: Changes::NoManifest,
            };
            if let Some(manifest) = &mut task.manifest {
                checkpoint.files = manifest.files.len();
                checkpoint.directories = manifest.directories.len();
                checkpoint.changes = match &mut manifest.storage {
                    ManifestStorage::New => {
                        manifest.storage = ManifestStorage::Loaded(Default::default());
                        Changes::Replace(manifest.clone())
                    }
                    ManifestStorage::Deferred { files, directories } => {
                        checkpoint.files = *files;
                        checkpoint.directories = *directories;
                        Changes::Update(Vec::new())
                    }
                    ManifestStorage::Loaded(indices) => Changes::Update(
                        std::mem::take(indices)
                            .into_iter()
                            .map(|index| {
                                let entry = &manifest.files[index];
                                (index, entry.status.clone(), entry.transferred_bytes)
                            })
                            .collect(),
                    ),
                };
            }
            checkpoint
        })
        .collect()
}

pub(super) fn save(
    root: &Path,
    expected: &str,
    snapshot: &[Checkpoint],
) -> Result<String, AppError> {
    let mut db = open(root, false)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if version(&tx)? != SCHEMA_VERSION {
        return Err(transfer_error("传输数据库尚未初始化"));
    }
    let revision = write(&tx, expected, snapshot)?;
    tx.commit()?;
    Ok(revision)
}

fn write(
    tx: &Transaction<'_>,
    expected: &str,
    snapshot: &[Checkpoint],
) -> Result<String, AppError> {
    let revision = uuid::Uuid::new_v4().to_string();
    if tx.execute(
        "UPDATE journal SET revision=? WHERE id=1 AND revision=?",
        [&revision, expected],
    )? != 1
    {
        return Err(transfer_error("传输记录已由其他实例更新，请重启后重试"));
    }
    let ids: HashSet<_> = snapshot
        .iter()
        .map(|item| item.header.id.as_str())
        .collect();
    if ids.len() != snapshot.len() {
        return Err(transfer_error("传输任务 ID 重复，已保留原记录"));
    }
    let mut existing = tx.prepare("SELECT id FROM tasks")?;
    let previous = existing
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in previous {
        if !ids.contains(id.as_str()) {
            tx.execute("INSERT OR IGNORE INTO legacy_seen VALUES (?)", [&id])?;
            tx.execute("DELETE FROM tasks WHERE id=?", [&id])?;
        }
    }
    let mut header = tx.prepare(
        "INSERT INTO tasks (id, position, summary, file_count, directory_count) VALUES (?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET position=excluded.position, summary=excluded.summary,
            file_count=excluded.file_count, directory_count=excluded.directory_count
         WHERE position<>excluded.position OR summary<>excluded.summary
            OR file_count<>excluded.file_count OR directory_count<>excluded.directory_count",
    )?;
    let mut directory = tx.prepare("INSERT INTO directories VALUES (?,?,?)")?;
    let mut file = tx.prepare("INSERT INTO files VALUES (?,?,?,?,?,?,?,?,?,?,?)")?;
    let mut progress = tx
        .prepare("UPDATE files SET status=?, transferred_bytes=? WHERE task_id=? AND position=?")?;
    for (position, item) in snapshot.iter().enumerate() {
        let id = &item.header.id;
        let summary = serde_json::to_string(&item.header)
            .map_err(|e| AppError::Serialization(e.to_string()))?;
        let changed =
            header.execute(params![id, position, summary, item.files, item.directories])?;
        if matches!(item.changes, Changes::Replace(_))
            || (changed > 0 && matches!(item.changes, Changes::NoManifest))
        {
            tx.execute("DELETE FROM directories WHERE task_id=?", [id])?;
            tx.execute("DELETE FROM files WHERE task_id=?", [id])?;
        }
        match &item.changes {
            Changes::Replace(manifest) => {
                for (i, path) in manifest.directories.iter().enumerate() {
                    directory.execute(params![id, i, path])?;
                }
                for (i, entry) in manifest.files.iter().enumerate() {
                    file.execute(params![
                        id,
                        i,
                        entry.relative_path,
                        entry.source_path,
                        entry.destination_path,
                        entry.partial_path,
                        entry.staging_path,
                        entry.source_identity.size,
                        entry.source_identity.modified_at,
                        entry.status,
                        entry.transferred_bytes
                    ])?;
                }
            }
            Changes::Update(entries) => {
                for (i, status, bytes) in entries {
                    if progress.execute(params![status, bytes, id, i])? != 1 {
                        return Err(transfer_error("传输数据库缺少文件记录，未保存本次进度"));
                    }
                }
            }
            Changes::NoManifest => {}
        }
    }
    Ok(revision)
}

#[test]
fn full_database_rolls_back_the_checkpoint_and_allows_retry() {
    // Limit only this SQLite connection. Never fill the host volume.
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db.execute_batch("INSERT INTO journal VALUES(1,'before'); PRAGMA max_page_count=1;")
        .unwrap();
    let mut task: TransferTask = serde_json::from_value(serde_json::json!({
        "id":"job", "name":"a".repeat(256*1024), "direction":"download",
        "createdAt":1, "updatedAt":1, "progress":100, "status":"done"
    }))
    .unwrap();
    let batch = snapshot(std::slice::from_mut(&mut task));
    {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let err = write(&tx, "before", &batch).unwrap_err();
        assert!(
            err.to_string().contains("database or disk is full"),
            "{err}"
        );
    }
    let revision: String = db
        .query_row("SELECT revision FROM journal", [], |row| row.get(0))
        .unwrap();
    assert_eq!(revision, "before");
    assert_eq!(
        db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("PRAGMA max_page_count=1024;").unwrap();
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    write(&tx, "before", &batch).unwrap();
    tx.commit().unwrap();
    assert_eq!(
        db.query_row("SELECT id FROM tasks", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "job"
    );
}
