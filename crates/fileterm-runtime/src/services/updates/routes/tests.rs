use super::*;

// Generated with a throwaway Tauri CLI signing key. Only the public fixture is retained.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEJERjdDRjIwN0RBRjFCRkYKUldUL0c2OTlJTS8zdmNvOEFBazJpNUlJU3JlV3RtRG80Q1o0U2lIWWM0ZTNTMkpZSGxRMFhXUHgK";
const SIGNATURE: &[u8] = b"dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUL0c2OTlJTS8zdmNyZUlDKzUwaUFuUUhMcFoxeHdOeTJGczRieVZzTm1UZDgyd2Q3WTFObEV1YVJrM0ZQRkZNRTVXbTZncWpKNWJ2WHNVR3VQY1BtSWZvcHFWQk1DZ2dNPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3OTMxMjI3CWZpbGU6bGF0ZXN0Lmpzb24JdmVyc2lvbjoyLjQuMApDYmRRNXdyRkJhNC8yVlBNa0dXbWRyVHNidGtlTjlsZDRXVTRMQmQ5WER2YW5KN2QwNmQrOHJmNlc4cFNDcGlFZzYyYi9wNmlvaW5jODlIVDI3RW9Bdz09Cg==";
const DATA: &[u8] = br#"{"filetermManifestVersion":1,"version":"2.4.0","platforms":{"windows-x86_64":{"signature":"test","url":"https://github.com/St0ff3l/fileterm/releases/download/v2.4.0/FileTerm.exe","size":7}}}"#;

#[test]
fn tauri_manifest_signature_covers_exact_bytes() {
    assert!(verify(DATA, SIGNATURE, KEY));
    assert!(verified_comment(DATA, SIGNATURE, KEY)
        .unwrap()
        .split('\t')
        .any(|field| field == "version:2.4.0"));
    assert!(!verify(b"{}", SIGNATURE, KEY));
    assert!(!verify(DATA, b"broken", KEY));
}

#[cfg(all(windows, not(feature = "desktop")))]
#[test]
fn native_download_binds_the_signed_version_and_bytes() {
    let mut update = super::super::native::Update {
        download_url: String::new(),
        signature: String::from_utf8(SIGNATURE.to_vec()).unwrap(),
        key: KEY.to_owned(),
        version: "2.4.0".into(),
    };
    assert!(update.verify(DATA).is_ok());
    assert!(update.verify(b"changed").is_err());
    update.version = "2.4.1".into();
    assert!(update.verify(DATA).is_err());
}

#[tokio::test]
async fn a_signed_proxy_can_serve_a_release_without_github() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let route = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (suffix, body) in [("latest.json", DATA), ("latest.json.sig", SIGNATURE)] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            assert_eq!(
                line,
                format!("GET /{RELEASE_DOWNLOAD_BASE}/v2.4.0/{suffix} HTTP/1.1\r\n")
            );
            loop {
                line.clear();
                if reader.read_line(&mut line).await.unwrap() <= 2 {
                    break;
                }
            }
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            socket.write_all(body).await.unwrap();
        }
    });
    // Only this loopback test client accepts HTTP. Production requires HTTPS.
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap();
    let manifest = probe(&client, &route, Some("v2.4.0".into()), "stable", KEY)
        .await
        .unwrap();
    assert!(manifest.authenticated);
    assert_eq!(manifest.version, Version::new(2, 4, 0));
    server.await.unwrap();
}

#[test]
fn fastest_route_must_match_the_newest_authenticated_manifest() {
    let candidate = |name: &str, ms, version, file: &str| Measurement {
        route: name.into(),
        ms,
        result: Ok(Manifest {
            version: Version::new(2, version, 0),
            json: json!({"file":file}),
            authenticated: true,
            known_tag: true,
        }),
    };
    let mut rows = vec![
        candidate("old", 1, 3, "old"),
        candidate("github", 90, 4, "new"),
        candidate("mirror", 24, 4, "new"),
        candidate("conflict", 2, 4, "other"),
        candidate("forged", 1, 8, "other"),
    ];
    rows[4].result.as_mut().unwrap().authenticated = false;
    let report = rank(
        rows,
        &RoutePreferences {
            selected: "auto".into(),
            custom: vec![],
            ..Default::default()
        },
        None,
    );
    assert_eq!(report.order, ["mirror", "github"]);
    assert_eq!(report.rows[0]["state"], "stale");
    assert_eq!(report.rows[3]["state"], "invalid");
    assert_eq!(report.rows[4]["state"], "invalid");
}

#[test]
fn fixed_mirror_needs_matching_legacy_metadata_and_never_downloads_directly() {
    let prefs = RoutePreferences {
        selected: "https://proxy.example".into(),
        custom: vec!["https://proxy.example".into()],
        ..Default::default()
    };
    let row = |route: &str, trusted, file: &str| Measurement {
        route: route.into(),
        ms: 12,
        result: Ok(Manifest {
            version: Version::new(2, 4, 0),
            json: json!({"file":file}),
            authenticated: trusted,
            known_tag: true,
        }),
    };
    let legacy = || row(&prefs.selected, false, "payload");
    assert!(rank(vec![legacy()], &prefs, None).order.is_empty());
    assert!(rank(
        vec![legacy(), row("github", true, "different")],
        &prefs,
        None
    )
    .order
    .is_empty());
    assert_eq!(
        rank(vec![legacy(), row("github", true, "payload")], &prefs, None).order,
        std::slice::from_ref(&prefs.selected)
    );
    assert_eq!(
        rank(vec![row(&prefs.selected, true, "payload")], &prefs, None).order,
        std::slice::from_ref(&prefs.selected)
    );
}

#[test]
fn signed_payload_paths_and_sizes_are_bound_to_the_release() {
    let v = Version::new(2, 4, 0);
    let mut manifest = json!({"filetermManifestVersion":1,"platforms":{"test":{"url":format!("{RELEASE_DOWNLOAD_BASE}/v2.4.0/FileTerm.exe"),"size":15,"signature":"test"}}});
    assert!(valid_payloads(&manifest, &v));
    assert!(!valid_payloads(&manifest, &Version::new(2, 5, 0)));
    manifest["platforms"]["test"]["size"] = json!(0);
    assert!(!valid_payloads(&manifest, &v));
    manifest["platforms"]["test"]["size"] = json!(15);
    manifest["platforms"]["test"]["url"] = json!("https://external.invalid/download.exe");
    assert!(!valid_payloads(&manifest, &v));
}
