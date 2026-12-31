mod remote;
mod working_file;

use super::Target;
use crate::{runtime::AppHandle, sessions::file_read::read_bounded};
pub use remote::RemoteCommand;
use std::path::Path;
use std::{env, path::PathBuf, process::Stdio, sync::LazyLock, time::Duration};
use tokio::{process::Command, time::timeout};

const MAX_OUTPUT: usize = 8 * 1024 * 1024;
const MAX_ERROR: usize = 64 * 1024;
const DEADLINE: Duration = Duration::from_secs(120);
const TIMED_OUT: &str =
    "Version control timed out. Check the working copy and repository before retrying.";
const TOO_LARGE: &str =
    "Version control output exceeded the limit. Narrow the selection and refresh.";
// Do not inherit an editor's or parent Git process's choice of repository/index.
// Disable traces before passing commit text to Git.
const REMOVE_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_PREFIX",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_TRACE",
    "GIT_TRACE2",
    "GIT_TRACE2_EVENT",
    "GIT_TRACE2_PERF",
    "GIT_TRACE_SETUP",
    "GIT_TRACE_PERFORMANCE",
    "GIT_TRACE_CURL",
    "GIT_CURL_VERBOSE",
];
const ENV: &[(&str, &str)] = &[
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", "false"),
    ("GCM_INTERACTIVE", "Never"),
    ("SSH_ASKPASS_REQUIRE", "never"),
    ("GIT_SSH_COMMAND", "ssh -o BatchMode=yes"),
    ("SVN_SSH", "ssh -o BatchMode=yes"),
    ("GIT_PAGER", "cat"),
    ("GIT_EDITOR", "false"),
];

pub(super) struct Context<'a> {
    pub app: &'a AppHandle,
    pub target: &'a Target,
}

#[derive(Default)]
struct Output {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    status: Option<u32>,
}

impl Context<'_> {
    pub(super) async fn resolve_locate_dir(&self) -> Result<String, String> {
        super::validate_target(self.target)?;
        match (&self.target.tab_id, &self.target.expected_session_revision) {
            (Some(tab), Some(revision)) => remote::resolve_locate_dir(self, tab, revision).await,
            (None, None) => match tokio::fs::metadata(&self.target.working_copy).await {
                Err(_) => Err(format!(
                    "Directory does not exist or cannot be accessed: {}",
                    self.target.working_copy
                )),
                Ok(meta) if !meta.is_dir() => Err(format!(
                    "Path is not a directory: {}",
                    self.target.working_copy
                )),
                Ok(_) => Ok(self.target.working_copy.clone()),
            },
            _ => Err("Incomplete SSH session identity".into()),
        }
    }

    pub(super) async fn read_file(&self, path: &str) -> Result<String, String> {
        super::validate_target(self.target)?;
        match (&self.target.tab_id, &self.target.expected_session_revision) {
            (Some(tab), Some(revision)) => {
                working_file::validate(path)?;
                let bytes = remote::read_file(self, tab, revision, path).await?;
                working_file::text(bytes)
            }
            (None, None) => read_local_file(Path::new(&self.target.working_copy), path).await,
            _ => Err("Incomplete SSH session identity".into()),
        }
    }

    pub(super) async fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
        super::validate_target(self.target)?;
        if !matches!(program, "git" | "svn") || args.iter().any(|arg| arg.contains('\0')) {
            return Err("Invalid version control command".into());
        }

        let output = match (&self.target.tab_id, &self.target.expected_session_revision) {
            (Some(tab), Some(revision)) => remote::run(self, tab, revision, program, args).await?,
            (None, None) => local(&self.target.working_copy, program, args).await?,
            _ => return Err("Incomplete SSH session identity".into()),
        };
        if output.status != Some(0) {
            return Err(diagnostic(program, args, &output));
        }
        // Never substitute characters in machine-readable status or path data.
        // Some Windows CLI notifications after a successful write use a native code page.
        let verb = args.iter().find(|arg| !arg.starts_with('-')).copied();
        if matches!(
            verb,
            Some(
                "add"
                    | "commit"
                    | "reset"
                    | "restore"
                    | "delete"
                    | "revert"
                    | "update"
                    | "push"
                    | "pull"
            )
        ) {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        String::from_utf8(output.stdout).map_err(|_| format!("{program} returned non-UTF-8 data"))
    }
}

pub(crate) async fn read_local_file(root: &Path, path: &str) -> Result<String, String> {
    working_file::validate(path)?;
    if !root.is_absolute() {
        return Err("The working copy must be an absolute directory".into());
    }
    let root = root.to_owned();
    let path = path.to_owned();
    let bytes = tokio::task::spawn_blocking(move || working_file::read(&root, &path))
        .await
        .map_err(|_| "Failed to read the working copy file")??;
    working_file::text(bytes)
}

