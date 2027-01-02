//! A path selected without native overwrite confirmation can only create a new file.
use gpui_kit::App;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(crate) enum Save {
    Log,
    Screenshot,
    Connections,
    Clipboard,
}

pub(crate) struct Target {
    pub path: PathBuf,
    existing: Option<(u64, SystemTime)>,
}

impl Save {
    pub fn pick(
        self,
        cx: &App,
        name: &str,
        directory: Option<&Path>,
    ) -> impl Future<Output = io::Result<Option<Target>>> + use<> {
        let mut dialog = rfd::AsyncFileDialog::new().set_file_name(name);
        if let Some(dir) = directory {
            dialog = dialog.set_directory(dir);
        }
        let dialog = match self {
            Self::Log => dialog
                .set_title("保存会话日志")
                .add_filter("会话日志", &["log", "txt"]),
            Self::Screenshot => dialog.add_filter("PNG", &["png"]),
            Self::Connections => dialog.add_filter("JSON", &["json"]),
            Self::Clipboard => dialog,
        };
        #[cfg(test)]
        {
            // The mock picker reports a path but cannot confirm replacement.
            drop(dialog);
            let picker = cx.prompt_for_new_path(directory.unwrap_or(Path::new("")), Some(name));
            async move {
                let path = picker
                    .await
                    .map_err(io::Error::other)?
                    .map_err(io::Error::other)?;
                Ok(path.map(Target::new_file))
            }
        }
        #[cfg(not(test))]
        {
            let executor = cx.background_executor().clone();
            async move {
                let Some(file) = dialog.save_file().await else {
                    return Ok(None);
                };
                let path = file.path().to_owned();
                executor
                    .spawn(async move { Target::confirmed(path).map(Some) })
                    .await
            }
        }
    }
}

impl Target {
    #[cfg(test)]
    pub fn new_file(path: PathBuf) -> Self {
        Self {
            path,
            existing: None,
        }
    }

    fn confirmed(path: PathBuf) -> io::Result<Self> {
        let existing = match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && !m.permissions().readonly() => Some((m.len(), m.modified()?)),
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(Self { path, existing })
    }

    pub fn write(self, bytes: &[u8]) -> io::Result<PathBuf> {
        let path = self.path;
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let mut staged = tempfile::NamedTempFile::new_in(dir)?;
        staged.write_all(bytes)?;
        staged.as_file().sync_all()?;
        if self.existing.is_some() {
            // Encoding or waiting for the library lock may outlive the selected file.
            if Self::confirmed(path.clone())?.existing != self.existing {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            staged.persist(&path).map_err(|e| e.error)?;
        } else {
            staged.persist_noclobber(&path).map_err(|e| e.error)?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_save_rechecks_the_target_before_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.log");
        let select = || Target::confirmed(path.clone()).unwrap();
        let absent = select();
        fs::write(&path, b"original").unwrap();
        assert!(absent.write(b"late").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        let stale = select();
        select().write(b"new").unwrap();
        assert!(stale.write(b"stale").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"new");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(Target::confirmed(path).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_cannot_redirect_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("original");
        let link = dir.path().join("link");
        fs::write(&file, b"original").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(Target::confirmed(link).is_err());
        assert_eq!(fs::read(file).unwrap(), b"original");
    }
}
