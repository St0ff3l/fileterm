use super::{is_newer, select_release, windows_update_target_for_portable, GithubRelease};

#[cfg(feature = "desktop")]
#[test]
fn update_mode_preserves_release_page_fallback_and_legacy_in_app_status() {
    use serde_json::json;

    let fallback = json!({"state": "available", "updateMode": "release-page"});
    assert_eq!(super::current_update_mode(&fallback), "release-page");
    for status in [
        json!({"state": "downloaded", "updateMode": "in-app"}),
        json!({"state": "downloaded"}),
        json!({"updateMode": null}),
    ] {
        assert_eq!(super::current_update_mode(&status), "in-app");
    }
}

#[cfg(feature = "desktop")]
#[test]
fn routes_keep_direct_private_and_reject_unsafe_or_duplicate_prefixes() {
    use super::RoutePreferences;
    let prefs = RoutePreferences::default();
    assert_eq!(prefs.candidates(), vec!["github"]);
    for bad in [
        "http://proxy.example",
        "https://user@proxy.example",
        "https://localhost:4443",
        "https://127.0.0.1",
        "https://a.example/?token=x",
        "https://gh-proxy.com/",
        "https://a.example/https://github.com",
    ] {
        let mut prefs = prefs.clone();
        prefs.custom.push(bad.into());
        assert!(prefs.validate().is_err(), "{bad}");
    }
    let mut auto = RoutePreferences {
        selected: "auto".into(),
        custom: vec!["https://EXAMPLE.com/path/".into()],
        ..Default::default()
    }
    .validate()
    .unwrap();
    assert_eq!(
        auto.candidates(),
        vec!["github", "https://gh-proxy.com", "https://example.com/path"]
    );
    auto.selected = auto.custom[0].clone();
    assert_eq!(auto.candidates(), auto.custom);
    auto.custom.push("https://example.com/path".into());
    assert!(auto.validate().is_err());
}

#[test]
fn stable_preference_survives_normalization() {
    assert_eq!(super::normalize_update_channel("stable"), "stable");
    assert_eq!(super::normalize_update_channel("bad"), "beta");
}

#[test]
fn portable_updates_cannot_select_the_installer_payload() {
    assert_eq!(
        windows_update_target_for_portable(true, "x86_64"),
        Some("windows-x86_64-portable")
    );
    assert_eq!(
        windows_update_target_for_portable(true, "aarch64"),
        Some("windows-aarch64-portable")
    );
    assert_eq!(windows_update_target_for_portable(false, "x86_64"), None);
}

#[test]
fn compares_release_tags_numerically() {
    assert!(is_newer("v1.10.0", "1.9.9"));
    assert!(!is_newer("v1.1.1", "1.1.1"));
    assert!(is_newer("v2.2.0-beta.3", "2.2.0-beta.2"));
    assert!(is_newer("v2.2.0", "2.2.0-beta.2"));
    assert!(!is_newer("v2.2.0-beta.2", "2.2.0"));
}

fn release(tag_name: &str, prerelease: bool) -> GithubRelease {
    GithubRelease {
        tag_name: tag_name.to_string(),
        html_url: format!("https://github.com/St0ff3l/fileterm/releases/tag/{tag_name}"),
        prerelease,
        draft: false,
    }
}

#[test]
fn stable_channel_ignores_prereleases() {
    let selected = select_release(
        vec![
            release("v2.2.0-beta.3", true),
            release("v2.2.0-beta.2", false),
            release("v2.1.8", false),
        ],
        "stable",
    )
    .expect("stable release should be selected");

    assert_eq!(selected.tag_name, "v2.1.8");
}

#[test]
fn beta_channel_includes_stable_releases() {
    let selected = select_release(
        vec![release("v2.2.0-beta.3", true), release("v2.2.0", false)],
        "beta",
    )
    .expect("beta release should be selected");

    assert_eq!(selected.tag_name, "v2.2.0");
}

#[test]
fn draft_and_invalid_tags_are_ignored() {
    let mut draft = release("v9.0.0", false);
    draft.draft = true;
    let selected = select_release(
        vec![
            draft,
            release("not-a-version", true),
            release("v2.2.0-beta.2", true),
        ],
        "beta",
    )
    .expect("valid prerelease should be selected");

    assert_eq!(selected.tag_name, "v2.2.0-beta.2");
}

#[test]
fn pending_downloads_and_verified_packages_block_rechecks() {
    for state in ["downloaded", "downloading"] {
        assert!(super::pending_install(&serde_json::json!({"state":state})));
    }
    for state in ["available", "not-available", "error", "idle"] {
        assert!(!super::pending_install(&serde_json::json!({"state":state})));
    }
}

#[cfg(feature = "desktop")]
#[test]
fn saved_accelerators_exclude_removed_routes_after_reload() {
    use super::RoutePreferences;
    let load = |value| {
        serde_json::from_value::<RoutePreferences>(value)
            .unwrap()
            .validate()
    };
    let old = load(serde_json::json!({"selected":"auto","custom":[]})).unwrap();
    assert_eq!(old.candidates(), ["github", "https://gh-proxy.com"]);
    let mut data = serde_json::to_value(old).unwrap();
    data["builtins"] = serde_json::json!(["https://gh-proxy.com", "https://ghfast.top"]);
    data["custom"] = serde_json::json!(["https://mine.example"]);
    let prefs = load(data.clone()).unwrap();
    assert_eq!(
        prefs.candidates(),
        ["github", "https://gh-proxy.com", "https://mine.example"]
    );
    data["builtins"] = serde_json::json!(["https://ghfast.top"]);
    data["selected"] = serde_json::json!("https://ghfast.top");
    let migrated = load(data.clone()).unwrap();
    assert!(migrated.builtins.is_empty());
    assert_eq!(migrated.selected, "github");
    assert_eq!(migrated.custom, ["https://mine.example"]);
    let restored = load(serde_json::to_value(migrated).unwrap()).unwrap();
    assert_eq!(restored.candidates(), ["github"]);
    data["selected"] = serde_json::json!("auto");
    data["builtins"] = serde_json::json!([]);
    assert_eq!(
        load(data.clone()).unwrap().candidates(),
        ["github", "https://mine.example"]
    );
    data["selected"] = serde_json::json!("https://gh-proxy.com");
    assert!(load(data).is_err());
    let manual =
        load(serde_json::json!({"selected":"https://ghfast.top","custom":["https://ghfast.top"]}))
            .unwrap();
    assert_eq!(manual.candidates(), ["https://ghfast.top"]);
    for invalid in [
        vec!["github"],
        vec!["https://other.example"],
        vec!["https://gh-proxy.com", "https://gh-proxy.com"],
    ] {
        assert!(load(serde_json::json!({"builtins":invalid})).is_err());
    }
}
