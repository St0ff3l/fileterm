use super::{
    Context, Output, DEADLINE, ENV, MAX_ERROR, MAX_OUTPUT, REMOVE_ENV, TIMED_OUT, TOO_LARGE,
};
use crate::{
    services::{SessionSnapshot, WorkspaceState},
    sessions::{system_metrics, WorkerCmd},
};
use russh::{
    client::{Handle, Handler},
    ChannelMsg,
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::oneshot, time::timeout};
use tokio_util::sync::CancellationToken;

const UNAVAILABLE: &str = "SSH session unavailable or changed. Reopen the working copy.";
const UNSUPPORTED: &str = "Version control requires a Linux, macOS or FreeBSD SSH server with a POSIX exec channel. Windows SSH servers are not supported.";
// Only this fixed, non-sensitive command is transmitted as an SSH exec request.
// Wait for a binary marker before sending any working paths or commit text to stdin.
const START: &str = r#"/bin/sh -c 'case "$(uname -s)" in Darwin) c="en_US.UTF-8 C.UTF-8 UTF-8 C";; Linux|FreeBSD) c="C.UTF-8 C.utf8 en_US.UTF-8 en_US.utf8 C";; *) exit 126;; esac; a=$(locale -a 2>/dev/null); loc=C; for x in $c; do if [ -n "$a" ]; then ok=0; for y in $a; do [ "$y" = "$x" ] && ok=1 && break; done; [ "$ok" = 1 ] || continue; fi; [ -z "$(LC_ALL=$x /bin/sh -c : 2>&1)" ] && loc=$x && break; done; export LC_ALL=$loc; printf "\000fileterm-vcs\000"; exec /bin/sh -s'"#;
const READY: &[u8] = b"\0fileterm-vcs\0";

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn script(cwd: &str, program: &str, args: &[&str]) -> String {
    // Do not resolve the executable from a relative PATH element inside the working copy.
    let mut script = String::from("set -f\npath=\nIFS=:\nfor dir in $PATH; do case $dir in /*) path=$path$dir:;; esac; done\nunset IFS CDPATH ");
    script.push_str(&REMOVE_ENV.join(" "));
    script.push_str(
        "\nexport PATH=${path}/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin:/opt/local/bin\n",
    );
    for (key, value) in ENV {
        script.push_str(&format!("export {key}={}\n", quote(value)));
    }
    let qcwd = quote(cwd);
    script.push_str(&format!(
        "if [ ! -e {qcwd} ]; then exit 124; fi\nif [ ! -d {qcwd} ]; then exit 123; fi\ncd -- {qcwd} 2>/dev/null || exit 125\nexec {}",
        quote(program)
    ));
    for arg in args {
        script.push(' ');
        script.push_str(&quote(arg));
    }
    script.push_str(" </dev/null\n");
    script
}

// Only the typed VCS transport can construct a command with a script.
pub struct RemoteCommand {
    revision: String,
    script: String,
    cancellation: CancellationToken,
    respond_to: oneshot::Sender<Result<Output, String>>,
}

fn check_session(session: Option<&SessionSnapshot>, revision: &str) -> Result<(), String> {
    let session = session.ok_or(UNAVAILABLE)?;
    if !session.connected
        || session.ssh_connection_id.as_deref() != Some(revision)
        || !session.capabilities.shell_integration
        || session.device_mode.as_deref() == Some("network-device")
    {
        return Err(UNAVAILABLE.into());
    }
    if session
        .system_metrics
        .as_ref()
        .is_some_and(|metrics| metrics["platform"] == "windows")
    {
        return Err(UNSUPPORTED.into());
    }
    Ok(())
}

async fn check(state: &WorkspaceState, tab: &str, revision: &str) -> Result<(), String> {
    if !state.tabs.read().await.iter().any(|t| {
        t.id == tab && t.session_type == "ssh" && t.status.is_connected() && !t.is_background
    }) {
        return Err(UNAVAILABLE.into());
    }
    check_session(state.sessions.read().await.get(tab), revision)
}

pub(super) fn locate_dir_candidates(working_copy: &str, shell_cwd: Option<&str>) -> Vec<String> {
    let mut candidates = crate::sessions::ssh::shell_file_path_candidates(working_copy, shell_cwd);
    if working_copy == "/homes" || working_copy.starts_with("/homes/") {
        let synology_service = format!("/var/services{working_copy}");
        if !candidates.iter().any(|item| item == &synology_service) {
            candidates.push(synology_service);
        }
    }
    candidates
}

