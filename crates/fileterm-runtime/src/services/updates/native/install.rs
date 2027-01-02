use super::AppHandle;
#[cfg(unix)]
use std::path::PathBuf;
use std::{fs, process::Command};
use tempfile::TempDir;

#[cfg(target_os = "linux")]
fn linux_package() -> Option<(&'static str, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    if let (Some(image), Some(dir)) = (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR")) {
        let image = PathBuf::from(image);
        if image.is_absolute()
            && image.is_file()
            && !image.is_symlink()
            && exe == PathBuf::from(dir).join("usr/bin/fileterm-gpui")
        {
            return Some(("AppImage", image));
        }
        return None;
    }
    if exe != std::path::Path::new("/usr/bin/fileterm-gpui") {
        return None;
    }
    if super::super::pacman::owns(&exe, "file-term-gpui") {
        return Some(("pacman", exe));
    }
    for (tool, args, fmt) in [
        ("dpkg-query", vec!["-S"], "deb"),
        ("rpm", vec!["-qf", "--qf", "%{NAME}"], "rpm"),
    ] {
        if let Ok(out) = Command::new(tool).args(args).arg(&exe).output() {
            let name = String::from_utf8_lossy(&out.stdout);
            if out.status.success()
                && matches!(
                    name.split(':').next(),
                    Some("file-term-gpui" | "fileterm-gpui")
                )
            {
                return Some((fmt, exe));
            }
        }
    }
    None
}

pub(crate) fn target() -> Option<(String, String)> {
    let arch = std::env::consts::ARCH;
    let short = match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    #[cfg(windows)]
    {
        let kind = if super::super::is_portable_build() {
            "portable"
        } else if std::env::current_exe().ok()?.file_name()? == "fileterm-gpui.exe" {
            "setup"
        } else {
            return None;
        };
        Some((
            format!("windows-{arch}-gpui-{kind}"),
            format!("windows-{short}-gpui-{kind}.exe"),
        ))
    }
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().ok()?;
        if !exe.ends_with("FileTerm GPUI.app/Contents/MacOS/fileterm-gpui")
            || exe.starts_with("/Volumes")
            || exe
                .components()
                .any(|part| part.as_os_str() == "AppTranslocation")
        {
            return None;
        }
        Some((
            format!("darwin-{arch}-gpui"),
            format!("macos-{short}-gpui.app.tar.gz"),
        ))
    }
    #[cfg(target_os = "linux")]
    {
        let (fmt, _) = linux_package()?;
        let asset = if short == "x64" { "x86_64" } else { short };
        Some((
            format!("linux-{arch}-gpui-{}", fmt.to_ascii_lowercase()),
            format!(
                "linux-{asset}-gpui.{}",
                if fmt == "pacman" { "pkg.tar.zst" } else { fmt }
            ),
        ))
    }
}

pub enum Prepared {
    #[cfg(windows)]
    Portable(super::super::portable::PreparedUpdate),
    #[cfg(target_os = "linux")]
    Restart,
    #[cfg(windows)]
    Launch(Command, TempDir),
    #[cfg(unix)]
    Replace(PathBuf, PathBuf, TempDir),
}
impl Prepared {
    pub fn commit(self) -> Result<(), String> {
        match self {
            #[cfg(windows)]
            Self::Portable(p) => {
                p.commit();
                Ok(())
            }
            #[cfg(target_os = "linux")]
            Self::Restart => Command::new("/usr/bin/fileterm-gpui")
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string()),
            #[cfg(windows)]
            Self::Launch(mut cmd, dir) => {
                cmd.spawn().map_err(|e| e.to_string())?;
                let _ = dir.keep();
                Ok(())
            }
            #[cfg(unix)]
            Self::Replace(old, new, dir) => {
                let backup = dir.path().join("previous");
                fs::rename(&old, &backup).map_err(|e| e.to_string())?;
                let result = fs::rename(&new, &old).and_then(|_| {
                    #[cfg(target_os = "macos")]
                    let launch = Command::new("/usr/bin/open")
                        .arg("-n")
                        .arg(&old)
                        .status()
                        .and_then(|status| {
                            if status.success() {
                                Ok(())
                            } else {
                                Err(std::io::Error::other("无法重新打开应用"))
                            }
                        });
                    #[cfg(target_os = "linux")]
                    let launch = Command::new(&old)
                        .env_remove("APPDIR")
                        .env_remove("APPIMAGE")
                        .env_remove("LD_LIBRARY_PATH")
                        .spawn()
                        .map(|_| ());
                    launch
                });
                if let Err(err) = result {
                    if old.exists() {
                        let _ = fs::rename(&old, &new);
                    }
                    if fs::rename(&backup, &old).is_err() {
                        return Err(format!("{err}: {:?}", dir.keep()));
                    }
                    return Err(err.to_string());
                }
                Ok(())
            }
        }
    }
}

