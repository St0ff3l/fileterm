#[cfg(test)]
mod tests {
    use super::{
        build_export_bundle, config_from_input, download_payload, merge_synced_profile,
        normalize_remote_path, parse_bundle, parse_download_mode, parse_upload_mode, read_config_at,
        sanitize_import_profile, sha256_hex, upload_payload, validate_config, write_config_at,
        DownloadMode, StoredConfig, UploadMode,
    };
    use reqwest::Client;
    use serde_json::json;
    use std::fs;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Build a `Client` that ignores `HTTP_PROXY`/`HTTPS_PROXY` env vars.
    ///
    /// The real WebDAV `client()` uses reqwest's default behavior, which honors
    /// system proxy settings. On developer machines running Clash/V2Ray (typical
    /// `127.0.0.1:7897` setup), the loopback WebDAV fixture would be routed
    /// through the Go-based proxy, which rewrites header capitalization
    /// (`if-match` → `If-Match`) and breaks the assertion. The proxy is also
    /// irrelevant for the in-process fixture, so we disable it explicitly.
    fn test_client() -> Client {
        Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("test client must build")
    }

    async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut byte = [0_u8; 1];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = socket.read(&mut byte).await.unwrap();
            assert!(count > 0, "client closed before completing HTTP headers");
            request.extend_from_slice(&byte[..count]);
        }

        let headers = String::from_utf8(request.clone()).unwrap();
        let content_length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().unwrap())
            })
            .unwrap_or_default();
        if content_length > 0 {
            let mut body = vec![0_u8; content_length];
            socket.read_exact(&mut body).await.unwrap();
            request.extend_from_slice(&body);
        }

        String::from_utf8(request).unwrap()
    }

    #[test]
    fn transfer_metadata_does_not_restore_an_old_target() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let root =
            std::env::temp_dir().join(format!("fileterm-backup-target-{}", uuid::Uuid::new_v4()));
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        super::save_config(&app, json!({"url":"https://one.example.test"})).unwrap();
        let started = super::read_config(&app).unwrap();
        let original_revision = started.revision.clone().unwrap();
        let mut finished = started.clone();
        finished.last_synced_at = Some("first".into());
        assert!(super::persist_sync_metadata(&app, &started, &finished).unwrap());
        assert_eq!(
            super::read_config(&app).unwrap().last_synced_at.as_deref(),
            Some("first")
        );
        super::save_config(&app, json!({"url":"https://one.example.test"})).unwrap();
        assert!(super::persist_sync_metadata(&app, &started, &finished).unwrap());
        super::save_config(&app, json!({"url":"https://two.example.test"})).unwrap();
        finished.last_synced_at = Some("stale".into());
        assert!(!super::persist_sync_metadata(&app, &started, &finished).unwrap());
        let latest = super::read_config(&app).unwrap();
        assert_eq!(latest.url, "https://two.example.test");
        assert_ne!(latest.last_synced_at.as_deref(), Some("stale"));
        let rejected = super::save_config(&app, json!({"url": "https://stale.example.test", "revision": original_revision}));
        assert!(rejected.unwrap_err().to_string().contains("BACKUP_CONFIG_CONFLICT"));
        assert_eq!(super::read_config(&app).unwrap().url, "https://two.example.test");
        let revision = latest.revision.unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let jobs: Vec<_> = ["https://first.example.test", "https://second.example.test"]
            .into_iter().map(|target| {
                let app = app.clone();
                let barrier = barrier.clone();
                let revision = revision.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    super::save_config(&app, json!({"url": target, "revision": revision}))
                })
            }).collect();
        barrier.wait();
        let results: Vec<_> = jobs.into_iter().map(|job| job.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(results.iter().filter_map(|result| result.as_ref().err()).all(|error| error.to_string().contains("BACKUP_CONFIG_CONFLICT")));
        crate::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_traversal_remote_paths() {
        assert!(normalize_remote_path("../profiles.json").is_err());
        assert!(normalize_remote_path("profiles/../secret.json").is_err());
        assert_eq!(
            normalize_remote_path("sync/profiles.json").unwrap(),
            "sync/profiles.json"
        );
    }

    #[test]
    fn allows_connection_tests_without_enabling_webdav_sync() {
        let config = StoredConfig {
            enabled: false,
            url: "https://dav.example.test/remote.php/dav/files/fileterm".to_string(),
            remote_path: "fileterm/connections.json".to_string(),
            ..StoredConfig::default()
        };
        assert!(validate_config(&config, false).is_ok());
        assert!(validate_config(&config, true).is_err());
    }

    #[test]
    fn draft_connection_test_uses_unsaved_values_and_falls_back_to_saved_password() {
        let saved = StoredConfig {
            url: "https://saved.example.test".to_string(),
            username: Some("saved-user".to_string()),
            password: Some("saved-password".to_string()),
            remote_path: "saved/backup.json".to_string(),
            last_etag: Some("saved-etag".to_string()),
            ..StoredConfig::default()
        };
        let draft = json!({
            "url": "https://draft.example.test",
            "username": "draft-user",
            "remotePath": "draft/backup.json"
        });

        let tested = config_from_input(saved.clone(), &draft).expect("draft config should merge");
        assert_eq!(tested.url, "https://draft.example.test");
        assert_eq!(tested.username.as_deref(), Some("draft-user"));
        assert_eq!(tested.remote_path, "draft/backup.json");
        assert_eq!(tested.password.as_deref(), Some("saved-password"));
        assert_eq!(tested.last_etag.as_deref(), Some("saved-etag"));
        assert_eq!(saved.url, "https://saved.example.test");

        let draft_with_password = json!({ "password": "temporary-password" });
        let tested_with_password = config_from_input(saved, &draft_with_password)
            .expect("temporary test password should merge");
        assert_eq!(
            tested_with_password.password.as_deref(),
            Some("temporary-password")
        );
    }

    #[test]
    fn backup_sync_modes_have_directional_defaults_and_reject_unknown_values() {
        assert_eq!(parse_upload_mode(None).unwrap(), UploadMode::OverwriteCloud);
        assert_eq!(parse_download_mode(None).unwrap(), DownloadMode::MergeLocal);
        assert_eq!(
            parse_upload_mode(Some("merge-cloud")).unwrap(),
            UploadMode::MergeCloud
        );
        assert_eq!(
            parse_download_mode(Some("overwrite-local")).unwrap(),
            DownloadMode::OverwriteLocal
        );
        assert!(parse_upload_mode(Some("merge-local")).is_err());
        assert!(parse_download_mode(Some("overwrite-cloud")).is_err());
    }

    #[test]
    fn plaintext_webdav_password_is_migrated_to_encrypted_storage() {
        let directory =
            std::env::temp_dir().join(format!("fileterm-webdav-secret-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).expect("fixture directory should be created");
        let path = directory.join("webdav-sync.json");
        let legacy = StoredConfig {
            url: "https://dav.example.test".to_string(),
            password: Some("webdav-password".to_string()),
            ..StoredConfig::default()
        };
        fs::write(
            &path,
            serde_json::to_vec(&legacy).expect("legacy config json"),
        )
        .expect("legacy config write");

        let (config, migrated) = read_config_at(&path).expect("legacy config read");
        assert!(migrated);
        assert_eq!(config.password.as_deref(), Some("webdav-password"));
        write_config_at(&path, &config).expect("migrated config write");
        let raw = fs::read_to_string(&path).expect("migrated config read");
        assert!(!raw.contains("webdav-password"));

        let (decoded, migrated_again) = read_config_at(&path).expect("encrypted config read");
        assert!(!migrated_again);
        assert_eq!(decoded.password.as_deref(), Some("webdav-password"));
        fs::remove_dir_all(directory).expect("fixture directory should be removed");
    }

    #[test]
    fn verifies_profile_bundle_hash() {
        let profiles =
            json!([{ "name": "dev", "type": "ssh", "host": "example.test", "port": 22 }]);
        let hash = sha256_hex(&serde_json::to_vec(&profiles).unwrap());
        let payload = json!({ "profiles": profiles, "contentHash": hash });
        assert_eq!(
            parse_bundle(&serde_json::to_vec(&payload).unwrap(), None)
                .unwrap()
                .profiles
                .len(),
            1
        );
    }

    #[test]
    fn keeps_connection_credentials_when_sanitizing_webdav_profiles() {
        let profile = sanitize_import_profile(&json!({
            "id": "remote-id",
            "name": "dev",
            "type": "ssh",
            "host": "example.test",
            "port": 22,
            "username": "ops",
            "password": "secret",
            "passphrase": "key-secret",
            "proxy": { "type": "http", "password": "proxy-secret" }
        }))
        .unwrap();
        assert_eq!(profile["password"], "secret");
        assert_eq!(profile["passphrase"], "key-secret");
        assert_eq!(profile["proxy"]["password"], "proxy-secret");
        assert_eq!(profile["id"], "remote-id");
    }

    #[test]
    fn webdav_upload_bundle_contains_saved_credentials() {
        let profiles = vec![json!({
            "id": "profile-1",
            "name": "dev",
            "type": "ssh",
            "host": "example.test",
            "port": 22,
            "username": "ops",
            "password": "secret",
            "passphrase": "key-secret",
            "proxy": { "type": "http", "password": "proxy-secret" }
        })];
        let (bytes, _) = build_export_bundle(
            profiles,
            &[],
            Vec::new(),
            crate::services::backup_crypto::BackupDependencies::default(),
            "Backup password 8",
        )
        .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(payload["schemaVersion"], 3);
        assert_eq!(payload["containsSecrets"], true);
        assert!(payload.get("profiles").is_none());
        assert!(!bytes
            .windows("proxy-secret".len())
            .any(|window| window == b"proxy-secret"));
    }

    #[test]
    fn remote_duplicate_updates_credentials_without_replacing_local_identity() {
        let existing = json!({
            "id": "local-id",
            "name": "dev",
            "type": "ssh",
            "host": "example.test",
            "port": 22,
            "username": "ops",
            "password": "old",
            "order": 42
        });
        let incoming = json!({
            "name": "dev",
            "type": "ssh",
            "host": "example.test",
            "port": 22,
            "username": "ops",
            "password": "new"
        });
        let merged = merge_synced_profile(&existing, &incoming).unwrap();
        assert_eq!(merged["id"], "local-id");
        assert_eq!(merged["order"], 42);
        assert_eq!(merged["password"], "new");
    }

    #[test]
    fn svn_backups_recognize_local_urls_and_distinguish_repository_case() {
        let profile = |url: &str| {
            sanitize_import_profile(&json!({
                "name":"project", "type":"svn", "remotePath":url, "username":"bob"
            }))
        };
        let a = profile("https://host/repo/A").unwrap();
        let b = profile("https://host/repo/a").unwrap();
        assert_ne!(super::profile_fingerprint(&a), super::profile_fingerprint(&b));
        let local = profile("file:///repos/project").unwrap();
        assert_eq!(local["host"], "localhost");
        assert_eq!(local["port"], 0);
        assert!(profile("https://user:secret@host/repo").is_err());
    }

    #[test]
    fn backup_identity_keeps_same_named_serial_devices_separate() {
        let first = json!({"type":"serial", "name":"console", "devicePath":"/dev/ttyUSB0"});
        let second = json!({"type":"serial", "name":"console", "devicePath":"/dev/ttyUSB1"});
        assert_ne!(super::profile_fingerprint(&first), super::profile_fingerprint(&second));
        let mut restored = first.clone();
        restored["id"] = json!("another-installation-id");
        assert_eq!(super::profile_fingerprint(&first), super::profile_fingerprint(&restored));
    }

    #[test]
    fn overwrite_restore_rejects_partially_invalid_backup() {
        let valid = json!({"type":"ssh", "name":"dev", "host":"example.test", "port":22});
        for incoming in [vec![json!({})], vec![valid.clone(), json!({})]] {
            assert!(super::prepare_import_profiles(incoming, DownloadMode::OverwriteLocal).is_err());
        }
        let (profiles, skipped) = super::prepare_import_profiles(vec![valid, json!({})], DownloadMode::MergeLocal).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(skipped, 1);
        assert!(super::prepare_import_profiles(vec![], DownloadMode::OverwriteLocal).unwrap().0.is_empty());
    }

    #[test]
    fn missing_backup_can_be_recreated_but_existing_versions_remain_protected() {
        let old = Some("old");
        assert!(super::validate_upload_version(old, false, None).is_ok());
        assert!(super::validate_upload_version(old, true, old).is_ok());
        assert!(super::validate_upload_version(old, true, Some("new")).is_err());
        assert!(super::validate_upload_version(old, true, None).is_err());
    }

    #[tokio::test]
    async fn head_distinguishes_deleted_objects_from_missing_etags_and_access_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for (status, extra) in [
                ("404 Not Found", "ETag: \"error-page-version\"\r\n"),
                ("200 OK", ""),
                ("403 Forbidden", ""),
                ("500 Internal Server Error", ""),
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                assert!(read_request(&mut socket).await.starts_with("HEAD "));
                socket.write_all(format!("HTTP/1.1 {status}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            }
        });
        let config = StoredConfig {
            url: format!("http://{address}"), remote_path: "profiles.json".into(),
            allow_insecure_tls: Some(true), last_etag: Some("old-version".into()),
            ..StoredConfig::default()
        };
        let client = test_client();
        assert_eq!(super::head_payload(&client, &config).await.unwrap(), (false, None));
        assert_eq!(super::head_payload(&client, &config).await.unwrap(), (true, None));
        assert!(super::head_payload(&client, &config).await.unwrap_err().to_string().contains("403"));
        assert!(super::head_payload(&client, &config).await.unwrap_err().to_string().contains("500"));
        server.await.unwrap();
        assert_eq!(config.last_etag.as_deref(), Some("old-version"));
    }

    #[tokio::test]
    async fn real_webdav_server_rejects_stale_etag_with_if_match() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut head, _) = listener.accept().await.unwrap();
            let head_request = read_request(&mut head).await;
            assert!(head_request.starts_with("HEAD /profiles.json HTTP/1.1\r\n"));
            head.write_all(
                b"HTTP/1.1 200 OK\r\nETag: \"etag-before-write\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();

            let (mut put, _) = listener.accept().await.unwrap();
            let put_request = read_request(&mut put).await;
            assert!(put_request.starts_with("PUT /profiles.json HTTP/1.1\r\n"));
            assert!(put_request.contains("if-match: \"etag-before-write\"\r\n"));
            put.write_all(
                b"HTTP/1.1 412 Precondition Failed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });

        let config = StoredConfig {
            enabled: true,
            url: format!("http://{address}"),
            username: None,
            remote_path: "profiles.json".to_string(),
            allow_insecure_tls: Some(true),
            password: None,
            last_synced_at: None,
            last_etag: Some("\"etag-before-write\"".to_string()),
            content_hash: None,
            revision: None,
        };
        let client = test_client();
        let (_, expected_etag) = super::head_payload(&client, &config).await.unwrap();
        let result = upload_payload(&client, &config, b"{}".to_vec(), true, expected_etag.as_deref()).await;
        server.await.unwrap();
        let error = result.unwrap_err();
        assert!(error.to_string().contains("ETag 冲突"), "{error}");
    }

    #[tokio::test]
    async fn real_webdav_server_uploads_payload_and_returns_fresh_etag() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let payload = br#"{"profiles":[]}"#.to_vec();
        let expected_payload = payload.clone();
        let server = tokio::spawn(async move {
            let (mut head, _) = listener.accept().await.unwrap();
            let head_request = read_request(&mut head).await;
            assert!(head_request.starts_with("HEAD /profiles.json HTTP/1.1\r\n"));
            head.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();

            let (mut put, _) = listener.accept().await.unwrap();
            let put_request = read_request(&mut put).await;
            assert!(put_request.starts_with("PUT /profiles.json HTTP/1.1\r\n"));
            assert!(put_request.contains("if-none-match: *\r\n"));
            assert!(
                put_request.contains(&format!("content-length: {}\r\n", expected_payload.len()))
            );
            let body = put_request.split_once("\r\n\r\n").unwrap().1.as_bytes();
            assert_eq!(body, expected_payload);
            put.write_all(
                b"HTTP/1.1 201 Created\r\nETag: \"etag-after-write\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });

        let config = StoredConfig {
            enabled: true,
            url: format!("http://{address}"),
            username: None,
            remote_path: "profiles.json".to_string(),
            allow_insecure_tls: Some(true),
            password: None,
            last_synced_at: None,
            last_etag: Some("\"deleted-version\"".into()),
            content_hash: None,
            revision: None,
        };
        let client = test_client();
        let (_, expected_etag) = super::head_payload(&client, &config).await.unwrap();
        assert_eq!(
            upload_payload(&client, &config, payload, false, expected_etag.as_deref())
                .await
                .unwrap(),
            Some("\"etag-after-write\"".to_string())
        );
        server.await.unwrap();
    }

    #[tokio::test]
    async fn recreating_deleted_backup_rejects_concurrent_creation() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut put, _) = listener.accept().await.unwrap();
            let request = read_request(&mut put).await;
            assert!(request.starts_with("PUT "));
            assert!(request.contains("if-none-match: *\r\n"));
            assert!(!request.contains("if-match:"));
            put.write_all(b"HTTP/1.1 412 Precondition Failed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        let config = StoredConfig {
            enabled: true,
            url: format!("http://{address}"),
            remote_path: "profiles.json".into(),
            allow_insecure_tls: Some(true),
            last_etag: Some("deleted-version".into()),
            ..StoredConfig::default()
        };
        let result = upload_payload(&test_client(), &config, b"{}".to_vec(), false, None).await;
        server.await.unwrap();
        assert!(result.unwrap_err().to_string().contains("ETag 冲突"));
        assert_eq!(config.last_etag.as_deref(), Some("deleted-version"));
    }

    #[tokio::test]
    async fn merge_can_use_get_version_when_head_omits_etag() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for (method, response) in [
                ("HEAD ", "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                ("GET ", "HTTP/1.1 200 OK\r\nETag: \"known\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"),
                ("PUT ", "HTTP/1.1 201 Created\r\nETag: \"next\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let request = read_request(&mut socket).await;
                assert!(request.starts_with(method));
                if method == "PUT " { assert!(request.contains("if-match: \"known\"\r\n")); }
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let config = StoredConfig {
            url: format!("http://{address}"), remote_path: "profiles.json".into(),
            allow_insecure_tls: Some(true), last_etag: Some("\"known\"".into()),
            ..StoredConfig::default()
        };
        let client = test_client();
        let (exists, head_etag) = super::head_payload(&client, &config).await.unwrap();
        assert!(exists);
        assert!(head_etag.is_none());
        let (bytes, downloaded_etag) = download_payload(&client, &config).await.unwrap();
        let next = upload_payload(&client, &config, bytes, exists, downloaded_etag.as_deref()).await.unwrap();
        assert_eq!(next.as_deref(), Some("\"next\""));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn merge_upload_uses_downloaded_etag_when_server_changes_before_put() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut get, _) = listener.accept().await.unwrap();
            assert!(read_request(&mut get).await.starts_with("GET "));
            get.write_all(b"HTTP/1.1 200 OK\r\nETag: \"downloaded-version\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}").await.unwrap();
            let (mut put, _) = listener.accept().await.unwrap();
            let request = read_request(&mut put).await;
            // The server has changed now. A new HEAD here would give the new
            // ETag and incorrectly authorize a PUT containing the old merge.
            assert!(request.starts_with("PUT "));
            assert!(request.contains("if-match: \"downloaded-version\"\r\n"));
            put.write_all(b"HTTP/1.1 412 Precondition Failed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        let config = StoredConfig {
            enabled: true, url: format!("http://{address}"),
            remote_path: "profiles.json".into(), allow_insecure_tls: Some(true),
            ..StoredConfig::default()
        };
        let client = test_client();
        let (bytes, version) = download_payload(&client, &config).await.unwrap();
        let result = upload_payload(&client, &config, bytes, true, version.as_deref()).await;
        server.await.unwrap();
        assert!(result.unwrap_err().to_string().contains("ETag 冲突"));
    }

    #[tokio::test]
    async fn real_webdav_server_downloads_payload_and_hash_is_verified() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let profiles =
            json!([{ "name": "dev", "type": "ssh", "host": "example.test", "port": 22 }]);
        let profile_bytes = serde_json::to_vec(&profiles).unwrap();
        let payload = serde_json::to_vec(&json!({
            "schemaVersion": 1,
            "contentHash": sha256_hex(&profile_bytes),
            "profiles": profiles,
        }))
        .unwrap();
        let server_payload = payload.clone();
        let server = tokio::spawn(async move {
            let (mut get, _) = listener.accept().await.unwrap();
            let get_request = read_request(&mut get).await;
            assert!(get_request.starts_with("GET /profiles.json HTTP/1.1\r\n"));
            get.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nETag: \"etag-download\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    server_payload.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
            get.write_all(&server_payload).await.unwrap();
        });

        let config = StoredConfig {
            enabled: true,
            url: format!("http://{address}"),
            username: None,
            remote_path: "profiles.json".to_string(),
            allow_insecure_tls: Some(true),
            password: None,
            last_synced_at: None,
            last_etag: None,
            content_hash: None,
            revision: None,
        };
        let (downloaded, etag) = download_payload(&test_client(), &config).await.unwrap();
        assert_eq!(downloaded, payload);
        assert_eq!(etag.as_deref(), Some("\"etag-download\""));
        assert_eq!(parse_bundle(&downloaded, None).unwrap().profiles.len(), 1);
        server.await.unwrap();
    }
}
