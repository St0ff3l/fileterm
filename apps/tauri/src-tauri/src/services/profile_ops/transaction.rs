// Readers outside library_mutation must not recover a write still in progress.
static PROFILE_PAIR: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(serde::Serialize, serde::Deserialize)]
struct ProfileRollback {
    before: String,
    after: String,
    previous_secrets: Option<String>,
}

fn profile_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn lock_profile_pair(
    app: &AppHandle,
) -> Result<std::sync::MutexGuard<'static, ()>, AppError> {
    let guard = PROFILE_PAIR
        .lock()
        .map_err(|_| AppError::Storage("连接事务锁不可用".into()))?;
    let marker = workspace_file(app, ".profile-rollback.json")?;
    if let Some(bytes) = read_optional_file(&marker)? {
        let rollback: ProfileRollback =
            serde_json::from_slice(&bytes).map_err(|e| AppError::Serialization(e.to_string()))?;
        let public = std::fs::read(workspace_file(app, "profiles.json")?)
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let current = profile_digest(&public);
        if current == rollback.before {
            restore_secret_file(
                &workspace_file(app, "profile-secrets.json")?,
                rollback.previous_secrets.as_deref().map(str::as_bytes),
            )?;
        } else if current != rollback.after {
            return Err(AppError::Storage(
                "连接配置在事务恢复前已改变，已保留恢复记录".into(),
            ));
        }
        remove_file_if_present(&marker)?;
    }
    Ok(guard)
}

fn prepare_profile_rollback(
    app: &AppHandle,
    public: &[Value],
    previous: Option<&[u8]>,
) -> Result<Option<std::path::PathBuf>, AppError> {
    let before = std::fs::read(workspace_file(app, "profiles.json")?)
        .map_err(|e| AppError::Storage(e.to_string()))?;
    let after =
        serde_json::to_vec_pretty(public).map_err(|e| AppError::Serialization(e.to_string()))?;
    if before == after {
        return Ok(None);
    }
    let marker = workspace_file(app, ".profile-rollback.json")?;
    let rollback = ProfileRollback {
        before: profile_digest(&before),
        after: profile_digest(&after),
        previous_secrets: previous
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|e| AppError::Serialization(e.to_string()))?
            .map(str::to_owned),
    };
    let bytes =
        serde_json::to_vec(&rollback).map_err(|e| AppError::Serialization(e.to_string()))?;
    write_secure_secret_file(&marker, &bytes)?;
    Ok(Some(marker))
}

#[test]
fn interrupted_profile_replacement_recovers_the_matching_secret_generation() {
    for committed in [false, true] {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let app = AppHandle::from_web(crate::runtime::WebRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let old = [serde_json::json!({"id":"p","host":"old","password":"first"})];
        let new = [serde_json::json!({"id":"p","host":"new","password":"second"})];
        persist_profiles(&app, &old).unwrap();
        let path = workspace_file(&app, "profile-secrets.json").unwrap();
        let public = [strip_secret_fields(&new[0])];
        let marker = prepare_profile_rollback(&app, &public, Some(&std::fs::read(&path).unwrap()))
            .unwrap()
            .unwrap();
        persist_profile_secrets_at(&path, &new).unwrap();
        if committed {
            write_json_array(&app, "profiles.json", &public).unwrap();
        }
        let profiles = read_json_array(&app, "profiles.json").unwrap();
        let expected = if committed { &new } else { &old };
        assert_eq!(profiles[0]["host"], expected[0]["host"]);
        assert_eq!(profiles[0]["password"], expected[0]["password"]);
        assert!(!marker.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
