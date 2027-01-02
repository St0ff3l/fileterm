use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Source {
    Local,
    Remote {
        id: String,
        revision: String,
        host: String,
    },
    Repository(String),
}
impl Source {
    pub(super) fn available(&self, ws: &Workspace) -> bool {
        if ws.store.locked {
            return false;
        }
        match self {
            Self::Local => true,
            Self::Repository(id) => ws.sessions.tabs.iter().any(|tab| {
                tab["id"] == *id && tab["sessionType"] == "svn" && tab["status"] == "connected"
            }),
            Self::Remote { id, revision, .. } => {
                let s = &ws.sessions.snapshot["sessions"][id];
                !id.is_empty()
                    && !revision.is_empty()
                    && s["connected"] == true
                    && s["sshConnectionId"] == *revision
                    && s["capabilities"]["shellIntegration"] == true
                    && s["deviceMode"] != "network-device"
                    && ws.sessions.tabs.iter().any(|tab| {
                        tab["id"] == *id
                            && tab["isBackground"] != true
                            && tab["paneRootTabId"].is_null()
                            && tab["sessionType"] == "ssh"
                            && tab["status"] == "connected"
                    })
            }
        }
    }
    pub(super) fn host_label(&self, masked: bool, zh: bool) -> String {
        match self {
            Self::Remote { host, .. } if !masked && !host.is_empty() => format!("SSH · {host}"),
            Self::Remote { .. } => "SSH".into(),
            _ => tr(zh, "本机", "Local").to_owned(),
        }
    }

    pub(super) async fn call(
        &self,
        app: &AppHandle,
        dir: &str,
        kind: &str,
        mut req: Value,
    ) -> Result<Value, String> {
        if let Self::Repository(id) = self {
            if !matches!(
                req["action"].as_str(),
                Some("list" | "cat" | "open" | "log" | "checkout" | "export")
            ) {
                req["workingCopy"] = dir.into();
            }
            return svn::execute(app, id, req).await;
        }
        let mut target = json!({"workingCopy":dir});
        if let Self::Remote { id, revision, .. } = self {
            target["tabId"] = id.clone().into();
            target["expectedSessionRevision"] = revision.clone().into();
        }
        let decode = |err: serde_json::Error| err.to_string();
        vcs::execute(
            app,
            serde_json::from_value(target).map_err(decode)?,
            serde_json::from_value(json!(kind)).map_err(decode)?,
            serde_json::from_value(req).map_err(decode)?,
        )
        .await
    }
}

// A file panel can show the path inside an SFTP chroot. The shell path
// names the same location only when it has that complete absolute suffix.
fn remote_path(session: &Value) -> &str {
    let absolute = |field: &str| {
        session[field]
            .as_str()
            .filter(|path| path.starts_with('/'))
            .unwrap_or_default()
    };
    let remote = absolute("remotePath");
    let shell = absolute("shellCwd");
    if remote.is_empty() || shell.ends_with(remote) {
        shell
    } else {
        remote
    }
}

fn local_path(path: &str) -> &str {
    if path == fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH
        || path.starts_with(r"\\")
        || path.starts_with("smb://")
    {
        ""
    } else {
        path
    }
}

impl Workspace {
    fn remote_version_source(&self, id: &str, revision: &str) -> Source {
        let session = &self.sessions.snapshot["sessions"][id];
        // A reconnect can reuse the tab ID. Never label an old working copy
        // with the address or account of the replacement connection.
        let host = if session["sshConnectionId"] != revision {
            String::new()
        } else {
            let address = match string(&session["accessHost"]) {
                "" => self
                    .sessions
                    .tabs
                    .iter()
                    .find(|tab| tab["id"] == id)
                    .map_or("", |tab| string(&tab["title"])),
                host => host,
            };
            let user = match string(&session["loginUser"]) {
                "" => string(&session["summary"])
                    .rsplit_once('@')
                    .map_or("", |(user, _)| user),
                user => user,
            };
            if user.is_empty() {
                address.into()
            } else {
                format!("{user}@{address}")
            }
        };
        Source::Remote {
            id: id.into(),
            revision: revision.into(),
            host,
        }
    }

