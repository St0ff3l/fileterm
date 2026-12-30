#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[tokio::test]
async fn local_download_does_not_replace_a_symlink_destination() {
    use std::os::unix::fs::symlink;

    let root = std::env::temp_dir().join(format!(
        "fileterm-download-replace-safety-{}",
        uuid::Uuid::new_v4()
    ));
    let partial = root.join("download.fileterm-part");
    let destination = root.join("download");
    let outside = root.join("outside");
    tokio::fs::create_dir_all(&root).await.unwrap();
    tokio::fs::write(&partial, b"new data").await.unwrap();
    tokio::fs::write(&outside, b"outside data").await.unwrap();
    symlink(&outside, &destination).unwrap();

    assert!(replace_local_file(&partial, &destination).await.is_err());
    assert_eq!(tokio::fs::read(&outside).await.unwrap(), b"outside data");
    assert_eq!(tokio::fs::read(&partial).await.unwrap(), b"new data");
    tokio::fs::remove_dir_all(root).await.unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn directory_download_rejects_a_symlink_parent_for_creation_and_cleanup() {
    let fixture =
        std::env::temp_dir().join(format!("fileterm-download-parent-{}", uuid::Uuid::new_v4()));
    let parent = fixture.join("selected");
    let outside = fixture.join("outside");
    std::fs::create_dir_all(&parent).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let parent = std::fs::canonicalize(parent).unwrap();
    std::os::unix::fs::symlink(&outside, parent.join("folder")).unwrap();
    let target = parent.join("folder").join("nested");
    assert!(checked_download_parent(&parent, &target, true)
        .await
        .is_err());
    assert!(checked_download_parent(&parent, &target, false)
        .await
        .is_err());
    assert!(!outside.join("nested").exists());
    std::fs::remove_dir_all(&fixture).unwrap();
}

#[tokio::test]
async fn legacy_cleanup_requires_a_trusted_root() {
    let task = serde_json::from_value(serde_json::json!({
        "id":"legacy","direction":"download","name":"file","progress":0,"status":"paused"
    }))
    .unwrap();
    assert!(
        super::cleanup_download_partial(&task, "missing.fileterm-part")
            .await
            .is_err()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn long_download_replaces_an_existing_file_without_overlong_backup() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&root).unwrap();
    let destination = root.join("a".repeat(240));
    let path = destination.to_str().unwrap();
    let backup = crate::sessions::transfer_file_safety::remote_backup_path(path);
    assert_eq!(Path::new(&backup).parent(), Some(root.as_path()));
    assert!(Path::new(&backup).file_name().unwrap().len() <= 255);
    let partial = owned_checkpoint(path, "transfer-1234", true);
    std::fs::write(&destination, b"old").unwrap();
    std::fs::write(&partial, b"new").unwrap();
    replace_local_file(Path::new(&partial), &destination)
        .await
        .unwrap();
    assert_eq!(std::fs::read(destination).unwrap(), b"new");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    std::fs::remove_dir_all(root).unwrap();
}
