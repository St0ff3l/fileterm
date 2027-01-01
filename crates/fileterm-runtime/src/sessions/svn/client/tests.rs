use super::*;
use std::fs;

pub(super) async fn run(profile: &Value, request: Request) -> Result<Value, String> {
    super::run(profile, request, &mut Vec::new()).await
}

#[test]
fn requests_and_targets_are_scoped_to_a_single_repository() {
    let base = parse_svn_url("https://example.org/repo/").unwrap();
    for path in [
        "../a",
        ".",
        "a//b",
        "a/../b",
        "/etc",
        "a\\b",
        "^/a",
        "a/.svn/wc.db",
    ] {
        assert!(paths::target(base.clone(), path, None).is_err(), "{path}");
    }
    assert_eq!(
        paths::target(base.clone(), "-x @1/%2F#?", Some(4)).unwrap(),
        "https://example.org/repo/-x%20@1/%252F%23%3F@4"
    );
    assert!(paths::ensure_belongs_to(&base, "https://example.org/repo/sub").is_ok());
    for other in [
        "https://example.org/repo2",
        "https://elsewhere.org/repo",
        "http://example.org/repo",
    ] {
        assert!(paths::ensure_belongs_to(&base, other).is_err());
    }
    for request in [
        json!({"action":"checkout", "path":""}),
        json!({"action":"commit", "workingCopy":"a", "message":"no selection"}),
        json!({"action":"list", "path":"", "args":["--trust-server-cert"]}),
        json!({"action":"cleanup", "workingCopy":"a"}),
        json!({"action":"open", "path":"book.xlsx", "destination":"arbitrary"}),
        json!({"action":"open", "path":"book.xlsx", "program":"arbitrary"}),
        json!({"action":"install", "args":["arbitrary"]}),
    ] {
        assert!(serde_json::from_value::<Request>(request).is_err());
    }
}

#[test]
fn parses_properties_changelists_conflicts_and_optional_log_fields() {
    let data = r#"<status><target path=".">
        <entry path="."><wc-status item="normal" props="modified"/></entry>
        <entry path="branch"><wc-status item="normal" props="none" switched="true"/></entry>
        <entry path="new"><wc-status item="unversioned" props="none"/></entry>
        </target><changelist name="work"><entry path="a &amp; b">
        <wc-status item="modified" tree-conflicted="true" props="none"/>
        </entry></changelist></status>"#;
    assert!(xml::check_update(data).is_err());
    assert_eq!(
        xml::status(data, false).unwrap()["changes"],
        json!([
            {"path":".", "status":"modified", "conflicted":false},
            {"path":"new", "status":"unversioned", "conflicted":false},
            {"path":"a & b", "status":"modified", "conflicted":true}
        ])
    );
    assert_eq!(
        xml::log("<log><logentry revision=\"7\"/></log>").unwrap()["logs"][0],
        json!({"revision":7, "author":"", "message":"", "date":""})
    );
    assert!(xml::list("<lists><list><entry>").is_err());
    let dir = xml::info(
        r#"<info><entry kind="dir"><url>https://example.org/repo/src</url>
        <wc-info><schedule>delete</schedule></wc-info></entry></info>"#,
    )
    .unwrap();
    assert!(dir[0].includes_subtree());
}

#[test]
fn status_and_comparison_follow_the_working_copy_platform() {
    let xml = r#"<status><target path=".">
        <entry path="dir\文件.txt"><wc-status item="modified" props="none"/></entry>
        </target></status>"#;
    assert_eq!(
        xml::status(xml, true).unwrap()["changes"][0]["path"],
        "dir/文件.txt"
    );
    assert_eq!(
        xml::status(xml, false).unwrap()["changes"][0]["path"],
        r"dir\文件.txt"
    );
    assert_eq!(
        compare_sides(xml, "dir/文件.txt", true).unwrap(),
        (true, true)
    );
    assert!(compare_sides(xml, "dir/文件.txt", false).is_err());
}

#[test]
fn svn_info_preserves_unicode_working_copy_roots() {
    let xml = r#"<info><entry kind="dir"><url>https://example.org/repo/child</url>
        <wc-info><wcroot-abspath>C:\工作区\A &amp; B</wcroot-abspath>
        <schedule>normal</schedule></wc-info></entry></info>"#;
    assert_eq!(xml::working_copy_root(xml).unwrap(), r"C:\工作区\A & B");
    assert!(xml::working_copy_root("<info/>").is_err());
}