    pub(crate) fn open_version(
        &mut self,
        tab: Option<String>,
        path: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_navigate() {
            return;
        }
        let remote = if let Some(id) = tab {
            // Bind the root file panel, never a focused child terminal or an
            // old panel that fired after its workspace ceased to be active.
            if self.sessions.active.as_ref() != Some(&id) || self.sessions.inspector.is_some() {
                return;
            }
            let session = &self.sessions.snapshot["sessions"][&id];
            let revision = string(&session["sshConnectionId"]);
            if !self.remote_version_source(&id, revision).available(self) {
                return;
            }
            Some((id, revision.to_owned(), remote_path(session).to_owned()))
        } else {
            None
        };
        let index = self.sessions.next_version_index();
        let initial = if let Some((id, revision, initial)) = remote {
            self.sessions.version_targets.insert(index, (id, revision));
            initial
        } else {
            local_path(&path).to_owned()
        };
        self.open_tool_tab(Page::VersionControl(index), cx);
        self.init_version(index, initial, w, cx);
    }

    pub(super) fn init_version(
        &mut self,
        index: usize,
        path: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = format!("vc:{index}");
        let source = self
            .sessions
            .version_targets
            .get(&index)
            .map_or(Source::Local, |(id, rev)| {
                self.remote_version_source(id, rev)
            });
        let local = source == Source::Local;
        let ready = !path.is_empty() && source.available(self);
        let mut board = Board::new(source, self.zh, path, &self.store.app, w, cx);
        board.from_home = local
            && self
                .sessions
                .tool_home_origins
                .contains(&Page::VersionControl(index));
        self.sessions.versions.insert(key.clone(), board);
        if ready {
            self.run_version(&key, json!({"action":"locate"}), local, w, cx)
        }
    }

