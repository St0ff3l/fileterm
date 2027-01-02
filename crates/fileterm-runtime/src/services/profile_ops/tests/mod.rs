#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn profile_save_rejects_new_missing_route_references() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let root =
            std::env::temp_dir().join(format!("fileterm-profile-route-{}", uuid::Uuid::new_v4()));
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let input = json!({"name":"profile","type":"ssh","host":"example.test","port":22});
        let mut invalid = input.clone();
        invalid["proxyProfileId"] = json!("missing-proxy");
        assert!(create_profile(&app, invalid).is_err());
        let profile = create_profile(&app, input).unwrap();
        let id = profile["id"].as_str().unwrap();
        let mut invalid = profile.clone();
        invalid["tunnelProfileId"] = json!("missing-tunnel");
        assert!(update_profile(&app, id, invalid).is_err());
        let (stored, _) = read_and_heal_profiles(&app).unwrap();
        assert!(stored[0].get("tunnelProfileId").is_none());
        let mut legacy = stored[0].clone();
        legacy["proxyProfileId"] = json!("legacy-missing-proxy");
        persist_profiles(&app, &[legacy.clone()]).unwrap();
        legacy["name"] = json!("renamed");
        assert_eq!(update_profile(&app, id, legacy).unwrap()["name"], "renamed");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profile_creation_and_route_deletion_cannot_leave_a_dangling_reference() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let root = std::env::temp_dir().join(format!(
            "fileterm-profile-route-race-{}",
            uuid::Uuid::new_v4()
        ));
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let proxy = crate::services::proxies::save(
            &app,
            serde_json::from_value(
                json!({"name":"proxy","type":"socks5","host":"example.test","port":1080}),
            )
            .unwrap(),
        )
        .unwrap();
        let id = proxy["id"].as_str().unwrap().to_string();
        let barrier = std::sync::Barrier::new(2);
        let (created, deleted) = std::thread::scope(|scope| {
            let create = scope.spawn(|| {
                barrier.wait();
                create_profile(&app, json!({"name":"profile","type":"ssh","host":"example.test","port":22,"proxyProfileId":id}))
            });
            let delete = scope.spawn(|| {
                barrier.wait();
                crate::services::proxies::delete(&app, &id)
            });
            (create.join().unwrap(), delete.join().unwrap())
        });
        assert_ne!(created.is_ok(), deleted.is_ok());
        assert_eq!(
            crate::services::proxies::get_internal(&root, &id)
                .unwrap()
                .is_some(),
            created.is_ok()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profile_creation_and_tunnel_deletion_cannot_leave_a_dangling_reference() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let root = std::env::temp_dir().join(format!(
            "fileterm-profile-tunnel-race-{}",
            uuid::Uuid::new_v4()
        ));
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let tunnel = crate::services::tunnels::save(
            &app,
            serde_json::from_value(json!({"name":"tunnel","type":"ssh","forwards":[]})).unwrap(),
        )
        .unwrap();
        let id = tunnel["id"].as_str().unwrap().to_string();
        let barrier = std::sync::Barrier::new(2);
        let (created, deleted) = std::thread::scope(|scope| {
            let create = scope.spawn(|| {
                barrier.wait();
                create_profile(&app, json!({"name":"profile","type":"ssh","host":"example.test","port":22,"tunnelProfileId":id}))
            });
            let delete = scope.spawn(|| {
                barrier.wait();
                crate::services::tunnels::delete(&app, &id)
            });
            (create.join().unwrap(), delete.join().unwrap())
        });
        assert_ne!(created.is_ok(), deleted.is_ok());
        assert_eq!(
            crate::services::tunnels::get_internal(&root, &id)
                .unwrap()
                .is_some(),
            created.is_ok()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn folder(id: &str, name: &str) -> Value {
        json!({ "id": id, "name": name, "type": "folder" })
    }

    fn profile(id: &str, group: &str, parent_id: Option<&str>) -> Value {
        let mut obj = Map::new();
        obj.insert("id".to_string(), Value::String(id.to_string()));
        obj.insert("name".to_string(), Value::String(format!("Profile {}", id)));
        obj.insert("type".to_string(), Value::String("ssh".to_string()));
        obj.insert("group".to_string(), Value::String(group.to_string()));
        obj.insert(
            "parentId".to_string(),
            parent_id
                .map(|s| Value::String(s.to_string()))
                .unwrap_or(Value::Null),
        );
        Value::Object(obj)
    }

    #[test]
    fn heals_when_group_points_to_valid_folder_but_parent_id_wrong() {
        let folders = vec![folder("f1", "Alpha"), folder("f2", "Beta")];
        let mut profiles = vec![profile("p1", "Alpha", Some("f2"))];
        let dirty = heal_profiles(&mut profiles, &folders);
        assert!(dirty);
        assert_eq!(
            profiles[0].get("parentId").and_then(|v| v.as_str()),
            Some("f1")
        );
    }

    #[test]
    fn heals_when_parent_id_points_to_valid_folder_but_group_wrong() {
        let folders = vec![folder("f1", "Alpha"), folder("f2", "Beta")];
        let mut profiles = vec![profile("p1", "默认", Some("f2"))];
        let dirty = heal_profiles(&mut profiles, &folders);
        assert!(dirty);
        assert_eq!(
            profiles[0].get("group").and_then(|v| v.as_str()),
            Some("Beta")
        );
    }

    #[test]
    fn heals_when_group_points_to_missing_folder() {
        let folders = vec![folder("f1", "Alpha")];
        let mut profiles = vec![profile("p1", "Ghost", Some("ghost-id"))];
        let dirty = heal_profiles(&mut profiles, &folders);
        assert!(dirty);
        assert_eq!(
            profiles[0].get("group").and_then(|v| v.as_str()),
            Some("默认")
        );
        assert!(profiles[0].get("parentId").unwrap().is_null());
    }

    #[test]
    fn no_change_when_consistent() {
        let folders = vec![folder("f1", "Alpha")];
        let mut profiles = vec![profile("p1", "Alpha", Some("f1"))];
        let dirty = heal_profiles(&mut profiles, &folders);
        assert!(!dirty);
    }

    #[test]
    fn default_group_with_null_parent_id_untouched() {
        let folders = vec![folder("f1", "Alpha")];
        let mut profiles = vec![profile("p1", "默认", None)];
        let dirty = heal_profiles(&mut profiles, &folders);
        assert!(!dirty);
    }

    #[test]
    fn changes_only_the_profile_file_pane_mode() {
        let mut profiles = vec![json!({
            "id": "p1",
            "type": "ssh",
            "password": "kept-in-secret-store",
            "filePaneMode": "local"
        })];

        set_file_pane_mode_in_profiles(&mut profiles, "p1", "remote-tree").unwrap();

        assert_eq!(profiles[0]["filePaneMode"], "remote-tree");
        assert_eq!(profiles[0]["password"], "kept-in-secret-store");
    }

    #[test]
    fn rejects_unknown_profile_file_pane_modes() {
        let mut profiles = vec![profile("p1", "默认", None)];
        assert!(set_file_pane_mode_in_profiles(&mut profiles, "p1", "unexpected").is_err());
    }

    #[test]
    fn default_directory_updates_only_the_selected_profile_path() {
        let mut profile = json!({ "id": "p1", "type": "ssh", "followShellCwd": true, "remotePath": "/old", "localPath": "/home" });
        set_default_directory_in_profile(&mut profile, "remote", "/srv/www").unwrap();
        assert_eq!(profile["remotePath"], "/srv/www");
        assert_eq!(profile["followShellCwd"], false);
        assert_eq!(profile["localPath"], "/home");
        set_default_directory_in_profile(&mut profile, "local", "/work").unwrap();
        assert_eq!(profile["localPath"], "/work");
    }

    #[test]
    fn default_directory_rejects_invalid_pane_and_path() {
        let mut profile = json!({ "id": "p1" });
        assert!(set_default_directory_in_profile(&mut profile, "other", "/path").is_err());
        assert!(set_default_directory_in_profile(&mut profile, "local", " ").is_err());
        assert!(set_default_directory_in_profile(&mut profile, "remote", "/bad\0path").is_err());
    }

    #[test]
    fn heals_legacy_folder_and_command_entity_shapes() {
        let mut connection_folders = vec![json!({ "id": "f1", "name": "Legacy" })];
        let mut command_folders = vec![json!({ "id": "cf1", "name": "Legacy commands" })];
        let mut commands = vec![json!({ "id": "c1", "name": "Legacy command" })];

        assert!(heal_connection_folders(&mut connection_folders));
        assert!(heal_command_folders(&mut command_folders));
        assert!(heal_command_templates(&mut commands));

        assert_eq!(connection_folders[0]["type"], "folder");
        assert!(connection_folders[0]["order"].is_number());
        assert_eq!(command_folders[0]["type"], "command-folder");
        assert!(command_folders[0]["order"].is_number());
        assert_eq!(commands[0]["type"], "command-template");
        assert!(commands[0]["order"].is_number());
        assert_eq!(commands[0]["command"], "");
        assert_eq!(commands[0]["appendCarriageReturn"], true);

        assert!(!heal_connection_folders(&mut connection_folders));
        assert!(!heal_command_folders(&mut command_folders));
        assert!(!heal_command_templates(&mut commands));
    }

    #[test]
    fn rebuilding_secrets_prunes_deleted_profile_ids_and_encrypts_values() {
        let directory =
            std::env::temp_dir().join(format!("fileterm-profile-secrets-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("profile-secrets.json");
        let profiles = vec![serde_json::json!({
            "id": "profile-current",
            "password": "plain-text-password",
            "sudoPassword": "plain-text-sudo-password",
            "suPassword": "plain-text-su-password",
            "proxy": { "password": "plain-text-proxy-password" }
        })];
        let secrets = build_profile_secrets(&path, &profiles, None).unwrap();
        let stored = secrets["profiles"].as_object().unwrap();

        assert_eq!(stored.len(), 1);
        assert!(stored.contains_key("profile-current"));
        assert!(!stored.contains_key("profile-deleted"));
        assert_eq!(
            stored["profile-current"]["password"]["storage"].as_str(),
            Some(crate::services::secret_crypto::ENCRYPTED_STORAGE)
        );
        assert_ne!(
            stored["profile-current"]["password"]["value"].as_str(),
            Some("plain-text-password")
        );
        assert_eq!(
            stored["profile-current"]["sudoPassword"]["storage"].as_str(),
            Some(crate::services::secret_crypto::ENCRYPTED_STORAGE)
        );
        assert_eq!(
            stored["profile-current"]["suPassword"]["storage"].as_str(),
            Some(crate::services::secret_crypto::ENCRYPTED_STORAGE)
        );

        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn hydrates_encrypted_profile_secrets_only_into_internal_profile_values() {
        let directory =
            std::env::temp_dir().join(format!("fileterm-profile-hydrate-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("profile-secrets.json");
        let source = vec![json!({
            "id": "profile-current",
            "password": "login-password",
            "otpSecret": "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
            "sudoPassword": "sudo-password",
            "suPassword": "su-password",
            "proxy": { "password": "proxy-password" }
        })];
        let stored = build_profile_secrets(&path, &source, None).unwrap();
        write_secure_secret_file(
            &path,
            &serde_json::to_vec_pretty(&stored).expect("secret store should serialize"),
        )
        .unwrap();

        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("GEZDGNBVGY3TQOJQ"));
        let mut public_profiles = vec![json!({
            "id": "profile-current",
            "name": "Server",
            "proxy": { "type": "http" }
        })];
        hydrate_profile_secrets(&path, &mut public_profiles).unwrap();

        assert_eq!(public_profiles[0]["password"], "login-password");
        assert_eq!(
            public_profiles[0]["otpSecret"],
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(public_profiles[0]["sudoPassword"], "sudo-password");
        assert_eq!(public_profiles[0]["suPassword"], "su-password");
        assert_eq!(public_profiles[0]["proxy"]["password"], "proxy-password");
        let public = strip_secret_fields_public(&public_profiles[0]);
        assert!(!public.as_object().unwrap().contains_key("password"));
        assert!(!public.as_object().unwrap().contains_key("sudoPassword"));
        assert_eq!(public["hasSavedSudoPassword"], true);
        assert_eq!(public["hasSavedSuPassword"], true);
        assert!(public.get("otpSecret").is_none());
        assert_eq!(public["hasSavedOtpSecret"], true);

        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn otp_secret_edits_preserve_replace_and_clear() {
        let previous = json!({"otpSecret": "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"});
        for input in [json!({}), json!({"otpSecret": ""})] {
            let mut edit = input.as_object().unwrap().clone();
            normalize_profile_secret_input(&mut edit, Some(&previous));
            assert_eq!(edit["otpSecret"], previous["otpSecret"]);
        }
        let mut edit = json!({"otpSecret": "JBSWY3DPEHPK3PXP"})
            .as_object()
            .unwrap()
            .clone();
        normalize_profile_secret_input(&mut edit, Some(&previous));
        assert_eq!(edit["otpSecret"], "JBSWY3DPEHPK3PXP");
        edit.insert("otpSecret".to_string(), Value::Null);
        normalize_profile_secret_input(&mut edit, Some(&previous));
        assert!(!edit.contains_key("otpSecret"));
        assert_eq!(
            strip_secret_fields_public(&Value::Object(edit))["hasSavedOtpSecret"],
            false
        );
    }

    #[test]
    fn redacted_edit_placeholders_preserve_stored_profile_secrets() {
        let previous = json!({
            "id": "profile-1",
            "password": "stored-password",
            "passphrase": "stored-passphrase",
            "privateKeyPath": "/keys/id_ed25519",
            "sudoPassword": "stored-sudo-password",
            "suPassword": "stored-su-password",
            "proxy": {
                "type": "http",
                "host": "proxy.example.com",
                "port": 8080,
                "password": "stored-proxy-password"
            }
        });
        let mut edit = json!({
            "id": "profile-1",
            "password": "",
            "passphrase": "",
            "privateKeyPath": "",
            "sudoPassword": "",
            "suPassword": "",
            "proxyPassword": "",
            "proxy": {
                "type": "http",
                "host": "proxy.example.com",
                "port": 8080
            }
        })
        .as_object()
        .unwrap()
        .clone();

        assert!(normalize_profile_secret_input(&mut edit, Some(&previous)));
        assert_eq!(edit["password"], "stored-password");
        assert_eq!(edit["passphrase"], "stored-passphrase");
        assert_eq!(edit["privateKeyPath"], "/keys/id_ed25519");
        assert_eq!(edit["sudoPassword"], "stored-sudo-password");
        assert_eq!(edit["suPassword"], "stored-su-password");
        assert_eq!(edit["proxy"]["password"], "stored-proxy-password");
        assert!(!edit.contains_key("proxyPassword"));

        let public = strip_secret_fields_public(&Value::Object(edit));
        assert!(public.get("password").is_none());
        assert!(public.get("passphrase").is_none());
        assert!(public.get("privateKeyPath").is_none());
        assert!(public.get("proxyPassword").is_none());
        assert!(public["proxy"].get("password").is_none());
        assert_eq!(public["hasSavedPassword"], true);
        assert_eq!(public["hasSavedSudoPassword"], true);
        assert_eq!(public["hasSavedSuPassword"], true);
    }

    #[test]
    fn copying_a_connection_only_inherits_the_login_password() {
        let source = json!({
            "id": "source",
            "type": "ssh",
            "host": "old.example.com",
            "password": "saved-login",
            "sudoPassword": "privileged",
            "otpSecret": "OTP",
            "trustedHostFingerprint": "SHA256:old"
        });
        for (protocol, password, use_empty, expected) in [
            ("ssh", json!(""), false, Some("saved-login")),
            ("ssh", json!("replacement"), false, Some("replacement")),
            ("ssh", Value::Null, false, None),
            ("ssh", json!(""), true, None),
            ("ftp", json!(""), false, None),
        ] {
            let mut input = json!({
                "copyPasswordFromProfileId": "source",
                "type": protocol,
                "host": "new.example.com",
                "password": password,
                "useEmptyPassword": use_empty
            })
            .as_object()
            .unwrap()
            .clone();
            inherit_copied_login_password(&mut input, std::slice::from_ref(&source)).unwrap();
            normalize_profile_secret_input(&mut input, None);
            assert_eq!(input.get("password").and_then(Value::as_str), expected);
            for field in [
                COPY_LOGIN_PASSWORD_FIELD,
                "sudoPassword",
                "otpSecret",
                "trustedHostFingerprint",
            ] {
                assert!(!input.contains_key(field));
            }
            let public = strip_secret_fields_public(&Value::Object(input));
            assert!(public.get("password").is_none());
            assert_eq!(public["hasSavedPassword"], expected.is_some());
        }
        assert_eq!(source["password"], "saved-login");
    }

    #[test]
    fn empty_password_mode_discards_any_saved_password() {
        let previous = json!({
            "id": "profile-1",
            "password": "stored-password"
        });
        let mut edit = json!({
            "id": "profile-1",
            "password": "",
            "useEmptyPassword": true
        })
        .as_object()
        .unwrap()
        .clone();

        assert!(normalize_profile_secret_input(&mut edit, Some(&previous)));
        assert!(!edit.contains_key("password"));
        assert_eq!(edit["useEmptyPassword"], true);
        assert_eq!(
            strip_secret_fields_public(&Value::Object(edit))["hasSavedPassword"],
            false
        );
    }

    #[test]
    fn empty_trusted_host_fingerprint_preserves_saved_value() {
        let previous = json!({
            "id": "profile-1",
            "trustedHostFingerprint": "SHA256:saved-fingerprint"
        });
        let mut edit = json!({
            "trustedHostFingerprint": ""
        })
        .as_object()
        .unwrap()
        .clone();

        assert!(preserve_trusted_host_fingerprint(
            &mut edit,
            Some(&previous)
        ));
        assert_eq!(edit["trustedHostFingerprint"], "SHA256:saved-fingerprint");
    }

    #[test]
    fn null_trusted_host_fingerprint_remains_an_explicit_clear() {
        let previous = json!({
            "id": "profile-1",
            "trustedHostFingerprint": "SHA256:saved-fingerprint"
        });
        let mut clear = json!({
            "trustedHostFingerprint": null
        })
        .as_object()
        .unwrap()
        .clone();

        assert!(!preserve_trusted_host_fingerprint(
            &mut clear,
            Some(&previous)
        ));
        assert!(clear["trustedHostFingerprint"].is_null());
    }

    #[test]
    fn proxy_form_password_is_normalized_and_can_be_explicitly_cleared() {
        let mut create = json!({
            "proxyPassword": "new-proxy-password",
            "proxy": { "type": "socks5", "host": "proxy.example.com", "port": 1080 }
        })
        .as_object()
        .unwrap()
        .clone();
        assert!(normalize_profile_secret_input(&mut create, None));
        assert_eq!(create["proxy"]["password"], "new-proxy-password");
        assert!(!create.contains_key("proxyPassword"));

        let previous = Value::Object(create.clone());
        let mut clear = json!({
            "proxyPassword": null,
            "proxy": { "type": "socks5", "host": "proxy.example.com", "port": 1080 }
        })
        .as_object()
        .unwrap()
        .clone();
        assert!(normalize_profile_secret_input(&mut clear, Some(&previous)));
        assert!(clear["proxy"].get("password").is_none());
    }

    #[test]
    fn svn_credentials_stay_bound_to_the_saved_repository_and_account() {
        let root =
            std::env::temp_dir().join(format!("fileterm-svn-profile-{}", uuid::Uuid::new_v4()));
        let app = AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let profile = create_profile_from_form(
            &app,
            json!({
                "name":"Project", "type":"svn", "remotePath":"https://host/repo",
                "username":"alice", "password":"svn-password", "localPath":"/work"
            }),
        )
        .unwrap();
        let id = profile["id"].as_str().unwrap();
        let mut edited = strip_secret_fields_public(&profile);
        assert_eq!(edited["hasSavedPassword"], true);
        assert!(edited.get("password").is_none());
        assert_eq!(edited["localPath"], "/work");
        assert_eq!(
            profile_for_connection_test(&app, Some(id), edited.clone()).unwrap()["password"],
            "svn-password"
        );
        assert!(set_default_directory(&app, id, "remote", "https://another/repo").is_err());
        for (key, value) in [
            ("username", "bob"),
            ("type", "ssh"),
            ("remotePath", "https://other/repo"),
        ] {
            let mut draft = edited.clone();
            draft[key] = json!(value);
            assert!(profile_for_connection_test(&app, Some(id), draft)
                .unwrap()
                .get("password")
                .is_none());
        }
        edited["remotePath"] = json!("https://other/repo");
        let changed = update_profile(&app, id, edited).unwrap();
        assert_eq!(changed["host"], "other");
        assert!(changed.get("password").is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_public_profile_store_leaves_existing_credentials_intact() {
        let root = std::env::temp_dir().join(format!(
            "fileterm-profile-recovery-{}",
            uuid::Uuid::new_v4()
        ));
        let runtime =
            crate::runtime::StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
        let app = AppHandle::from_web(runtime);
        let profiles = [json!({"id":"p1", "type":"ssh", "password":"test-password"})];
        persist_profiles(&app, &profiles).unwrap();
        let public = workspace_file(&app, "profiles.json").unwrap();
        let secrets = workspace_file(&app, "profile-secrets.json").unwrap();
        let original = std::fs::read(&secrets).unwrap();
        std::fs::rename(&public, public.with_extension("bak")).unwrap();

        assert!(read_and_heal_profiles(&app).is_err());
        assert_eq!(std::fs::read(&secrets).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn plaintext_secret_file_is_written_with_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let directory =
            std::env::temp_dir().join(format!("fileterm-profile-secrets-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("profile-secrets.json");
        let profiles = vec![serde_json::json!({
            "id": "profile-1",
            "password": "plain-text-password"
        })];

        persist_profile_secrets_at(&path, &profiles).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o600);

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        lock_down_secret_file(&path).unwrap();
        let healed_mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(healed_mode, 0o600);

        std::fs::remove_dir_all(directory).unwrap();
    }
}
