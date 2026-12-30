#[derive(serde::Serialize, serde::Deserialize)]
struct ProfileRollback {
    before: String,
    after: String,
    previous_secrets: Option<String>,
    previous_folders: Option<Vec<Value>>,
}

fn profile_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn lock_profile_pair(app: &AppHandle) -> Result<std::fs::File, AppError> {
    let guard = crate::storage::lock_store(&workspace_file(app, ".profiles.lock")?)?;
    let marker = workspace_file(app, ".profile-rollback.json")?;
    if let Some(bytes) = read_optional_file(&marker)? {
        let rollback: ProfileRollback =
            serde_json::from_slice(&bytes).map_err(|e| AppError::Serialization(e.to_string()))?;
        let public = std::fs::read(workspace_file(app, "profiles.json")?)
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let current = profile_digest(&public);
        if current == rollback.before {
            if let Some(folders) = rollback.previous_folders {
                write_json_array(app, "folders.json", &folders)?;
            }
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
    previous_folders: Option<&[Value]>,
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
        previous_folders: previous_folders.map(<[Value]>::to_vec),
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
        let app = AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let old = [serde_json::json!({"id":"p","host":"old","password":"first"})];
        let new = [serde_json::json!({"id":"p","host":"new","password":"second"})];
        persist_profiles(&app, &old).unwrap();
        let path = workspace_file(&app, "profile-secrets.json").unwrap();
        let public = [strip_secret_fields(&new[0])];
        let marker = prepare_profile_rollback(
            &app,
            &public,
            Some(&std::fs::read(&path).unwrap()),
            Some(&[]),
        )
        .unwrap()
        .unwrap();
        write_json_array(&app, "folders.json", &[serde_json::json!({"id":"new"})]).unwrap();
        persist_profile_secrets_at(&path, &new).unwrap();
        if committed {
            write_json_array(&app, "profiles.json", &public).unwrap();
        }
        let profiles = read_json_array(&app, "profiles.json").unwrap();
        assert_eq!(
            read_json_array(&app, "folders.json").unwrap().len(),
            usize::from(committed)
        );
        let expected = if committed { &new } else { &old };
        assert_eq!(profiles[0]["host"], expected[0]["host"]);
        assert_eq!(profiles[0]["password"], expected[0]["password"]);
        assert!(!marker.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn concurrent_profile_changes_and_reload_preserve_credentials() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let open = || {
        AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ))
    };
    let app = open();
    let other = open();
    let original = serde_json::json!({"id":"p","type":"ssh","password":"test-login","suPassword":"test-su","otpSecret":"test-otp","passphrase":"test-key"});
    persist_profiles(&app, std::slice::from_ref(&original)).unwrap();
    let revision = read_privileged_credential(&app, "p", "sudoPassword")
        .unwrap()
        .1;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            PendingPrivilegedCredential::new(&app, "p", "sudoPassword", "test-sudo")
                .unwrap()
                .save(&app, &revision)
                .unwrap()
        });
        scope.spawn(|| set_file_pane_mode(&other, "p", "local").unwrap());
        scope.spawn(|| read_and_heal_profiles(&open()).unwrap());
    });
    let restarted = open();
    let (profiles, _) = read_and_heal_profiles(&restarted).unwrap();
    for field in ["password", "suPassword", "otpSecret", "passphrase"] {
        assert_eq!(profiles[0][field], original[field]);
    }
    assert_eq!(profiles[0]["filePaneMode"], "local");
    assert_eq!(profiles[0]["sudoPassword"], "test-sudo");
    assert!(
        PendingPrivilegedCredential::new(&app, "p", "sudoPassword", "stale")
            .unwrap()
            .save(&app, &revision)
            .is_err()
    );
    let public = workspace_file(&app, "profiles.json").unwrap();
    let secrets = workspace_file(&app, "profile-secrets.json").unwrap();
    for path in [&public, &secrets] {
        assert!(!std::fs::read_to_string(path).unwrap().contains("test-"));
    }
    let bytes = std::fs::read(&secrets).unwrap();
    let before = std::fs::read(&public).unwrap();
    for damaged in ["[]", "[{\"id\":\"other\"}]", "broken"] {
        std::fs::write(&public, damaged).unwrap();
        let _ = read_and_heal_profiles(&restarted);
        assert_eq!(std::fs::read(&secrets).unwrap(), bytes);
    }
    std::fs::write(&public, before).unwrap();
    assert_eq!(
        read_sudo_password(&app, "p").unwrap().as_deref(),
        Some("test-sudo")
    );
    delete_profile(&app, "p").unwrap();
    assert_eq!(
        read_profile_secret_store(&secrets).unwrap().unwrap()["profiles"],
        serde_json::json!({})
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn stale_import_and_damaged_store_cannot_replace_a_new_credential() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let app = AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let profile = serde_json::json!({"id":"p","type":"ssh","host":"example.test"});
    replace_profiles(&app, &[], vec![profile]).unwrap();
    let (before, _) = read_and_heal_profiles(&app).unwrap();
    let revision = read_privileged_credential(&app, "p", "sudoPassword")
        .unwrap()
        .1;
    let candidate = PendingPrivilegedCredential::new(&app, "p", "sudoPassword", "first").unwrap();
    let seed = root.join("secret-store-v1.key");
    let key = std::fs::read(&seed).unwrap();
    std::fs::remove_file(&seed).unwrap();
    let path = root.join("profile-secrets.json");
    let original = std::fs::read(&path).unwrap();
    assert!(candidate.save(&app, &revision).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(!seed.exists());
    crate::storage::write_restricted_file(&seed, &key).unwrap();
    PendingPrivilegedCredential::new(&app, "p", "sudoPassword", "latest")
        .unwrap()
        .save(&app, &revision)
        .unwrap();
    assert!(replace_profiles(&app, &before, before.clone()).is_err());
    let mut redacted = strip_secret_fields(&before[0]);
    redacted["name"] = Value::String("renamed".into());
    update_profile(&app, "p", redacted).unwrap();
    assert_eq!(
        read_sudo_password(&app, "p").unwrap().as_deref(),
        Some("latest")
    );
    let mut damaged = read_profile_secret_store(&path).unwrap().unwrap();
    damaged["profiles"]["p"]["sudoPassword"]["value"] = Value::String("truncated".into());
    let bytes = serde_json::to_vec(&damaged).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    assert!(read_and_heal_profiles(&app).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_dir_all(root).unwrap();
}