pub async fn prepare_install(app: &AppHandle) -> Result<Prepared, String> {
    if !app.is_native_desktop() || super::super::STORE_BUILD {
        return Err("当前安装不支持更新".into());
    }
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _operation = state.update_operation.lock().await;
    let pending = state.downloaded_update.lock().await;
    let update = pending.as_ref().ok_or("请重新检查更新")?;
    let (_, file) = target().ok_or("无法识别安装方式")?;
    if !update.update.download_url.ends_with(&format!("-{file}")) {
        return Err("安装方式已变化".into());
    }
    #[cfg(windows)]
    if super::super::is_portable_build() {
        return super::super::portable::install(&update.bytes, &update.update.version)
            .await
            .map(Prepared::Portable);
    }
    #[cfg(target_os = "linux")]
    if file.ends_with(".pkg.tar.zst") {
        super::super::pacman::install(&update.bytes, &update.update.version, "file-term-gpui")?;
        return Ok(Prepared::Restart);
    }
    stage(&update.bytes).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn stage(bytes: &[u8]) -> std::io::Result<Prepared> {
    let dir = tempfile::tempdir()?;
    let setup = dir.path().join("setup.exe");
    fs::write(&setup, bytes)?;
    let mut cmd = Command::new(setup);
    cmd.args(["/P", "/R"]);
    Ok(Prepared::Launch(cmd, dir))
}

#[cfg(target_os = "macos")]
fn stage(bytes: &[u8]) -> std::io::Result<Prepared> {
    let exe = std::env::current_exe()?;
    let old = exe
        .ancestors()
        .nth(3)
        .ok_or(std::io::ErrorKind::InvalidInput)?
        .to_owned();
    let dir = tempfile::tempdir_in(old.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
    tar::Archive::new(flate2::read::GzDecoder::new(bytes)).unpack(dir.path())?;
    let new = dir.path().join("FileTerm GPUI.app");
    if new.is_symlink() || !new.join("Contents/MacOS/fileterm-gpui").is_file() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(Prepared::Replace(old, new, dir))
}

#[cfg(target_os = "linux")]
fn stage(bytes: &[u8]) -> std::io::Result<Prepared> {
    use std::os::unix::fs::PermissionsExt;
    let (fmt, old) = linux_package().ok_or(std::io::ErrorKind::InvalidInput)?;
    if fmt == "AppImage" {
        super::super::appimage::validate_appimage(bytes, std::env::consts::ARCH)
            .map_err(std::io::Error::other)?;
        let dir = tempfile::tempdir_in(old.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
        let new = dir.path().join("update.AppImage");
        fs::write(&new, bytes)?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
        return Ok(Prepared::Replace(old, new, dir));
    }
    if !matches!(fmt, "deb" | "rpm") {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let dir = tempfile::tempdir()?;
    let pkg = dir.path().join(format!("update.{fmt}"));
    fs::write(&pkg, bytes)?;
    let (tool, flag) = if fmt == "deb" {
        ("/usr/bin/dpkg", "-i")
    } else {
        ("/usr/bin/rpm", "-U")
    };
    let status = Command::new("/usr/bin/pkexec")
        .args([tool, flag])
        .arg(pkg)
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(format!(
            "安装失败或授权已取消 ({status})"
        )));
    }
    Ok(Prepared::Restart)
}
