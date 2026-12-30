use super::*;

fn folder(id: &str, name: &str, parent: Option<&str>) -> Value {
    json!({"type":"folder","id":id,"name":name,"parentId":parent,"order":3.5})
}

#[test]
fn legacy_groups_ignore_foreign_ids_and_keep_existing_folders() {
    let existing = [folder("local", "Other", None)];
    let mut profiles = [
        json!({"group":"Team","parentId":"local","order":0.25}),
        json!({"group":"Team"}),
        json!({"group":"默认"}),
    ];
    let folders = restore(&existing, None, &mut profiles, DownloadMode::OverwriteLocal).unwrap();
    assert_eq!(folders.len(), 2);
    assert_eq!(folders[1]["name"], "Team");
    assert_eq!(profiles[0]["parentId"], folders[1]["id"]);
    assert_eq!(profiles[1]["parentId"], folders[1]["id"]);
    assert_eq!(profiles[0]["order"], 0.25);
    assert!(profiles[2]["parentId"].is_null());
}

#[test]
fn rejects_cycles_duplicate_ids_and_dangling_references() {
    for invalid in [
        vec![folder("a", "A", Some("b")), folder("b", "B", Some("a"))],
        vec![folder("a", "A", None), folder("a", "B", None)],
        vec![folder("a", "A", Some("missing"))],
    ] {
        assert!(restore(&[], Some(&invalid), &mut [], DownloadMode::MergeLocal).is_err());
    }
    assert!(restore(
        &[],
        Some(&[]),
        &mut [json!({"parentId":"missing"})],
        DownloadMode::OverwriteLocal
    )
    .is_err());
}

#[tokio::test]
async fn encrypted_round_trip_preserves_nested_names_empty_folders_and_manual_order() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let runtime = |label: &str| {
        let path = root.join(label);
        AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
            path.clone(),
            path.clone(),
            path,
        ))
    };
    let source = runtime("source");
    let folders = [
        folder("left", "Hosts", Some("a")),
        folder("right", "Hosts", Some("b")),
        folder("a", "A", None),
        folder("b", "B", None),
        folder("empty", "Unused", Some("b")),
    ];
    let profiles = (0..17).map(|i| json!({
        "type":if i%2==0 {"ssh"} else {"sftp"},"id":format!("p{i}"),"name":format!("host-{i}"),
        "host":"example.test","port":22,"group":"Hosts","parentId":if i%2==0 {"left"} else {"right"},
        "order":17.5 - i as f64
    })).collect();
    profile_ops::replace_library(&source, &[], profiles, &[], &folders).unwrap();
    let password = "Backup password 8";
    let (bytes, _) = export_bundle(&source, password).await.unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("Unused"));
    let app = runtime("target");
    profile_ops::create_folder(&app, "Local", None).unwrap();
    let (combined, _) = merge_bundle_with_local(&app, &bytes, password)
        .await
        .unwrap();
    assert_eq!(
        parse_bundle(&combined, Some(password))
            .unwrap()
            .folders
            .as_ref()
            .unwrap()
            .len(),
        6
    );
    for mode in [
        DownloadMode::MergeLocal,
        DownloadMode::MergeLocal,
        DownloadMode::OverwriteLocal,
    ] {
        let summary = import_bundle(&app, &bytes, Some(password), mode)
            .await
            .unwrap();
        assert_eq!(summary.imported + summary.updated, 17);
        let (profiles, folders) = profile_ops::read_and_heal_profiles(&app).unwrap();
        assert_eq!(profiles.len(), 17);
        assert_eq!(
            folders.len(),
            if mode == DownloadMode::MergeLocal {
                6
            } else {
                5
            }
        );
        assert!(folders
            .iter()
            .any(|f| f["name"] == "Unused" && f["order"] == 3.5));
        for p in profiles {
            let leaf = folders.iter().find(|f| f["id"] == p["parentId"]).unwrap();
            let parent = folders
                .iter()
                .find(|f| f["id"] == leaf["parentId"])
                .unwrap();
            assert_eq!(parent["name"], if p["type"] == "ssh" { "A" } else { "B" });
            let index = p["name"].as_str().unwrap()[5..].parse::<u32>().unwrap();
            assert_eq!(p["order"], 17.5 - f64::from(index));
        }
    }
    fs::remove_dir_all(root).unwrap();
}
