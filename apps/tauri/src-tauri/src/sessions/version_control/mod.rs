mod git;
mod svn;
pub(crate) mod transport;

use crate::runtime::AppHandle;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use transport::Context;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Target {
    working_copy: String,
    tab_id: Option<String>,
    expected_session_revision: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    Detect,
    Git,
    Svn,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Request {
    Locate,
    Status,
    Log {
        #[serde(default)]
        limit: Option<usize>,
        #[serde(default)]
        skip: Option<usize>,
    },
    Compare {
        path: String,
        #[serde(default)]
        staged: bool,
    },
    Diff {
        paths: Vec<String>,
        #[serde(default)]
        staged: bool,
    },
    Add {
        paths: Vec<String>,
    },
    Unstage {
        paths: Vec<String>,
    },
    Revert {
        paths: Vec<String>,
    },
    Delete {
        paths: Vec<String>,
    },
    Update,
    Commit {
        paths: Vec<String>,
        message: String,
    },
    Push {
        branch: String,
        upstream: String,
    },
}

fn validate_target(target: &Target) -> Result<(), String> {
    let path = &target.working_copy;
    let valid = match (&target.tab_id, &target.expected_session_revision) {
        (None, None) => std::path::Path::new(path).is_absolute(),
        (Some(id), Some(rev)) => !id.is_empty() && !rev.is_empty() && path.starts_with('/'),
        _ => false,
    };
    if !valid || path.contains(['\0', '\n', '\r']) {
        return Err("Invalid version control target or absolute directory".into());
    }
    Ok(())
}

async fn root(ctx: &Context<'_>, kind: Kind) -> Result<String, String> {
    let output = match kind {
        Kind::Git => ctx.run("git", &["rev-parse", "--show-toplevel"]).await?,
        Kind::Svn => {
            // SVN XML is UTF-8, independent of the Windows console code page.
            let info = ctx
                .run(
                    "svn",
                    &[
                        "info",
                        "--non-interactive",
                        "--xml",
                        "--depth",
                        "empty",
                        "--",
                        ".",
                    ],
                )
                .await?;
            return crate::sessions::svn::client::xml::working_copy_root(&info);
        }
        Kind::Detect => return Err("Select Git or SVN first".into()),
    };
    let path = output.trim_end_matches(['\r', '\n']);
    if path.is_empty() || path.contains(['\r', '\n', '\0']) {
        return Err("Invalid working copy root".into());
    }
    Ok(path.to_owned())
}

fn is_cli_missing(message: &str) -> bool {
    message.to_ascii_lowercase().contains("not found")
}

fn is_not_repo(kind: Kind, message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    match kind {
        Kind::Git => lower.contains("not a git repository"),
        Kind::Svn => lower.contains("e155007") || lower.contains("is not a working copy"),
        Kind::Detect => false,
    }
}

fn format_detect_error(git: &str, svn: &str) -> String {
    let git_missing = is_cli_missing(git);
    let svn_missing = is_cli_missing(svn);
    if git_missing && svn_missing {
        return "Neither Git nor SVN was found. Install Git or SVN on the target and check PATH."
            .into();
    }
    let git_trivial = git_missing || is_not_repo(Kind::Git, git);
    let svn_trivial = svn_missing || is_not_repo(Kind::Svn, svn);
    if git_trivial && svn_trivial {
        return "No Git repository or SVN working copy found in this directory.".into();
    }
    if !git_trivial && svn_trivial {
        return git.to_owned();
    }
    if git_trivial && !svn_trivial {
        return svn.to_owned();
    }
    format!("Git: {git}\nSVN: {svn}")
}

pub(crate) async fn execute(
    app: &AppHandle,
    target: Target,
    kind: Kind,
    request: Request,
) -> Result<Value, String> {
    validate_target(&target)?;
    let ctx = Context {
        app,
        target: &target,
    };
    if matches!(request, Request::Locate) {
        let resolved_dir = ctx.resolve_locate_dir().await?;
        let resolved_target = Target {
            working_copy: resolved_dir,
            tab_id: target.tab_id.clone(),
            expected_session_revision: target.expected_session_revision.clone(),
        };
        let locate_ctx = Context {
            app,
            target: &resolved_target,
        };
        let (kind, path) = if kind == Kind::Detect {
            // A working copy may itself live under another repository.
            match (
                root(&locate_ctx, Kind::Git).await,
                root(&locate_ctx, Kind::Svn).await,
            ) {
                (Ok(git), Ok(svn)) if svn.len() > git.len() => (Kind::Svn, svn),
                (Ok(git), _) => (Kind::Git, git),
                (_, Ok(svn)) => (Kind::Svn, svn),
                (Err(git), Err(svn)) => return Err(format_detect_error(&git, &svn)),
            }
        } else {
            (kind, root(&locate_ctx, kind).await?)
        };
        return Ok(json!({"kind": kind, "workingCopy": path}));
    }

    // A removed .git/.svn must never redirect the operation to an enclosing repository.
    if root(&ctx, kind).await? != target.working_copy {
        return Err("Working copy root changed. Reopen the directory.".into());
    }
    match kind {
        Kind::Git => git::run(&ctx, request).await,
        Kind::Svn => svn::run(&ctx, request).await,
        Kind::Detect => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_target_requires_both_identity_fields_and_an_absolute_path() {
        let mut target = Target {
            working_copy: "/work".into(),
            tab_id: Some("ssh".into()),
            expected_session_revision: None,
        };
        assert!(validate_target(&target).is_err());
        target.expected_session_revision = Some("1".into());
        assert!(validate_target(&target).is_ok());
        target.working_copy = "../other".into();
        assert!(validate_target(&target).is_err());
        target.tab_id = None;
        target.working_copy = std::env::temp_dir().display().to_string();
        assert!(validate_target(&target).is_err());
        target.expected_session_revision = None;
        assert!(validate_target(&target).is_ok());
    }

    #[test]
    fn request_does_not_accept_extra_arguments() {
        assert!(serde_json::from_value::<Request>(
            json!({"action":"add","paths":["a"],"args":["--all"]})
        )
        .is_err());
        assert!(serde_json::from_value::<Request>(json!({"action":"diff","paths":[]})).is_ok());
        assert!(serde_json::from_value::<Request>(json!({"action":"log"})).is_ok());
        assert!(
            serde_json::from_value::<Request>(json!({"action":"log","limit":50,"skip":20})).is_ok()
        );
        assert!(
            serde_json::from_value::<Request>(json!({"action":"log","limit":50,"extra":true}))
                .is_err()
        );
    }

    #[test]
    fn detect_error_summarizes_missing_tools_and_non_repositories() {
        assert_eq!(
            format_detect_error(
                "git not found. Install it on the target and check PATH.",
                "svn not found. Install it on the target and check PATH."
            ),
            "Neither Git nor SVN was found. Install Git or SVN on the target and check PATH."
        );
        assert_eq!(
            format_detect_error(
                "fatal: not a git repository (or any of the parent directories): .git",
                "svn: E155007: '/Users/demo' is not a working copy"
            ),
            "No Git repository or SVN working copy found in this directory."
        );
        assert_eq!(
            format_detect_error(
                "fatal: not a git repository",
                "svn not found. Install it on the target and check PATH."
            ),
            "No Git repository or SVN working copy found in this directory."
        );
        assert_eq!(
            format_detect_error(
                "fatal: detected dubious ownership in repository",
                "svn: E155007: '/repo' is not a working copy"
            ),
            "fatal: detected dubious ownership in repository"
        );
        assert_eq!(
            format_detect_error(
                "fatal: not a git repository",
                "svn: E155036: working copy is too old"
            ),
            "svn: E155036: working copy is too old"
        );
    }
}
