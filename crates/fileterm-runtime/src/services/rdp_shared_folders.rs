use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{runtime::AppHandle, AppError};

static STORE_MUTATION: Mutex<()> = Mutex::new(());

const STORE_FILE: &str = "rdp-shared-folders.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RdpSharedFolder {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub short_name: String,
}

type SharedFolderStore = BTreeMap<String, Vec<RdpSharedFolder>>;

fn store_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(crate::storage::app_data_directory(app)?.join(STORE_FILE))
}

fn read_store(app: &AppHandle) -> Result<SharedFolderStore, AppError> {
    let path = store_path(app)?;
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(AppError::Storage(error.to_string())),
    };
    if raw.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut store: SharedFolderStore =
        serde_json::from_str(&raw).map_err(|e| AppError::Serialization(e.to_string()))?;
    for folders in store.values_mut() {
        assign_short_names(folders);
    }
    Ok(store)
}

fn write_store(app: &AppHandle, store: &SharedFolderStore) -> Result<(), AppError> {
    let path = store_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    let raw =
        serde_json::to_vec_pretty(store).map_err(|e| AppError::Serialization(e.to_string()))?;
    let staged = path.with_file_name(format!("{STORE_FILE}.{}.tmp", Uuid::new_v4()));
    let result = crate::storage::write_restricted_file(&staged, &raw)
        .and_then(|()| crate::storage::replace_file_atomically(&staged, &path));
    if result.is_err() {
        let _ = std::fs::remove_file(staged);
    }
    result
}

pub(crate) fn assign_short_names(folders: &mut [RdpSharedFolder]) {
    let mut used = HashSet::new();
    for folder in folders.iter_mut() {
        let alias = &folder.short_name;
        if alias.is_empty()
            || alias.len() > 7
            || !alias
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
            || !used.insert(alias.clone())
        {
            folder.short_name.clear();
        }
    }
    let mut next = 1;
    for folder in folders
        .iter_mut()
        .filter(|folder| folder.short_name.is_empty())
    {
        let base: String = folder
            .name
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
            .map(|ch| ch.to_ascii_uppercase())
            .take(7)
            .collect();
        if !base.is_empty() && used.insert(base.clone()) {
            folder.short_name = base;
            continue;
        }
        loop {
            let candidate = format!("S{next:06X}");
            next += 1;
            if used.insert(candidate.clone()) {
                folder.short_name = candidate;
                break;
            }
        }
    }
}

pub fn sanitize_share_name(path: &Path) -> String {
    let raw = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("Shared");
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "Shared".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn unique_share_name(existing: &[RdpSharedFolder], base: &str) -> String {
    if !existing
        .iter()
        .any(|item| item.name.eq_ignore_ascii_case(base))
    {
        return base.to_string();
    }
    for suffix in 2..=999 {
        let candidate = format!("{base}_{suffix}");
        if !existing
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
    format!("{base}_{}", Uuid::new_v4().simple())
}

pub fn list_for_profile(
    app: &AppHandle,
    profile_id: &str,
) -> Result<Vec<RdpSharedFolder>, AppError> {
    let store = read_store(app)?;
    Ok(store.get(profile_id).cloned().unwrap_or_default())
}

pub fn add_folders(
    app: &AppHandle,
    profile_id: &str,
    paths: Vec<PathBuf>,
) -> Result<Vec<RdpSharedFolder>, AppError> {
    if profile_id.trim().is_empty() {
        return Err(AppError::Command("Profile ID is required".into()));
    }
    let _guard = STORE_MUTATION
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut store = read_store(app)?;
    let entries = store.entry(profile_id.to_string()).or_default();
    for path in paths {
        let canonical = std::fs::canonicalize(&path)
            .map_err(|error| AppError::Command(format!("Invalid folder path: {error}")))?;
        if !canonical.is_dir() {
            return Err(AppError::Command("Selected path is not a folder".into()));
        }
        let canonical_str = canonical.to_str().ok_or_else(|| {
            AppError::Command("Selected folder path cannot be represented as Unicode".into())
        })?;
        if entries.iter().any(|entry| entry.path == canonical_str) {
            continue;
        }
        let name = unique_share_name(entries, &sanitize_share_name(&canonical));
        entries.push(RdpSharedFolder {
            id: Uuid::new_v4().to_string(),
            name,
            path: canonical_str.into(),
            read_only: false,
            short_name: String::new(),
        });
    }
    assign_short_names(entries);
    let updated = entries.clone();
    write_store(app, &store)?;
    Ok(updated)
}

pub fn set_read_only(
    app: &AppHandle,
    profile_id: &str,
    folder_id: &str,
    read_only: bool,
) -> Result<Vec<RdpSharedFolder>, AppError> {
    let _guard = STORE_MUTATION
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut store = read_store(app)?;
    let entries = store
        .get_mut(profile_id)
        .ok_or_else(|| AppError::Command("Shared folder no longer exists".into()))?;
    let folder = entries
        .iter_mut()
        .find(|folder| folder.id == folder_id)
        .ok_or_else(|| AppError::Command("Shared folder no longer exists".into()))?;
    folder.read_only = read_only;
    let updated = entries.clone();
    write_store(app, &store)?;
    Ok(updated)
}

pub fn remove_folder(
    app: &AppHandle,
    profile_id: &str,
    folder_id: &str,
) -> Result<Vec<RdpSharedFolder>, AppError> {
    let _guard = STORE_MUTATION
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut store = read_store(app)?;
    let updated = if let Some(entries) = store.get_mut(profile_id) {
        entries.retain(|entry| entry.id != folder_id);
        let cloned = entries.clone();
        if entries.is_empty() {
            store.remove(profile_id);
        }
        cloned
    } else {
        Vec::new()
    };
    write_store(app, &store)?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_deduplicates_and_removes_shared_folders_locally() {
        let root = std::env::temp_dir().join(format!("fileterm-rdpdr-store-{}", Uuid::new_v4()));
        let share_a = root.join("Projects");
        let share_b = root.join("nested").join("Projects");
        std::fs::create_dir_all(&share_a).unwrap();
        std::fs::create_dir_all(&share_b).unwrap();

        let runtime =
            crate::runtime::StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
        let app = AppHandle::from_web(runtime);

        let first = add_folders(&app, "prof-1", vec![share_a.clone()]).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].name, "Projects");

        // Duplicate canonical path is a no-op.
        let dup = add_folders(&app, "prof-1", vec![share_a]).unwrap();
        assert_eq!(dup.len(), 1);

        // Colliding basename gets _2 suffix.
        let second = add_folders(&app, "prof-1", vec![share_b]).unwrap();
        assert_eq!(second.len(), 2);
        assert_eq!(second[1].name, "Projects_2");

        assert_ne!(second[0].short_name, second[1].short_name);
        assert_eq!(second[0].short_name, first[0].short_name);
        let updated = set_read_only(&app, "prof-1", &second[1].id, true).unwrap();
        assert!(updated[1].read_only);
        let removed = remove_folder(&app, "prof-1", &second[0].id).unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].short_name, second[1].short_name);
        assert_eq!(list_for_profile(&app, "prof-1").unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
