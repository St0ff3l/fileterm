use super::*;

const NEXT_VERSION: &str = "2.3.4-beta.26";
const OLD_NAME: &str = "FileTerm-2.3.4-beta.25-windows-x64-portable.exe";
const NEXT_NAME: &str = "FileTerm-2.3.4-beta.26-windows-x64-portable.exe";

#[test]
fn gpui_successors_preserve_runtime_and_architecture() {
    for arch in ["x64", "arm64"] {
        let source = format!("FileTerm-1.0.0-windows-{arch}-gpui-portable.exe");
        let target = format!("FileTerm-2.0.0-windows-{arch}-gpui-portable.exe");
        assert_eq!(
            versioned::updated_name(&source, "2.0.0").unwrap(),
            Some(target.clone())
        );
        assert!(versioned::is_successor(&source, &target));
        assert!(!versioned::is_successor(
            &source,
            &target.replace("-gpui", "")
        ));
        assert!(!versioned::is_successor(
            &source.replace("-gpui", ""),
            &target
        ));
    }
}

struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("fileterm-update-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("config")).unwrap();
        fs::write(root.join("config/profiles.json"), b"user-data").unwrap();
        fs::write(root.join("portable"), b"").unwrap();
        fs::write(root.join("自定义 FileTerm.exe"), b"old").unwrap();
        Self(root)
    }
    fn target(&self) -> std::path::PathBuf {
        self.0.join("自定义 FileTerm.exe")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn replaces_renamed_executable_and_preserves_portable_data() {
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let transaction = read_transaction(&stage).unwrap();
    replace_and_launch(&stage, &transaction, |target| {
        assert_eq!(target, fixture.target());
        assert_eq!(fs::read(target).unwrap(), b"new");
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read(stage.join(BACKUP)).unwrap(), b"old");
    assert_eq!(
        fs::read(fixture.0.join("config/profiles.json")).unwrap(),
        b"user-data"
    );
    assert!(fixture.0.join("portable").is_file());
}

#[test]
fn original_mcp_path_resolves_to_the_latest_executable_after_two_updates() {
    let fixture = Fixture::new();
    let original = fixture.0.join(OLD_NAME);
    let second = fixture.0.join(NEXT_NAME);
    let latest = fixture.0.join("FileTerm-2.3.4-windows-x64-portable.exe");
    fs::write(&original, b"old").unwrap();

    for (source, version, destination) in [
        (&original, NEXT_VERSION, &second),
        (&second, "2.3.4", &latest),
    ] {
        let stage = prepare(source, b"updated", version).unwrap();
        let transaction = read_transaction(&stage).unwrap();
        replace_and_launch(&stage, &transaction, |target| {
            assert_eq!(target, destination);
            assert_eq!(fs::read(target).unwrap(), b"updated");
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(fs::read(&original).unwrap(), b"old");
    assert_eq!(versioned::resolve(&original).unwrap(), Some(latest.clone()));
    assert_eq!(versioned::resolve(&second).unwrap(), Some(latest.clone()));
    assert_eq!(versioned::resolve(&latest).unwrap(), None);
    assert!(fixture.0.join("portable").is_file());
}

#[test]
fn in_place_update_from_older_updater_gains_the_versioned_filename_on_launch() {
    let fixture = Fixture::new();
    let original = fixture.0.join(OLD_NAME);
    let destination = fixture.0.join(NEXT_NAME);
    fs::write(&original, b"already upgraded").unwrap();
    assert!(
        versioned::activate_installed(&original, NEXT_VERSION, |target| {
            assert_eq!(target, destination);
            assert_eq!(fs::read(target).unwrap(), b"already upgraded");
            Ok(())
        })
        .unwrap()
    );
    assert_eq!(versioned::resolve(&original).unwrap(), Some(destination));
}

#[test]
fn versioned_update_rolls_back_launch_failure_and_preserves_occupied_destination() {
    let fixture = Fixture::new();
    let original = fixture.0.join(OLD_NAME);
    let destination = fixture.0.join(NEXT_NAME);
    fs::write(&original, b"old").unwrap();
    let stage = prepare(&original, b"new", NEXT_VERSION).unwrap();
    let transaction = read_transaction(&stage).unwrap();
    fs::write(&destination, b"other file").unwrap();
    assert!(replace_and_launch(&stage, &transaction, |_| panic!("must not launch")).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"other file");
    fs::remove_file(&destination).unwrap();

    assert!(replace_and_launch(&stage, &transaction, |_| Err("launch failed".into())).is_err());
    assert_eq!(fs::read(&original).unwrap(), b"old");
    assert_eq!(versioned::resolve(&original).unwrap(), None);
    assert!(!destination.exists());
    assert_eq!(fs::read(stage.join(PAYLOAD)).unwrap(), b"new");
}

#[test]
fn refuses_redirects_to_other_folders_or_architectures() {
    let fixture = Fixture::new();
    let original = fixture.0.join(OLD_NAME);
    fs::write(&original, b"old").unwrap();
    let redirect = original.with_extension("exe.fileterm-next");
    for target in [
        "../FileTerm-2.3.4-beta.26-windows-x64-portable.exe",
        "FileTerm-2.3.4-beta.26-windows-arm64-portable.exe",
        OLD_NAME,
    ] {
        fs::write(&redirect, target).unwrap();
        assert!(versioned::resolve(&original).is_err());
    }
}

#[test]
fn failed_launch_restores_original_executable() {
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let transaction = read_transaction(&stage).unwrap();
    assert!(replace_and_launch(&stage, &transaction, |_| Err("launch failed".into())).is_err());
    assert_eq!(fs::read(fixture.target()).unwrap(), b"old");
    assert_eq!(fs::read(stage.join(PAYLOAD)).unwrap(), b"new");
}

#[test]
fn changed_payload_or_original_is_never_installed() {
    for change_payload in [true, false] {
        let fixture = Fixture::new();
        let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
        let transaction = read_transaction(&stage).unwrap();
        let path = if change_payload {
            stage.join(PAYLOAD)
        } else {
            fixture.target()
        };
        fs::write(path, b"tampered").unwrap();
        assert!(replace_and_launch(&stage, &transaction, |_| panic!("must not launch")).is_err());
        assert!(!stage.join(BACKUP).exists());
    }
}

#[test]
fn rejects_targets_outside_original_directory() {
    for name in [
        "../FileTerm.exe",
        "..\\FileTerm.exe",
        "C:\\FileTerm.exe",
        "config",
        "a.exe:stream",
    ] {
        assert!(!valid_target(name));
    }
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let mut transaction = read_transaction(&stage).unwrap();
    transaction.target = "../FileTerm.exe".into();
    fs::write(
        stage.join("transaction.json"),
        serde_json::to_vec(&transaction).unwrap(),
    )
    .unwrap();
    assert!(read_transaction(&stage).is_err());
}

#[cfg(target_os = "windows")]
#[test]
fn occupied_executable_is_kept_without_installing_payload() {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let transaction = read_transaction(&stage).unwrap();
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
        .open(fixture.target())
        .unwrap();
    assert!(replace_and_launch(&stage, &transaction, |_| panic!("must not launch")).is_err());
    assert!(fixture.target().exists());
    assert!(!stage.join(BACKUP).exists());
    assert_eq!(fs::read(stage.join(PAYLOAD)).unwrap(), b"new");
}

#[cfg(target_os = "windows")]
#[test]
fn helper_signals_readiness_and_waits_for_real_process_exit() {
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let mut child = std::process::Command::new("cmd.exe")
        .args(["/C", "ping -n 2 127.0.0.1 > nul"])
        .spawn()
        .unwrap();
    wait_for_parent(&stage, child.id()).unwrap();
    assert!(stage.join("ready").is_file());
    assert!(child.try_wait().unwrap().is_some());
}

#[cfg(target_os = "windows")]
#[test]
fn occupied_payload_rolls_back_after_original_was_backed_up() {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Fixture::new();
    let stage = prepare(&fixture.target(), b"new", NEXT_VERSION).unwrap();
    let transaction = read_transaction(&stage).unwrap();
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
        .open(stage.join(PAYLOAD))
        .unwrap();
    assert!(replace_and_launch(&stage, &transaction, |_| panic!("must not launch")).is_err());
    assert_eq!(fs::read(fixture.target()).unwrap(), b"old");
    assert!(!stage.join(BACKUP).exists());
    assert_eq!(fs::read(stage.join(PAYLOAD)).unwrap(), b"new");
}