fn git_executable() -> Result<PathBuf, String> {
    let mut dirs = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    #[cfg(windows)]
    for root in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .into_iter()
        .filter_map(env::var_os)
    {
        dirs.push(PathBuf::from(root).join("Git").join("cmd"));
    }
    #[cfg(target_os = "macos")]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
    #[cfg(unix)]
    dirs.extend(["/usr/bin", "/usr/local/bin"].map(PathBuf::from));

    let name = if cfg!(windows) { "git.exe" } else { "git" };
    dirs.into_iter()
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| {
            let Ok(metadata) = file.metadata() else {
                return false;
            };
            #[cfg(unix)]
            if std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 == 0 {
                return false;
            }
            metadata.is_file()
        })
        .ok_or_else(|| "Git not found. Install Git and add it to PATH.".into())
}

async fn local(cwd: &str, program: &str, args: &[&str]) -> Result<Output, String> {
    let executable = match program {
        "git" => git_executable()?,
        "svn" => crate::sessions::svn::executable()?,
        _ => return Err("Unsupported version control command".into()),
    };
    let mut command = Command::new(executable);
    command
        .current_dir(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for key in REMOVE_ENV {
        command.env_remove(key);
    }
    command.envs(ENV.iter().copied());
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    #[cfg(target_os = "macos")]
    command.env("LC_ALL", "en_US.UTF-8");
    #[cfg(target_os = "linux")]
    command.env("LC_ALL", "C.UTF-8");

    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start {program}: {e}"))?;
    let mut out = child
        .stdout
        .take()
        .ok_or("Missing version control stdout")?;
    let mut err = child
        .stderr
        .take()
        .ok_or("Missing version control stderr")?;
    let (stdout, stderr, status) = timeout(DEADLINE, async {
        tokio::try_join!(
            async {
                read_bounded(&mut out, MAX_OUTPUT)
                    .await
                    .map_err(|_| TOO_LARGE.to_owned())
            },
            async {
                read_bounded(&mut err, MAX_ERROR)
                    .await
                    .map_err(|_| TOO_LARGE.to_owned())
            },
            async { child.wait().await.map_err(|e| e.to_string()) },
        )
    })
    .await
    .map_err(|_| TIMED_OUT)??;
    Ok(Output {
        stdout,
        stderr,
        status: status.code().map(|code| code as u32),
    })
}

fn diagnostic(program: &str, args: &[&str], output: &Output) -> String {
    static URL: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)\b[a-z][a-z0-9+.\-]*://\S+").expect("URL pattern")
    });
    static SECRET: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)(authorization|password|passphrase|token|secret|api[_-]?key)\s*[:=][^\r\n]*",
        )
        .expect("secret pattern")
    });
    let error = String::from_utf8_lossy(&output.stderr);
    let error = error.trim();
    if error.is_empty() {
        return match output.status {
            Some(123) => "Path is not a directory.".into(),
            Some(124) => "Directory does not exist.".into(),
            Some(125) => "Cannot access directory.".into(),
            Some(127) => format!("{program} not found. Install it on the target and check PATH."),
            Some(code) => format!("{program} exited with status {code}"),
            None => format!(
                "{program} ended without an exit status. Check the repository before retrying."
            ),
        };
    }
    let error = URL.replace_all(error, "[URL]");
    let error = SECRET.replace_all(&error, "$1=[redacted]");
    if let Some(pair) = args.windows(2).find(|p| matches!(p[0], "--message" | "-m")) {
        if pair[1]
            .lines()
            .any(|line| !line.is_empty() && error.contains(line))
        {
            return format!("{program} rejected the commit. Check the message and working copy.");
        }
    }
    error
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(4096)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_hide_urls_tokens_and_commit_messages() {
        let mut output = Output {
            stderr: b"fatal: authentication failed for https://user:password@host/repo\nAuthorization: Basic test".to_vec(),
            status: Some(1),
            ..Default::default()
        };
        let error = diagnostic("git", &["pull"], &output);
        assert!(error.contains("authentication failed"));
        for hidden in ["password", "user", "Basic test"] {
            assert!(!error.contains(hidden));
        }
        output.stderr = b"failed hook: private second line".to_vec();
        let error = diagnostic(
            "git",
            &["commit", "--message", "first\nprivate second line"],
            &output,
        );
        assert!(!error.contains("private second line"));
    }
}