pub(super) async fn resolve_locate_dir(
    ctx: &Context<'_>,
    tab: &str,
    revision: &str,
) -> Result<String, String> {
    let state = ctx.app.state::<WorkspaceState>();
    let shell_cwd = state
        .sessions
        .read()
        .await
        .get(tab)
        .and_then(|session| session.shell_cwd.clone());
    let candidates = locate_dir_candidates(&ctx.target.working_copy, shell_cwd.as_deref());
    let mut script = String::from("set -f\nunset CDPATH\nfor dir in");
    for candidate in &candidates {
        script.push(' ');
        script.push_str(&quote(candidate));
    }
    script.push_str(
        "\ndo\n  if [ -d \"$dir\" ] && cd -P -- \"$dir\" 2>/dev/null; then\n    pwd -P\n    exit 0\n  fi\ndone\nexit 124\n",
    );
    let output = send(ctx, tab, revision, script).await?;
    if output.status == Some(0) {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let resolved = stdout.trim_end_matches(['\r', '\n']);
        if !resolved.is_empty()
            && resolved.starts_with('/')
            && !resolved.contains(['\0', '\n', '\r'])
        {
            return Ok(resolved.to_owned());
        }
    }
    Err(format!(
        "Directory does not exist or cannot be accessed: {}",
        ctx.target.working_copy
    ))
}

pub(super) async fn run(
    ctx: &Context<'_>,
    tab: &str,
    revision: &str,
    program: &str,
    args: &[&str],
) -> Result<Output, String> {
    send(
        ctx,
        tab,
        revision,
        script(&ctx.target.working_copy, program, args),
    )
    .await
}

pub(super) async fn read_file(
    ctx: &Context<'_>,
    tab: &str,
    revision: &str,
    path: &str,
) -> Result<Vec<u8>, String> {
    let mut script = format!(
        "set -- {} {}",
        MAX_OUTPUT + 1,
        quote(&ctx.target.working_copy)
    );
    for part in path.split('/') {
        script.push(' ');
        script.push_str(&quote(part));
    }
    // Walk physical directories and compare the opened file descriptor with
    // the entry inspected before opening. BSD stat without a path uses stdin.
    script.push_str(
        r#"
set -ef
export PATH=/usr/bin:/bin
unset CDPATH
limit=$1
[ ! -L "$2" ]
cd -P "$2"
shift 2
base=$(pwd -P)
while [ "$#" -gt 1 ]; do
  [ ! -L "./$1" ]
  cd -P "./$1"
  base=${base%/}/$1
  [ "$(pwd -P)" = "$base" ]
  shift
done
name=./$1
[ ! -L "$name" ] && [ -f "$name" ] || exit 125
case "$(uname -s)" in
  Linux)
    expected=$(stat -c '%d:%i:%h' "$name")
    exec 3< "$name"
    actual=$(stat -Lc '%d:%i:%h' /proc/self/fd/3)
    ;;
  Darwin|FreeBSD)
    expected=$(stat -f '%d:%i:%l' "$name")
    exec 3< "$name"
    actual=$(stat -f '%d:%i:%l' <&3)
    ;;
  *) exit 125 ;;
esac
[ "$actual" = "$expected" ] && [ "${actual##*:}" = 1 ] && [ ! -L "$name" ] || exit 125
exec head -c "$limit" <&3
"#,
    );
    let output = send(ctx, tab, revision, script).await?;
    if output.status != Some(0) {
        return Err(super::working_file::UNSAFE_FILE.into());
    }
    Ok(output.stdout)
}

async fn send(
    ctx: &Context<'_>,
    tab: &str,
    revision: &str,
    script: String,
) -> Result<Output, String> {
    let state = ctx.app.state::<WorkspaceState>();
    let worker = state
        .workers
        .read()
        .await
        .get(tab)
        .cloned()
        .ok_or(UNAVAILABLE)?;
    let cancellation = state
        .worker_controls
        .read()
        .await
        .get(tab)
        .ok_or(UNAVAILABLE)?
        .child_token();
    let _guard = cancellation.clone().drop_guard();
    check(&state, tab, revision).await?;
    let (respond_to, response) = oneshot::channel();
    let command = RemoteCommand {
        revision: revision.to_owned(),
        script,
        cancellation,
        respond_to,
    };
    timeout(DEADLINE, async move {
        worker
            .send(WorkerCmd::VersionControl(command))
            .await
            .map_err(|_| UNAVAILABLE)?;
        response.await.map_err(|_| UNAVAILABLE)?
    })
    .await
    .map_err(|_| TIMED_OUT)?
}

