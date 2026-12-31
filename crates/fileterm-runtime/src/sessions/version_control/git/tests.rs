use super::*;
use crate::runtime::{AppHandle, StandaloneRuntime};
use crate::sessions::version_control::{execute, Kind, Target};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn status_keeps_each_side_of_the_index_and_detects_conflicts() {
    let data = concat!(
        "# branch.oid 01234\0# branch.head release/main\0# branch.upstream origin/main\0",
        "1 AM N... 0 0 0 0 0 源 #1\nfile\0",
        "1 D. N... 0 0 0 0 0 replaced\0? replaced\0",
        "u UU N... 0 0 0 0 0 0 0 conflict\0"
    );
    let status = parse_status(data).unwrap();
    assert_eq!(status.branch, "release/main");
    assert_eq!(status.upstream, Some("origin/main"));
    let partial = &status.changes["源 #1\nfile"];
    assert_eq!(partial.staged_status, Some("added"));
    assert_eq!(partial.status, "modified");
    let deleted = &status.changes["replaced"];
    assert!(deleted.staged && deleted.unstaged);
    assert_eq!(deleted.staged_status, Some("deleted"));
    assert_eq!(deleted.status, "unversioned");
    assert!(status.changes["conflict"].conflicted);
    assert!(parse_status(&data[..data.len() - 1]).is_err());
    assert!(parse_log("unexpected").is_err());
    for path in [
        ".",
        "../secret",
        "/file",
        "a/.git/index",
        "a/../other",
        "\\share",
    ] {
        assert!(validate_path(path).is_err());
    }
}

