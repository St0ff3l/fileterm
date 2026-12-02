use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{runtime::AppHandle, AppError};

const STORE_FILE: &str = "rdp-shared-folders.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RdpSharedFolder {
    pub id: String,
    pub name: String,
    pub path: String,
}

type SharedFolderStore = BTreeMap<String, Vec<RdpSharedFolder>>;

fn store_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(crate::storage::app_data_directory(app)?.join(STORE_FILE))
}

fn read_store(app: &AppHandle) -> Result<SharedFolderStore, AppError> {
    let path = store_path(app)?;
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| AppError::Storage(e.to_string()))?;
    if raw.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_str(&raw).map_err(|e| AppError::Serialization(e.to_string()))
}

fn write_store(app: &AppHandle, store: &SharedFolderStore) -> Result<(), AppError> {
    let path = store_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    let raw = serde_json::to_string_pretty(store)
        .map_err(|e| AppError::Serialization(e.to_string()))?;
    std::fs::write(path, raw).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(())
}

pub fn sanitize_share_name(path: &Path) -> String {
    let raw = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("Shared");
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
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
    if !existing.iter().any(|item| item.name.eq_ignore_ascii_case(base)) {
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

pub fn list_for_profile(app: &AppHandle, profile_id: &str) -> Result<Vec<RdpSharedFolder>, AppError> {
    let store = read_store(app)?;
    Ok(store.get(profile_id).cloned().unwrap_or_default())
}

pub fn add_folder(
    app: &AppHandle,
    profile_id: &str,
    folder_path: PathBuf,
) -> Result<Vec<RdpSharedFolder>, AppError> {
    if profile_id.trim().is_empty() {
        return Err(AppError::Command("Profile ID is required".into()));
    }
    let canonical = std::fs::canonicalize(&folder_path)
        .map_err(|error| AppError::Command(format!("Invalid folder path: {error}")))?;
    if !canonical.is_dir() {
        return Err(AppError::Command("Selected path is not a folder".into()));
    }
    let canonical_str = canonical.to_string_lossy().into_owned();
    let mut store = read_store(app)?;
    let entries = store.entry(profile_id.to_string()).or_default();
    if entries.iter().any(|entry| entry.path == canonical_str) {
        return Ok(entries.clone());
    }
    let base_name = sanitize_share_name(&canonical);
    let name = unique_share_name(entries, &base_name);
    entries.push(RdpSharedFolder {
        id: Uuid::new_v4().to_string(),
        name,
        path: canonical_str,
    });
    let updated = entries.clone();
    write_store(app, &store)?;
    Ok(updated)
}

pub fn remove_folder(
    app: &AppHandle,
    profile_id: &str,
    folder_id: &str,
) -> Result<Vec<RdpSharedFolder>, AppError> {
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

        let runtime = crate::runtime::WebRuntime::new(root.clone(), root.clone(), root.clone());
        let app = AppHandle::from_web(runtime);

        let first = add_folder(&app, "prof-1", share_a.clone()).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].name, "Projects");

        // Duplicate canonical path is a no-op.
        let dup = add_folder(&app, "prof-1", share_a).unwrap();
        assert_eq!(dup.len(), 1);

        // Colliding basename gets _2 suffix.
        let second = add_folder(&app, "prof-1", share_b).unwrap();
        assert_eq!(second.len(), 2);
        assert_eq!(second[1].name, "Projects_2");

        let removed = remove_folder(&app, "prof-1", &second[0].id).unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(list_for_profile(&app, "prof-1").unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
