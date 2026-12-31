use super::{transport::Context, Request};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
struct Change<'a> {
    path: &'a str,
    #[serde(skip)]
    tracked: Option<&'a str>,
    status: &'static str,
    conflicted: bool,
    staged: bool,
    #[serde(rename = "stagedStatus", skip_serializing_if = "Option::is_none")]
    staged_status: Option<&'static str>,
    unstaged: bool,
}

struct Status<'a> {
    branch: &'a str,
    upstream: Option<&'a str>,
    initial: bool,
    changes: BTreeMap<&'a str, Change<'a>>,
}

fn parse_status(output: &str) -> Result<Status<'_>, String> {
    let invalid = "Invalid Git porcelain status";
    let label = |code| match code {
        b'A' => "added",
        b'D' => "deleted",
        b'?' => "unversioned",
        _ => "modified",
    };
    let mut state = Status {
        branch: "",
        initial: false,
        upstream: None,
        changes: BTreeMap::new(),
    };
    // Porcelain v2 with -z preserves tabs, newlines, spaces and unquoted UTF-8 names.
    for record in output.split_terminator('\0') {
        if let Some(header) = record.strip_prefix("# ") {
            if let Some(branch) = header.strip_prefix("branch.head ") {
                state.branch = branch;
            }
            if let Some(upstream) = header.strip_prefix("branch.upstream ") {
                state.upstream = Some(upstream);
            }
            state.initial |= header == "branch.oid (initial)";
            continue;
        }
        let (xy, path) = if let Some(name) = record.strip_prefix("? ") {
            (b".?".as_slice(), name)
        } else {
            let fields = match record.as_bytes().first() {
                Some(b'1') => 9,
                Some(b'u') => 11,
                _ => return Err(invalid.into()),
            };
            let mut parts = record.splitn(fields, ' ');
            let xy = parts.nth(1).filter(|s| s.len() == 2).ok_or(invalid)?;
            (xy.as_bytes(), parts.nth(fields - 3).ok_or(invalid)?)
        };
        if path.is_empty() {
            return Err(invalid.into());
        }
        let conflicted = record.starts_with("u ");
        let staged = !conflicted && xy[0] != b'.';
        let unstaged = xy[1] != b'.';
        let status = if conflicted {
            "conflicted"
        } else {
            label(if unstaged { xy[1] } else { xy[0] })
        };
        // A staged deletion may coexist with a new untracked file at the same path.
        let change = state.changes.entry(path).or_insert(Change {
            path,
            tracked: None,
            status,
            conflicted,
            staged,
            staged_status: None,
            unstaged,
        });
        if record.starts_with("1 ") {
            change.tracked = Some(record);
        }
        if staged {
            change.staged = true;
            change.staged_status = Some(label(xy[0]));
        }
        if unstaged {
            change.unstaged = true;
            change.status = status;
        }
    }
    if state.branch.is_empty() || (!output.is_empty() && !output.ends_with('\0')) {
        return Err(invalid.into());
    }
    Ok(state)
}

fn parse_refs(decorate: &str) -> Vec<Value> {
    let mut refs = Vec::new();
    for raw in decorate.split(", ") {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        if let Some(name) = entry.strip_prefix("HEAD -> refs/heads/") {
            if !name.is_empty() {
                refs.push(json!({ "kind": "head", "name": name }));
            }
        } else if entry == "HEAD" {
            refs.push(json!({ "kind": "head", "name": "HEAD" }));
        } else if let Some(name) = entry.strip_prefix("refs/heads/") {
            if !name.is_empty() {
                refs.push(json!({ "kind": "branch", "name": name }));
            }
        } else if let Some(name) = entry
            .strip_prefix("tag: refs/tags/")
            .or_else(|| entry.strip_prefix("refs/tags/"))
        {
            if !name.is_empty() {
                refs.push(json!({ "kind": "tag", "name": name }));
            }
        } else if let Some(rest) = entry.strip_prefix("refs/remotes/") {
            let target = rest.split(" -> ").next().unwrap_or(rest);
            if let Some((remote, branch)) = target.split_once('/') {
                if !remote.is_empty() && !branch.is_empty() && branch != "HEAD" {
                    refs.push(json!({ "kind": "remote", "remote": remote, "name": branch }));
                }
            }
        }
    }
    refs
}

fn parse_log_entries(output: &str) -> Result<Vec<Value>, String> {
    let invalid = "Invalid Git history";
    let mut fields = output.split_terminator('\0');
    let mut logs = Vec::new();
    while let Some(hash) = fields.next() {
        let revision = fields.next().ok_or(invalid)?;
        let parents_raw = fields.next().ok_or(invalid)?;
        let decorate = fields.next().ok_or(invalid)?;
        let author = fields.next().ok_or(invalid)?;
        let date = fields.next().ok_or(invalid)?;
        let message = fields.next().ok_or(invalid)?.trim_end();
        let parents: Vec<&str> = parents_raw.split_whitespace().collect();
        let refs = parse_refs(decorate);
        logs.push(json!({
            "hash": hash,
            "revision": revision,
            "parents": parents,
            "refs": refs,
            "author": author,
            "date": date,
            "message": message,
        }));
    }
    Ok(logs)
}