#[test]
fn parse_log_extracts_hashes_parents_and_decorated_refs() {
    let raw = concat!(
        "aaaa1111\0aaaa111\0bbbb2222 cccc3333\0HEAD -> refs/heads/feat/svn-connections, refs/heads/main, refs/remotes/origin/main, refs/remotes/origin/HEAD, refs/remotes/origin/feat/migrate-to-gpui, tag: refs/tags/v2.3.6-beta.3\0Alice\02026-12-29T16:01:00+08:00\0Merge PR #1\n\nBody line\0",
        "bbbb2222\0bbbb222\0\0HEAD\0Bob\02026-12-28T10:00:00+08:00\0Initial commit\0",
    );
    let parsed = parse_log(raw).unwrap();
    let logs = parsed["logs"].as_array().unwrap();
    assert_eq!(logs.len(), 2);
    assert_eq!(logs[0]["hash"], "aaaa1111");
    assert_eq!(logs[0]["revision"], "aaaa111");
    assert_eq!(logs[0]["parents"], json!(["bbbb2222", "cccc3333"]));
    assert_eq!(logs[0]["message"], "Merge PR #1\n\nBody line");
    assert_eq!(
        logs[0]["refs"],
        json!([
            { "kind": "head", "name": "feat/svn-connections" },
            { "kind": "branch", "name": "main" },
            { "kind": "remote", "remote": "origin", "name": "main" },
            { "kind": "remote", "remote": "origin", "name": "feat/migrate-to-gpui" },
            { "kind": "tag", "name": "v2.3.6-beta.3" }
        ])
    );
    assert_eq!(logs[1]["parents"], json!([]));
    assert_eq!(logs[1]["refs"], json!([{ "kind": "head", "name": "HEAD" }]));
    assert!(parse_log("aaaa1111\0aaaa111\0\0\0Alice\0").is_err());
}

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[tokio::test]
async fn git_workflow_commits_just_the_index_and_syncs_only_the_configured_upstream() {
    let temp = Fixture(std::env::temp_dir().join(format!("fileterm-git-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&temp.0).unwrap();
    let root = temp.0.join("local work");
    let remote = temp.0.join("origin");
    let peer = temp.0.join("peer");
    git(&temp.0, &["init", "--bare", "origin"]);
    git(&temp.0, &["init", "local work"]);
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/work"]);
    for (key, val) in [
        ("user.name", "Tester"),
        ("user.email", "test@example.invalid"),
        ("core.autocrlf", "false"),
        ("commit.gpgsign", "false"),
    ] {
        git(&root, &["config", key, val]);
    }
    let app = AppHandle::from_web(StandaloneRuntime::new(
        temp.0.clone(),
        temp.0.clone(),
        temp.0.clone(),
    ));
    let located = execute(
        &app,
        Target {
            working_copy: root.display().to_string(),
            tab_id: None,
            expected_session_revision: None,
        },
        Kind::Detect,
        Request::Locate,
    )
    .await
    .unwrap();
    assert_eq!(located["kind"], "git");
    let act = |request| {
        execute(
            &app,
            Target {
                working_copy: located["workingCopy"].as_str().unwrap().to_owned(),
                tab_id: None,
                expected_session_revision: None,
            },
            Kind::Git,
            request,
        )
    };
    assert_eq!(
        act(Request::Log {
            limit: None,
            skip: None,
        })
        .await
        .unwrap()["logs"],
        json!([])
    );
    let push = |branch: &str, upstream: &str| Request::Push {
        branch: branch.to_owned(),
        upstream: upstream.to_owned(),
    };
    assert!(act(push("work", "origin/review")).await.is_err());
    let name = "-中文 [a] ' file.txt";
    let other = "-中文 a ' file.txt";
    let compare = |path: &str, staged| {
        act(Request::Compare {
            path: path.to_owned(),
            staged,
        })
    };
    let paths = vec![name.to_owned()];
    let extra = vec![other.to_owned()];
    fs::write(root.join(name), "only staged\n").unwrap();
    fs::write(root.join(other), "keep\n").unwrap();
    assert_eq!(
        compare(name, false).await.unwrap(),
        json!({"original":"","modified":"only staged\n"})
    );
    assert!(compare(".git/config", false).await.is_err());
    assert!(compare("../origin/HEAD", false).await.is_err());
    act(Request::Add {
        paths: paths.clone(),
    })
    .await
    .unwrap();
    act(Request::Unstage {
        paths: paths.clone(),
    })
    .await
    .unwrap();
    assert_eq!(git(&root, &["ls-files"]), "");
    act(Request::Add {
        paths: paths.clone(),
    })
    .await
    .unwrap();
    fs::write(root.join(name), "unsaved change\n").unwrap();
    let changes = act(Request::Status).await.unwrap();
    assert_eq!(changes["changes"][0]["stagedStatus"], "added");
    assert_eq!(changes["changes"][0]["status"], "modified");
    assert_eq!(changes["changes"][1]["staged"], false);
    assert_eq!(
        compare(name, true).await.unwrap(),
        json!({"original":"","modified":"only staged\n"})
    );
    assert_eq!(
        compare(name, false).await.unwrap(),
        json!({"original":"only staged\n","modified":"unsaved change\n"})
    );
    for (staged, text) in [(true, "+only staged"), (false, "+unsaved change")] {
        let out = act(Request::Diff {
            paths: paths.clone(),
            staged,
        })
        .await
        .unwrap();
        assert!(out["output"].as_str().unwrap().contains(text));
    }
    let commit = || Request::Commit {
        paths: paths.clone(),
        message: "subject\n\ncafé".into(),
    };
    act(Request::Add {
        paths: extra.clone(),
    })
    .await
    .unwrap();
    assert!(act(commit()).await.is_err());
    act(Request::Unstage {
        paths: extra.clone(),
    })
    .await
    .unwrap();
    act(commit()).await.unwrap();
    // A user's console preference must not change machine-readable log fields.
    git(&root, &["config", "i18n.logOutputEncoding", "ISO-8859-1"]);
    assert_eq!(
        git(&root, &["show", &format!("HEAD:{name}")]),
        "only staged\n"
    );
    assert_eq!(
        act(Request::Log {
            limit: None,
            skip: None,
        })
        .await
        .unwrap()["logs"][0]["message"],
        "subject\n\ncafé"
    );
    git(&root, &["config", "--unset", "i18n.logOutputEncoding"]);
    assert_eq!(
        fs::read_to_string(root.join(name)).unwrap(),
        "unsaved change\n"
    );
    assert!(act(Request::Revert { paths: extra }).await.is_err());
    act(Request::Revert { paths }).await.unwrap();
    assert_eq!(
        fs::read_to_string(root.join(name)).unwrap(),
        "only staged\n"
    );
    assert_eq!(fs::read_to_string(root.join(other)).unwrap(), "keep\n");

    git(
        &root,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&root, &["push", "-u", "origin", "work:review"]);
    git(&root, &["branch", "private"]);
    git(
        &root,
        &[
            "config",
            "remote.origin.push",
            "refs/heads/private:refs/heads/unwanted",
        ],
    );
    assert_eq!(
        act(Request::Status).await.unwrap()["upstream"],
        "origin/review"
    );
    git(&root, &["commit", "--allow-empty", "-m", "publish"]);
    assert!(act(push("stale", "origin/review")).await.is_err());
    assert!(act(push("work", "origin/other")).await.is_err());
    act(push("work", "origin/review")).await.unwrap();
    assert_eq!(
        git(&remote, &["branch", "--format=%(refname:short)"]),
        "review\n"
    );
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "review"]),
        "publish\n"
    );
    git(&temp.0, &["clone", "-b", "review", "origin", "peer"]);
    git(&peer, &["commit", "--allow-empty", "-m", "receive"]);
    git(&peer, &["push", "origin", "review"]);
    act(Request::Update).await.unwrap();
    assert_eq!(git(&root, &["log", "-1", "--format=%s"]), "receive\n");
    git(&root, &["commit", "--allow-empty", "-m", "diverge"]);
    git(&peer, &["commit", "--allow-empty", "-m", "other"]);
    git(&peer, &["push", "origin", "review"]);
    assert!(act(Request::Update).await.is_err());
    assert_eq!(git(&root, &["log", "-1", "--format=%s"]), "diverge\n");
    git(&root, &["branch", "--set-upstream-to=private"]);
    assert!(act(push("work", "private")).await.is_err());

    fs::rename(root.join(name), root.join("backup")).unwrap();
    assert_eq!(
        compare(name, false).await.unwrap(),
        json!({"original":"only staged\n","modified":""})
    );
    fs::write(root.join(name), "new staged\n").unwrap();
    act(Request::Add {
        paths: vec![name.into()],
    })
    .await
    .unwrap();
    fs::write(root.join(name), "worktree\n").unwrap();
    assert_eq!(
        compare(name, true).await.unwrap(),
        json!({"original":"only staged\n","modified":"new staged\n"})
    );
    assert_eq!(
        compare(name, false).await.unwrap(),
        json!({"original":"new staged\n","modified":"worktree\n"})
    );
    git(
        &root,
        &["--literal-pathspecs", "rm", "--cached", "-f", "--", name],
    );
    assert_eq!(
        compare(name, true).await.unwrap(),
        json!({"original":"only staged\n","modified":""})
    );
    assert_eq!(
        compare(name, false).await.unwrap(),
        json!({"original":"","modified":"worktree\n"})
    );
    act(Request::Unstage {
        paths: vec![name.into()],
    })
    .await
    .unwrap();
    fs::write(root.join(name), [0, 64]).unwrap();
    assert!(compare(name, false).await.is_err());
    act(Request::Add {
        paths: vec![name.into()],
    })
    .await
    .unwrap();
    assert!(compare(name, true).await.is_err());
    act(Request::Unstage {
        paths: vec![name.into()],
    })
    .await
    .unwrap();
    fs::write(root.join(name), [255]).unwrap();
    assert!(compare(name, false).await.is_err());
    fs::remove_file(root.join(name)).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join(other), root.join(name)).unwrap();
        assert!(compare(name, false).await.is_err());
        fs::remove_file(root.join(name)).unwrap();
    }
    fs::create_dir(root.join(name)).unwrap();
    let untracked = root.join(name).join("precious");
    fs::write(&untracked, "keep").unwrap();
    let paths = vec![name.to_owned()];
    assert!(act(Request::Add {
        paths: paths.clone()
    })
    .await
    .is_err());
    assert!(act(Request::Revert { paths }).await.is_err());
    assert_eq!(fs::read_to_string(untracked).unwrap(), "keep");
}

