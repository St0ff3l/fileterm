use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::AppError;

use super::replace_file_atomically;

fn stage_json<T: Serialize + ?Sized>(
    path: &Path,
    value: &T,
    private: bool,
) -> Result<(), AppError> {
    let data = serde_json::to_vec_pretty(value)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        if private {
            options.mode(0o600);
        }
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options
        .open(path)
        .map_err(|error| AppError::Storage(error.to_string()))?;
    file.write_all(&data)
        .and_then(|_| file.sync_all())
        .map_err(|error| AppError::Storage(error.to_string()))
}

#[derive(Serialize, Deserialize)]
struct Journal {
    first_exists: bool,
    second_exists: bool,
}

#[cfg(test)]
fn interrupt_at(step: &str) {
    if std::env::var_os("FILETERM_PAIR_TEST_INTERRUPT").as_deref() == Some(step.as_ref()) {
        std::process::exit(73);
    }
}

fn journal_prefix(target: &Path) -> Result<String, AppError> {
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::Storage("Invalid storage file name".into()))?;
    Ok(format!(".fileterm-pair-{name}-"))
}

fn backup_file(target: &Path, backup: &Path) -> Result<bool, AppError> {
    let exists = target
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?;
    if exists {
        fs::hard_link(target, backup)
            .or_else(|_| fs::copy(target, backup).map(|_| ()))
            .map_err(|e| AppError::Storage(e.to_string()))?;
    }
    Ok(exists)
}

fn restore_file(target: &Path, backup: &Path, existed: bool) -> Result<(), AppError> {
    if existed {
        let restore = backup.with_extension(format!("restore-{}", uuid::Uuid::new_v4()));
        fs::hard_link(backup, &restore)
            .or_else(|_| fs::copy(backup, &restore).map(|_| ()))
            .map_err(|e| AppError::Storage(e.to_string()))?;
        replace_file_atomically(&restore, target)
    } else {
        match fs::remove_file(target) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(AppError::Storage(error.to_string())),
        }
    }
}

fn recover_directory(directory: &Path, first: &Path, second: &Path) -> Result<(), AppError> {
    let prepared = directory.join("prepared.json");
    if prepared
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?
        && !directory
            .join("committed")
            .try_exists()
            .map_err(|e| AppError::Storage(e.to_string()))?
    {
        let journal: Journal = serde_json::from_slice(
            &fs::read(&prepared).map_err(|e| AppError::Storage(e.to_string()))?,
        )
        .map_err(|e| AppError::Serialization(e.to_string()))?;
        restore_file(first, &directory.join("first.backup"), journal.first_exists)?;
        restore_file(
            second,
            &directory.join("second.backup"),
            journal.second_exists,
        )?;
    }
    fs::remove_dir_all(directory).map_err(|e| AppError::Storage(e.to_string()))
}

/// Caller holds the lock for this pair, including during recovery.
pub(crate) fn recover_json_pair(first: &Path, second: &Path) -> Result<(), AppError> {
    let root = first
        .parent()
        .ok_or_else(|| AppError::Storage("Missing storage directory".into()))?;
    if second.parent() != Some(root) || first == second {
        return Err(AppError::Storage("Invalid storage file pair".into()));
    }
    let prefix = journal_prefix(second)?;
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(AppError::Storage(error.to_string())),
    };
    for entry in entries {
        let entry = entry.map_err(|e| AppError::Storage(e.to_string()))?;
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            if !entry
                .file_type()
                .map_err(|e| AppError::Storage(e.to_string()))?
                .is_dir()
            {
                return Err(AppError::Storage("Invalid storage journal".into()));
            }
            recover_directory(&entry.path(), first, second)?;
        }
    }
    Ok(())
}

