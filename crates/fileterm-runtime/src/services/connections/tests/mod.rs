use super::{
    build_compatible_profile_payload, build_export_payload, collect_import_files, export_filename,
    fingerprint, normalize_external_profile, parse_json, parse_ssh_config, IMPORT_FILE_LIMIT,
};
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn parses_ssh_config_and_skips_wildcards() {
    let entries = parse_ssh_config(
        "Host dev\n HostName dev.example\n User ops\n\nHost *\n User default",
        "config",
        &[],
    );
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].preview["name"], "dev");
}

#[test]
fn svn_urls_determine_endpoints_and_round_trip_without_merging_repositories() {
    for (url, host, port) in [
        ("https://Example.org/svn/Project", "example.org", 443),
        ("http://example.org/repo", "example.org", 80),
        ("svn://Example.org:3690/Repo", "example.org", 3690),
        ("svn://[2001:db8::1]:1234/Repo", "2001:db8::1", 1234),
        ("file:///C:/repos/Local%20Project", "localhost", 0),
    ] {
        let profile = normalize_external_profile(
            &json!({"type":"svn","host":"incorrect","port":22,"remotePath":url,"username":"Dev"}),
            "repo",
        )
        .unwrap();
        assert_eq!(profile["host"], host);
        assert_eq!(profile["port"], port);
        let compatible = build_compatible_profile_payload(&profile);
        let roundtrip = normalize_external_profile(&compatible, "repo").unwrap();
        assert_eq!(roundtrip["type"], "svn");
        assert_eq!(roundtrip["remotePath"], profile["remotePath"]);
        assert_eq!(fingerprint(&roundtrip), fingerprint(&profile));
        let mut other = profile.clone();
        other["remotePath"] = json!(url.to_lowercase() + "/another");
        assert_ne!(fingerprint(&profile), fingerprint(&other));
    }
}

#[test]
fn svn_rejects_untrusted_and_credential_bearing_urls_without_echoing_them() {
    for url in [
        "svn+ssh://host/repo",
        "https://user:secret@host/repo",
        "svn://@host/repo",
        "http://host/repo?token=secret",
        "svn://host/repo#secret",
        "file://server/share",
        "file:////server/share",
        "file:///%2Fserver/share",
        "file:///%5Cserver/share",
        "https:///missing-host",
        "svn://host:0/repo",
        "svn://host:65536/repo",
        "svn://host/\nrepo",
        "C:\\repos\\local",
    ] {
        let error = super::parse_svn_url(url).unwrap_err();
        assert!(!error.contains("secret"));
    }
    let entries = parse_json(
        r#"{"type":"svn","remotePath":"https://user:secret@host/repo"}"#,
        "svn.json",
        &[],
    )
    .unwrap();
    assert_eq!(entries[0].preview["status"], "invalid");
    assert!(!entries[0].preview.to_string().contains("secret"));
    assert!(entries[0].input.is_none());
}

#[test]
fn normalizes_compatible_json() {
    let profile = normalize_external_profile(&json!({"name":"dev","conection_type":"ssh","host":"dev.example","port":22,"user_name":"ops","authentication_type":"key"}), "fallback").unwrap();
    assert_eq!(profile["type"], "ssh");
    assert_eq!(profile["username"], "ops");
    assert_eq!(profile["authType"], "privateKey");
}

#[test]
fn native_export_and_import_preserve_tags_and_accept_legacy_profiles() {
    let mut profiles = vec![
        json!({"name":"prod", "type":"ssh", "host":"prod.example", "deviceRole":"vm", "tags":[" 生产 ", "", "生产", "db\r\nprimary", 42]}),
        json!({"name":"legacy", "type":"ssh", "host":"legacy.example", "deviceRole":"invalid-role"}),
        json!({"name":"empty", "type":"ssh", "host":"empty.example", "tags":[]}),
    ];
    assert!(crate::services::profile_ops::heal_profiles(
        &mut profiles,
        &[]
    ));
    assert_eq!(profiles[0]["deviceRole"], json!("vm"));
    assert_eq!(profiles[1].get("deviceRole"), None);
    assert_eq!(profiles[0]["tags"], json!(["生产", "db", "primary"]));
    assert!(!crate::services::profile_ops::heal_profiles(
        &mut profiles,
        &[]
    ));

    let bundle = build_export_payload(&profiles, "fileterm").unwrap();
    let entries = parse_json(&bundle.to_string(), "fileterm.json", &[]).unwrap();
    let tags = |index: usize| entries[index].input.as_ref().unwrap().get("tags").cloned();
    assert_eq!(
        entries[0].input.as_ref().unwrap().get("deviceRole"),
        Some(&json!("vm"))
    );
    assert_eq!(tags(0), Some(json!(["生产", "db", "primary"])));
    assert_eq!(tags(1), None);
    assert_eq!(tags(2), Some(json!([])));
}