#[cfg(test)]
fn parse_log(output: &str) -> Result<Value, String> {
    Ok(json!({ "logs": parse_log_entries(output)? }))
}

async fn status(context: &Context<'_>) -> Result<String, String> {
    context
        .run(
            "git",
            &[
                "--no-optional-locks",
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-renames",
                "--untracked-files=all",
                "-z",
            ],
        )
        .await
}

async fn blob(context: &Context<'_>, mode: &str, id: &str) -> Result<String, String> {
    if mode == "000000" {
        return Ok(String::new());
    }
    if !matches!(mode, "100644" | "100755")
        || !matches!(id.len(), 40 | 64)
        || !id.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Git comparison requires a regular file".into());
    }
    let text = context
        .run("git", &["--no-replace-objects", "cat-file", "blob", id])
        .await?;
    if text.contains('\0') {
        return Err("Cannot compare a binary Git file".into());
    }
    Ok(text)
}

async fn compare(context: &Context<'_>, path: &str, staged: bool) -> Result<Value, String> {
    validate_path(path)?;
    let raw = status(context).await?;
    let state = parse_status(&raw)?;
    let change = state
        .changes
        .get(path)
        .filter(|item| !item.conflicted && if staged { item.staged } else { item.unstaged })
        .ok_or("Git file is conflicted or the selected change is no longer available")?;
    // Both object IDs come from the same status snapshot, even for a partially staged file.
    let (original, modified) = if let Some(record) = change.tracked {
        let fields: Vec<_> = record.splitn(9, ' ').collect();
        let index = blob(context, fields[4], fields[7]).await?;
        if staged {
            (blob(context, fields[3], fields[6]).await?, index)
        } else if change.status == "deleted" {
            (index, String::new())
        } else {
            (index, context.read_file(path).await?)
        }
    } else {
        (String::new(), context.read_file(path).await?)
    };
    Ok(json!({ "original": original, "modified": modified }))
}

async fn sync(context: &Context<'_>, request: &Request) -> Result<String, String> {
    let raw = status(context).await?;
    let state = parse_status(&raw)?;
    let invalid = "Configure a remote upstream branch before pulling or pushing";
    let upstream = state.upstream.ok_or(invalid)?;
    if let Request::Push {
        branch,
        upstream: confirmed,
    } = request
    {
        if state.branch != branch || upstream != confirmed {
            return Err(
                "Git branch or upstream changed. Review the destination before pushing.".into(),
            );
        }
    }
    let branch = format!("refs/heads/{}", state.branch);
    let refs = context.run("git", &["for-each-ref",
        "--format=%(upstream:remotename)%00%(upstream:remoteref)%00%(upstream:short)%00%(refname)", "--", &branch
    ]).await?;
    let fields: Vec<_> = refs.trim_end_matches(['\r', '\n']).split('\0').collect();
    let [remote, target, name, local] = fields.as_slice() else {
        return Err(invalid.into());
    };
    if remote.is_empty()
        || remote.contains(':')
        || remote.starts_with('-')
        || !target.starts_with("refs/heads/")
        || *name != upstream
        || *local != branch
    {
        return Err(invalid.into());
    }
    if matches!(request, Request::Push { .. }) {
        if *remote == "." {
            return Err("A local tracking branch is not a remote push target".into());
        }
        // An explicit refspec prevents remote.<name>.push from publishing other branches.
        let refspec = format!("{branch}:{target}");
        context
            .run(
                "git",
                &[
                    "push",
                    "--no-force",
                    "--no-follow-tags",
                    "--no-recurse-submodules",
                    "--",
                    remote,
                    &refspec,
                ],
            )
            .await
    } else {
        context
            .run(
                "git",
                &[
                    "pull",
                    "--ff-only",
                    "--no-rebase",
                    "--no-autostash",
                    "--no-recurse-submodules",
                    "--",
                    remote,
                    target,
                ],
            )
            .await
    }
}

