pub(in crate::sessions) mod paths;
mod viewer;
pub(in crate::sessions) mod xml;

use crate::services::connections::parse_svn_url;
use crate::sessions::file_read::read_bounded;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};
use url::Url;

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Request {
    List {
        path: String,
        revision: Option<u64>,
    },
    Cat {
        path: String,
        revision: Option<u64>,
    },
    Open {
        path: String,
        revision: Option<u64>,
    },
    Log {
        path: String,
        revision: Option<u64>,
    },
    Export {
        path: String,
        revision: Option<u64>,
        destination: PathBuf,
    },
    Checkout {
        path: String,
        revision: Option<u64>,
        destination: PathBuf,
    },
    Status {
        working_copy: PathBuf,
    },
    Update {
        working_copy: PathBuf,
    },
    Compare {
        working_copy: PathBuf,
        path: String,
    },
    Diff {
        working_copy: PathBuf,
        #[serde(default)]
        paths: Vec<String>,
    },
    Add {
        working_copy: PathBuf,
        paths: Vec<String>,
    },
    Delete {
        working_copy: PathBuf,
        paths: Vec<String>,
    },
    Revert {
        working_copy: PathBuf,
        paths: Vec<String>,
    },
    Commit {
        working_copy: PathBuf,
        paths: Vec<String>,
        message: String,
    },
}

pub(crate) fn executable() -> Result<PathBuf, String> {
    let mut search = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    #[cfg(windows)]
    for root in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .into_iter()
        .filter_map(env::var_os)
    {
        for folder in ["TortoiseSVN", "Subversion", "VisualSVN Server", "SlikSvn"] {
            search.push(Path::new(&root).join(folder).join("bin"));
        }
    }
    #[cfg(target_os = "macos")]
    search.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
    #[cfg(unix)]
    search.extend(["/usr/bin", "/usr/local/bin"].map(PathBuf::from));
    let name = if cfg!(windows) { "svn.exe" } else { "svn" };
    for dir in search.into_iter().filter(|dir| dir.is_absolute()) {
        let path = dir.join(name);
        let Ok(metadata) = path.metadata() else {
            continue;
        };
        #[cfg(unix)]
        if std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 == 0 {
            continue;
        }
        if metadata.is_file() {
            return Ok(path);
        }
    }
    Err(if cfg!(windows) {
        "svn.exe not found. Install TortoiseSVN Command Line Tools or add Subversion to PATH."
    } else {
        "svn not found. Install the Subversion command-line client and add it to PATH."
    }
    .into())
}

struct Client<'a> {
    executable: PathBuf,
    base: Url,
    username: &'a str,
    password: &'a str,
}

