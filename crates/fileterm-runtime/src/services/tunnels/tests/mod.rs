use super::*;

#[test]
fn paired_tunnel_reads_never_mix_concurrent_updates() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!("fileterm-tunnel-pair-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let input = serde_json::json!({"name":"0","type":"http","scriptUrl":"https://example.test","token":"0"});
    let id = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for i in 1..=25 {
                let mut input = input.clone();
                input["id"] = serde_json::json!(id);
                input["name"] = serde_json::json!(i.to_string());
                input["token"] = serde_json::json!(i.to_string());
                save(&app, serde_json::from_value(input).unwrap()).unwrap();
            }
        });
        for _ in 0..50 {
            let (profile, secret) = get_with_secret_internal(&root, &id).unwrap().unwrap();
            assert_eq!(Some(profile.name), secret);
        }
        writer.join().unwrap();
    });
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn validates_ssh_forward_rules() {
    let rules = vec![serde_json::json!({
        "id": "forward-1",
        "kind": "local",
        "bindHost": "127.0.0.1",
        "bindPort": 8080,
        "targetHost": "internal.example.com",
        "targetPort": 443,
        "autoStart": true
    })];
    validate_forwards(&rules).unwrap();
}

#[test]
fn rejects_invalid_http_tunnel_url() {
    assert!(validate_script_url("127.0.0.1:8080/tunnel").is_err());
    assert!(validate_script_url("https://example.com/tunnel.php").is_ok());
}

#[test]
fn serializes_tunnel_profile_without_token() {
    let tunnel = StoredTunnelProfile {
        id: "tunnel-1".to_string(),
        name: "HTTP Relay".to_string(),
        tunnel_type: "http".to_string(),
        standalone: None,
        forwards: Vec::new(),
        script_url: Some("https://example.com/tunnel.php".to_string()),
        timeout_seconds: Some(30),
        created_at: 1,
        updated_at: 2,
    };
    let json = serde_json::to_string(&tunnel).unwrap();
    assert!(!json.contains("token"));
    assert!(json.contains("scriptUrl"));
    assert_eq!(
        serde_json::from_str::<StoredTunnelProfile>(&json).unwrap(),
        tunnel
    );
}

#[test]
fn standalone_update_preserves_omitted_associations_and_accepts_explicit_clear() {
    let mut input = serde_json::json!({ "name": "SSH forwarding", "type": "ssh" });
    assert_eq!(
        serde_json::from_value::<SaveTunnelInput>(input.clone())
            .unwrap()
            .standalone,
        None
    );
    input["standalone"] = Value::Null;
    assert_eq!(
        serde_json::from_value::<SaveTunnelInput>(input)
            .unwrap()
            .standalone,
        Some(None)
    );
}

#[test]
fn stale_edit_cannot_overwrite_configuration_or_secret() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!("fileterm-route-race-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let initial = serde_json::json!({ "name": "initial", "type": "http", "scriptUrl": "https://example.test", "timeoutSeconds": 30, "token": "initial-secret" });
    let created = save(&app, serde_json::from_value(initial.clone()).unwrap()).unwrap();
    let mut newer = initial.clone();
    newer["id"] = created["id"].clone();
    newer["expectedUpdatedAt"] = created["updatedAt"].clone();
    newer["name"] = serde_json::json!("newer");
    newer["token"] = serde_json::json!("new-secret");
    let saved = save(&app, serde_json::from_value(newer.clone()).unwrap()).unwrap();
    assert!(saved["updatedAt"].as_u64().unwrap() > created["updatedAt"].as_u64().unwrap());
    newer["name"] = serde_json::json!("stale");
    newer["token"] = serde_json::json!("stale-secret");
    assert!(save(&app, serde_json::from_value(newer).unwrap()).is_err());
    let id = created["id"].as_str().unwrap();
    assert_eq!(get_internal(&root, id).unwrap().unwrap().name, "newer");
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some("new-secret")
    );
    let mut keep = initial;
    keep["id"] = serde_json::json!(id);
    keep["expectedUpdatedAt"] = saved["updatedAt"].clone();
    keep.as_object_mut().unwrap().remove("token");
    let kept = save(&app, serde_json::from_value(keep.clone()).unwrap()).unwrap();
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some("new-secret")
    );
    keep["expectedUpdatedAt"] = kept["updatedAt"].clone();
    keep["token"] = Value::Null;
    let cleared = save(&app, serde_json::from_value(keep.clone()).unwrap()).unwrap();
    assert!(get_secret_internal(&root, id).unwrap().is_none());
    keep["expectedUpdatedAt"] = cleared["updatedAt"].clone();
    keep["token"] = serde_json::json!("replacement");
    save(&app, serde_json::from_value(keep).unwrap()).unwrap();
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some("replacement")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn token_update_distinguishes_missing_null_and_replacement() {
    let mut json = serde_json::json!({"name":"relay", "type":"http"});
    let missing: SaveTunnelInput = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(missing.token, None);
    assert!(serde_json::to_value(missing)
        .unwrap()
        .get("token")
        .is_none());
    json["token"] = Value::Null;
    let clear: SaveTunnelInput = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(clear.token, Some(None));
    assert_eq!(serde_json::to_value(clear).unwrap()["token"], Value::Null);
    json["token"] = serde_json::json!("replacement");
    let replace: SaveTunnelInput = serde_json::from_value(json).unwrap();
    assert_eq!(replace.token, Some(Some("replacement".into())));
}

