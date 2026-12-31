use super::{transport::Context, Request};
use crate::sessions::svn::client::{
    compare_sides, info_targets, paths::working_copy, selected_args, verify_info, xml,
};
use serde_json::{json, Value};
use std::path::Path;

async fn svn(context: &Context<'_>, command: &[&str], params: &[String]) -> Result<String, String> {
    let mut args = command.to_vec();
    args.extend(["--non-interactive", "--no-auth-cache"]);
    args.extend(params.iter().map(String::as_str));
    context.run("svn", &args).await
}

pub(super) async fn run(context: &Context<'_>, request: Request) -> Result<Value, String> {
    use Request::*;
    let log_limit = match &request {
        Log { limit, skip } => {
            let page_limit = limit.unwrap_or(100).clamp(1, 500);
            let page_skip = skip.unwrap_or(0);
            Some((
                page_limit,
                page_skip,
                page_skip
                    .saturating_add(page_limit)
                    .saturating_add(1)
                    .to_string(),
            ))
        }
        _ => None,
    };
    let log_args = log_limit.as_ref().map(|(_, _, fetch_limit)| {
        vec![
            "log",
            "--xml",
            "--limit",
            fetch_limit.as_str(),
            "-r",
            "HEAD:0",
        ]
    });
    let (command, paths): (&[&str], &[String]) = match &request {
        Compare {
            path,
            staged: false,
        } => (&["cat", "--revision", "BASE"], std::slice::from_ref(path)),
        Status => (&["status", "--ignore-externals", "--xml"], &[]),
        Log { .. } => (log_args.as_deref().unwrap_or(&[]), &[]),
        Diff {
            paths,
            staged: false,
        } => (&["diff", "--internal-diff"], paths),
        Add { paths } => (&["add", "--depth", "empty"], paths),
        Delete { paths } => (&["delete", "--keep-local"], paths),
        Revert { paths } => (&["revert", "--depth", "empty"], paths),
        Commit { paths, .. } => (&["commit", "--depth", "empty"], paths),
        Update => (
            &[
                "update",
                "--ignore-externals",
                "--accept",
                "postpone",
                "--quiet",
            ],
            &[],
        ),
        _ => return Err("Unsupported SVN operation".into()),
    };
    let local = context.target.tab_id.is_none();
    let windows_paths = local && cfg!(windows);
    if local {
        working_copy(Path::new(&context.target.working_copy), paths).await?;
    }
    let sides = if let Compare { path, .. } = &request {
        let status = svn(context, &["status", "--ignore-externals", "--xml"], &[]).await?;
        Some(compare_sides(&status, path, windows_paths)?)
    } else {
        None
    };
    let action = if matches!(sides, Some((false, _))) {
        "add"
    } else {
        command[0]
    };
    let targets = info_targets(paths, action)?;
    let info = svn(context, &["info", "--xml", "--depth", "empty"], &targets).await?;
    verify_info(&info, action, None)?;
    if let Some((base, working)) = sides {
        let original = if base {
            let contents = svn(context, command, &selected_args(paths, false, None)?).await?;
            if contents.contains('\0') {
                return Err("Cannot compare a binary SVN file".into());
            }
            contents
        } else {
            String::new()
        };
        let modified = if working {
            context.read_file(&paths[0]).await?
        } else {
            String::new()
        };
        return Ok(json!({"original":original,"modified":modified}));
    }
    if matches!(request, Update) {
        let check = svn(context, &["status", "--ignore-externals", "--xml"], &[]).await?;
        xml::check_update(&check)?;
    }
    let message = match &request {
        Commit { message, .. } => Some(message.as_str()),
        _ => None,
    };
    let targets = selected_args(paths, matches!(request, Diff { .. }), message)?;
    let out = svn(context, command, &targets).await?;
    match request {
        Status => xml::status(&out, windows_paths),
        Log { .. } => {
            let (page_limit, page_skip, _) = log_limit.unwrap_or((100, 0, String::new()));
            let result = xml::log(&out)?;
            let mut logs: Vec<Value> = result["logs"]
                .as_array()
                .map(|items| items.iter().skip(page_skip).cloned().collect())
                .unwrap_or_default();
            let has_more = logs.len() > page_limit;
            logs.truncate(page_limit);
            for log in &mut logs {
                log["revision"] = Value::String(log["revision"].to_string());
            }
            Ok(json!({ "logs": logs, "hasMore": has_more }))
        }
        _ => Ok(json!({ "output": out })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use crate::sessions::version_control::{execute, Kind, Target};
    use std::fs;

    #[tokio::test]
    async fn svn_working_copy_needs_no_saved_connection() {
        let Some(temp) = crate::sessions::svn::client::tests::repository() else {
            return;
        };
        let app = AppHandle::from_web(StandaloneRuntime::new(
            temp.0.clone(),
            temp.0.clone(),
            temp.0.clone(),
        ));
        let path = temp.0.join("wc");
        let url = url::Url::from_file_path(temp.0.join("repo")).unwrap();
        assert!(
            std::process::Command::new(crate::sessions::svn::executable().unwrap())
                .args(["checkout", "--non-interactive", "--quiet", url.as_str()])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let located = execute(
            &app,
            Target {
                working_copy: path.display().to_string(),
                tab_id: None,
                expected_session_revision: None,
            },
            Kind::Detect,
            Request::Locate,
        )
        .await
        .unwrap();
        assert_eq!(located["kind"], "svn");
        let act = |request| {
            execute(
                &app,
                Target {
                    working_copy: located["workingCopy"].as_str().unwrap().to_owned(),
                    tab_id: None,
                    expected_session_revision: None,
                },
                Kind::Svn,
                request,
            )
        };
        let file = "demo@3.txt";
        let paths = vec![file.to_string()];
        fs::write(path.join(file), "new\n").unwrap();
        let compare = || {
            act(Request::Compare {
                path: file.into(),
                staged: false,
            })
        };
        assert_eq!(
            compare().await.unwrap(),
            json!({"original":"","modified":"new\n"})
        );
        assert_eq!(
            act(Request::Status).await.unwrap()["changes"][0]["status"],
            "unversioned"
        );
        act(Request::Add {
            paths: paths.clone(),
        })
        .await
        .unwrap();
        assert_eq!(
            compare().await.unwrap(),
            json!({"original":"","modified":"new\n"})
        );
        act(Request::Commit {
            paths: paths.clone(),
            message: "add text".into(),
        })
        .await
        .unwrap();
        assert_eq!(
            act(Request::Log {
                limit: None,
                skip: None,
            })
            .await
            .unwrap()["logs"][0]["revision"],
            "1"
        );
        fs::write(path.join(file), "changed\n").unwrap();
        assert_eq!(
            compare().await.unwrap(),
            json!({"original":"new\n","modified":"changed\n"})
        );
        let diff = act(Request::Diff {
            paths: paths.clone(),
            staged: false,
        })
        .await
        .unwrap();
        assert!(diff["output"].as_str().unwrap().contains("+changed"));
        act(Request::Revert {
            paths: paths.clone(),
        })
        .await
        .unwrap();
        act(Request::Update).await.unwrap();
        assert!(act(Request::Delete {
            paths: vec!["../repo".into()]
        })
        .await
        .is_err());
        act(Request::Delete { paths }).await.unwrap();
        assert_eq!(
            act(Request::Status).await.unwrap()["changes"][0]["status"],
            "deleted"
        );
        assert_eq!(
            compare().await.unwrap(),
            json!({"original":"new\n","modified":""})
        );
        assert_eq!(fs::read_to_string(path.join(file)).unwrap(), "new\n");
    }
}