#[test]
fn preserves_jumpserver_koko_mfa_when_normalizing_compatible_json() {
    let profile = normalize_external_profile(
        &json!({
            "name": "bastion",
            "conection_type": "ssh",
            "host": "jump.example.com",
            "port": 2222,
            "user_name": "alice@root@192.168.1.100@jump.example.com",
            "authentication_type": "JumpServer / KoKo MFA Interactive"
        }),
        "fallback",
    )
    .unwrap();
    assert_eq!(profile["authType"], "jumpserver-koko-mfa");
}

#[test]
fn canonicalizes_display_label_when_auth_type_key_is_used() {
    let profile = normalize_external_profile(
        &json!({
            "name": "bastion",
            "type": "ssh",
            "host": "jump.example.com",
            "port": 2222,
            "username": "alice@root@192.168.1.100@jump.example.com",
            "authType": "JumpServer / KoKo MFA Interactive"
        }),
        "fallback",
    )
    .unwrap();
    assert_eq!(profile["authType"], "jumpserver-koko-mfa");
}

#[test]
fn preserves_kubernetes_auth_mode_when_normalizing_compatible_json() {
    let profile = normalize_external_profile(
        &json!({
            "name": "pod-shell",
            "type": "ssh",
            "host": "ssh.example.com",
            "port": 22,
            "username": "pod-7f8c9",
            "authType": "Kubernetes mode"
        }),
        "fallback",
    )
    .unwrap();
    assert_eq!(profile["authType"], "kubernetes");
}

#[test]
fn normalizes_hosts_and_detects_endpoint_conflicts() {
    let profile = normalize_external_profile(
        &json!({"name":"ipv6","host":" [2001:db8::1] ","port":22}),
        "fallback",
    )
    .unwrap();
    assert_eq!(profile["host"], "2001:db8::1");
    assert!(normalize_external_profile(
        &json!({"name":"bad","host":"ssh://host","port":22}),
        "fallback"
    )
    .is_err());
    assert_eq!(
        fingerprint(
            &json!({"type":"ssh","name":"old","host":"Example.test","port":22,"username":"OPS"})
        ),
        fingerprint(
            &json!({"type":"ssh","name":"new","host":"example.test","port":22,"username":"ops"})
        )
    );
}

#[test]
fn creates_unique_cross_platform_export_names() {
    let mut used = HashSet::new();
    assert_eq!(
        export_filename("CON", "abcdefgh", &mut used),
        "connection-CON-abcdefgh"
    );
    assert_eq!(
        export_filename("same", "12345678", &mut used),
        "same-12345678"
    );
    assert_eq!(
        export_filename("same", "87654321", &mut used),
        "same-2-87654321"
    );
}

#[test]
fn exports_saved_credentials_in_both_supported_formats() {
    let profiles = vec![json!({
        "id": "profile-1",
        "name": "dev",
        "type": "ssh",
        "host": "example.test",
        "port": 22,
        "username": "ops",
        "password": "secret",
        "passphrase": "key-secret"
    })];
    let native = build_export_payload(&profiles, "fileterm").unwrap();
    assert_eq!(native["containsSecrets"], true);
    assert_eq!(native["profiles"][0]["password"], "secret");
    assert_eq!(native["profiles"][0]["passphrase"], "key-secret");

    let compatible = build_export_payload(&profiles, "compatible").unwrap();
    assert_eq!(compatible[0]["password"], "secret");
    assert_eq!(compatible[0]["passphrase"], "key-secret");
}

