//! Machine-local preference, available before GTK and the Tauri app handle exist.
use std::{fs, io, path::Path};

const DISABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
const SHM: &str = "WEBKIT_DMABUF_RENDERER_FORCE_SHM";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Shm,
    Compatibility,
}

fn preference(dir: &Path, change: Option<Mode>) -> io::Result<Mode> {
    let path = dir.join("linux-rendering.json");
    if let Some(mode) = change {
        fs::create_dir_all(dir)?;
        let staged = dir.join(format!(".rendering-{}", uuid::Uuid::new_v4()));
        let file = fs::File::create_new(&staged)?;
        if let Err(error) = serde_json::to_writer(file, &mode)
            .map_err(io::Error::from)
            .and_then(|()| fs::rename(&staged, &path))
        {
            let _ = fs::remove_file(staged);
            return Err(error);
        }
        return Ok(mode);
    }
    match fs::File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(file).unwrap_or_default()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Mode::Auto),
        Err(err) => Err(err),
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn configure(change: Option<Mode>) -> io::Result<Mode> {
    let dir = dirs::config_dir().ok_or_else(|| io::Error::other("Missing config directory"))?;
    preference(&dir.join("com.fileterm.desktop"), change)
}

fn variable(mode: Mode, explicit: bool) -> Option<&'static str> {
    match mode {
        Mode::Auto => None,
        _ if explicit => None,
        Mode::Shm => Some(SHM),
        Mode::Compatibility => Some(DISABLE),
    }
}

#[cfg(target_os = "linux")]
pub fn apply_before_startup() {
    let explicit = [DISABLE, SHM, "WEBKIT_DISABLE_COMPOSITING_MODE"]
        .iter()
        .any(|key| std::env::var_os(key).is_some());
    if let Some(key) = variable(configure(None).unwrap_or_default(), explicit) {
        // Called by the desktop entry point before GTK or any worker threads start.
        std::env::set_var(key, "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_round_trip_and_never_override_the_launcher() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert_eq!(preference(&dir, None).unwrap(), Mode::Auto);
        assert!(!dir.exists());
        for (mode, key) in [
            (Mode::Shm, Some(SHM)),
            (Mode::Compatibility, Some(DISABLE)),
            (Mode::Auto, None),
        ] {
            assert_eq!(preference(&dir, Some(mode)).unwrap(), mode);
            assert_eq!(preference(&dir, None).unwrap(), mode);
            assert_eq!(variable(mode, false), key);
            assert_eq!(variable(mode, true), None);
        }
        fs::write(dir.join("linux-rendering.json"), "invalid").unwrap();
        assert_eq!(preference(&dir, None).unwrap(), Mode::Auto);
        fs::remove_file(dir.join("linux-rendering.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
