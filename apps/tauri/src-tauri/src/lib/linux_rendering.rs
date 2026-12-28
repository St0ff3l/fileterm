//! Machine-local preference, available before GTK and the Tauri app handle exist.
use std::{fs, io, path::Path};

const STALL_MARKER: &str = "linux-rendering.stalled";
#[cfg(target_os = "linux")]
static WATCHED_MODE: std::sync::OnceLock<Mode> = std::sync::OnceLock::new();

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
        clear_stall(dir)?;
        return Ok(mode);
    }
    match fs::File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(file).unwrap_or_default()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Mode::Auto),
        Err(err) => Err(err),
    }
}

fn clear_stall(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(STALL_MARKER)) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn mark_stall(dir: &Path, watched: Mode, stalled: bool) -> io::Result<()> {
    if !stalled {
        return clear_stall(dir);
    }
    if preference(dir, None)? != watched {
        return Ok(()); // A different mode was already chosen for the next start.
    }
    fs::create_dir_all(dir)?;
    match fs::File::create_new(dir.join(STALL_MARKER)) {
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        result => result.map(drop),
    }
}

fn startup_mode(dir: &Path, explicit: bool) -> Option<Mode> {
    if explicit {
        return None;
    }
    if dir.join(STALL_MARKER).is_file() {
        // A read-only preference directory must not prevent recovery for this launch.
        let _ = preference(dir, Some(Mode::Compatibility));
        return Some(Mode::Compatibility);
    }
    Some(preference(dir, None).unwrap_or_default())
}

#[cfg(target_os = "linux")]
fn directory() -> io::Result<std::path::PathBuf> {
    dirs::config_dir()
        .map(|dir| dir.join("com.fileterm.desktop"))
        .ok_or_else(|| io::Error::other("Missing config directory"))
}

#[cfg(target_os = "linux")]
pub(crate) fn configure(change: Option<Mode>) -> io::Result<Mode> {
    preference(&directory()?, change)
}

#[cfg(target_os = "linux")]
pub(crate) fn record_stall(stalled: bool) -> io::Result<()> {
    if let Some(&mode) = WATCHED_MODE.get() {
        mark_stall(&directory()?, mode, stalled)?;
    }
    Ok(())
}

fn variable(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Auto => None,
        Mode::Shm => Some(SHM),
        Mode::Compatibility => Some(DISABLE),
    }
}

#[cfg(target_os = "linux")]
pub fn apply_before_startup() {
    let explicit = [DISABLE, SHM, "WEBKIT_DISABLE_COMPOSITING_MODE"]
        .iter()
        .any(|key| std::env::var_os(key).is_some());
    let Ok(dir) = directory() else { return };
    let Some(mode) = startup_mode(&dir, explicit) else {
        return;
    };
    if mode != Mode::Compatibility {
        let _ = WATCHED_MODE.set(mode);
    }
    if let Some(key) = variable(mode) {
        // Called by the desktop entry point before GTK or any worker threads start.
        std::env::set_var(key, "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_round_trip() {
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
            assert_eq!(variable(mode), key);
        }
        fs::write(dir.join("linux-rendering.json"), "invalid").unwrap();
        assert_eq!(preference(&dir, None).unwrap(), Mode::Auto);
        fs::remove_file(dir.join("linux-rendering.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn only_unrecovered_stalls_select_compatibility_at_next_start() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        for mode in [Mode::Auto, Mode::Shm] {
            preference(&dir, Some(mode)).unwrap();
            mark_stall(&dir, mode, true).unwrap();
            assert_eq!(preference(&dir, None).unwrap(), mode);
            mark_stall(&dir, mode, false).unwrap();
            assert_eq!(startup_mode(&dir, false), Some(mode));
            mark_stall(&dir, mode, true).unwrap();
            assert_eq!(startup_mode(&dir, true), None);
            assert_eq!(startup_mode(&dir, false), Some(Mode::Compatibility));
            assert!(!dir.join(STALL_MARKER).exists());
            assert_eq!(preference(&dir, None).unwrap(), Mode::Compatibility);
        }
        preference(&dir, Some(Mode::Auto)).unwrap();
        mark_stall(&dir, Mode::Shm, true).unwrap();
        assert_eq!(startup_mode(&dir, false), Some(Mode::Auto));
        mark_stall(&dir, Mode::Auto, true).unwrap();
        preference(&dir, Some(Mode::Shm)).unwrap();
        assert_eq!(startup_mode(&dir, false), Some(Mode::Shm));
        fs::remove_dir_all(dir).unwrap();
    }
}
