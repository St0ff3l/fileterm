use semver::Version;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(super) const REDIRECT: &str = "next-executable";

fn release_name(name: &str) -> Option<(Version, &str)> {
    let (version, variant) = name
        .strip_prefix("FileTerm-")?
        .strip_suffix("-portable.exe")?
        .rsplit_once("-windows-")?;
    if !matches!(variant, "x64" | "arm64" | "x64-gpui" | "arm64-gpui") {
        return None;
    }
    Some((Version::parse(version).ok()?, variant))
}

pub(super) fn is_successor(source: &str, target: &str) -> bool {
    match (release_name(source), release_name(target)) {
        (Some((old, old_variant)), Some((new, new_variant))) => {
            old_variant == new_variant && new.cmp_precedence(&old).is_gt()
        }
        _ => false,
    }
}

pub(super) fn updated_name(source: &str, version: &str) -> Result<Option<String>, String> {
    let Some((old_version, variant)) = release_name(source) else {
        return Ok(None);
    };
    let version = Version::parse(version).map_err(|error| format!("更新版本号无效: {error}"))?;
    Ok(version
        .cmp_precedence(&old_version)
        .is_gt()
        .then(|| format!("FileTerm-{version}-windows-{variant}-portable.exe")))
}

fn redirect_path(executable: &Path) -> PathBuf {
    executable.with_extension("exe.fileterm-next")
}

pub(super) fn check_destination(destination: &Path, source: &Path) -> Result<(), String> {
    for path in [destination.to_path_buf(), redirect_path(source)] {
        match fs::symlink_metadata(&path) {
            Ok(_) => return Err(format!("更新目标已存在: {}", path.display())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("无法检查更新目标 {}: {error}", path.display())),
        }
    }
    Ok(())
}

/// Keep the old EXE so registered commands can enter through its original path.
pub(super) fn publish(
    stage: &Path,
    source: &Path,
    new_name: &str,
    launch: impl Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let staged_redirect = stage.join(REDIRECT);
    if fs::read_to_string(&staged_redirect).as_deref().ok() != Some(new_name) {
        return Err("更新路径记录发生变化，拒绝替换".into());
    }
    let destination = source.with_file_name(new_name);
    check_destination(&destination, source)?;
    let payload = stage.join(super::PAYLOAD);
    move_without_replacing(&payload, &destination)
        .map_err(|error| format!("无法安装新版程序: {error}"))?;

    let redirect = redirect_path(source);
    let error = match move_without_replacing(&staged_redirect, &redirect) {
        Ok(()) => {
            let Err(error) = launch(&destination) else {
                return Ok(());
            };
            // Leave the new EXE in place if the compatibility entry cannot be removed.
            fs::remove_file(&redirect)
                .map_err(|rollback| format!("{error}，无法恢复旧程序入口: {rollback}"))?;
            error
        }
        Err(error) => format!("无法保存旧程序入口: {error}"),
    };
    move_without_replacing(&destination, &payload)
        .map_err(|rollback| format!("{error}，无法移回新版程序: {rollback}"))?;
    Err(error)
}

pub(super) fn activate_installed(
    executable: &Path,
    version: &str,
    launch: impl Fn(&Path) -> Result<(), String>,
) -> Result<bool, String> {
    let Some(source_name) = executable.file_name().and_then(|name| name.to_str()) else {
        return Ok(false);
    };
    let Some(new_name) = updated_name(source_name, version)? else {
        return Ok(false);
    };
    check_destination(&executable.with_file_name(&new_name), executable)?;
    let stage = executable.with_file_name(format!("{}{}", super::PREFIX, uuid::Uuid::new_v4()));
    fs::create_dir(&stage).map_err(|error| format!("无法准备新版文件名: {error}"))?;
    let result = (|| {
        let bytes = fs::read(executable).map_err(|error| error.to_string())?;
        super::write_synced(&stage.join(super::PAYLOAD), &bytes)?;
        super::write_synced(&stage.join(REDIRECT), new_name.as_bytes())?;
        publish(&stage, executable, &new_name, launch)
    })();
    let _ = fs::remove_dir_all(&stage);
    result.map(|()| true)
}

pub(super) fn resolve(source: &Path) -> Result<Option<PathBuf>, String> {
    let Some(name) = source.file_name().and_then(|name| name.to_str()) else {
        return Ok(None);
    };
    if release_name(name).is_none() {
        return Ok(None);
    }
    let mut current = source.to_path_buf();
    let mut name = name.to_owned();
    loop {
        let path = redirect_path(&current);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(format!("无法读取便携版入口: {error}")),
        };
        if !metadata.is_file() {
            return Err("便携版入口不是普通文件".into());
        }
        let mut next = String::new();
        fs::File::open(&path)
            .and_then(|file| file.take(512).read_to_string(&mut next))
            .map_err(|error| format!("无法读取便携版入口: {error}"))?;
        if next.len() == 512 || !is_successor(&name, &next) {
            return Err("便携版入口目标无效".into());
        }
        current.set_file_name(&next);
        name = next;
    }
    if current == source {
        return Ok(None);
    }
    if !fs::symlink_metadata(&current).is_ok_and(|metadata| metadata.is_file()) {
        return Err(format!("找不到新版便携程序: {}", current.display()));
    }
    Ok(Some(current))
}

#[cfg(target_os = "windows")]
fn move_without_replacing(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let source = wide(source);
    let destination = wide(destination);
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn move_without_replacing(source: &Path, destination: &Path) -> io::Result<()> {
    fs::hard_link(source, destination)?;
    fs::remove_file(source)
}