impl<'a> Client<'a> {
    fn new(profile: &'a Value) -> Result<Self, String> {
        let base = parse_svn_url(profile["remotePath"].as_str().unwrap_or_default())?;
        let username = profile["username"].as_str().unwrap_or_default();
        let password = profile["password"].as_str().unwrap_or_default();
        if username.contains(char::is_control) || password.contains(['\r', '\n', '\0']) {
            return Err("Invalid SVN credentials".into());
        }
        Ok(Self {
            executable: executable()?,
            base,
            username,
            password,
        })
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.executable);
        cmd.args(args)
            .args(["--non-interactive", "--no-auth-cache"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        #[cfg(target_os = "macos")]
        cmd.env("LC_ALL", "en_US.UTF-8");
        #[cfg(target_os = "linux")]
        cmd.env("LC_ALL", "C.UTF-8");
        if !self.username.is_empty() {
            cmd.arg("--username").arg(self.username);
        }
        if !self.password.is_empty() {
            cmd.arg("--password-from-stdin").stdin(Stdio::piped());
        }
        cmd
    }

    async fn execute(&self, cmd: &mut Command, seconds: u64) -> Result<String, String> {
        self.execute_to(cmd, seconds, None).await
    }

    async fn execute_to(
        &self,
        cmd: &mut Command,
        seconds: u64,
        output: Option<tokio::fs::File>,
    ) -> Result<String, String> {
        let mut child = cmd.spawn().map_err(|e| format!("Cannot start svn: {e}"))?;
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take().ok_or("Missing SVN stdout")?;
        let mut stderr = child.stderr.take().ok_or("Missing SVN stderr")?;
        let result = timeout(Duration::from_secs(seconds), async {
            tokio::try_join!(
                async {
                    if let Some(mut input) = stdin {
                        input
                            .write_all(self.password.as_bytes())
                            .await
                            .map_err(|e| e.to_string())?;
                        // End stdin at EOF. SVN reads APR_EOL_STR (CRLF on Windows),
                        // so a lone LF can become part of the password.
                    }
                    Ok(())
                },
                async {
                    if let Some(file) = output {
                        viewer::write_copy(stdout, file).await?;
                        Ok(Vec::new())
                    } else {
                        read_bounded(&mut stdout, 8 * 1024 * 1024).await
                    }
                },
                read_bounded(&mut stderr, 64 * 1024),
                async { child.wait().await.map_err(|e| e.to_string()) },
            )
        })
        .await
        .map_err(|_| "SVN timed out. Check the working copy and repository before retrying.")??;
        let (_, out, err, status) = result;
        if !status.success() {
            let mut error = String::from_utf8_lossy(&err).trim().to_owned();
            if error.is_empty() {
                error = format!("svn exited with {status}");
            }
            if !self.password.is_empty() {
                error = error.replace(self.password, "***");
            }
            return Err(error);
        }
        // Windows can print localized notifications in the system code page after a successful write.
        if matches!(
            cmd.as_std()
                .get_args()
                .next()
                .and_then(|value| value.to_str()),
            Some("commit" | "add" | "delete" | "revert" | "update" | "checkout" | "export")
        ) {
            return Ok(String::from_utf8(out).unwrap_or_default());
        }
        if out.contains(&0) {
            return Err("Binary file. Export the file to view it.".into());
        }
        String::from_utf8(out)
            .map_err(|_| "SVN output is not UTF-8 text. Export the file to view it.".into())
    }

    async fn verify_targets(
        &self,
        root: &Path,
        paths: &[String],
        action: &str,
    ) -> Result<(), String> {
        paths::working_copy(root, paths).await?;
        let mut cmd = self.command(&["info", "--xml", "--depth", "empty"]);
        cmd.current_dir(root).args(info_targets(paths, action)?);
        verify_info(&self.execute(&mut cmd, 30).await?, action, Some(&self.base))
    }
}

pub(in crate::sessions) fn info_targets(
    paths: &[String],
    action: &str,
) -> Result<Vec<String>, String> {
    if paths.is_empty() && matches!(action, "add" | "delete" | "commit" | "revert") {
        return Err("Select at least one SVN path".into());
    }
    let mut targets = vec!["--".to_owned(), ".".to_owned()];
    for path in paths {
        if path != "." {
            paths::validate_relative(path)?;
        }
        let selected = if action == "add" {
            path.rsplit_once('/').map_or(".", |(parent, _)| parent)
        } else {
            path
        };
        if selected != "." {
            targets.push(format!("./{selected}@"));
        } else if action == "delete" {
            return Err("Select files to schedule for deletion".into());
        }
    }
    Ok(targets)
}

pub(in crate::sessions) fn verify_info(
    input: &str,
    action: &str,
    profile: Option<&Url>,
) -> Result<(), String> {
    let info = xml::info(input)?;
    let root = info.first().ok_or("Missing working copy root")?;
    let base = parse_svn_url(&root.url)?;
    if let Some(expected) = profile {
        paths::ensure_belongs_to(expected, &root.url)?;
    }
    for (index, item) in info.iter().enumerate() {
        paths::ensure_belongs_to(&base, &item.url)?;
        if item.root() != root.root() {
            return Err("SVN target crosses into a nested working copy".into());
        }
        if action == "commit" && item.includes_subtree() {
            return Err("Commit directory deletions or copies with an SVN client that reviews the entire tree".into());
        }
        if index > 0 && action == "delete" && item.kind != "file" {
            return Err("Only individual SVN files can be scheduled for deletion".into());
        }
    }
    Ok(())
}

pub(in crate::sessions) fn selected_args(
    paths: &[String],
    diff: bool,
    message: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    if let Some(message) = message {
        if message.trim().is_empty() || message.contains('\0') {
            return Err("Enter an SVN commit message".into());
        }
        args.extend(["--message".into(), message.into()]);
    }
    if diff && !paths.is_empty() {
        args.extend(["--depth".into(), "empty".into()]);
    }
    args.push("--".into());
    // With no revision range, local diff treats @ literally. Other commands parse peg revisions.
    args.extend(paths.iter().map(|path| {
        if diff {
            format!("./{path}")
        } else {
            format!("./{path}@")
        }
    }));
    Ok(args)
}

pub(in crate::sessions) fn compare_sides(
    status: &str,
    path: &str,
    windows_paths: bool,
) -> Result<(bool, bool), String> {
    paths::validate_relative(path)?;
    if path
        .split('/')
        .any(|part| part.eq_ignore_ascii_case(".git"))
    {
        return Err("Git administrative files are not comparison targets".into());
    }
    let data = xml::status(status, windows_paths)?;
    let item = data["changes"]
        .as_array()
        .and_then(|changes| changes.iter().find(|entry| entry["path"] == path))
        .and_then(|entry| entry["status"].as_str());
    match item {
        Some("added" | "unversioned") => Ok((false, true)),
        Some("deleted" | "missing") => Ok((true, false)),
        Some("modified" | "replaced" | "conflicted") => Ok((true, true)),
        _ => Err("SVN file is unavailable or no longer changed".into()),
    }
}

async fn compare(client: &Client<'_>, root: &Path, path: &str) -> Result<Value, String> {
    paths::working_copy(root, &[]).await?;
    let mut status = client.command(&["status", "--ignore-externals", "--xml"]);
    status.current_dir(root).args(["--", "."]);
    let (base, working) = compare_sides(
        &client.execute(&mut status, 120).await?,
        path,
        cfg!(windows),
    )?;
    client
        .verify_targets(root, &[path.to_owned()], if base { "diff" } else { "add" })
        .await?;
    let original = if base {
        let mut cat = client.command(&["cat", "--revision", "BASE"]);
        cat.current_dir(root).arg("--").arg(format!("./{path}@"));
        client.execute(&mut cat, 60).await?
    } else {
        String::new()
    };
    let modified = if working {
        crate::sessions::version_control::transport::read_local_file(root, path).await?
    } else {
        String::new()
    };
    Ok(json!({"original":original,"modified":modified}))
}

pub(crate) async fn test_connection(profile: &Value) -> Result<(), String> {
    let client = Client::new(profile)?;
    let mut cmd = client.command(&["info", "--show-item", "kind"]);
    cmd.arg("--")
        .arg(paths::target(client.base.clone(), "", None)?);
    if client.execute(&mut cmd, 30).await?.trim() != "dir" {
        return Err("Choose a repository directory as the SVN connection URL".into());
    }
    Ok(())
}

pub(super) async fn run(
    profile: &Value,
    request: Request,
    copies: &mut Vec<tempfile::TempDir>,
) -> Result<Value, String> {
    use Request::*;
    let client = Client::new(profile)?;
    let (args, seconds): (&[&str], u64) = match &request {
        Open { path, revision } => {
            copies.push(viewer::open(&client, path, *revision).await?);
            return Ok(json!({ "output": "" }));
        }
        Cat { path, .. } if viewer::external_preview(path) => {
            paths::validate_relative(path)?;
            return Ok(json!({ "external": true }));
        }
        Compare { working_copy, path } => return compare(&client, working_copy, path).await,
        List { .. } => (&["list", "--xml"], 60),
        Cat { .. } => (&["cat"], 60),
        Log { .. } => (&["log", "--xml", "--limit", "100"], 60),
        Checkout { .. } => (&["checkout", "--ignore-externals", "--quiet"], 1800),
        Export { .. } => (&["export", "--ignore-externals", "--quiet"], 1800),
        Status { .. } => (&["status", "--ignore-externals", "--xml"], 120),
        Update { .. } => (
            &[
                "update",
                "--ignore-externals",
                "--accept",
                "postpone",
                "--quiet",
            ],
            1800,
        ),
        Diff { .. } => (&["diff", "--internal-diff"], 120),
        Add { .. } => (&["add", "--depth", "empty"], 120),
        Delete { .. } => (&["delete", "--keep-local"], 120),
        Revert { .. } => (&["revert", "--depth", "empty"], 120),
        Commit { .. } => (&["commit", "--depth", "empty"], 1800),
    };
    let mut cmd = client.command(args);
    match &request {
        Compare { .. } | Open { .. } => unreachable!(),
        List { path, revision }
        | Cat { path, revision }
        | Log { path, revision }
        | Checkout { path, revision, .. }
        | Export { path, revision, .. } => {
            cmd.arg("--")
                .arg(paths::target(client.base.clone(), path, *revision)?);
            if let Checkout { destination, .. } | Export { destination, .. } = &request {
                paths::destination(destination, matches!(request, Checkout { .. })).await?;
                cmd.arg(destination);
            }
        }
        Status { working_copy } | Update { working_copy } => {
            client.verify_targets(working_copy, &[], args[0]).await?;
            if matches!(request, Update { .. }) {
                let mut check = client.command(&["status", "--ignore-externals", "--xml"]);
                check.current_dir(working_copy).args(["--", "."]);
                xml::check_update(&client.execute(&mut check, 120).await?)?;
            }
            cmd.current_dir(working_copy).args(["--", "."]);
        }
        Diff {
            working_copy,
            paths,
        }
        | Add {
            working_copy,
            paths,
        }
        | Delete {
            working_copy,
            paths,
        }
        | Revert {
            working_copy,
            paths,
        }
        | Commit {
            working_copy,
            paths,
            ..
        } => {
            client.verify_targets(working_copy, paths, args[0]).await?;
            let message = match &request {
                Commit { message, .. } => Some(message.as_str()),
                _ => None,
            };
            cmd.current_dir(working_copy).args(selected_args(
                paths,
                matches!(request, Diff { .. }),
                message,
            )?);
        }
    }
    let output = client.execute(&mut cmd, seconds).await?;
    match request {
        List { .. } => xml::list(&output),
        Log { .. } => xml::log(&output),
        Status { .. } => xml::status(&output, cfg!(windows)),
        _ => Ok(json!({ "output": output })),
    }
}

#[cfg(test)]
pub(in crate::sessions) mod tests;