pub(in crate::sessions) struct Fixture(pub(in crate::sessions) PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(in crate::sessions) fn repository() -> Option<Fixture> {
    let svn = executable().ok()?;
    let admin = svn.with_file_name(if cfg!(windows) {
        "svnadmin.exe"
    } else {
        "svnadmin"
    });
    if !admin.is_file() {
        return None;
    }
    let dir = Fixture(env::temp_dir().join(format!("fileterm-svn-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&dir.0).unwrap();
    assert!(std::process::Command::new(admin)
        .arg("create")
        .arg(dir.0.join("repo"))
        .status()
        .unwrap()
        .success());
    Some(dir)
}

#[tokio::test]
async fn real_repository_checkout_selected_commit_history_update_revert_and_delete() {
    let Some(temp) = repository() else {
        eprintln!("Skipping SVN integration test: install svn and svnadmin");
        return;
    };
    let url = Url::from_file_path(temp.0.join("repo")).unwrap();
    let profile = json!({"remotePath":url.as_str(), "username":"test"});
    #[cfg(unix)]
    let wc = temp.0.join("working copy@1 ");
    #[cfg(not(unix))]
    let wc = temp.0.join("working copy@1");
    let peer = temp.0.join("peer");
    #[cfg(unix)]
    let export = temp.0.join("copy ");
    #[cfg(not(unix))]
    let export = temp.0.join("copy");
    let name = "-a @2 中文.txt";
    let file = wc.join(name);
    let other = wc.join("other");
    let execute = |input: Value| run(&profile, serde_json::from_value(input).unwrap());
    test_connection(&profile).await.unwrap();
    assert_eq!(
        execute(json!({"action":"list","path":""})).await.unwrap()["entries"],
        json!([])
    );
    for path in [&wc, &peer] {
        execute(json!({"action":"checkout","path":"","destination":path}))
            .await
            .unwrap();
    }
    fs::write(&file, "first\n").unwrap();
    fs::write(&other, "second\n").unwrap();
    execute(json!({"action":"add","workingCopy":wc,"paths":[name, "other"]}))
        .await
        .unwrap();
    assert!(
        execute(json!({"action":"commit","workingCopy":wc,"paths":[],"message":"blocked"}))
            .await
            .is_err()
    );
    execute(json!({"action":"commit","workingCopy":wc,"paths":[name],"message":"first & only"}))
        .await
        .unwrap();
    let changes = execute(json!({"action":"status","workingCopy":wc}))
        .await
        .unwrap();
    assert_eq!(
        changes["changes"],
        json!([{"path":"other","status":"added","conflicted":false}])
    );
    let entries = execute(json!({"action":"list","path":""})).await.unwrap();
    assert_eq!(entries["entries"][0]["name"], name);
    assert_eq!(entries["entries"][0]["size"], 6);
    assert_eq!(
        execute(json!({"action":"log","path":name})).await.unwrap()["logs"][0]["message"],
        "first & only"
    );
    execute(json!({"action":"update","workingCopy":peer}))
        .await
        .unwrap();
    assert_eq!(fs::read_to_string(peer.join(name)).unwrap(), "first\n");
    fs::write(&file, "changed\n").unwrap();
    let compare = json!({"action":"compare", "workingCopy":wc, "path":name});
    assert_eq!(
        execute(compare.clone()).await.unwrap(),
        json!({"original":"first\n","modified":"changed\n"})
    );
    assert!(run(
        &json!({"remotePath":format!("{url}/other")}),
        serde_json::from_value(compare).unwrap()
    )
    .await
    .is_err());
    let diff = execute(json!({"action":"diff","workingCopy":wc,"paths":[name]}))
        .await
        .unwrap();
    assert!(diff["output"].as_str().unwrap().contains("+changed"));
    execute(json!({"action":"revert","workingCopy":wc,"paths":[name]}))
        .await
        .unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "first\n");
    execute(json!({"action":"delete","workingCopy":wc,"paths":[name]}))
        .await
        .unwrap();
    execute(json!({"action":"commit","workingCopy":wc,"paths":[name],"message":"delete"}))
        .await
        .unwrap();
    assert!(file.exists());
    assert_eq!(
        execute(json!({"action":"cat","path":name,"revision":1}))
            .await
            .unwrap()["output"],
        "first\n"
    );
    let request = json!({"action":"export","path":name,"revision":1,"destination":export});
    execute(request.clone()).await.unwrap();
    assert!(execute(request).await.is_err());
    assert_eq!(fs::read_to_string(export).unwrap(), "first\n");
    assert!(
        execute(json!({"action":"checkout","path":"","destination":wc}))
            .await
            .is_err()
    );
    let other_profile = json!({"remotePath":format!("{url}/other")});
    assert!(run(&other_profile, Request::Update { working_copy: peer })
        .await
        .is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&temp.0, wc.join("linked")).unwrap();
        assert!(
            execute(json!({"action":"add","workingCopy":wc,"paths":["linked/copy"]}))
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn local_svnserve_accepts_stdin_credentials_only() {
    let Some(temp) = repository() else {
        return;
    };
    let server = executable().unwrap().with_file_name(if cfg!(windows) {
        "svnserve.exe"
    } else {
        "svnserve"
    });
    if !server.is_file() {
        eprintln!("Skipping SVN authentication test: install svnserve");
        return;
    }
    let conf = temp.0.join("repo/conf");
    fs::write(
        conf.join("svnserve.conf"),
        "[general]\nanon-access = none\nauth-access = read\npassword-db = passwd\n",
    )
    .unwrap();
    let password = uuid::Uuid::new_v4().to_string();
    fs::write(
        conf.join("passwd"),
        format!("[users]\nreader = {password}\n"),
    )
    .unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut server = Command::new(server)
        .args([
            "--daemon",
            "--foreground",
            "--listen-host",
            "127.0.0.1",
            "--listen-port",
        ])
        .arg(addr.port().to_string())
        .arg("--root")
        .arg(&temp.0)
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while tokio::net::TcpStream::connect(addr).await.is_err() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    let mut profile = json!({"remotePath":format!("svn://{addr}/repo"), "username":"reader", "password": password});
    let client = Client::new(&profile).unwrap();
    let cmd = client.command(&["info"]);
    assert!(cmd
        .as_std()
        .get_args()
        .all(|arg| !arg.to_string_lossy().contains(&password)));
    #[cfg(unix)]
    {
        let mut echo = Command::new("cat");
        echo.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        assert_eq!(client.execute(&mut echo, 5).await.unwrap(), password);
    }
    test_connection(&profile).await.unwrap();
    profile["password"] = json!("incorrect-test-password");
    let err = test_connection(&profile).await.unwrap_err();
    assert!(!err.contains("incorrect-test-password"));
    server.kill().await.unwrap();
}

#[tokio::test]
async fn tab_operations_are_serialized_and_stop_on_disconnect() {
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use crate::services::workspace::WorkspaceState;
    use crate::sessions::svn::{execute, start};
    use tokio_util::sync::CancellationToken;

    let Some(temp) = repository() else {
        return;
    };
    let app = AppHandle::from_web(StandaloneRuntime::new(
        temp.0.clone(),
        temp.0.clone(),
        temp.0.clone(),
    ));
    let url = Url::from_file_path(temp.0.join("repo")).unwrap();
    let cancel = CancellationToken::new();
    start(
        "tab".into(),
        json!({"remotePath":url.as_str()}),
        app.clone(),
        cancel.clone(),
    );
    let state = app.state::<WorkspaceState>();
    let session = timeout(Duration::from_secs(5), async {
        loop {
            if let Some(session) = state.svn_sessions.read().await.get("tab").cloned() {
                break session;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let list = || execute(&app, "tab", json!({"action":"list","path":""}));
    let guard = session.operation.lock().await;
    assert!(list().await.unwrap_err().contains("already running"));
    drop(guard);
    assert_eq!(list().await.unwrap()["entries"], json!([]));
    let open = execute(&app, "tab", json!({"action":"open","path":"book.xlsx"}));
    assert!(open.await.unwrap_err().contains("desktop"));
    cancel.cancel();
    assert!(list().await.unwrap_err().contains("disconnected"));
    timeout(Duration::from_secs(2), async {
        while state.svn_sessions.read().await.contains_key("tab") {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
