#[cfg(target_os = "linux")]
use std::{path::Path, process::Command};

#[cfg(target_os = "linux")]
pub(super) fn owns(exe: &Path, name: &str) -> bool {
    Command::new("/usr/bin/pacman")
        .arg("-Qqo")
        .arg(exe)
        .output()
        .is_ok_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == name
        })
}

fn matches_package(info: &str, name: &str, arch: &str, version: &str) -> bool {
    let field = |key: &str| {
        info.lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    field("Name") == Some(name)
        && field("Architecture") == Some(arch)
        && field("Version") == Some(format!("{}-1", version.replace('-', "_")).as_str())
}

#[cfg(target_os = "linux")]
pub(super) fn install(bytes: &[u8], version: &str, name: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if !owns(&exe, name) {
        return Err("当前程序不属于预期的 Pacman 包".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join("update.pkg.tar.zst");
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let output = Command::new("/usr/bin/pacman")
        .env("LC_ALL", "C")
        .arg("-Qip")
        .arg(&path)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success()
        || !matches_package(
            &String::from_utf8_lossy(&output.stdout),
            name,
            std::env::consts::ARCH,
            version,
        )
    {
        return Err("Pacman 包名、架构或版本不匹配".into());
    }
    let status = Command::new("/usr/bin/pkexec")
        .args(["/usr/bin/pacman", "-U", "--noconfirm"])
        .arg(path)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("Pacman 安装失败或授权被取消 ({status})"));
    }
    Ok(())
}

#[test]
fn requires_exact_identity() {
    let info="Name            : file-term-gpui\nVersion         : 2.3.6_beta.6-1\nArchitecture    : aarch64";
    let valid = |n, a, v| matches_package(info, n, a, v);
    assert!(valid("file-term-gpui", "aarch64", "2.3.6-beta.6"));
    assert!(!valid("file-term", "aarch64", "2.3.6-beta.6"));
    assert!(!valid("file-term-gpui", "x86_64", "2.3.6-beta.6"));
    assert!(!valid("file-term-gpui", "aarch64", "2.3.6-beta.5"));
}