    pub(crate) fn version_page(
        &mut self,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = format!("vc:{index}");
        if !self.sessions.versions.contains_key(&key) {
            // The lock screen drops all board contents. A retained SSH
            // binding must never fall through to the local startup directory.
            let path = match self.sessions.version_targets.get(&index) {
                Some((id, rev)) => {
                    let session = &self.sessions.snapshot["sessions"][id];
                    if session["sshConnectionId"] == *rev {
                        remote_path(session)
                    } else {
                        ""
                    }
                }
                None => local_path(string(&self.sessions.snapshot["localPath"])),
            };
            self.init_version(index, path.to_owned(), w, cx);
        }
        self.resume_version(&key, w, cx);
        let board = self.render_version(&key, w, cx);
        if self.server_mode() {
            return board;
        }
        // Version tabs always hide Copilot. The workspace frame belongs to
        // the tab shell, not to embedded repository or working-copy views.
        div().flex().size_full().child(board).child(
            div()
                .id("vc-right-frame")
                .test_support()
                .h_full()
                .flex_none()
                .w(unit(12.))
                .bg(self.palette.sidebar)
                .border_l_1()
                .border_r_1()
                .border_color(self.palette.border_default),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Source, local_path, remote_path};
    use crate::{Page, tabs::Tab};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[test]
    fn initial_directories_follow_the_renderer_and_never_reinterpret_a_relative_ssh_path() {
        for (remote, shell, expected) in [
            ("/project", "/root/project", "/root/project"),
            ("/project", "/elsewhere", "/project"),
            ("/project", "/project", "/project"),
            ("relative", "/abs", "/abs"),
            ("/abs", "relative", "/abs"),
            ("", "relative", ""),
            (".", "~/project", ""),
            ("/", "/var", "/"),
            ("", "", ""),
        ] {
            assert_eq!(
                remote_path(&json!({"remotePath":remote,"shellCwd":shell})),
                expected
            );
        }
        for path in [
            fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH,
            r"\\server\docs",
            "smb://server/docs",
        ] {
            assert_eq!(local_path(path), "");
        }
        assert_eq!(local_path("/project"), "/project");
        assert_eq!(local_path(r"C:\project"), r"C:\project");
    }

    #[gpui_kit::test]
    fn each_local_open_has_its_own_draft_and_only_an_origin_tab_goes_home(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let (first, first_key) = view.update(cx, |ws, cx| {
                ws.navigate(Page::Overview, cx);
                let first = ws.sessions.home;
                ws.open_version(None, String::new(), w, cx);
                let Page::VersionControl(id) = ws.page else {
                    panic!("expected a version tab")
                };
                let first_key = format!("vc:{id}");
                assert_eq!(ws.sessions.home, first);
                let board = ws.sessions.versions.get_mut(&first_key).unwrap();
                board
                    .message
                    .update(cx, |input, cx| input.set_value("draft 1", w, cx));
                board
                    .path
                    .update(cx, |input, cx| input.set_value("/first", w, cx));
                board.split = false;
                board.recent = vec![
                    json!({"path":"/fixtures/one", "kind":"git"}),
                    json!({"path":"/fixtures/two", "kind":"svn"}),
                ];
                (first, first_key)
            });
            w.render_frame(cx);
            assert!(w.try_find("tool-back-home").is_some());
            let second_key = view.update(cx, |ws, cx| {
                ws.open_version(
                    None,
                    fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH.into(),
                    w,
                    cx,
                );
                let Page::VersionControl(id) = ws.page else {
                    panic!("expected a second tab")
                };
                let second_key = format!("vc:{id}");
                assert_ne!(first_key, second_key);
                assert_eq!(ws.sessions.home, first + 1);
                assert!(
                    ws.sessions.versions[&second_key]
                        .path
                        .read(cx)
                        .value()
                        .is_empty()
                );
                assert!(
                    ws.sessions.versions[&second_key]
                        .message
                        .read(cx)
                        .value()
                        .is_empty()
                );
                assert!(ws.sessions.versions[&second_key].split);
                ws.sync_recent_repos(&first_key);
                ws.change_recent_repo(&second_key, "/fixtures/two", true, false, cx);
                assert_eq!(
                    ws.sessions.versions[&first_key].recent[0]["path"],
                    "/fixtures/two"
                );
                ws.change_recent_repo(&first_key, "/fixtures/one", false, false, cx);
                assert_eq!(ws.sessions.versions[&second_key].recent.len(), 2);
                ws.change_recent_repo(&second_key, "/fixtures/one", false, false, cx);
                assert_eq!(ws.sessions.versions[&first_key].recent.len(), 1);
                second_key
            });
            w.render_frame(cx);
            assert!(w.try_find("vc-empty").is_some());
            assert!(w.try_find("tool-back-home").is_none());
            w.click(("vc-recent-item", 0usize), cx);
            view.update(cx, |ws, cx| {
                assert_eq!(
                    ws.sessions.versions[&second_key]
                        .path
                        .read(cx)
                        .value()
                        .as_ref(),
                    "/fixtures/two"
                );
                assert_eq!(ws.sessions.versions.len(), 2);
                ws.switch_tab(first, w, cx);
                let board = &ws.sessions.versions[&first_key];
                assert_eq!(board.message.read(cx).value().as_ref(), "draft 1");
                assert_eq!(board.path.read(cx).value().as_ref(), "/first");
                assert!(!board.split);
            });
            w.render_frame(cx);
            w.click("tool-back-home", cx);
            let ws = view.read(cx);
            assert_eq!(ws.page, Page::Overview);
            assert_eq!(ws.sessions.home, first);
            assert!(!ws.sessions.versions.contains_key(&first_key));
            assert!(ws.sessions.versions.contains_key(&second_key));
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn rebuilding_under_server_management_keeps_the_home_origin(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let old_mode = view.update(cx, |ws, cx| {
                ws.navigate(Page::Overview, cx);
                ws.open_version(None, String::new(), w, cx);
                let mode = ws.store.preferences["workspaceMode"].clone();
                ws.store.preferences["workspaceMode"] = "server-management".into();
                // As on lock, keep the tab metadata but drop transient boards.
                ws.sessions.versions.clear();
                ws.sessions.snapshot["localPath"] = "".into();
                cx.notify();
                mode
            });
            w.render_frame(cx);
            assert!(w.try_find("vc-empty").is_some());
            assert!(w.try_find("vc-right-frame").is_none());
            assert!(w.try_find("tool-back-home").is_none());
            view.update(cx, |ws, cx| {
                ws.store.preferences["workspaceMode"] = old_mode;
                cx.notify();
            });
            w.render_frame(cx);
            let frame = w.find("vc-right-frame").bounds();
            assert_eq!(frame.size.width, crate::ui::unit(12.));
            assert_eq!(frame.left(), w.find("version-workspace").bounds().right());
            assert!(w.try_find("tool-back-home").is_some());
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn ssh_pages_keep_the_original_root_identity_and_never_become_local(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let last = view.update(cx, |ws, cx| {
                ws.sessions.tabs.push(json!({
                    "id":"root", "title":"Alias", "sessionType":"ssh", "status":"connected"
                }));
                ws.sessions.order.push(Tab::Session("root".into()));
                let session = json!({
                    "connected":true, "sshConnectionId":"rev-a",
                    "summary":"demo@company@alias", "accessHost":"fixture.invalid",
                    "remotePath":".", "shellCwd":"relative",
                    "capabilities":{"shellIntegration":true}
                });
                ws.sessions.snapshot["sessions"]["root"] = session.clone();
                let open =
                    |ws: &mut crate::Workspace,
                     w: &mut gpui_kit::Window,
                     cx: &mut gpui_kit::Context<crate::Workspace>| {
                        ws.open_version(Some("root".into()), "/stale-file-panel".into(), w, cx);
                    };
                open(ws, w, cx);
                assert!(ws.sessions.versions.is_empty());
                ws.sessions.active = Some("root".into());
                for (key, invalid) in [
                    ("sshConnectionId", json!("")),
                    ("connected", json!(false)),
                    ("deviceMode", json!("network-device")),
                    ("capabilities", json!({"shellIntegration":false})),
                ] {
                    ws.sessions.snapshot["sessions"]["root"][key] = invalid;
                    open(ws, w, cx);
                    assert!(ws.sessions.versions.is_empty());
                    ws.sessions.snapshot["sessions"]["root"] = session.clone();
                }
                open(ws, w, cx);
                let Page::VersionControl(first) = ws.page else {
                    panic!("expected an SSH board")
                };
                ws.sessions.active = Some("root".into());
                open(ws, w, cx);
                let Page::VersionControl(second) = ws.page else {
                    panic!("expected another SSH board")
                };
                assert_ne!(first, second);
                assert_eq!(ws.sessions.versions.len(), 2);
                for index in [first, second] {
                    let b = &ws.sessions.versions[&format!("vc:{index}")];
                    assert!(b.path.read(cx).value().is_empty());
                    assert!(b.recent.is_empty() && !b.from_home);
                    assert_eq!(
                        b.source.host_label(false, false),
                        "SSH · demo@company@fixture.invalid"
                    );
                    assert_eq!(b.source.host_label(true, true), "SSH");
                    assert!(b.source.available(ws));
                }
                format!("vc:{second}")
            });
            w.render_frame(cx);
            assert!(w.try_find("vc-empty").is_some());
            for id in [
                "tool-back-home",
                "vc-welcome-select",
                "vc-choose",
                "vc-new-svn",
                "vc-recent-open",
            ] {
                assert!(w.try_find(id).is_none(), "{id}");
            }
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"]["root"]["sshConnectionId"] = "rev-b".into();
                ws.sessions.snapshot["sessions"]["root"]["accessHost"] = "another.invalid".into();
                let board = &ws.sessions.versions[&last];
                assert!(!board.source.available(ws));
                assert_eq!(
                    board.source.host_label(false, false),
                    "SSH · demo@company@fixture.invalid"
                );
                ws.run_version(&last, json!({"action":"status"}), false, w, cx);
                assert!(!ws.sessions.versions[&last].busy);
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("vc-disconnected").is_some());
            view.update(cx, |ws, cx| {
                ws.sessions.versions.remove(&last);
                ws.sessions.snapshot["localPath"] = "/must-never-open".into();
                cx.notify();
            });
            w.render_frame(cx);
            let restored = &view.read(cx).sessions.versions[&last];
            assert!(matches!(&restored.source,Source::Remote{revision,..} if revision=="rev-a"));
            assert!(restored.path.read(cx).value().is_empty());
            assert_eq!(restored.source.host_label(false, false), "SSH");
            assert!(w.try_find("vc-disconnected").is_some());
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