impl RemoteCommand {
    pub(crate) fn reject(self) {
        let _ = self.respond_to.send(Err(UNAVAILABLE.into()));
    }

    pub(crate) async fn dispatch<H: Handler + Send + 'static>(
        self,
        handle: &Arc<Handle<H>>,
        state: &WorkspaceState,
        tab: &str,
        enabled: bool,
    ) {
        if !enabled
            || self.cancellation.is_cancelled()
            || check(state, tab, &self.revision).await.is_err()
        {
            self.reject();
            return;
        }
        let sessions = Arc::clone(&state.sessions);
        let tab = tab.to_owned();
        let handle = Arc::clone(handle);
        tokio::spawn(async move {
            let Self {
                script,
                revision,
                cancellation,
                respond_to,
            } = self;
            let result = async {
                let mut channel = system_metrics::open_background_exec_channel(
                    &handle, START, None, system_metrics::ExecPty::None, Duration::from_secs(15), Some(&cancellation),
                ).await.map_err(|_| UNSUPPORTED)?;
                let result = tokio::select! {
                    biased;
                    _ = cancellation.cancelled() => Err(UNAVAILABLE.to_string()),
                    result = async {
                        timeout(Duration::from_secs(15), expect_ready(&mut channel.reader)).await.map_err(|_| UNSUPPORTED)??;
                        check_session(sessions.read().await.get(&tab), &revision)?;
                        channel.writer.data_bytes(script.into_bytes()).await.map_err(|_| UNAVAILABLE)?;
                        channel.writer.eof().await.map_err(|_| UNAVAILABLE)?;
                        collect(&mut channel.reader).await
                    } => result,
                };
                if result.is_err() {
                    system_metrics::terminate_exec_channel_writer(&channel.writer).await;
                }
                result
            }.await;
            let _ = respond_to.send(result);
        });
    }
}

async fn expect_ready(reader: &mut russh::ChannelReadHalf) -> Result<(), String> {
    let mut banner = Vec::new();
    while let Some(message) = reader.wait().await {
        match message {
            ChannelMsg::Data { data } => {
                if banner.len() + data.len() > MAX_ERROR {
                    break;
                }
                banner.extend_from_slice(&data);
                if banner.ends_with(READY) {
                    return Ok(());
                }
            }
            ChannelMsg::Eof | ChannelMsg::Close | ChannelMsg::ExitStatus { .. } => break,
            _ => {}
        }
    }
    Err(UNSUPPORTED.into())
}

async fn collect(reader: &mut russh::ChannelReadHalf) -> Result<Output, String> {
    let mut output = Output::default();
    while let Some(message) = reader.wait().await {
        let (dest, data, cap) = match message {
            ChannelMsg::Data { data } => (&mut output.stdout, data, MAX_OUTPUT),
            ChannelMsg::ExtendedData { data, .. } => (&mut output.stderr, data, MAX_ERROR),
            ChannelMsg::ExitStatus { exit_status } => {
                output.status = Some(exit_status);
                continue;
            }
            ChannelMsg::Close => break,
            _ => continue,
        };
        if dest.len() + data.len() > cap {
            return Err(TOO_LARGE.into());
        }
        dest.extend_from_slice(&data);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_dir_candidates_maps_synology_homes_paths() {
        let with_cwd = locate_dir_candidates("/homes/Stoffel", Some("/volume1/homes/Stoffel"));
        assert_eq!(with_cwd[0], "/homes/Stoffel");
        assert!(with_cwd.iter().any(|p| p == "/volume1/homes/Stoffel"));
        assert!(with_cwd.iter().any(|p| p == "/var/services/homes/Stoffel"));

        let without_cwd = locate_dir_candidates("/homes/Stoffel", None);
        assert_eq!(
            without_cwd,
            vec!["/homes/Stoffel", "/var/services/homes/Stoffel"]
        );

        let ordinary = locate_dir_candidates("/srv/app", Some("/home/user"));
        assert_eq!(ordinary, vec!["/srv/app"]);
    }

    #[cfg(unix)]
    #[test]
    fn start_command_emits_ready_marker_without_locale_stderr() {
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", START])
            .env("LC_ALL", "C")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run START command");
        assert!(output.status.success(), "status={:?}", output.status);
        assert!(output.stdout.ends_with(READY), "stdout={:?}", output.stdout);
        assert!(
            output.stderr.is_empty(),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