#[test]
fn compatible_export_preserves_ssh_device_settings() {
    let profiles = vec![json!({
        "id": "profile-network-device",
        "name": "switch",
        "type": "ssh",
        "host": "switch.example",
        "port": 22,
        "username": "ops",
        "deviceMode": "network-device",
        "terminalType": "vt100",
        "networkDeviceVendor": "huawei",
        "backspaceKey": "Ctrl-H",
        "deleteKey": "ASCII",
        "encoding": "GBK",
        "sshInputCompatibility": true
    })];

    let single = build_compatible_profile_payload(&profiles[0]);
    let compatible = build_export_payload(&profiles, "compatible").unwrap();
    assert_eq!(single, compatible[0]);
    assert_eq!(compatible[0]["deviceMode"], "network-device");
    assert_eq!(compatible[0]["terminalType"], "vt100");
    assert_eq!(compatible[0]["networkDeviceVendor"], "huawei");
    assert_eq!(compatible[0]["backspaceKey"], "Ctrl-H");

    let imported = normalize_external_profile(&compatible[0], "fallback").unwrap();
    assert_eq!(imported["deviceMode"], "network-device");
    assert_eq!(imported["terminalType"], "vt100");
    assert_eq!(imported["networkDeviceVendor"], "huawei");
    assert_eq!(imported["backspaceKey"], "Ctrl-H");
    assert_eq!(imported["deleteKey"], "ASCII");
    assert_eq!(imported["encoding"], "GBK");
    assert_eq!(imported["sshInputCompatibility"], true);
}

/// Build a unique scratch directory under the system temp dir. Each test
/// gets its own path so parallel `cargo test` runs don't stomp on each
/// other. The directory is intentionally not cleaned up — tests are
/// short-lived and the OS reaps temp files.
fn scratch_dir(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "fileterm-import-test-{}-{}-{}",
        std::process::id(),
        label,
        rand::random::<u32>()
    ));
    fs::create_dir_all(&path).expect("create scratch dir");
    path
}

fn write_file(dir: &Path, name: &str, contents: &str) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&path, contents).expect("write scratch file");
    path
}

#[test]
fn collect_import_files_skips_symlink_loops() {
    // Regression for M2: a symlinked directory loop must not send the
    // recursion into a stack overflow. The scan should simply skip the
    // symlink and return the real files in the root.
    let root = scratch_dir("loop");
    write_file(&root, "real.json", "{}");
    // `self` → root, creating a cycle through a symlinked directory.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, root.join("self")).expect("create loop symlink");
    }

    let mut files = Vec::new();
    collect_import_files(&root, &mut files).expect("scan must complete");

    let names: Vec<String> = files
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();
    assert!(
        names.iter().any(|name| name == "real.json"),
        "real file should be collected, got {:?}",
        names
    );
    assert!(
        !names.iter().any(|name| name == "self"),
        "symlinked directory must not be followed"
    );
    // Sanity: the scan didn't duplicate the real file via the loop.
    let real_count = names.iter().filter(|name| name == &"real.json").count();
    assert_eq!(real_count, 1, "real file must only be collected once");
}

#[test]
fn collect_import_files_respects_file_limit() {
    let root = scratch_dir("limit");
    // Create more files than the limit to confirm the scan stops at
    // IMPORT_FILE_LIMIT instead of growing unbounded.
    for index in 0..(IMPORT_FILE_LIMIT + 50) {
        write_file(&root, &format!("file-{index}.json"), "{}");
    }

    let mut files = Vec::new();
    collect_import_files(&root, &mut files).expect("scan must complete");
    assert!(
        files.len() <= IMPORT_FILE_LIMIT,
        "scan must cap at IMPORT_FILE_LIMIT, got {}",
        files.len()
    );
}

#[test]
fn collect_import_files_filters_unsupported_extensions() {
    let root = scratch_dir("filter");
    write_file(&root, "kept.json", "{}");
    write_file(&root, "skipped.bin", "binary");
    write_file(&root, "also-kept.txt", "notes");

    let mut files = Vec::new();
    collect_import_files(&root, &mut files).expect("scan must complete");

    let names: Vec<String> = files
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();
    assert!(names.contains(&"kept.json".to_string()));
    assert!(names.contains(&"also-kept.txt".to_string()));
    assert!(!names.contains(&"skipped.bin".to_string()));
}
