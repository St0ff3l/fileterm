// UI state, command history, snapshot, and connection-library commands.
static UI_STATE_STORAGE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn ui_state_storage_lock() -> std::sync::MutexGuard<'static, ()> {
    UI_STATE_STORAGE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn app_get_ui_state_item(app: AppHandle, key: String) -> Result<Option<String>, AppError> {
    let _guard = ui_state_storage_lock();
    Ok(read_ui_state(&app)?
        .get(&key)
        .and_then(Value::as_str)
        .map(ToString::to_string))
}

pub fn app_set_ui_state_item(app: AppHandle, key: String, value: String) -> Result<(), AppError> {
    let _guard = ui_state_storage_lock();
    let mut states = read_ui_state(&app)?;
    states.insert(key, Value::String(value));
    write_ui_state(&app, states)
}

pub fn app_compare_and_set_ui_state_item(
    app: AppHandle,
    key: String,
    expected: Option<String>,
    value: String,
) -> Result<bool, AppError> {
    let _guard = ui_state_storage_lock();
    let mut states = read_ui_state(&app)?;
    if match states.get(&key) {
        None => expected.is_some(),
        Some(Value::String(current)) => expected.as_ref() != Some(current),
        Some(_) => true,
    } {
        return Ok(false);
    }
    states.insert(key, Value::String(value));
    write_ui_state(&app, states)?;
    Ok(true)
}

pub fn app_remove_ui_state_item(app: AppHandle, key: String) -> Result<(), AppError> {
    let _guard = ui_state_storage_lock();
    let mut states = read_ui_state(&app)?;
    states.remove(&key);
    write_ui_state(&app, states)
}

pub fn app_get_terminal_command_history(
    app: AppHandle,
    profile_id: String,
) -> Result<Vec<TerminalCommandHistoryEntry>, AppError> {
    let value = crate::storage::read_json_object(&app, "command-history.json")?;
    Ok(value
        .get(&profile_id)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<TerminalCommandHistoryEntry>(entry).ok())
        .filter(|entry| !entry.command.trim().is_empty())
        .collect())
}

static COMMAND_HISTORY_STORAGE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn app_set_terminal_command_history(
    app: AppHandle,
    profile_id: String,
    entries: Vec<TerminalCommandHistoryEntry>,
) -> Result<(), AppError> {
    let _guard = COMMAND_HISTORY_STORAGE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    set_terminal_command_history(&app, profile_id, entries)
}

pub fn app_compare_and_set_terminal_command_history(
    app: AppHandle,
    profile_id: String,
    expected: Vec<TerminalCommandHistoryEntry>,
    entries: Vec<TerminalCommandHistoryEntry>,
) -> Result<bool, AppError> {
    let _guard = COMMAND_HISTORY_STORAGE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let current = app_get_terminal_command_history(app.clone(), profile_id.clone())?;
    if !current
        .iter()
        .map(|v| (&v.command, v.created_at))
        .eq(expected.iter().map(|v| (&v.command, v.created_at)))
    {
        return Ok(false);
    }
    set_terminal_command_history(&app, profile_id, entries)?;
    Ok(true)
}

fn set_terminal_command_history(
    app: &AppHandle,
    profile_id: String,
    entries: Vec<TerminalCommandHistoryEntry>,
) -> Result<(), AppError> {
    let mut value = crate::storage::read_json_object(app, "command-history.json")?;
    let sanitized = entries
        .into_iter()
        .filter(|entry| !entry.command.trim().is_empty())
        .take(500)
        .collect::<Vec<_>>();
    let object = value
        .as_object_mut()
        .ok_or_else(|| AppError::Serialization("命令历史文件格式无效".to_string()))?;
    object.insert(
        profile_id,
        serde_json::to_value(sanitized)
            .map_err(|error| AppError::Serialization(error.to_string()))?,
    );
    write_json_object(app, "command-history.json", &value)
}

pub fn app_get_command_send_preferences(
    app: AppHandle,
) -> Result<CommandSendPreferences, AppError> {
    let value = crate::storage::read_json_object(&app, "command-send-preferences.json")?;
    let preferences = serde_json::from_value::<CommandSendPreferences>(value).unwrap_or_default();
    Ok(CommandSendPreferences {
        send_scope: match preferences.send_scope.as_str() {
            "current" | "all-ssh" | "selected-ssh" => preferences.send_scope,
            _ => "current".to_string(),
        },
        ..preferences
    })
}