#[test]
fn unreadable_secrets_do_not_allow_save_or_delete_to_replace_data() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root =
        std::env::temp_dir().join(format!("fileterm-route-corrupt-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let mut input = serde_json::json!({"name":"tunnel","type":"http","scriptUrl":"https://example.test","token":"secret"});
    let saved = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap();
    let id = saved["id"].as_str().unwrap();
    let paths = TunnelPaths::for_app(&app).unwrap();
    let original_profiles = fs::read(&paths.tunnels_path).unwrap();
    for invalid in ["", "not json"] {
        fs::write(root.join("tunnel-secrets.json"), invalid).unwrap();
        input["id"] = serde_json::json!(id);
        input["token"] = serde_json::json!("replacement");
        assert!(list(&app).is_err());
        assert!(save(&app, serde_json::from_value(input.clone()).unwrap()).is_err());
        assert!(delete(&app, id).is_err());
        assert_eq!(
            fs::read_to_string(root.join("tunnel-secrets.json")).unwrap(),
            invalid
        );
        assert_eq!(fs::read(&paths.tunnels_path).unwrap(), original_profiles);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn concurrent_runtimes_do_not_overwrite_a_newer_edit_or_secret() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use std::sync::Barrier;
    let root = std::env::temp_dir().join(format!(
        "fileterm-route-concurrent-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&root).unwrap();
    let open = || {
        AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ))
    };
    let first = open();
    let second = open();
    let mut input = serde_json::json!({"name":"tunnel","type":"http","scriptUrl":"https://example.test","token":"original"});
    let saved = save(&first, serde_json::from_value(input.clone()).unwrap()).unwrap();
    input["id"] = saved["id"].clone();
    input["expectedUpdatedAt"] = saved["updatedAt"].clone();
    let mut other = input.clone();
    input["name"] = serde_json::json!("first");
    input["token"] = serde_json::json!("first");
    other["name"] = serde_json::json!("second");
    other["token"] = serde_json::json!("second");
    let barrier = Barrier::new(2);
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            save(&first, serde_json::from_value(input).unwrap())
        });
        let b = scope.spawn(|| {
            barrier.wait();
            save(&second, serde_json::from_value(other).unwrap())
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_ne!(a.is_ok(), b.is_ok());
    let winner = if a.is_ok() { "first" } else { "second" };
    let id = saved["id"].as_str().unwrap();
    assert_eq!(get_internal(&root, id).unwrap().unwrap().name, winner);
    assert_eq!(
        get_secret_internal(&root, id).unwrap().as_deref(),
        Some(winner)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unreadable_public_store_does_not_replace_existing_secrets() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    let root = std::env::temp_dir().join(format!(
        "fileterm-route-public-corrupt-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&root).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    ));
    let input = serde_json::json!({"name":"tunnel","type":"http","scriptUrl":"https://example.test","token":"secret"});
    let saved = save(&app, serde_json::from_value(input.clone()).unwrap()).unwrap();
    let id = saved["id"].as_str().unwrap();
    let paths = TunnelPaths::for_app(&app).unwrap();
    let original_secrets = fs::read(root.join("tunnel-secrets.json")).unwrap();
    for invalid in ["", "not json"] {
        fs::write(&paths.tunnels_path, invalid).unwrap();
        assert!(list(&app).is_err());
        assert!(save(&app, serde_json::from_value(input.clone()).unwrap()).is_err());
        assert!(delete(&app, id).is_err());
        assert_eq!(fs::read_to_string(&paths.tunnels_path).unwrap(), invalid);
        assert_eq!(
            fs::read(root.join("tunnel-secrets.json")).unwrap(),
            original_secrets
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn inaccessible_store_is_not_treated_as_missing() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("fileterm-route-denied-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
    let permission_enforced = root.join("probe").try_exists().is_err();
    let paths = TunnelPaths::for_root(&root);
    let public = read_tunnels(&paths);
    let secret = read_secrets(&paths);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(root).unwrap();
    if permission_enforced {
        assert!(public.is_err());
        assert!(secret.is_err());
    }
}
