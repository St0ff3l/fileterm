//! Local desktop only. The renderer cannot supply a package, executable or arguments.
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Command, sync::Mutex, time::timeout};

struct Installer {
    name: &'static str,
    program: PathBuf,
    args: &'static [&'static str],
}

#[cfg(windows)]
fn installer() -> Option<Installer> {
    let program =
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\winget.exe");
    (program.is_absolute() && program.is_file()).then_some(Installer {
        name: "WinGet",
        program,
        args: &[
            "install",
            "--source",
            "winget",
            "--exact",
            "--id",
            "Slik.Subversion",
            "--no-upgrade",
            "--disable-interactivity",
        ],
    })
}

#[cfg(target_os = "macos")]
fn installer() -> Option<Installer> {
    let program = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())?;
    Some(Installer {
        name: "Homebrew",
        program,
        args: &["install", "subversion"],
    })
}

#[cfg(target_os = "linux")]
fn installer() -> Option<Installer> {
    let program = PathBuf::from("/usr/bin/pkexec");
    if !program.is_file() {
        return None;
    }
    let (name, args): (_, &[&str]) = if Path::new("/usr/bin/apt-get").is_file() {
        (
            "APT",
            &[
                "--disable-internal-agent",
                "/usr/bin/apt-get",
                "install",
                "--no-remove",
                "-y",
                "subversion",
            ],
        )
    } else if Path::new("/usr/bin/dnf").is_file() {
        (
            "DNF",
            &[
                "--disable-internal-agent",
                "/usr/bin/dnf",
                "install",
                "-y",
                "subversion",
            ],
        )
    } else {
        return None;
    };
    Some(Installer {
        name,
        program,
        args,
    })
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn installer() -> Option<Installer> {
    None
}

pub fn status() -> &'static str {
    if super::executable().is_ok() {
        "installed"
    } else {
        installer().map_or("manual", |plan| plan.name)
    }
}

fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd
}

pub async fn install() -> Result<(), String> {
    static INSTALL: Mutex<()> = Mutex::const_new(());
    let _guard = INSTALL
        .try_lock()
        .map_err(|_| "SVN installation already running")?;
    if super::executable().is_err() {
        let plan = installer().ok_or("No supported SVN installer")?;
        let status = timeout(
            Duration::from_secs(1200),
            command(&plan.program).args(plan.args).status(),
        )
        .await
        .map_err(|_| "SVN installation timed out")?
        .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("{} exited with {status}", plan.name));
        }
    }
    let mut cmd = command(&super::executable()?);
    cmd.stdout(Stdio::piped()).args(["--version", "--quiet"]);
    let result = timeout(Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| "SVN verification timed out")?
        .map_err(|e| e.to_string())?;
    if result.status.success() && supported(&String::from_utf8_lossy(&result.stdout)) {
        Ok(())
    } else {
        Err("SVN 1.10 or later is required".into())
    }
}

fn supported(version: &str) -> bool {
    let mut parts = version.trim().split('.').map(|s| s.parse::<u32>());
    matches!((parts.next(), parts.next()), (Some(Ok(major)), Some(Ok(minor))) if (major, minor) >= (1, 10))
}

#[cfg(test)]
mod tests {
    #[test]
    fn verifies_the_cli_version_without_installing_anything() {
        for version in ["1.14.5\r\n", "1.10.0", "2.0.0"] {
            assert!(super::supported(version));
        }
        for version in ["", "1.9.9", "svn not found"] {
            assert!(!super::supported(version));
        }
        if let Some(plan) = super::installer() {
            assert!(plan.program.is_absolute());
            assert!(plan.args.contains(&"subversion") || plan.args.contains(&"Slik.Subversion"));
        }
    }
}