pub fn app_set_command_send_preferences(
    app: AppHandle,
    preferences: CommandSendPreferences,
) -> Result<(), AppError> {
    if !matches!(
        preferences.send_scope.as_str(),
        "current" | "all-ssh" | "selected-ssh"
    ) {
        return Err(AppError::Command("命令发送范围无效".to_string()));
    }
    let selected_tab_ids = preferences
        .selected_tab_ids
        .into_iter()
        .filter(|id| !id.trim().is_empty())
        .take(200)
        .collect::<Vec<_>>();
    write_json_object(
        &app,
        "command-send-preferences.json",
        &serde_json::to_value(CommandSendPreferences {
            selected_tab_ids,
            ..preferences
        })
        .map_err(|error| AppError::Serialization(error.to_string()))?,
    )
}

async fn lock_library_after_transfer_hydration(
    app: &AppHandle,
) -> Result<tokio::sync::OwnedMutexGuard<()>, AppError> {
    // Transfer hydration can emit a cleanup snapshot. Finish it before taking
    // the library lock so that nested snapshot cannot wait on this same lock.
    crate::services::transfers::ensure_loaded(app).await?;
    Ok(app
        .state::<crate::services::workspace::WorkspaceState>()
        .library_mutation
        .clone()
        .lock_owned()
        .await)
}

pub async fn app_get_snapshot(app: AppHandle) -> Result<serde_json::Value, AppError> {
    get_workspace_snapshot(app).await
}

pub async fn app_get_connection_library(app: AppHandle) -> Result<serde_json::Value, AppError> {
    let library_mutation = app
        .state::<crate::services::workspace::WorkspaceState>()
        .library_mutation
        .clone();
    let _guard = library_mutation.lock().await;
    let (profiles, folders) = read_public_connection_library(&app)?;
    Ok(serde_json::json!({
        "profiles": profiles,
        "folders": folders,
    }))
}

// The caller holds the workspace library lock.
fn read_public_connection_library(app: &AppHandle) -> Result<(Vec<Value>, Vec<Value>), AppError> {
    let (profiles_with_secrets, folders) =
        crate::services::profile_ops::read_and_heal_profiles(app)?;
    let profiles = profiles_with_secrets
        .iter()
        .map(crate::services::profile_ops::strip_secret_fields_public)
        .collect::<Vec<_>>();
    Ok((profiles, folders))
}

#[cfg(test)]
mod command_history_concurrency_tests {
    use super::{
        app_compare_and_set_terminal_command_history, app_get_terminal_command_history,
        app_set_terminal_command_history, TerminalCommandHistoryEntry,
    };
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use std::sync::{Arc, Barrier};

    #[test]
    fn simultaneous_profiles_keep_their_command_histories() {
        let dir = std::env::temp_dir().join(format!("fileterm-history-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = AppHandle::from_web(StandaloneRuntime::new(
            dir.clone(),
            dir.clone(),
            dir.clone(),
        ));
        let count = 24;
        let start = Arc::new(Barrier::new(count));
        let workers = (0..count)
            .map(|index| {
                let app = app.clone();
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    app_set_terminal_command_history(
                        app,
                        format!("profile-{index}"),
                        vec![TerminalCommandHistoryEntry {
                            command: format!("command-{index}"),
                            created_at: index as u64,
                        }],
                    )
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().unwrap().unwrap();
        }
        for index in 0..count {
            let history =
                app_get_terminal_command_history(app.clone(), format!("profile-{index}")).unwrap();
            assert_eq!(history.len(), 1, "profile-{index}");
            assert_eq!(history[0].command, format!("command-{index}"));
        }
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn stale_history_cannot_overwrite_another_successful_save() {
        let dir =
            std::env::temp_dir().join(format!("fileterm-history-cas-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = AppHandle::from_web(StandaloneRuntime::new(
            dir.clone(),
            dir.clone(),
            dir.clone(),
        ));
        let seed = TerminalCommandHistoryEntry {
            command: "before".into(),
            created_at: 1,
        };
        app_set_terminal_command_history(app.clone(), "shared".into(), vec![seed.clone()]).unwrap();
        let count = 12;
        let start = Arc::new(Barrier::new(count));
        let workers = (0..count)
            .map(|index| {
                let app = app.clone();
                let start = Arc::clone(&start);
                let seed = seed.clone();
                std::thread::spawn(move || {
                    start.wait();
                    let command = format!("next-{index}");
                    let saved = app_compare_and_set_terminal_command_history(
                        app,
                        "shared".into(),
                        vec![seed],
                        vec![TerminalCommandHistoryEntry {
                            command: command.clone(),
                            created_at: 2,
                        }],
                    )
                    .unwrap();
                    saved.then_some(command)
                })
            })
            .collect::<Vec<_>>();
        let successes = workers
            .into_iter()
            .filter_map(|worker| worker.join().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(successes.len(), 1);
        let history = app_get_terminal_command_history(app.clone(), "shared".into()).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].command, successes[0]);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