/// Stages both files and restores the old pair after an interrupted write.
/// Callers hold the store lock and recover pending journals before reading.
pub(crate) fn write_json_pair<A: Serialize + ?Sized, B: Serialize + ?Sized>(
    first_target: &Path,
    first: &A,
    second_target: &Path,
    second: &B,
) -> Result<(), AppError> {
    let root = first_target
        .parent()
        .ok_or_else(|| AppError::Storage("Missing storage directory".into()))?;
    if second_target.parent() != Some(root) || first_target == second_target {
        return Err(AppError::Storage("Invalid storage file pair".into()));
    }
    let directory = root.join(format!(
        "{}{}",
        journal_prefix(second_target)?,
        uuid::Uuid::new_v4()
    ));
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let mut builder = builder;
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&directory)
        .map_err(|e| AppError::Storage(e.to_string()))?;
    let first_stage = directory.join("first.tmp");
    let second_stage = directory.join("second.tmp");
    let first_backup = directory.join("first.backup");
    let second_backup = directory.join("second.backup");
    let mut prepared = false;
    let result = (|| {
        stage_json(&first_stage, first, true)?;
        stage_json(&second_stage, second, false)?;
        let journal = Journal {
            first_exists: backup_file(first_target, &first_backup)?,
            second_exists: backup_file(second_target, &second_backup)?,
        };
        stage_json(&directory.join("prepared.tmp"), &journal, true)?;
        replace_file_atomically(
            &directory.join("prepared.tmp"),
            &directory.join("prepared.json"),
        )?;
        prepared = true;
        replace_file_atomically(&first_stage, first_target)?;
        #[cfg(test)]
        interrupt_at("first");
        replace_file_atomically(&second_stage, second_target)?;
        #[cfg(test)]
        interrupt_at("second");
        stage_json(&directory.join("commit.tmp"), &true, true)?;
        replace_file_atomically(&directory.join("commit.tmp"), &directory.join("committed"))?;
        #[cfg(test)]
        interrupt_at("committed");
        Ok(())
    })();
    match result {
        Ok(()) => {
            if let Err(error) = fs::remove_dir_all(&directory) {
                crate::services::logging::error_global(
                    "storage",
                    format!("Failed to remove storage journal: {error}"),
                );
            }
            Ok(())
        }
        Err(error) => {
            let cleanup = if prepared {
                recover_directory(&directory, first_target, second_target)
            } else {
                fs::remove_dir_all(&directory).map_err(|e| AppError::Storage(e.to_string()))
            };
            match cleanup {
                Ok(()) => Err(error),
                Err(recovery) => Err(AppError::Storage(format!(
                    "{error}; recovery failed: {recovery}; journal retained at {}",
                    directory.display()
                ))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_write_child() {
        let Some(root) = std::env::var_os("FILETERM_PAIR_TEST_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        write_json_pair(
            &root.join("secrets.json"),
            &"new-first",
            &root.join("profiles.json"),
            &"new-second",
        )
        .unwrap();
    }

    #[test]
    fn process_exit_recovers_or_keeps_the_complete_pair() {
        for step in ["first", "second", "committed"] {
            let root =
                std::env::temp_dir().join(format!("fileterm-pair-exit-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            let first = root.join("secrets.json");
            let second = root.join("profiles.json");
            fs::write(&first, b"old-first").unwrap();
            fs::write(&second, b"old-second").unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "storage::pair::tests::interrupted_write_child"])
                .env("FILETERM_PAIR_TEST_ROOT", &root)
                .env("FILETERM_PAIR_TEST_INTERRUPT", step)
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(73));
            recover_json_pair(&first, &second).unwrap();
            if step == "committed" {
                assert_eq!(fs::read(first).unwrap(), br#""new-first""#);
                assert_eq!(fs::read(second).unwrap(), br#""new-second""#);
            } else {
                assert_eq!(fs::read(first).unwrap(), b"old-first");
                assert_eq!(fs::read(second).unwrap(), b"old-second");
            }
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn interrupted_pair_is_restored_and_committed_pair_is_kept() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("secrets.json");
        let second = root.join("profiles.json");
        for changed_files in 1..=2 {
            fs::write(&first, b"old-first").unwrap();
            fs::write(&second, b"old-second").unwrap();
            let journal = root.join(format!("{}interrupted", journal_prefix(&second).unwrap()));
            fs::create_dir(&journal).unwrap();
            fs::copy(&first, journal.join("first.backup")).unwrap();
            fs::copy(&second, journal.join("second.backup")).unwrap();
            stage_json(
                &journal.join("prepared.json"),
                &Journal {
                    first_exists: true,
                    second_exists: true,
                },
                true,
            )
            .unwrap();
            fs::write(&first, b"new-first").unwrap();
            if changed_files == 2 {
                fs::write(&second, b"new-second").unwrap();
            }
            recover_json_pair(&first, &second).unwrap();
            assert_eq!(fs::read(&first).unwrap(), b"old-first");
            assert_eq!(fs::read(&second).unwrap(), b"old-second");
            assert!(!journal.exists());
        }
        let journal = root.join(format!("{}committed", journal_prefix(&second).unwrap()));
        fs::create_dir(&journal).unwrap();
        stage_json(
            &journal.join("prepared.json"),
            &Journal {
                first_exists: true,
                second_exists: true,
            },
            true,
        )
        .unwrap();
        fs::write(journal.join("committed"), b"true").unwrap();
        fs::write(&first, b"new-first").unwrap();
        fs::write(&second, b"new-second").unwrap();
        recover_json_pair(&first, &second).unwrap();
        assert_eq!(fs::read(&first).unwrap(), b"new-first");
        assert_eq!(fs::read(&second).unwrap(), b"new-second");
        assert!(!journal.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_or_unrestorable_journal_is_preserved() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("secrets.json");
        let second = root.join("profiles.json");
        let journal = root.join(format!("{}broken", journal_prefix(&second).unwrap()));
        fs::create_dir(&journal).unwrap();
        fs::write(&first, b"new-first").unwrap();
        fs::write(&second, b"old-second").unwrap();
        fs::write(journal.join("prepared.json"), b"invalid").unwrap();
        assert!(recover_json_pair(&first, &second).is_err());
        assert!(journal.exists());
        stage_json(
            &journal.join("prepared.tmp"),
            &Journal {
                first_exists: true,
                second_exists: true,
            },
            true,
        )
        .unwrap();
        replace_file_atomically(
            &journal.join("prepared.tmp"),
            &journal.join("prepared.json"),
        )
        .unwrap();
        assert!(recover_json_pair(&first, &second).is_err());
        assert!(journal.exists());
        assert_eq!(fs::read(first).unwrap(), b"new-first");
        assert_eq!(fs::read(second).unwrap(), b"old-second");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_creation_removes_new_files() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-new-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("secrets.json");
        let second = root.join("profiles.json");
        let journal = root.join(format!("{}interrupted", journal_prefix(&second).unwrap()));
        fs::create_dir(&journal).unwrap();
        stage_json(
            &journal.join("prepared.json"),
            &Journal {
                first_exists: false,
                second_exists: false,
            },
            true,
        )
        .unwrap();
        fs::write(&first, b"new-first").unwrap();
        fs::write(&second, b"new-second").unwrap();
        recover_json_pair(&first, &second).unwrap();
        assert!(!first.exists());
        assert!(!second.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn staged_pair_keeps_both_files_when_second_target_cannot_be_replaced() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("secret.json");
        let blocked = root.join("blocked");
        fs::write(&first, b"old-secret").unwrap();
        fs::create_dir(&blocked).unwrap();
        assert!(write_json_pair(&first, &"new-secret", &blocked, &"new-profile").is_err());
        assert_eq!(fs::read(&first).unwrap(), b"old-secret");
        assert!(blocked.is_dir());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_file(&first).unwrap();
        assert!(write_json_pair(&first, &"new-secret", &blocked, &"new-profile").is_err());
        assert!(!first.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn successful_pair_updates_both_files_and_removes_staging() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("secret.json");
        let second = root.join("profile.json");
        fs::write(&first, b"old-secret").unwrap();
        fs::write(&second, b"old-profile").unwrap();
        write_json_pair(&first, &"new-secret", &second, &"new-profile").unwrap();
        assert_eq!(fs::read(&first).unwrap(), br#""new-secret""#);
        assert_eq!(fs::read(&second).unwrap(), br#""new-profile""#);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&first).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn failed_actual_replacement_does_not_remove_backup() {
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let target = root.join("blocked");
        let backup = root.join("backup");
        fs::create_dir(&target).unwrap();
        fs::write(&backup, b"old-secret").unwrap();
        assert!(restore_file(&target, &backup, true).is_err());
        assert_eq!(fs::read(&backup).unwrap(), b"old-secret");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn serialization_failure_does_not_replace_either_file() {
        struct Fails;
        impl Serialize for Fails {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("injected serialization failure"))
            }
        }
        let root = std::env::temp_dir().join(format!("fileterm-pair-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("first");
        let second = root.join("second");
        fs::write(&first, b"old-first").unwrap();
        fs::write(&second, b"old-second").unwrap();
        assert!(write_json_pair(&first, &"new", &second, &Fails).is_err());
        assert_eq!(fs::read(first).unwrap(), b"old-first");
        assert_eq!(fs::read(second).unwrap(), b"old-second");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