pub(super) async fn run(context: &Context<'_>, request: Request) -> Result<Value, String> {
    use Request::*;
    let mut args = vec!["--literal-pathspecs"];
    match &request {
        Status => {
            let raw = status(context).await?;
            let state = parse_status(&raw)?;
            let changes: Vec<_> = state.changes.into_values().collect();
            let mut result = json!({"branch": state.branch, "changes": changes});
            if let Some(upstream) = state.upstream {
                result["upstream"] = upstream.into();
            }
            return Ok(result);
        }
        Log { limit, skip } => {
            if parse_status(&status(context).await?)?.initial {
                return Ok(json!({ "logs": [], "hasMore": false }));
            }
            let page_limit = limit.unwrap_or(200).clamp(1, 500);
            let page_skip = skip.unwrap_or(0);
            let max_count = format!("--max-count={}", page_limit.saturating_add(1));
            let skip_arg = format!("--skip={page_skip}");
            let output = context
                .run(
                    "git",
                    &[
                        "log",
                        &max_count,
                        &skip_arg,
                        "--branches",
                        "--remotes",
                        "--tags",
                        "HEAD",
                        "--date-order",
                        "--encoding=UTF-8",
                        "--no-show-signature",
                        "--no-notes",
                        "--no-color",
                        "--decorate=full",
                        "-z",
                        "--format=%H%x00%h%x00%P%x00%D%x00%an%x00%aI%x00%B",
                        "--",
                    ],
                )
                .await?;
            let mut logs = parse_log_entries(&output)?;
            let has_more = logs.len() > page_limit;
            logs.truncate(page_limit);
            return Ok(json!({ "logs": logs, "hasMore": has_more }));
        }
        Update | Push { .. } => {
            let output = sync(context, &request).await?;
            return Ok(json!({ "output": output }));
        }
        Locate | Delete { .. } => return Err("Unsupported Git operation".into()),
        Compare { path, staged } => return compare(context, path, *staged).await,
        Diff { paths, staged } => {
            args.extend([
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-renames",
            ]);
            if *staged {
                args.push("--cached");
            }
            args.push("--");
            for path in paths {
                validate_path(path)?;
                args.push(path);
            }
        }
        Add { paths } | Unstage { paths } | Revert { paths } | Commit { paths, .. } => {
            if paths.is_empty() {
                return Err("Select at least one Git path".into());
            }
            let raw = status(context).await?;
            let state = parse_status(&raw)?;
            for path in paths {
                validate_path(path)?;
            }
            if let Commit { message, .. } = &request {
                if message.trim().is_empty() || message.contains('\0') {
                    return Err("Enter a Git commit message".into());
                }
                let expected: BTreeSet<_> = paths.iter().map(String::as_str).collect();
                let staged = state
                    .changes
                    .values()
                    .filter(|entry| entry.staged)
                    .map(|entry| entry.path);
                if !staged.eq(expected) || state.changes.values().any(|entry| entry.conflicted) {
                    return Err(
                        "Git index changed or has conflicts. Refresh and review the staged files."
                            .into(),
                    );
                }
                // Passing paths to git commit would commit working files, including unstaged edits.
                args.extend(["commit", "--message", message]);
            } else {
                if matches!(request, Add { .. } | Revert { .. })
                    && paths.iter().any(|path| {
                        state
                            .changes
                            .get(path.as_str())
                            .is_some_and(|entry| entry.status == "deleted")
                    })
                {
                    // A tracked file replaced by a directory appears deleted. Restore would erase its untracked children.
                    let killed = context.run("git", &["ls-files", "--killed", "-z"]).await?;
                    if killed.split_terminator('\0').any(|item| {
                        paths
                            .iter()
                            .any(|path| item == path || inside(item, path) || inside(path, item))
                    }) {
                        return Err("An untracked file or directory blocks this Git operation. Move it aside first.".into());
                    }
                }
                match request {
                    Add { .. } => args.push("add"),
                    Unstage { .. } => args.extend(["reset", "--quiet"]),
                    Revert { .. } => args.extend(["restore", "--worktree"]),
                    _ => unreachable!(),
                }
                args.push("--");
                for path in paths {
                    let valid =
                        state
                            .changes
                            .get(path.as_str())
                            .is_some_and(|entry| match request {
                                Add { .. } => entry.unstaged || entry.conflicted,
                                Unstage { .. } => entry.staged,
                                Revert { .. } => {
                                    entry.unstaged
                                        && !entry.conflicted
                                        && entry.status != "unversioned"
                                }
                                _ => false,
                            });
                    if !valid {
                        return Err("Git changes no longer match this selection. Refresh and review the files.".into());
                    }
                    args.push(path);
                }
            }
        }
    }
    let output = context.run("git", &args).await?;
    Ok(json!({ "output": output }))
}

fn inside(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|suffix| suffix.starts_with('/'))
}

fn validate_path(path: &str) -> Result<(), String> {
    if path.contains(['\0', '\\'])
        || path.split('/').any(|segment| {
            matches!(segment, "" | ".." | ".")
                || segment.eq_ignore_ascii_case(".git")
                || segment.eq_ignore_ascii_case(".svn")
        })
    {
        return Err("Invalid Git path".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
