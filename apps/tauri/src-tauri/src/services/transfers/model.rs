use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::runtime::{AppHandle, EventTarget};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{oneshot, watch};
use tokio_util::sync::CancellationToken;

use crate::sessions::WorkerCmd;
use crate::AppError;

const JOURNAL_VERSION: u8 = 3;
const JOURNAL_MAX_TASKS: usize = 200;
const UPDATE_INTERVAL: Duration = Duration::from_millis(200);
const SPEED_SAMPLE_INTERVAL: Duration = Duration::from_millis(120);
const TRANSFER_STOP_TIMEOUT: Duration = Duration::from_secs(15);
const TRANSFER_WORKER_SEND_TIMEOUT: Duration = Duration::from_secs(5);
const TRANSFER_WORKER_CONTROL_TIMEOUT: Duration = Duration::from_secs(20);
// A data command may legitimately run for hours. Cancellation is the fast
// path; this ceiling still prevents a lost worker reply from hanging the
// transfer task forever when the connection never observes the token.
const TRANSFER_WORKER_DATA_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const MAX_REMOTE_TREE_DEPTH: usize = 64;
const MAX_REMOTE_TREE_ENTRIES: usize = 100_000;
const MAX_REMOTE_TREE_BYTES: u64 = 1 << 40;
const PARTIAL_SUFFIX: &str = ".fileterm-part";
// /tmp is frequently mounted as tmpfs on small Linux hosts. Keep new root
// upload staging on the disk-oriented temporary filesystem instead.
const ROOT_STAGING_PREFIX: &str = "/var/tmp/fileterm-root-upload-";
const LEGACY_ROOT_STAGING_PREFIX: &str = "/tmp/fileterm-root-upload-";

fn is_false(value: &bool) -> bool {
    !*value
}