#[tokio::test]
async fn git_log_paginates_with_limit_skip_and_has_more() {
    let temp =
        Fixture(std::env::temp_dir().join(format!("fileterm-git-page-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&temp.0).unwrap();
    git(&temp.0, &["init"]);
    git(&temp.0, &["config", "user.name", "Tester"]);
    git(&temp.0, &["config", "user.email", "test@example.invalid"]);
    git(&temp.0, &["config", "commit.gpgsign", "false"]);
    for n in 1..=3 {
        git(
            &temp.0,
            &["commit", "--allow-empty", "-m", &format!("c{n}")],
        );
    }
    let app = AppHandle::from_web(StandaloneRuntime::new(
        temp.0.clone(),
        temp.0.clone(),
        temp.0.clone(),
    ));
    let located = execute(
        &app,
        Target {
            working_copy: temp.0.display().to_string(),
            tab_id: None,
            expected_session_revision: None,
        },
        Kind::Detect,
        Request::Locate,
    )
    .await
    .unwrap();
    let target = Target {
        working_copy: located["workingCopy"].as_str().unwrap().to_owned(),
        tab_id: None,
        expected_session_revision: None,
    };
    let page1 = execute(
        &app,
        target.clone(),
        Kind::Git,
        Request::Log {
            limit: Some(2),
            skip: Some(0),
        },
    )
    .await
    .unwrap();
    assert_eq!(page1["hasMore"], true);
    let logs1 = page1["logs"].as_array().unwrap();
    assert_eq!(logs1.len(), 2);
    assert_eq!(logs1[0]["message"], "c3");
    assert_eq!(logs1[1]["message"], "c2");

    let page2 = execute(
        &app,
        target,
        Kind::Git,
        Request::Log {
            limit: Some(2),
            skip: Some(2),
        },
    )
    .await
    .unwrap();
    assert_eq!(page2["hasMore"], false);
    let logs2 = page2["logs"].as_array().unwrap();
    assert_eq!(logs2.len(), 1);
    assert_eq!(logs2[0]["message"], "c1");
}