fn deserialize_optional_modified_at<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    let Some(value) = value else {
        return Ok(None);
    };
    let Value::Number(number) = value else {
        return Err(D::Error::custom("modifiedAt must be a non-negative number"));
    };
    if let Some(timestamp) = number.as_u64() {
        return Ok(Some(timestamp));
    }

    // Some older journals contain filesystem mtime values in fractional
    // milliseconds (for example Node's `mtimeMs`). Sub-millisecond precision
    // is not used by transfer identity checks, so truncate to whole ms to
    // match `SystemTime::duration_since(...).as_millis()`.
    let timestamp = number
        .as_f64()
        .filter(|timestamp| timestamp.is_finite() && *timestamp >= 0.0)
        .ok_or_else(|| D::Error::custom("modifiedAt must be a non-negative number"))?;
    let timestamp = timestamp.floor();
    if timestamp >= u64::MAX as f64 {
        return Err(D::Error::custom("modifiedAt is out of range"));
    }
    Ok(Some(timestamp as u64))
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferFileIdentity {
    pub size: u64,
    #[serde(
        default,
        deserialize_with = "deserialize_optional_modified_at",
        skip_serializing_if = "Option::is_none"
    )]
    pub modified_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferManifestEntry {
    pub relative_path: String,
    pub source_path: String,
    pub destination_path: String,
    pub partial_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staging_path: Option<String>,
    pub source_identity: TransferFileIdentity,
    pub status: String,
    pub transferred_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferManifest {
    pub version: u8,
    pub directories: Vec<String>,
    pub files: Vec<TransferManifestEntry>,
    #[serde(skip)]
    storage: ManifestStorage,
}

#[derive(Clone, Debug, Default)]
enum ManifestStorage {
    #[default]
    New,
    Loaded(std::collections::BTreeSet<usize>),
    Deferred {
        files: usize,
        directories: usize,
    },
}

impl TransferManifest {
    fn file_mut(&mut self, index: usize) -> &mut TransferManifestEntry {
        if let ManifestStorage::Loaded(dirty) = &mut self.storage {
            dirty.insert(index);
        }
        &mut self.files[index]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferConflictPolicy {
    Skip,
    Replace,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferTask {
    pub id: String,
    pub direction: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_source: Option<CopySource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_policy: Option<TransferConflictPolicy>,
    pub name: String,
    pub progress: f64,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transferred_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) download_root: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_access_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staging_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_identity: Option<TransferFileIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<TransferManifest>,
    #[serde(default)]
    pub resumable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_attempt: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub cleanup_pending: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

#[derive(Deserialize, Serialize)]
struct TransferJournal {
    version: u8,
    transfers: Vec<TransferTask>,
}

impl TransferTask {
    fn active(&self) -> bool {
        matches!(
            self.status.as_str(),
            "queued" | "running" | "verifying" | "finalizing"
        )
    }

    pub(crate) fn done(&self) -> bool {
        self.status == "done"
    }

    pub(crate) fn terminal(&self) -> bool {
        self.done() || matches!(self.status.as_str(), "failed" | "canceled")
    }

    pub fn to_ui_task(&self) -> TransferTask {
        let mut task = self.summary();
        task.endpoint = None;
        task.download_root = None;
        task
    }

    fn summary(&self) -> TransferTask {
        // Construct the small projection directly: cloning then clearing a
        // 100,000-entry manifest still allocates every path on every event.
        TransferTask {
            id: self.id.clone(),
            direction: self.direction.clone(),
            copy_source: self.copy_source.clone(),
            conflict_policy: self.conflict_policy,
            name: self.name.clone(),
            progress: self.progress,
            status: self.status.clone(),
            message: self.message.clone(),
            speed: self.speed.clone(),
            transferred_bytes: self.transferred_bytes,
            total_bytes: self.total_bytes,
            tab_id: self.tab_id.clone(),
            profile_id: self.profile_id.clone(),
            session_type: self.session_type.clone(),
            endpoint: self.endpoint.clone(),
            download_root: self.download_root.clone(),
            file_access_mode: self.file_access_mode.clone(),
            target_type: self.target_type.clone(),
            source_path: self.source_path.clone(),
            destination_path: self.destination_path.clone(),
            partial_path: self.partial_path.clone(),
            staging_path: self.staging_path.clone(),
            source_identity: self.source_identity.clone(),
            manifest: self.manifest.as_ref().map(|manifest| TransferManifest {
                storage: ManifestStorage::New,
                version: manifest.version,
                directories: Vec::new(),
                files: Vec::new(),
            }),
            resumable: self.resumable,
            retry_attempt: self.retry_attempt,
            cleanup_pending: self.cleanup_pending,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Status a task transitions to when the application interrupts it (quit,
/// session lost, pane closed). Resumable tasks go to `paused` so the user
/// can resume from the partial file; non-resumable tasks are `canceled`.
fn interrupt_status(resumable: bool) -> &'static str {
    if resumable {
        "paused"
    } else {
        "canceled"
    }
}

/// Status a task transitions to when the transfer itself fails. Resumable
/// tasks go back to `paused` so the user can retry from the partial file;
/// non-resumable tasks land in the terminal `failed` state.
fn failure_status(resumable: bool) -> &'static str {
    if resumable {
        "paused"
    } else {
        "failed"
    }
}

/// Whether a task can be resumed from its current status. Only `paused`,
/// `interrupted`, and `failed` retain enough state to resume; terminal
/// statuses (`done`/`canceled`) and active statuses (`queued`/`running`/
/// `verifying`/`finalizing`) cannot be resumed.
fn can_resume_from(status: &str) -> bool {
    matches!(status, "paused" | "interrupted" | "failed")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn transfer_error(message: impl Into<String>) -> AppError {
    AppError::Command(message.into())
}

fn progress_event_due(previous: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    previous
        .map(|previous| now.saturating_duration_since(previous) >= UPDATE_INTERVAL)
        .unwrap_or(true)
}

fn task_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
        .to_string()
}

fn join_remote_path(directory: &str, name: &str) -> String {
    let directory = directory.trim_end_matches('/');
    if directory.is_empty() || directory == "/" {
        format!("/{name}")
    } else {
        format!("{directory}/{name}")
    }
}

fn partial_path(path: &str) -> String {
    format!("{path}{PARTIAL_SUFFIX}")
}

fn root_staging_path(name: &str) -> String {
    let safe_name = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .take(128)
        .collect::<String>();
    format!(
        "{ROOT_STAGING_PREFIX}{}-{}.part",
        uuid::Uuid::new_v4(),
        safe_name
    )
}

pub(crate) fn is_root_upload_staging_path(path: &str) -> bool {
    path.starts_with(ROOT_STAGING_PREFIX) || path.starts_with(LEGACY_ROOT_STAGING_PREFIX)
}

fn normalize_root_upload_staging(task: &mut TransferTask) {
    if task.endpoint.is_some()
        || task.direction != "upload"
        || task.file_access_mode.as_deref() != Some("root")
    {
        return;
    }

    if let (Some(destination), Some(current_partial)) =
        (task.destination_path.as_deref(), task.partial_path.clone())
    {
        if task.staging_path.is_none() {
            task.staging_path = Some(if is_root_upload_staging_path(&current_partial) {
                current_partial
            } else {
                root_staging_path(&task.name)
            });
        }
        task.partial_path = Some(partial_path(destination));
    }

    if let Some(manifest) = task.manifest.as_mut() {
        for entry in &mut manifest.files {
            if entry.staging_path.is_none() {
                entry.staging_path = Some(if is_root_upload_staging_path(&entry.partial_path) {
                    entry.partial_path.clone()
                } else {
                    root_staging_path(&entry.relative_path)
                });
            }
            entry.partial_path = partial_path(&entry.destination_path);
        }
    }
}

/// Retain every unfinished/resumable task and pending cleanup. The limit
/// bounds disposable history only when required tasks leave room for it.
fn retained_task_indexes(tasks: &[TransferTask], limit: usize) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut history = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        if !task.terminal() || task.resumable || task.cleanup_pending {
            kept.push(index);
        } else {
            history.push((index, task.updated_at.or(task.created_at).unwrap_or(0)));
        }
    }
    history.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let history_slots = limit.saturating_sub(kept.len());
    kept.extend(
        history
            .into_iter()
            .take(history_slots)
            .map(|(index, _)| index),
    );
    kept.sort_unstable();
    kept
}

#[cfg(test)]
fn select_journal_tasks(tasks: &[TransferTask], limit: usize) -> Vec<TransferTask> {
    retained_task_indexes(tasks, limit)
        .into_iter()
        .map(|index| tasks[index].clone())
        .collect()
}

fn prune_transfer_history(tasks: &mut Vec<TransferTask>) {
    if tasks.len() > JOURNAL_MAX_TASKS {
        let kept: HashSet<_> = retained_task_indexes(tasks, JOURNAL_MAX_TASKS)
            .into_iter()
            .collect();
        let mut index = 0;
        tasks.retain(|_| {
            let retain = kept.contains(&index);
            index += 1;
            retain
        });
    }
    for task in tasks.iter_mut() {
        if task.terminal() && !task.resumable && !task.cleanup_pending {
            // Completed history only needs the UI summary; release manifest capacity too.
            if let Some(manifest) = task.manifest.as_mut() {
                if !manifest.files.is_empty()
                    || !manifest.directories.is_empty()
                    || matches!(manifest.storage, ManifestStorage::Deferred { .. })
                {
                    manifest.storage = ManifestStorage::New;
                }
                manifest.files = Vec::new();
                manifest.directories = Vec::new();
            }
        }
    }
    if tasks.capacity() > tasks.len().max(JOURNAL_MAX_TASKS).saturating_mul(2) {
        tasks.shrink_to_fit();
    }
}

struct LegacySnapshot {
    digest: Vec<u8>,
    tasks: Vec<TransferTask>,
}

fn read_legacy_journal(
    path: &Path,
    backup: Option<&Path>,
    previous: Option<&[u8]>,
) -> Result<Option<LegacySnapshot>, AppError> {
    use sha2::{Digest, Sha256};

    let mut failures = Vec::new();
    for candidate in std::iter::once(path).chain(backup) {
        // Stream the common unchanged case without rebuilding a large legacy manifest.
        if let (Some(expected), Ok(mut file)) = (previous, std::fs::File::open(candidate)) {
            let mut hash = Sha256::new();
            if std::io::copy(&mut file, &mut hash).is_ok() && hash.finalize()[..] == *expected {
                return Ok(None);
            }
        }
        let content = match std::fs::read_to_string(candidate) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                failures.push(format!("{}: {error}", candidate.display()));
                continue;
            }
        };
        let digest = Sha256::digest(content.as_bytes()).to_vec();
        let parsed = serde_json::from_str::<TransferJournal>(&content);
        // A newer format may also change task fields. Never prefer a stale backup in that case.
        #[derive(Deserialize)]
        struct Version {
            version: u64,
        }
        let version = match &parsed {
            Ok(journal) => Some(u64::from(journal.version)),
            Err(_) => serde_json::from_str::<Version>(&content)
                .ok()
                .map(|v| v.version),
        };
        if let Some(version) = version.filter(|v| !(1..=u64::from(JOURNAL_VERSION)).contains(v)) {
            return Err(AppError::Storage(format!(
                "不支持的传输日志版本 {version}：{}；日志已保留",
                candidate.display()
            )));
        }
        let mut journal = match parsed {
            Ok(journal) => journal,
            Err(error) => {
                failures.push(format!("{}: {error}", candidate.display()));
                continue;
            }
        };
        let mut ids = HashSet::new();
        for task in &mut journal.transfers {
            if task.id.is_empty() || !ids.insert(task.id.clone()) {
                return Err(transfer_error("传输日志的任务 ID 为空或重复，已保留原记录"));
            }
            normalize_root_upload_staging(task);
            interrupt_loaded_task(task);
        }
        return Ok(Some(LegacySnapshot {
            digest,
            tasks: journal.transfers,
        }));
    }
    if failures.is_empty() {
        Ok(None)
    } else {
        Err(AppError::Storage(format!(
            "无法恢复传输日志，原文件已保留：{}",
            failures.join("；")
        )))
    }
}

fn interrupt_loaded_task(task: &mut TransferTask) {
    if task.active() {
        task.status = interrupt_status(task.resumable).to_string();
        task.message = Some(if task.resumable {
            "应用退出前传输未完成，可手动继续".to_string()
        } else {
            "应用退出前传输未完成".to_string()
        });
        // Loading an interrupted task must not make an older checkpoint look newer.
        task.speed = None;
    }
}
