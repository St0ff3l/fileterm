#[cfg(test)]
mod ui_preferences_race;

#[cfg(test)]
mod command_template_sparse;

#[cfg(test)]
mod ui_state_compare_and_set;

#[cfg(test)]
mod command_template_edit_race;

// Command contract and behavior tests.
#[cfg(test)]
mod ui_state_storage_tests {
    use crate::commands::{app_get_ui_state_item, app_set_ui_state_item};
    use crate::runtime::{AppHandle, StandaloneRuntime};
    use std::sync::{Arc, Barrier};

    #[test]
    fn concurrent_ui_state_updates_keep_all_keys() {
        let data_dir = std::env::temp_dir().join(format!(
            "fileterm-ui-state-concurrency-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&data_dir).unwrap();
        let runtime = StandaloneRuntime::new(data_dir.clone(), data_dir.clone(), data_dir.clone());
        let app = AppHandle::from_web(runtime);
        app_set_ui_state_item(app.clone(), "seed".to_string(), "initial".to_string()).unwrap();

        let worker_count = 24;
        let start = Arc::new(Barrier::new(worker_count));
        let workers = (0..worker_count)
            .map(|index| {
                let app = app.clone();
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    app_set_ui_state_item(
                        app,
                        format!("key-{index}"),
                        format!("value-{index}"),
                    )
                })
            })
            .collect::<Vec<_>>();

        for worker in workers {
            worker.join().unwrap().unwrap();
        }
        for index in 0..worker_count {
            assert_eq!(
                app_get_ui_state_item(app.clone(), format!("key-{index}")).unwrap(),
                Some(format!("value-{index}"))
            );
        }

        drop(app);
        std::fs::remove_dir_all(data_dir).unwrap();
    }
}

#[cfg(test)]
mod remote_directory_path_tests {
    use super::validate_remote_directory_path;

    #[test]
    fn allows_remote_names_without_using_host_path_rules() {
        for path in ["/", ".", "/home/a b/目录", r"/home/back\slash"] {
            assert!(validate_remote_directory_path(path).is_ok());
        }
    }

    #[test]
    fn rejects_empty_nul_and_oversized_remote_paths() {
        assert!(validate_remote_directory_path("").is_err());
        assert!(validate_remote_directory_path("/root\0/hidden").is_err());
        assert!(validate_remote_directory_path(&"a".repeat(4096)).is_ok());
        assert!(validate_remote_directory_path(&"a".repeat(4097)).is_err());
    }
}

#[cfg(test)]
mod command_template_tests {
    use super::render_command_template;

    #[test]
    fn renders_positional_command_template_arguments() {
        assert_eq!(
            render_command_template(
                "deploy [p#1] --region [p#2] --empty=[p#3]",
                &["api".to_string(), "cn-north".to_string(),]
            ),
            "deploy api --region cn-north --empty="
        );
    }
}

#[cfg(test)]
mod mcp_agent_setup_tests {
    use super::{
        app_get_mcp_agent_setup, append_home_cli_search_paths, opencode_extra_search_paths,
        resolve_local_cli_from_paths, quote_executable_argument, executable_invocation,
    };
    use std::path::{Path, PathBuf};

    #[test]
    fn separates_powershell_invocation_from_registration_argument() {
        let argument = quote_executable_argument(r"C:\Program Files\O'Brien $Tools\FileTerm.exe", true);
        assert_eq!(argument, r"'C:\Program Files\O''Brien $Tools\FileTerm.exe'");
        assert_eq!(executable_invocation(&argument, true), format!("& {argument}"));
        assert_eq!(executable_invocation(&argument, false), argument);
        assert_eq!(quote_executable_argument("/opt/O'Brien/FileTerm", false), "'/opt/O'\"'\"'Brien/FileTerm'");
    }

    #[test]
    fn resolves_cli_from_ordered_search_paths_without_running_it() {
        let root =
            std::env::temp_dir().join(format!("fileterm-cli-discovery-{}", uuid::Uuid::new_v4()));
        let first_dir = root.join("first");
        let second_dir = root.join("second");
        std::fs::create_dir_all(&first_dir).expect("first search directory should be created");
        std::fs::create_dir_all(&second_dir).expect("second search directory should be created");
        let first_cli = first_dir.join("claude");
        let second_cli = second_dir.join("claude");
        std::fs::write(&first_cli, b"placeholder")
            .expect("first CLI placeholder should be written");
        std::fs::write(&second_cli, b"placeholder")
            .expect("second CLI placeholder should be written");

        let resolved = resolve_local_cli_from_paths("claude", vec![first_dir, second_dir]);

        assert_eq!(resolved, Some(first_cli));
        std::fs::remove_dir_all(root).expect("temporary CLI discovery directory should be removed");
    }

    #[test]
    fn includes_nvm_node_bins_for_desktop_launcher_fallback() {
        let root = std::env::temp_dir().join(format!("fileterm-cli-home-{}", uuid::Uuid::new_v4()));
        let nvm_bin = root.join(".nvm/versions/node/v24.15.0/bin");
        std::fs::create_dir_all(&nvm_bin).expect("nvm bin directory should be created");
        let claude = nvm_bin.join("claude");
        std::fs::write(&claude, b"placeholder").expect("Claude placeholder should be written");

        let mut search_paths = Vec::new();
        append_home_cli_search_paths(&mut search_paths, &root);
        let resolved = resolve_local_cli_from_paths("claude", search_paths);

        assert_eq!(resolved, Some(claude));
        std::fs::remove_dir_all(root).expect("temporary CLI home should be removed");
    }

    #[test]
    fn ignores_claude_npm_stub_when_native_binary_is_missing() {
        let root =
            std::env::temp_dir().join(format!("fileterm-claude-stub-{}", uuid::Uuid::new_v4()));
        let npm_bin = root.join("npm");
        let native_bin = npm_bin.join("node_modules/@anthropic-ai/claude-code/bin");
        std::fs::create_dir_all(&native_bin)
            .expect("Claude native bin directory should be created");
        std::fs::write(
            npm_bin.join("claude"),
            b"#!/bin/sh\nexec node_modules/@anthropic-ai/claude-code/bin/claude.exe\n",
        )
        .expect("Claude npm shim should be written");
        std::fs::write(
            native_bin.join("claude.exe"),
            b"echo \"Error: claude native binary not installed.\" >&2\nexit 1\n",
        )
        .expect("Claude fallback stub should be written");

        let resolved = resolve_local_cli_from_paths("claude", vec![npm_bin]);

        assert_eq!(resolved, None);
        std::fs::remove_dir_all(root).expect("temporary Claude stub directory should be removed");
    }

    #[test]
    fn ignores_codex_bundled_inside_a_macos_desktop_app() {
        let root =
            std::env::temp_dir().join(format!("fileterm-codex-app-{}", uuid::Uuid::new_v4()));
        let app_resources = root.join("ChatGPT.app/Contents/Resources");
        std::fs::create_dir_all(&app_resources)
            .expect("desktop app Resources directory should be created");
        let bundled_codex = app_resources.join("codex");
        std::fs::write(&bundled_codex, b"desktop helper")
            .expect("bundled Codex placeholder should be written");

        let resolved = resolve_local_cli_from_paths("codex", vec![app_resources]);

        assert_eq!(resolved, None);
        std::fs::remove_dir_all(root).expect("temporary desktop app directory should be removed");
    }

    #[test]
    fn still_resolves_user_codex_cli_outside_a_desktop_app() {
        let root =
            std::env::temp_dir().join(format!("fileterm-codex-cli-{}", uuid::Uuid::new_v4()));
        let cli_dir = root.join(".local/bin");
        std::fs::create_dir_all(&cli_dir).expect("user CLI directory should be created");
        let codex = cli_dir.join("codex");
        std::fs::write(&codex, b"user CLI").expect("user Codex placeholder should be written");

        let resolved = resolve_local_cli_from_paths("codex", vec![cli_dir]);

        assert_eq!(resolved, Some(codex));
        std::fs::remove_dir_all(root).expect("temporary user CLI directory should be removed");
    }

    #[test]
    fn includes_opencode_official_and_manager_install_paths_in_priority_order() {
        let home = Path::new("/home/tester");
        let gopath = std::env::join_paths([PathBuf::from("/go/path1"), PathBuf::from("/go/path2")])
            .expect("test GOPATH should be representable");

        let paths = opencode_extra_search_paths(
            home,
            Some(std::ffi::OsString::from("/custom/opencode/bin")),
            Some(std::ffi::OsString::from("/xdg/bin")),
            Some(gopath),
        );

        assert_eq!(paths[0], PathBuf::from("/custom/opencode/bin"));
        assert_eq!(paths[1], PathBuf::from("/xdg/bin"));
        assert_eq!(paths[2], PathBuf::from("/home/tester/bin"));
        assert_eq!(paths[3], PathBuf::from("/home/tester/.opencode/bin"));
        assert!(paths.contains(&PathBuf::from("/home/tester/.bun/bin")));
        assert!(paths.contains(&PathBuf::from("/home/tester/go/bin")));
        assert!(paths.contains(&PathBuf::from("/go/path1/bin")));
        assert!(paths.contains(&PathBuf::from("/go/path2/bin")));
    }

    #[test]
    fn resolves_opencode_from_the_official_user_install_directory() {
        let root =
            std::env::temp_dir().join(format!("fileterm-opencode-cli-{}", uuid::Uuid::new_v4()));
        let cli_dir = root.join(".opencode/bin");
        std::fs::create_dir_all(&cli_dir).expect("OpenCode bin directory should be created");
        let opencode = cli_dir.join("opencode");
        std::fs::write(&opencode, b"OpenCode CLI").expect("OpenCode placeholder should be written");

        let paths = opencode_extra_search_paths(&root, None, None, None);
        let resolved = resolve_local_cli_from_paths("opencode", paths);

        assert_eq!(resolved, Some(opencode));
        std::fs::remove_dir_all(root).expect("temporary OpenCode directory should be removed");
    }

    #[test]
    fn deduplicates_opencode_install_paths() {
        let home = Path::new("/home/tester");
        let same_dir = std::ffi::OsString::from("/same/opencode/bin");

        let paths = opencode_extra_search_paths(home, Some(same_dir.clone()), Some(same_dir), None);

        assert_eq!(
            paths
                .iter()
                .filter(|path| path.as_path() == Path::new("/same/opencode/bin"))
                .count(),
            1
        );
    }

    #[test]
    fn generates_stdio_registration_commands_for_supported_clients() {
        let setup = app_get_mcp_agent_setup().expect("MCP Agent setup should be readable");
        assert!(!setup.fileterm_command.is_empty());
        assert!(setup
            .fileterm_command
            .starts_with(if cfg!(target_os = "windows") {
                "& '"
            } else {
                "'"
            }));

        let claude = setup
            .clients
            .iter()
            .find(|client| client.id == "claude-code")
            .expect("Claude Code client should be exposed");
        assert!(claude
            .setup_text
            .starts_with("claude mcp add-json --scope user fileterm "));
        assert!(claude.setup_text.contains(r#""timeout":600000"#));

        let codex = setup
            .clients
            .iter()
            .find(|client| client.id == "codex-cli")
            .expect("Codex CLI client should be exposed");
        assert!(codex.setup_text.starts_with("[mcp_servers.fileterm]"));
        assert!(codex.setup_text.ends_with("tool_timeout_sec = 600"));
        assert!(!codex.setup_text.contains("-- & "));

        let dsh_and_opencode = setup
            .clients
            .windows(2)
            .find(|clients| clients[0].id == "dsh" && clients[1].id == "opencode")
            .expect("dsh should appear directly above OpenCode");
        let dsh = &dsh_and_opencode[0];
        assert_eq!(dsh.command, "dsh");
        let expected_launch = match dsh.path.as_deref() {
            #[cfg(target_os = "macos")]
            Some(path) if Path::new(path).parent() == Some(Path::new(super::DSH_MACOS_CLI_DIR)) => {
                format!("{} web", quote_executable_argument(path, false))
            }
            _ => "dsh web".to_string(),
        };
        assert_eq!(dsh.launch_command, expected_launch);
        assert!(dsh
            .setup_text
            .contains("name: '@deepseek-ai/dsh-mcp-client'"));
        assert!(dsh
            .setup_text
            .contains("serverName: fileterm\n        transport: stdio"));
        assert!(dsh.setup_text.contains("toolCallTimeoutMs: 600000"));
        assert!(dsh.setup_text.ends_with("args: [mcp]"));
        let command = dsh
            .setup_text
            .lines()
            .find_map(|line| line.strip_prefix("        command: "))
            .expect("dsh must use the raw executable path");
        let path: String = serde_json::from_str(command).expect("command should be a YAML string");
        assert_eq!(
            setup.fileterm_command,
            executable_invocation(
                &quote_executable_argument(&path, cfg!(target_os = "windows")),
                cfg!(target_os = "windows")
            )
        );

        let opencode = setup
            .clients
            .iter()
            .find(|client| client.id == "opencode")
            .expect("OpenCode client should be exposed");
        assert_eq!(opencode.command, "opencode");
        let config: serde_json::Value = serde_json::from_str(&opencode.setup_text).unwrap();
        assert_eq!(
            config["mcp"]["servers"]["fileterm"]["timeout"]["execution"],
            600000
        );
        let agy = setup
            .clients
            .iter()
            .find(|client| client.id == "agy")
            .unwrap();
        let config: serde_json::Value = serde_json::from_str(&agy.setup_text).unwrap();
        assert_eq!(config["mcpServers"]["fileterm"]["timeoutSeconds"], 600);
        assert_eq!(config["mcpServers"]["fileterm"]["command"], path);
    }
}

#[cfg(test)]
mod split_pane_close_tests {
    use super::{attach_split_pane_to_tabs, remove_split_pane_from_tabs, supports_split_panes};
    use crate::services::{PaneNode, SplitDirection, WorkspaceTab, WorkspaceTabStatus};

    fn tab(id: &str, pane_root: Option<PaneNode>, pane_root_tab_id: Option<&str>) -> WorkspaceTab {
        WorkspaceTab {
            id: id.to_string(),
            profile_id: "profile-1".to_string(),
            session_type: "ssh".to_string(),
            title: "Server".to_string(),
            layout: "terminal-file".to_string(),
            status: WorkspaceTabStatus::Connected,
            is_background: false,
            source: None,
            pane_root,
            pane_root_tab_id: pane_root_tab_id.map(str::to_string),
        }
    }

    fn local_tab(
        id: &str,
        pane_root: Option<PaneNode>,
        pane_root_tab_id: Option<&str>,
    ) -> WorkspaceTab {
        WorkspaceTab {
            id: id.to_string(),
            profile_id: "__local_terminal__".to_string(),
            session_type: "local".to_string(),
            title: "Local Terminal".to_string(),
            layout: "terminal-only".to_string(),
            status: WorkspaceTabStatus::Connected,
            is_background: false,
            source: None,
            pane_root,
            pane_root_tab_id: pane_root_tab_id.map(str::to_string),
        }
    }

    #[test]
    fn closing_a_child_pane_keeps_the_existing_root_tab() {
        let mut tabs = vec![
            tab(
                "root",
                Some(PaneNode::Split {
                    direction: SplitDirection::Row,
                    children: vec![
                        PaneNode::Leaf {
                            tab_id: "root".to_string(),
                        },
                        PaneNode::Leaf {
                            tab_id: "child".to_string(),
                        },
                    ],
                    weights: vec![0.5, 0.5],
                }),
                None,
            ),
            tab("child", None, Some("root")),
        ];

        let outcome = remove_split_pane_from_tabs(&mut tabs, "root", "child").unwrap();

        assert_eq!(outcome.root_tab_id, "root");
        assert!(!outcome.keeps_split);
        assert_eq!(outcome.remaining_pane_tab_ids, vec!["root"]);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].id, "root");
        assert!(tabs[0].pane_root.is_none());
    }

    #[test]
    fn only_ssh_and_local_sessions_can_be_split() {
        assert!(supports_split_panes("ssh"));
        assert!(supports_split_panes("local"));
        assert!(!supports_split_panes("ftp"));
        assert!(!supports_split_panes("telnet"));
        assert!(!supports_split_panes("serial"));
    }

    #[test]
    fn closing_a_local_child_pane_preserves_the_local_root() {
        let mut tabs = vec![
            local_tab(
                "root",
                Some(PaneNode::Split {
                    direction: SplitDirection::Column,
                    children: vec![
                        PaneNode::Leaf {
                            tab_id: "root".to_string(),
                        },
                        PaneNode::Leaf {
                            tab_id: "child".to_string(),
                        },
                    ],
                    weights: vec![0.5, 0.5],
                }),
                None,
            ),
            local_tab("child", None, Some("root")),
        ];

        let outcome = remove_split_pane_from_tabs(&mut tabs, "root", "child").unwrap();

        assert_eq!(outcome.root_tab_id, "root");
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].session_type, "local");
        assert!(tabs[0].pane_root.is_none());
    }

    #[test]
    fn failed_promotion_preserves_the_root_and_unrelated_tabs() {
        let tree = PaneNode::Split {
            direction: SplitDirection::Row,
            children: ["root", "child"]
                .map(|id| PaneNode::Leaf { tab_id: id.into() })
                .to_vec(),
            weights: vec![0.5, 0.5],
        };
        let mut tabs = vec![tab("root", Some(tree), None)];
        for missing in [true, false] {
            if !missing {
                tabs.push(tab("child", None, Some("other")));
            }
            let before = serde_json::to_value(&tabs).unwrap();
            assert!(remove_split_pane_from_tabs(&mut tabs, "root", "root").is_err());
            assert_eq!(serde_json::to_value(&tabs).unwrap(), before);
        }
    }

    #[test]
    fn closing_the_original_root_leaf_promotes_a_surviving_pane() {
        let mut tabs = vec![
            tab(
                "root",
                Some(PaneNode::Split {
                    direction: SplitDirection::Row,
                    children: vec![
                        PaneNode::Leaf {
                            tab_id: "root".to_string(),
                        },
                        PaneNode::Split {
                            direction: SplitDirection::Column,
                            children: vec![
                                PaneNode::Leaf {
                                    tab_id: "second".to_string(),
                                },
                                PaneNode::Leaf {
                                    tab_id: "third".to_string(),
                                },
                            ],
                            weights: vec![0.5, 0.5],
                        },
                    ],
                    weights: vec![0.5, 0.5],
                }),
                None,
            ),
            tab("second", None, Some("root")),
            tab("third", None, Some("root")),
        ];

        let outcome = remove_split_pane_from_tabs(&mut tabs, "root", "root").unwrap();

        assert_eq!(outcome.root_tab_id, "second");
        assert!(outcome.keeps_split);
        assert_eq!(outcome.remaining_pane_tab_ids, vec!["second", "third"]);
        assert_eq!(tabs.len(), 2);

        let promoted_root = tabs.iter().find(|tab| tab.id == "second").unwrap();
        assert!(promoted_root.pane_root.is_some());
        assert!(promoted_root.pane_root_tab_id.is_none());
        assert_eq!(
            tabs.iter()
                .find(|tab| tab.id == "third")
                .and_then(|tab| tab.pane_root_tab_id.as_deref()),
            Some("second")
        );
    }

    #[test]
    fn attaching_a_pane_to_an_independent_tab_creates_a_root_tree() {
        let mut tabs = vec![tab("root", None, None), tab("child", None, Some("root"))];

        let root_id =
            attach_split_pane_to_tabs(&mut tabs, "root", "child", SplitDirection::Row).unwrap();

        assert_eq!(root_id, "root");
        let root = tabs.iter().find(|tab| tab.id == "root").unwrap();
        assert_eq!(
            root.pane_root.as_ref().unwrap().leaf_tab_ids(),
            vec!["root", "child"]
        );
    }

    #[test]
    fn attaching_a_pane_to_an_existing_leaf_preserves_the_root_id() {
        let mut tabs = vec![
            tab(
                "root",
                Some(PaneNode::Split {
                    direction: SplitDirection::Row,
                    children: vec![
                        PaneNode::Leaf {
                            tab_id: "root".to_string(),
                        },
                        PaneNode::Leaf {
                            tab_id: "other".to_string(),
                        },
                    ],
                    weights: vec![0.5, 0.5],
                }),
                None,
            ),
            tab("other", None, Some("root")),
            tab("child", None, Some("root")),
        ];

        let root_id =
            attach_split_pane_to_tabs(&mut tabs, "other", "child", SplitDirection::Column).unwrap();

        assert_eq!(root_id, "root");
        assert_eq!(
            tabs[0].pane_root.as_ref().unwrap().leaf_tab_ids(),
            vec!["root", "other", "child"]
        );
    }

    #[test]
    fn attaching_a_pane_fails_without_mutating_tabs_when_source_vanished() {
        let mut tabs = vec![tab("root", None, None)];
        let before = tabs.clone();

        let result = attach_split_pane_to_tabs(&mut tabs, "missing", "child", SplitDirection::Row);

        assert!(result.is_err());
        assert_eq!(
            serde_json::to_value(&tabs).unwrap(),
            serde_json::to_value(&before).unwrap()
        );
    }
}

#[cfg(test)]
mod reconnect_tests {
    use super::claim_reconnect_tab;
    use crate::services::{WorkspaceTab, WorkspaceTabStatus};

    fn tab(status: WorkspaceTabStatus) -> WorkspaceTab {
        WorkspaceTab {
            id: "tab-1".to_string(),
            profile_id: "profile-1".to_string(),
            session_type: "ssh".to_string(),
            title: "Server".to_string(),
            layout: "terminal-file".to_string(),
            status,
            is_background: false,
            source: None,
            pane_root: None,
            pane_root_tab_id: None,
        }
    }

    #[tokio::test]
    async fn paced_writes_accept_the_first_snapshot_and_reject_stale_revisions() {
        use super::{send_terminal_input, WorkerCmd};
        use crate::services::workspace::WorkspaceState;
        use tokio::sync::mpsc;

        let state = WorkspaceState::default();
        let (ssh, mut input) = mpsc::unbounded_channel();
        state
            .tabs
            .write()
            .await
            .push(tab(WorkspaceTabStatus::Connected));
        state
            .terminal_inputs
            .write()
            .await
            .insert("tab-1".into(), ssh);
        let send = |revision| {
            let state = &state;
            async move {
                tokio::time::timeout(
                    std::time::Duration::from_secs(3),
                    send_terminal_input(state, "tab-1", "show\r".into(), false, Some(revision)),
                )
                .await
                .unwrap()
            }
        };
        let (result, ()) = tokio::join!(send("0"), async {
            let mut line = tokio::time::timeout(std::time::Duration::from_secs(2), input.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(line.as_str(), "show\r");
            line.write_receipts.pop().unwrap().send(Ok(())).unwrap();
        });
        result.unwrap();
        state.touch_ai_session_revision("tab-1").await;
        assert!(send("0").await.is_err());
        assert!(input.try_recv().is_err());

        state.tabs.write().await[0].session_type = "serial".into();
        let (worker, mut commands) = mpsc::channel(1);
        state.workers.write().await.insert("tab-1".into(), worker);
        let (result, ()) = tokio::join!(send("1"), async {
            let Some(WorkerCmd::WriteTerminal(mut line)) =
                tokio::time::timeout(std::time::Duration::from_secs(2), commands.recv())
                    .await
                    .unwrap()
            else {
                panic!("missing serial write")
            };
            assert!(line.mode == crate::sessions::terminal_input::TerminalInputMode::SerialFrame);
            line.write_receipts
                .pop()
                .unwrap()
                .send(Err("invalid hex".into()))
                .unwrap();
        });
        assert!(result.unwrap_err().to_string().contains("invalid hex"));
        state.serial_transfer_cancellations.write().await.insert(
            "tab-1".into(),
            (
                "transfer".into(),
                tokio_util::sync::CancellationToken::new(),
            ),
        );
        assert!(send("1").await.is_err());
        state.serial_transfer_cancellations.write().await.clear();
        state.tabs.write().await[0].status = WorkspaceTabStatus::Closed;
        assert!(send("1").await.is_err());
        assert!(commands.try_recv().is_err());
    }

    #[tokio::test]
    async fn serial_control_targets_the_validated_session_worker() {
        use super::{app_serial_control, WorkerCmd};
        use crate::runtime::{AppHandle, StandaloneRuntime};
        use crate::services::workspace::WorkspaceState;
        use tokio::sync::mpsc;

        let root = std::env::temp_dir().join(format!("fileterm-serial-control-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let app = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root.clone()));
        let state = app.state::<WorkspaceState>();
        let mut serial = tab(WorkspaceTabStatus::Connected);
        serial.session_type = "serial".into();
        state.tabs.write().await.push(serial);
        state.touch_ai_session_revision("tab-1").await;
        let (old_tx, mut old_rx) = mpsc::channel(1);
        old_tx.send(WorkerCmd::Disconnect).await.unwrap();
        state.workers.write().await.insert("tab-1".into(), old_tx);
        let invoke = |app: AppHandle, revision: Option<&str>| app_serial_control(
            app, "tab-1".into(), "reset".into(), None, None, revision.map(str::to_owned),
        );
        assert!(invoke(app.clone(), Some("0")).await.unwrap_err().to_string().contains("串口会话已更改"));
        let task = tokio::spawn(invoke(app.clone(), Some("1")));
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while state.workers.read().await["tab-1"].strong_count() < 2 {
                tokio::task::yield_now().await;
            }
        }).await.unwrap();
        let (new_tx, mut new_rx) = mpsc::channel(1);
        state.touch_ai_session_revision("tab-1").await;
        state.workers.write().await.insert("tab-1".into(), new_tx);
        assert!(matches!(old_rx.recv().await, Some(WorkerCmd::Disconnect)));
        let Some(WorkerCmd::SerialControl { respond_to, .. }) = old_rx.recv().await else {
            panic!("missing original worker request")
        };
        assert!(new_rx.try_recv().is_err());
        let status = crate::sessions::SerialLineStatus {
            dtr: Some(true), rts: None, dtr_readback: false, rts_readback: false,
            rts_manual: true, cts: None, dsr: None, ring: None, carrier_detect: None,
        };
        respond_to.send(Ok(status.clone())).unwrap();
        assert_eq!(task.await.unwrap().unwrap().dtr, Some(true));
        state.tabs.write().await[0].status = WorkspaceTabStatus::Closed;
        assert!(invoke(app.clone(), Some("2")).await.is_err());
        assert!(new_rx.try_recv().is_err());
        state.tabs.write().await[0].status = WorkspaceTabStatus::Connected;
        let (result, ()) = tokio::join!(invoke(app.clone(), None), async {
            let Some(WorkerCmd::SerialControl { respond_to, .. }) = new_rx.recv().await else {
                panic!("missing legacy request")
            };
            respond_to.send(Ok(status)).unwrap();
        });
        assert!(result.is_ok());
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn serial_transfer_targets_the_validated_session_worker() {
        use super::{app_serial_cancel_transfer, app_serial_transfer, WorkerCmd};
        use crate::runtime::{AppHandle, StandaloneRuntime};
        use crate::services::workspace::WorkspaceState;
        use tokio::sync::mpsc;
        use tokio_util::sync::CancellationToken;

        let root =
            std::env::temp_dir().join(format!("fileterm-serial-revision-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("synthetic.txt");
        std::fs::write(&path, b"fixture").unwrap();
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let state = app.state::<WorkspaceState>();
        let mut serial = tab(WorkspaceTabStatus::Connected);
        serial.session_type = "serial".into();
        state.tabs.write().await.push(serial);
        let (old_tx, mut old_rx) = mpsc::channel(1);
        old_tx.send(WorkerCmd::Disconnect).await.unwrap();
        state.workers.write().await.insert("tab-1".into(), old_tx);
        state
            .worker_controls
            .write()
            .await
            .insert("tab-1".into(), CancellationToken::new());
        state.touch_ai_session_revision("tab-1").await;
        let invoke = |app: AppHandle, expected: Option<&str>| {
            app_serial_transfer(
                app,
                "tab-1".into(),
                "send".into(),
                "raw".into(),
                path.to_string_lossy().into_owned(),
                None,
                None,
                None,
                expected.map(str::to_owned),
            )
        };
        let err = invoke(app.clone(), Some("0"))
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("串口会话已更改"));
        assert!(state.serial_transfer_cancellations.read().await.is_empty());
        let task = tokio::spawn(invoke(app.clone(), Some("1")));
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while !state
                .serial_transfer_cancellations
                .read()
                .await
                .contains_key("tab-1")
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        state.touch_ai_session_revision("tab-1").await;
        let (new_tx, mut new_rx) = mpsc::channel(1);
        state.workers.write().await.insert("tab-1".into(), new_tx);
        state
            .worker_controls
            .write()
            .await
            .insert("tab-1".into(), CancellationToken::new());
        assert!(matches!(old_rx.recv().await, Some(WorkerCmd::Disconnect)));
        let Some(WorkerCmd::SerialTransfer {
            request,
            respond_to,
            ..
        }) = old_rx.recv().await
        else {
            panic!("missing original worker request")
        };
        assert_eq!(request.session_revision.as_deref(), Some("1"));
        assert!(new_rx.try_recv().is_err());
        respond_to
            .send(Ok(crate::sessions::SerialTransferResult {
                bytes_transferred: 7,
                local_path: path.to_string_lossy().into_owned(),
            }))
            .unwrap();
        assert_eq!(task.await.unwrap().unwrap().bytes_transferred, 7);
        assert!(state.serial_transfer_cancellations.read().await.is_empty());
        let token = CancellationToken::new();
        state
            .serial_transfer_cancellations
            .write()
            .await
            .insert("tab-1".into(), ("new".into(), token.clone()));
        assert!(
            app_serial_cancel_transfer(app.clone(), "tab-1".into(), Some("1".into()))
                .await
                .is_err()
        );
        assert!(!token.is_cancelled());
        app_serial_cancel_transfer(app.clone(), "tab-1".into(), Some("2".into()))
            .await
            .unwrap();
        assert!(token.is_cancelled());
        state.serial_transfer_cancellations.write().await.clear();
        let (result, ()) = tokio::join!(invoke(app.clone(), None), async {
            let Some(WorkerCmd::SerialTransfer {
                request,
                respond_to,
                ..
            }) = new_rx.recv().await
            else {
                panic!("missing legacy request")
            };
            assert_eq!(request.session_revision.as_deref(), Some("2"));
            respond_to
                .send(Ok(crate::sessions::SerialTransferResult {
                    bytes_transferred: 7,
                    local_path: path.to_string_lossy().into_owned(),
                }))
                .unwrap();
        });
        assert_eq!(result.unwrap().bytes_transferred, 7);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reconnect_can_only_be_claimed_once_while_connecting() {
        let mut tabs = vec![tab(WorkspaceTabStatus::Closed)];

        assert!(claim_reconnect_tab(&mut tabs, "tab-1"));
        assert_eq!(tabs[0].status, WorkspaceTabStatus::Connecting);
        assert!(!claim_reconnect_tab(&mut tabs, "tab-1"));
    }

    #[test]
    fn reconnect_does_not_claim_an_unknown_tab() {
        let mut tabs = vec![tab(WorkspaceTabStatus::Closed)];

        assert!(!claim_reconnect_tab(&mut tabs, "missing"));
        assert_eq!(tabs[0].status, WorkspaceTabStatus::Closed);
    }
}

#[cfg(test)]
mod linux_window_corner_tests {
    use super::resolve_linux_window_corner_style;

    #[test]
    fn square_desktops_and_remote_sessions_do_not_require_alpha_compositing() {
        for desktop in ["LXQt", "LXQt:labwc", "LXQt:GNOME", "KDE", "XFCE", "", "gnome-classic"] {
            for session in ["wayland", "x11", ""] {
                assert_eq!(resolve_linux_window_corner_style(desktop, session), "square");
            }
        }
        for session in ["x11", "", "unknown"] {
            assert_eq!(resolve_linux_window_corner_style("GNOME", session), "square");
        }
    }

    #[test]
    fn only_explicit_gnome_wayland_sessions_keep_the_rounded_policy() {
        for desktop in ["GNOME", "ubuntu:GNOME", "pop:GNOME", " gNoMe "] {
            assert_eq!(resolve_linux_window_corner_style(desktop, " Wayland "), "rounded");
        }
        assert_eq!(resolve_linux_window_corner_style("my-gnome", "wayland"), "square");
    }
}

#[cfg(test)]
mod architecture_tests {
    use super::resolve_native_arch;

    #[test]
    fn reports_apple_silicon_when_x64_process_runs_under_rosetta() {
        assert_eq!(resolve_native_arch("macos", "x86_64", true), "arm64");
    }

    #[test]
    fn canonicalizes_native_rust_architecture_names() {
        assert_eq!(resolve_native_arch("macos", "aarch64", true), "arm64");
        assert_eq!(resolve_native_arch("macos", "x86_64", false), "x64");
        assert_eq!(resolve_native_arch("linux", "x86_64", false), "x64");
    }
}

#[cfg(test)]
mod ui_state_tests {
    use super::normalize_ui_state;

    #[test]
    fn reads_current_object_ui_state() {
        let states = normalize_ui_state(serde_json::json!({ "main.tab-ui": "tabs" })).unwrap();
        assert_eq!(
            states.get("main.tab-ui").and_then(|value| value.as_str()),
            Some("tabs")
        );
    }

    #[test]
    fn migrates_electron_and_legacy_array_ui_state() {
        let electron = normalize_ui_state(serde_json::json!({
            "version": 1,
            "values": { "ssh-key-manager-ui": "folders" }
        }))
        .unwrap();
        assert_eq!(
            electron
                .get("ssh-key-manager-ui")
                .and_then(|value| value.as_str()),
            Some("folders")
        );

        let legacy = normalize_ui_state(serde_json::json!([
            { "key": "ssh-key-manager-ui", "value": "legacy-folders" }
        ]))
        .unwrap();
        assert_eq!(
            legacy
                .get("ssh-key-manager-ui")
                .and_then(|value| value.as_str()),
            Some("legacy-folders")
        );
    }
}

#[cfg(test)]
mod ui_preferences_tests {
    use std::collections::BTreeMap;

    use super::{
        default_app_icon, default_basic_logging_enabled, default_local_terminal_shells, default_overview_section_order,
        default_terminal_renderer, default_terminal_font_weight, default_terminal_line_height,
        default_compact_tab_bar, default_pill_buttons, default_mask_connection_addresses,
        default_workspace_mode, default_ui_locale,
        default_resource_monitoring_metric_order, default_resource_monitoring_metrics,
        default_theme_config, default_update_channel, normalize_local_terminal_shells,
        normalize_mcp_operation_policy, normalize_resource_monitoring_metric_order,
        normalize_theme_config, normalize_ui_preferences, ui_locale_for_system_tag,
        resolve_profile_with_connection_defaults,
        LocalTerminalShellPreferences, McpAgentPreferences, SavedTheme, SshConnectionDefaults,
        UiPreferences, UiPreferencesInput,
    };

    #[test]
    fn appearance_defaults_and_icon_compatibility() {
        let read = |value| normalize_ui_preferences(serde_json::from_value::<UiPreferences>(value).unwrap());
        let mut raw = serde_json::json!({"theme":"fileterm-dark", "locale":"zhCN"});
        let defaults = read(raw.clone());
        assert!(!defaults.follow_system_theme);
        assert_eq!(defaults.app_icon, "glass-light");
        assert_eq!(defaults.file_icon_theme, super::FileIconTheme::FileTerm);
        assert_eq!(
            defaults.version_control_file_icon_theme,
            super::FileIconTheme::JetBrains
        );
        raw["fileIconTheme"] = "unknown".into();
        raw["versionControlFileIconTheme"] = "unknown".into();
        let fallback = read(raw.clone());
        assert_eq!(fallback.file_icon_theme, super::FileIconTheme::FileTerm);
        assert_eq!(
            fallback.version_control_file_icon_theme,
            super::FileIconTheme::JetBrains
        );
        raw["versionControlFileIconTheme"] = "fileterm".into();
        assert_eq!(
            read(raw.clone()).version_control_file_icon_theme,
            super::FileIconTheme::FileTerm
        );
        raw["followSystemTheme"] = true.into();
        raw["appIconDefaultsVersion"] = 1.into();
        for variant in crate::commands::APP_ICON_VARIANTS {
            raw["appIcon"] = variant.into();
            let saved = read(raw.clone());
            assert!(saved.follow_system_theme);
            assert_eq!(saved.app_icon, variant);
        }
        for removed in ["folder-material", "folder-blue", "folder-clean", "folder-large", "unknown"] {
            raw["appIcon"] = removed.into();
            let saved = read(raw.clone());
            assert_eq!(saved.app_icon, defaults.app_icon);
            assert!(saved.follow_system_theme);
        }
    }

    #[test]
    fn legacy_default_icon_migrates_once_and_other_choices_survive() {
        let read = |value| normalize_ui_preferences(serde_json::from_value::<UiPreferences>(value).unwrap());
        let raw = serde_json::json!({"theme":"fileterm-dark", "locale":"zhCN", "appIcon":"classic"});
        let migrated = read(raw.clone());
        assert_eq!(migrated.app_icon, "glass-light");
        let mut saved = serde_json::to_value(migrated).unwrap();
        saved["appIcon"] = "classic".into();
        assert_eq!(read(saved).app_icon, "classic");
        let mut custom = raw;
        custom["appIcon"] = "material".into();
        assert_eq!(read(custom).app_icon, "material");
    }

    #[test]
    fn connection_tests_keep_unsaved_jump_route_and_credentials() {
        let saved = serde_json::json!({"id":"target", "type":"ssh", "jumpProfileId":"old", "password":"saved"});
        let edited = serde_json::json!({"id":"target", "type":"ssh", "jumpProfileId":"new", "password":"edited"});
        let profiles = vec![saved.clone()];
        assert_eq!(super::session_profile_input(&edited, &profiles, false), &edited);
        assert_eq!(super::session_profile_input(&edited, &profiles, true), &saved);
        let new_profile = serde_json::json!({"type":"ssh", "jumpProfileId":"new"});
        assert_eq!(super::session_profile_input(&new_profile, &profiles, true), &new_profile);
    }

    #[test]
    fn normalizes_theme_config_colors_fonts_and_variant() {
        let mut config = default_theme_config();
        config.variant = "light".to_string();
        config.theme.contrast = 255;
        config.theme.accent = "not-a-color".to_string();
        config.theme.surface_secondary = "not-a-color".to_string();
        config.theme.semantic_colors.text_secondary = "not-a-color".to_string();
        config.theme.terminal.ansi.red = "#abc".to_string();
        config
            .theme
            .overrides
            .insert("--bg-main".to_string(), "#abc".to_string());
        config.theme.fonts.ui = Some("Inter".to_string());
        config.theme.fonts.code = Some("font-family: unsafe".to_string());

        let normalized = normalize_theme_config(config, "light");

        assert_eq!(normalized.variant, "light");
        assert_eq!(normalized.theme.contrast, 100);
        assert_eq!(normalized.theme.accent, "#3B82F6");
        assert_eq!(normalized.theme.surface_secondary, "#FAFAFA");
        assert_eq!(normalized.theme.semantic_colors.text_secondary, "#5E5E61");
        assert_eq!(normalized.theme.terminal.ansi.red, "#ABC");
        assert_eq!(
            normalized.theme.overrides.get("--bg-main"),
            Some(&"#ABC".to_string())
        );
        assert_eq!(normalized.theme.fonts.ui.as_deref(), Some("Inter"));
        assert_eq!(normalized.theme.fonts.code, None);
    }

    #[test]
    fn default_theme_config_keeps_the_compact_contract_and_terminal_selection_alpha() {
        let dark = default_theme_config();
        let light = super::default_theme_config_for_variant("light");
        let serialized = serde_json::to_value(&dark).expect("default theme should serialize");

        assert!(serialized["theme"].get("overrides").is_none());
        assert_eq!(dark.code_theme_id, "fileterm");
        assert_eq!(dark.base_theme_id.as_deref(), Some("fileterm"));
        assert_eq!(dark.theme.semantic_colors.diff_added, "#34d399");
        assert_eq!(dark.theme.semantic_colors.keyword, "#fbbf24");
        assert_eq!(dark.theme.semantic_colors.info, "#38bdf8");
        assert_eq!(dark.theme.semantic_colors.success, "#34d399");
        assert_eq!(dark.theme.terminal.selection_background, "#388BFD85");
        assert_eq!(light.theme.terminal.selection_background, "#0969DA42");
    }

    #[test]
    fn legacy_component_color_table_does_not_override_the_default_css_theme() {
        let mut legacy =
            serde_json::to_value(default_theme_config()).expect("default theme should serialize");
        for key in ["surfaceSecondary", "surfaceElevated"] {
            legacy["theme"]
                .as_object_mut()
                .expect("theme should be an object")
                .remove(key);
        }
        for key in [
            "secondary",
            "textSecondary",
            "info",
            "warning",
            "error",
            "success",
        ] {
            legacy["theme"]["semanticColors"]
                .as_object_mut()
                .expect("semantic colors should be an object")
                .remove(key);
        }
        legacy["theme"]["ui"] = serde_json::json!({
            "surfaces": { "app": "#FF00FF" },
            "dialog": { "surface": "#00FF00" }
        });

        let config: super::ThemeConfig =
            serde_json::from_value(legacy).expect("legacy theme should still deserialize");
        let normalized = normalize_theme_config(config, "dark");

        assert!(normalized.theme.overrides.is_empty());
        assert_eq!(normalized.code_theme_id, "fileterm");
        assert_eq!(normalized.theme.surface_secondary, "#1E1E1E");
        assert_eq!(normalized.theme.surface_elevated, "#303030");
        assert_eq!(normalized.theme.semantic_colors.secondary, "#8BBFFF");
        assert_eq!(normalized.theme.semantic_colors.success, "#34D399");
    }

    #[test]
    fn theme_control_surfaces_roundtrip_and_migrate_legacy_greys() {
        let mut value = serde_json::to_value(default_theme_config()).unwrap();
        value["theme"]["surfaceSidebar"] = serde_json::json!("#242424");
        value["theme"]["surfaceInput"] = serde_json::json!("#1a1a1a");
        value["theme"]["surfaceContextMenu"] = serde_json::json!("#123456");
        value["theme"]["surfaceElevated"] = serde_json::json!("#2e2e2e");
        let config: super::ThemeConfig = serde_json::from_value(value).unwrap();
        let normalized = normalize_theme_config(config, "dark");
        let saved = serde_json::to_value(normalized).unwrap();
        assert_eq!(saved["theme"]["surfaceSidebar"], "#242424");
        assert_eq!(saved["theme"]["surfaceInput"], "#1A1A1A");
        assert_eq!(saved["theme"]["surfaceContextMenu"], "#123456");
        assert_eq!(saved["theme"]["surfaceElevated"], "#303030");
    }

    #[test]
    fn theme_action_and_network_semantic_colors_roundtrip() {
        let mut value = serde_json::to_value(default_theme_config()).unwrap();
        value["codeThemeId"] = serde_json::json!("custom");
        value["theme"]["semanticColors"]["primaryAction"] = serde_json::json!("#2568b5");
        value["theme"]["semanticColors"]["dangerAction"] = serde_json::json!("#b91c1c");
        value["theme"]["semanticColors"]["total"] = serde_json::json!("#3b82f6");
        value["theme"]["semanticColors"]["telnet"] = serde_json::json!("#0ea5e9");
        value["theme"]["semanticColors"]["networkRx"] = serde_json::json!("#38bdf8");
        value["theme"]["semanticColors"]["networkTx"] = serde_json::json!("#f43f5e");

        let config: super::ThemeConfig = serde_json::from_value(value).unwrap();
        let normalized = normalize_theme_config(config, "dark");
        let saved = serde_json::to_value(normalized).unwrap();

        assert_eq!(saved["theme"]["semanticColors"]["primaryAction"], "#2568B5");
        assert_eq!(saved["theme"]["semanticColors"]["dangerAction"], "#B91C1C");
        assert_eq!(saved["theme"]["semanticColors"]["total"], "#3B82F6");
        assert_eq!(saved["theme"]["semanticColors"]["telnet"], "#0EA5E9");
        assert_eq!(saved["theme"]["semanticColors"]["networkRx"], "#38BDF8");
        assert_eq!(saved["theme"]["semanticColors"]["networkTx"], "#F43F5E");
    }

    #[test]
    fn canonicalizes_legacy_fileterm_variant_id() {
        let mut config = default_theme_config();
        config.code_theme_id = "fileterm-dark".to_string();

        let normalized = normalize_theme_config(config, "dark");

        assert_eq!(normalized.code_theme_id, "fileterm");
    }

    #[test]
    fn migrates_legacy_file_list_zoom_to_app_interface_zoom() {
        let legacy: UiPreferences = serde_json::from_value(serde_json::json!({
            "theme": "default-dark",
            "locale": "zhCN",
            "fileListFontSize": 15,
            "fileListZoomLocked": true
        }))
        .expect("legacy zoom preferences should deserialize");

        let preferences = normalize_ui_preferences(legacy);

        assert_eq!(preferences.terminal_renderer, "webgl");
        assert_eq!(preferences.ui_zoom_percent, 140);
        assert_eq!(preferences.ui_font_scale_percent, 100);
        assert!(preferences.ui_zoom_locked);
        let serialized = serde_json::to_value(preferences).expect("preferences should serialize");
        assert_eq!(serialized["uiZoomPercent"], 140);
        assert_eq!(serialized["uiZoomLocked"], true);
        assert!(serialized.get("fileListFontSize").is_none());
    }

    #[test]
    fn clamps_interface_font_scale_percent() {
        let preferences: UiPreferences = serde_json::from_value(serde_json::json!({
            "theme": "default-dark",
            "locale": "enUS",
            "uiFontScalePercent": 500
        }))
        .expect("interface font scale preference should deserialize");

        assert_eq!(normalize_ui_preferences(preferences).ui_font_scale_percent, 150);
    }

    #[test]
    fn normalizes_saved_theme_identity_and_inherited_base() {
        let mut custom = default_theme_config();
        custom.code_theme_id = "custom".to_string();
        custom.base_theme_id = Some("codex".to_string());
        custom.theme.accent = "not-a-color".to_string();

        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "default-dark".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: vec![
                SavedTheme {
                    id: "  custom-one  ".to_string(),
                    name: "  My Codex Tweak  ".to_string(),
                    config: custom,
                    variants: BTreeMap::new(),
                },
                SavedTheme {
                    id: "custom-one".to_string(),
                    name: "Duplicate".to_string(),
                    config: default_theme_config(),
                    variants: BTreeMap::new(),
                },
            ],
            auto_check_updates: true,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: default_update_channel(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences::default(),
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: default_overview_section_order(),
        });

        assert_eq!(preferences.custom_themes.len(), 1);
        assert_eq!(preferences.custom_themes[0].id, "custom-one");
        assert_eq!(preferences.custom_themes[0].name, "My Codex Tweak");
        assert_eq!(
            preferences.custom_themes[0].config.base_theme_id.as_deref(),
            Some("codex")
        );
        assert_eq!(preferences.custom_themes[0].config.theme.accent, "#0169CC");
    }

    #[test]
    fn preserves_active_theme_preset_when_normalizing_preferences() {
        let mut custom_theme = default_theme_config();
        custom_theme.code_theme_id = "iterm2-tokyonight".to_string();
        custom_theme.base_theme_id = Some("fileterm".to_string());
        custom_theme.variant = "light".to_string();
        custom_theme.theme.accent = "#123456".to_string();
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "fileterm-light".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: custom_theme,
            custom_themes: Vec::new(),
            auto_check_updates: true,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: default_update_channel(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences::default(),
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: default_overview_section_order(),
        });

        assert_eq!(preferences.theme, "fileterm-light");
        assert_eq!(preferences.theme_config.code_theme_id, "iterm2-tokyonight");
        assert_eq!(preferences.theme_config.base_theme_id.as_deref(), Some("fileterm"));
        assert_eq!(preferences.theme_config.variant, "light");
    }

    #[test]
    fn falls_back_to_safe_values_for_unknown_preferences() {
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "unknown-theme".to_string(),
            locale: "unknown-locale".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "invalid".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: false,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: "nightly".to_string(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: "sideways".to_string(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences::default(),
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: vec![
                "unknown".to_string(),
                "stats".to_string(),
                "stats".to_string(),
            ],
        });

        assert_eq!(preferences.theme, "fileterm-dark");
        assert_eq!(preferences.locale, default_ui_locale());
        assert_eq!(preferences.terminal_renderer, "dom");
        assert_eq!(preferences.update_channel, "beta");
        assert_eq!(preferences.workspace_mode, "standard");
        assert!(preferences.overview_show_recent);
        assert!(preferences.overview_show_all_connections);
        assert_eq!(
            preferences.overview_section_order,
            default_overview_section_order()
        );
    }

    #[test]
    fn initial_locale_uses_chinese_only_for_chinese_system_languages() {
        assert_eq!(ui_locale_for_system_tag(Some("zh-CN")), "zhCN");
        assert_eq!(ui_locale_for_system_tag(Some("ZH_HK.UTF-8")), "zhCN");
        assert_eq!(ui_locale_for_system_tag(Some("en-US")), "enUS");
        assert_eq!(ui_locale_for_system_tag(Some("C.UTF-8")), "enUS");
        assert_eq!(ui_locale_for_system_tag(None), "enUS");
    }

    #[test]
    fn resource_monitoring_defaults_keep_gpu_metrics_opt_in_and_order_complete() {
        let enabled = default_resource_monitoring_metrics();
        let order = default_resource_monitoring_metric_order();

        assert!(!enabled.iter().any(|metric| metric == "gpu"));
        assert!(!enabled.iter().any(|metric| metric == "gpuMemory"));
        assert!(!enabled.iter().any(|metric| metric == "gpuTemperature"));
        assert!(!enabled.iter().any(|metric| metric == "gpuPower"));
        assert_eq!(order.len(), 11);
        let expected_order: Vec<String> = [
            "load",
            "cpu",
            "memory",
            "swap",
            "disk",
            "gpu",
            "gpuMemory",
            "gpuTemperature",
            "gpuPower",
            "processes",
            "network",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(order, expected_order);
    }

    #[test]
    fn resource_monitoring_metric_order_deduplicates_and_appends_missing_items() {
        let normalized = normalize_resource_monitoring_metric_order(vec![
            "network".to_string(),
            "network".to_string(),
            "not-a-metric".to_string(),
            "cpu".to_string(),
        ]);

        assert_eq!(normalized[0], "network");
        assert_eq!(normalized[1], "cpu");
        assert_eq!(normalized.len(), 11);
        assert_eq!(
            normalized
                .iter()
                .filter(|metric| metric.as_str() == "network")
                .count(),
            1
        );
    }

    #[test]
    fn keeps_supported_preferences_unchanged() {
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "default-light".to_string(),
            locale: "enUS".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "webgl".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: false,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: "beta".to_string(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: true,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: false,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences::default(),
            overview_show_stats: false,
            overview_show_recent: false,
            overview_show_all_connections: true,
            overview_show_quick_actions: false,
            overview_section_order: vec![
                "allConnections".to_string(),
                "stats".to_string(),
                "recent".to_string(),
                "quickActions".to_string(),
            ],
        });

        assert_eq!(preferences.theme, "default-light");
        assert_eq!(preferences.locale, "enUS");
        assert_eq!(preferences.terminal_renderer, "webgl");
        assert_eq!(preferences.update_channel, "beta");
        assert!(!preferences.auto_check_updates);
        assert!(preferences.terminal_zoom_locked);
        assert!(!preferences.overview_show_stats);
        assert!(!preferences.overview_show_recent);
        assert!(preferences.overview_show_all_connections);
        assert!(!preferences.overview_show_quick_actions);
        assert_eq!(
            preferences.overview_section_order,
            vec![
                "allConnections".to_string(),
                "stats".to_string(),
                "recent".to_string(),
                "quickActions".to_string()
            ]
        );
    }

    #[test]
    fn normalizes_invalid_mcp_agent_preferences_fail_closed() {
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "default-dark".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: true,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: default_update_channel(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences {
                connection_scope: "not-a-scope".to_string(),
                operation_policy: "not-a-policy".to_string(),
                allowed_profile_ids: vec![" profile-1 ".to_string(), "profile-1".to_string()],
                legacy_default_profile_id: Some("  ".to_string()),
            },
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: default_overview_section_order(),
        });

        assert_eq!(
            preferences.mcp_agent.connection_scope,
            "selected-connections"
        );
        assert_eq!(
            preferences.mcp_agent.operation_policy,
            "basic-safe-operations"
        );
        assert_eq!(
            preferences.mcp_agent.allowed_profile_ids,
            vec!["profile-1".to_string()]
        );
        assert_eq!(preferences.mcp_agent.legacy_default_profile_id, None);
        let serialized = serde_json::to_value(&preferences.mcp_agent)
            .expect("normalized MCP preferences should serialize");
        assert!(serialized.get("defaultProfileId").is_none());
        assert_eq!(
            normalize_mcp_operation_policy("approved-operations"),
            "basic-safe-operations"
        );
    }

    #[test]
    fn legacy_default_connection_scope_migrates_to_selected_allowlist() {
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "default-dark".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: true,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: default_update_channel(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences {
                connection_scope: "default-connection".to_string(),
                operation_policy: "read-only".to_string(),
                allowed_profile_ids: Vec::new(),
                legacy_default_profile_id: Some("profile-1".to_string()),
            },
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: default_overview_section_order(),
        });

        assert_eq!(
            preferences.mcp_agent.connection_scope,
            "selected-connections"
        );
        assert_eq!(preferences.mcp_agent.operation_policy, "read-only");
        assert_eq!(
            preferences.mcp_agent.allowed_profile_ids,
            vec!["profile-1".to_string()]
        );
        assert_eq!(preferences.mcp_agent.legacy_default_profile_id, None);
    }

    #[test]
    fn legacy_active_session_scope_fails_closed_to_empty_allowlist() {
        let preferences = normalize_ui_preferences(UiPreferences {
            follow_system_theme: false,
            theme: "default-dark".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: true,
            show_macos_menu_bar_icon: true,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: default_update_channel(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: false,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: true,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: true,
            workspace_mode: default_workspace_mode(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: default_compact_tab_bar(),
            pill_buttons: default_pill_buttons(),
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences {
                connection_scope: "active-session".to_string(),
                operation_policy: "read-only".to_string(),
                allowed_profile_ids: vec!["stale-profile".to_string()],
                legacy_default_profile_id: None,
            },
            overview_show_stats: true,
            overview_show_recent: true,
            overview_show_all_connections: true,
            overview_show_quick_actions: true,
            overview_section_order: default_overview_section_order(),
        });

        assert_eq!(
            preferences.mcp_agent.connection_scope,
            "selected-connections"
        );
        assert!(preferences.mcp_agent.allowed_profile_ids.is_empty());
    }

    #[test]
    fn preserves_saved_connection_values_and_explicit_overrides() {
        let defaults = SshConnectionDefaults {
            terminal_command_completion: true,
            use_empty_password: true,
            enable_exec_channel: false,
            enable_resource_monitoring: false,
            resource_monitoring_interval_seconds: 15,
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            reconnect_mode: "enter".to_string(),
            legacy_algorithms: false,
            ssh_agent_socket_path: "/run/agent.sock".to_string(),
        };
        let profile = serde_json::json!({
            "type": "ssh",
            "enableExecChannel": true,
            "enableResourceMonitoring": true,
            "resourceMonitoringIntervalSeconds": 5,
            "reconnectMode": "none",
            "legacyAlgorithms": false,
            "connectionOverrides": {
                "reconnectMode": "auto",
                "legacyAlgorithms": true
            }
        });

        let resolved = resolve_profile_with_connection_defaults(&profile, &defaults);

        assert_eq!(resolved["useEmptyPassword"], true);
        assert_eq!(resolved["enableExecChannel"], true);
        assert_eq!(resolved["enableResourceMonitoring"], true);
        assert_eq!(resolved["resourceMonitoringIntervalSeconds"], 5);
        assert_eq!(resolved["reconnectMode"], "auto");
        assert_eq!(resolved["legacyAlgorithms"], true);
        assert_eq!(resolved["sshAgentSocketPath"], "/run/agent.sock");
        assert_eq!(profile["enableExecChannel"], true);
    }

    #[test]
    fn preserves_legacy_profile_values_without_override_metadata() {
        let defaults = SshConnectionDefaults::default();
        let profile = serde_json::json!({
            "type": "ssh",
            "enableExecChannel": false,
            "reconnectMode": "auto"
        });

        let resolved = resolve_profile_with_connection_defaults(&profile, &defaults);

        assert_eq!(resolved["enableExecChannel"], false);
        assert_eq!(resolved["reconnectMode"], "auto");
        assert_eq!(resolved["enableResourceMonitoring"], true);
        assert_eq!(resolved["resourceMonitoringIntervalSeconds"], 1);
    }

    #[test]
    fn connection_completion_defaults_and_profile_opt_out_are_independent() {
        let mut defaults: SshConnectionDefaults = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(defaults.terminal_command_completion);
        defaults.terminal_command_completion = false;
        let serialized = serde_json::to_value(&defaults).unwrap();
        assert_eq!(serialized["terminalCommandCompletion"], false);
        let profile = serde_json::json!({ "type": "ssh" });
        assert_eq!(resolve_profile_with_connection_defaults(&profile, &defaults)["terminalCommandCompletion"], true);
        let opted_out = serde_json::json!({ "type": "ssh", "terminalCommandCompletion": false });
        assert_eq!(resolve_profile_with_connection_defaults(&opted_out, &defaults)["terminalCommandCompletion"], false);
    }

    #[test]
    fn terminal_completion_defaults_on_and_preserves_explicit_opt_out() {
        let mut value = serde_json::json!({ "theme": "default-dark", "locale": "zhCN" });
        let migrated: UiPreferences = serde_json::from_value(value.clone()).unwrap();
        assert!(migrated.terminal_command_completion);
        value["terminalCommandCompletion"] = serde_json::json!(false);
        let disabled: UiPreferences = serde_json::from_value(value).unwrap();
        let serialized = serde_json::to_value(normalize_ui_preferences(disabled)).unwrap();
        assert_eq!(serialized["terminalCommandCompletion"], false);
        let restored: UiPreferences = serde_json::from_value(serialized).unwrap();
        assert!(!restored.terminal_command_completion);
        let input: UiPreferencesInput = serde_json::from_value(serde_json::json!({ "terminalCommandCompletion": false })).unwrap();
        assert_eq!(input.terminal_command_completion, Some(false));
        assert!(serde_json::from_value::<UiPreferencesInput>(serde_json::json!({ "terminalCommandCompletion": "false" })).is_err());
    }

    #[test]
    fn defaults_auto_update_checks_for_existing_preferences() {
        let preferences: UiPreferences = serde_json::from_value(serde_json::json!({
            "theme": "default-dark",
            "locale": "zhCN"
        }))
        .expect("legacy UI preferences should still deserialize");

        assert!(preferences.auto_check_updates);
        assert_eq!(preferences.update_channel, "beta");
        assert_eq!(preferences.terminal_renderer, "webgl");
        assert!(preferences.overview_show_stats);
        assert!(preferences.overview_show_recent);
        assert!(preferences.overview_show_all_connections);
        assert!(preferences.overview_show_quick_actions);
        assert_eq!(preferences.theme_config.schema_version, "codex-theme-v1");
        assert_eq!(
            preferences.overview_section_order,
            default_overview_section_order()
        );
        let local_terminal_shell_defaults = default_local_terminal_shells();
        assert_eq!(
            preferences.local_terminal_shells.win32,
            local_terminal_shell_defaults.win32
        );
        assert_eq!(
            preferences.local_terminal_shells.darwin,
            local_terminal_shell_defaults.darwin
        );
        assert_eq!(
            preferences.local_terminal_shells.linux,
            local_terminal_shell_defaults.linux
        );
    }

    #[test]
    fn new_install_terminal_renderer_defaults_to_webgl() {
        assert_eq!(default_terminal_renderer(), "webgl");
    }

    #[test]
    fn restores_blank_local_terminal_shells_to_platform_defaults() {
        let defaults = default_local_terminal_shells();
        let normalized = normalize_local_terminal_shells(LocalTerminalShellPreferences {
            win32: "  ".to_string(),
            darwin: " /custom/zsh ".to_string(),
            linux: String::new(),
        });

        assert_eq!(normalized.win32, defaults.win32);
        assert_eq!(normalized.darwin, "/custom/zsh");
        assert_eq!(normalized.linux, defaults.linux);
    }

    #[test]
    fn file_icon_theme_is_persisted_and_broadcast_to_all_windows() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root.clone());
        let mut events = runtime.subscribe_events();
        let app = AppHandle::from_web(runtime);
        let save = |patch| {
            super::app_set_ui_preferences(app.clone(), serde_json::from_value(patch).unwrap()).unwrap()
        };
        assert_eq!(super::app_get_ui_preferences(app.clone()).unwrap().file_icon_theme, super::FileIconTheme::FileTerm);
        assert_eq!(
            super::app_get_ui_preferences(app.clone())
                .unwrap()
                .version_control_file_icon_theme,
            super::FileIconTheme::JetBrains
        );
        save(serde_json::json!({"fileIconTheme":"jetbrains"}));
        let event = events.try_recv().unwrap();
        assert_eq!(event.event, "app:ui-preferences-changed");
        assert!(event.target_window.is_none());
        assert_eq!(event.payload["fileIconTheme"], "jetbrains");
        assert_eq!(event.payload["versionControlFileIconTheme"], "jetbrains");
        save(serde_json::json!({"versionControlFileIconTheme":"fileterm"}));
        let vc_event = events.try_recv().unwrap();
        assert_eq!(vc_event.event, "app:ui-preferences-changed");
        assert_eq!(vc_event.payload["fileIconTheme"], "jetbrains");
        assert_eq!(vc_event.payload["versionControlFileIconTheme"], "fileterm");
        save(serde_json::json!({"theme":"fileterm-light"}));
        let restored = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root.clone()));
        let reloaded = super::app_get_ui_preferences(restored).unwrap();
        assert_eq!(reloaded.file_icon_theme, super::FileIconTheme::JetBrains);
        assert_eq!(
            reloaded.version_control_file_icon_theme,
            super::FileIconTheme::FileTerm
        );
        let reset = save(serde_json::json!({"fileIconTheme":"fileterm","versionControlFileIconTheme":"jetbrains"}));
        assert_eq!(reset.file_icon_theme, super::FileIconTheme::FileTerm);
        assert_eq!(
            reset.version_control_file_icon_theme,
            super::FileIconTheme::JetBrains
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(feature = "gpui")]
    #[test]
    fn gpui_route_preferences_survive_restart_and_web_cannot_overwrite_them() {
        use crate::runtime::{AppHandle, StandaloneRuntime};
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let open = || StandaloneRuntime::new(dir.clone(), dir.clone(), dir.clone());
        let patch = |selected: &str| {
            serde_json::from_value(serde_json::json!({"updateRoutes": {"selected": selected}}))
                .unwrap()
        };
        super::app_set_ui_preferences(AppHandle::from_gpui(open()), patch("auto")).unwrap();
        assert!(matches!(
            super::app_set_ui_preferences(AppHandle::from_web(open()), patch("github")),
            Err(crate::AppError::Command(message)) if message == "Desktop only"
        ));
        let saved = super::app_get_ui_preferences(AppHandle::from_gpui(open())).unwrap();
        assert_eq!(saved.update_routes.selected, "auto");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn terminal_interaction_survives_unrelated_preference_updates() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let app = crate::runtime::AppHandle::from_web(crate::runtime::StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let settings = serde_json::json!({
            "scrollbackLines": 20000, "unlimitedScrollback": true,
            "copyOnSelect": true, "rightClickPaste": true
        });
        for patch in [
            serde_json::json!({"terminalInteraction": settings}),
            serde_json::json!({"terminalZoomLocked": true}),
        ] {
            super::app_set_ui_preferences(app.clone(), serde_json::from_value(patch).unwrap())
                .unwrap();
        }
        let saved =
            serde_json::to_value(super::app_get_ui_preferences(app.clone()).unwrap()).unwrap();
        assert_eq!(saved["terminalInteraction"], settings);
        let start = std::sync::Arc::new(std::sync::Barrier::new(2));
        let writes = [
            serde_json::json!({"terminalInteraction": {"copyOnSelect": false}}),
            serde_json::json!({"terminalInteraction": {"scrollbackLines": 1234}}),
        ].into_iter().map(|patch| {
            let app = app.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                super::app_set_ui_preferences(app, serde_json::from_value(patch).unwrap()).unwrap();
            })
        }).collect::<Vec<_>>();
        for write in writes {
            write.join().unwrap();
        }
        let saved = serde_json::to_value(super::app_get_ui_preferences(app).unwrap()).unwrap();
        assert_eq!(
            saved["terminalInteraction"],
            serde_json::json!({
                "scrollbackLines": 1234, "unlimitedScrollback": true,
                "copyOnSelect": false, "rightClickPaste": true
            })
        );
        assert!(
            serde_json::from_value::<UiPreferencesInput>(serde_json::json!({
                "terminalInteraction": {"scrollbackLines": -1}
            }))
            .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn uses_camel_case_for_the_update_check_preference_contract() {
        let legacy: UiPreferences = serde_json::from_value(serde_json::json!({
            "theme": "fileterm-dark",
            "locale": "enUS"
        }))
        .expect("legacy preferences without the tray setting should deserialize");
        assert_eq!(legacy.terminal_interaction.scrollback_lines, 6000);
        assert!(!legacy.terminal_interaction.unlimited_scrollback);
        assert!(!legacy.terminal_interaction.copy_on_select);
        assert!(!legacy.terminal_interaction.right_click_paste);
        assert!(legacy.show_macos_menu_bar_icon);
        assert_eq!(legacy.workspace_mode, "standard");
        assert!(!legacy.compact_tab_bar);
        assert!(!legacy.pill_buttons);
        assert!(!legacy.sftp_concurrent_reads);

        let input: UiPreferencesInput = serde_json::from_value(serde_json::json!({
            "terminalRenderer": "dom",
            "autoCheckUpdates": false,
            "showMacosMenuBarIcon": false,
            "updateChannel": "beta",
            "tabBarLayout": "host-groups",
            "compactTabBar": true,
            "pillButtons": false,
            "overviewShowStats": false,
            "overviewShowRecent": false,
            "overviewShowAllConnections": true,
            "overviewShowQuickActions": false,
            "overviewSectionOrder": ["recent", "allConnections", "stats", "quickActions"],
            "localTerminalShells": { "win32": "pwsh.exe" }
        }))
        .expect("renderer preference input should deserialize");
        assert_eq!(input.terminal_renderer.as_deref(), Some("dom"));
        assert_eq!(input.auto_check_updates, Some(false));
        assert_eq!(input.show_macos_menu_bar_icon, Some(false));
        assert_eq!(input.update_channel.as_deref(), Some("beta"));
        assert_eq!(input.workspace_mode.as_deref(), Some("host-groups"));
        assert_eq!(input.compact_tab_bar, Some(true));
        assert_eq!(input.pill_buttons, Some(false));
        assert_eq!(input.overview_show_stats, Some(false));
        assert_eq!(input.overview_show_recent, Some(false));
        assert_eq!(input.overview_show_all_connections, Some(true));
        assert_eq!(input.overview_show_quick_actions, Some(false));
        assert_eq!(
            input
                .local_terminal_shells
                .as_ref()
                .and_then(|shells| shells.win32.as_deref()),
            Some("pwsh.exe")
        );
        assert_eq!(
            input.overview_section_order,
            Some(vec![
                "recent".to_string(),
                "allConnections".to_string(),
                "stats".to_string(),
                "quickActions".to_string()
            ])
        );

        let preferences = serde_json::to_value(UiPreferences {
            follow_system_theme: false,
            theme: "default-dark".to_string(),
            locale: "zhCN".to_string(),
            terminal_interaction: Default::default(),
            terminal_renderer: "dom".to_string(),
            terminal_font_weight: default_terminal_font_weight(),
            terminal_line_height: default_terminal_line_height(),
            diagnostic_log_categories: crate::services::logging::default_categories(),
            basic_logging_enabled: default_basic_logging_enabled(),
            diagnostic_log_defaults_version: 2,
            theme_config: default_theme_config(),
            custom_themes: Vec::new(),
            auto_check_updates: false,
            show_macos_menu_bar_icon: false,
            app_icon: default_app_icon(),
            app_icon_defaults_version: 1,
            update_channel: "beta".to_string(),
            update_routes: Default::default(),
            terminal_command_completion: true,
            terminal_zoom_locked: true,
            ui_zoom_locked: false,
            show_local_terminal_commands: false,
            local_terminal_shells: default_local_terminal_shells(),
            ui_zoom_percent: 100,
            ui_font_scale_percent: 100,
            legacy_file_list_font_size: None,
            file_panel_remember_ratio: false,
            transfer_sidebar_collapsed_by_default: true,
            sftp_concurrent_reads: false,
            remember_window_size: false,
            workspace_mode: "server-management".to_string(),
            topology_service_probe_interval_seconds: 60,
            compact_tab_bar: true,
            pill_buttons: false,
            file_icon_theme: Default::default(),
            version_control_file_icon_theme: super::FileIconTheme::JetBrains,
            mask_connection_addresses: default_mask_connection_addresses(),
            resource_monitoring_metrics: default_resource_monitoring_metrics(),
            resource_monitoring_metric_order: default_resource_monitoring_metric_order(),
            connection_defaults: SshConnectionDefaults::default(),
            mcp_agent: McpAgentPreferences::default(),
            overview_show_stats: false,
            overview_show_recent: false,
            overview_show_all_connections: true,
            overview_show_quick_actions: false,
            overview_section_order: vec![
                "recent".to_string(),
                "allConnections".to_string(),
                "stats".to_string(),
                "quickActions".to_string(),
            ],
        })
        .expect("preferences should serialize");
        assert_eq!(preferences["showLocalTerminalCommands"], false);
        let mut previous_commands_preferences = preferences.clone();
        previous_commands_preferences
            .as_object_mut()
            .unwrap()
            .remove("showLocalTerminalCommands");
        let previous_commands_preferences: UiPreferences =
            serde_json::from_value(previous_commands_preferences).unwrap();
        assert!(!previous_commands_preferences.show_local_terminal_commands);
        let commands_input: UiPreferencesInput =
            serde_json::from_value(serde_json::json!({ "showLocalTerminalCommands": true })).unwrap();
        assert_eq!(commands_input.show_local_terminal_commands, Some(true));
        assert_eq!(preferences["autoCheckUpdates"], false);
        assert_eq!(preferences["showMacosMenuBarIcon"], false);
        assert_eq!(preferences["updateChannel"], "beta");
        assert_eq!(preferences["terminalRenderer"], "dom");
        assert_eq!(preferences["terminalFontWeight"], 400);
        assert_eq!(preferences["terminalLineHeight"], 1.05);
        assert_eq!(preferences["diagnosticLogCategories"]["connection"], false);
        assert_eq!(preferences["diagnosticLogCategories"]["performance"], false);
        assert_eq!(preferences["compactTabBar"], true);
        assert_eq!(preferences["pillButtons"], false);
        assert_eq!(preferences["basicLoggingEnabled"], true);
        let mut disabled_basic = preferences.clone();
        disabled_basic["basicLoggingEnabled"] = serde_json::json!(false);
        let disabled_basic: UiPreferences = serde_json::from_value(disabled_basic).unwrap();
        let serialized = serde_json::to_value(normalize_ui_preferences(disabled_basic)).unwrap();
        let restored: UiPreferences = serde_json::from_value(serialized).unwrap();
        assert!(!restored.basic_logging_enabled);
        let input: UiPreferencesInput = serde_json::from_value(serde_json::json!({ "basicLoggingEnabled": false })).unwrap();
        assert_eq!(input.basic_logging_enabled, Some(false));
        assert!(input.diagnostic_log_categories.is_none());
        assert!(serde_json::from_value::<UiPreferencesInput>(serde_json::json!({ "basicLoggingEnabled": "false" })).is_err());
        let mut previous_defaults = preferences.clone();
        previous_defaults["diagnosticLogDefaultsVersion"] = serde_json::json!(1);
        previous_defaults["diagnosticLogCategories"]["performance"] = serde_json::json!(true);
        let mut migrated = normalize_ui_preferences(serde_json::from_value(previous_defaults).unwrap());
        assert_eq!(migrated.diagnostic_log_defaults_version, 2);
        assert!(migrated.diagnostic_log_categories.values().all(|enabled| !enabled));
        // A user can enable the same combination after migration without it being reset again.
        migrated.diagnostic_log_categories.insert("performance".into(), true);
        assert!(normalize_ui_preferences(migrated).diagnostic_log_categories["performance"]);

        let mut legacy = preferences.clone();
        legacy.as_object_mut().unwrap().remove("terminalFontWeight");
        legacy.as_object_mut().unwrap().remove("terminalLineHeight");
        legacy.as_object_mut().unwrap().remove("diagnosticLogCategories");
        legacy.as_object_mut().unwrap().remove("basicLoggingEnabled");
        let mut loaded: UiPreferences = serde_json::from_value(legacy).unwrap();
        assert!(loaded.basic_logging_enabled);
        assert_eq!(loaded.terminal_font_weight, 400);
        assert_eq!(loaded.terminal_line_height, default_terminal_line_height());
        assert_eq!(loaded.diagnostic_log_categories, crate::services::logging::default_categories());
        loaded.terminal_font_weight = 500;
        assert_eq!(normalize_ui_preferences(loaded).terminal_font_weight, 500);
        for weight in [0, 100, 450, 600, 700] {
            let mut value = preferences.clone();
            value["terminalFontWeight"] = serde_json::json!(weight);
            let loaded: UiPreferences = serde_json::from_value(value).unwrap();
            assert_eq!(normalize_ui_preferences(loaded).terminal_font_weight, if weight == 600 { 600 } else { 400 });
        }
        let mut custom_line_height = preferences.clone();
        custom_line_height["terminalLineHeight"] = serde_json::json!(1.25);
        let loaded: UiPreferences = serde_json::from_value(custom_line_height).unwrap();
        assert_eq!(normalize_ui_preferences(loaded).terminal_line_height, 1.25);
        for line_height in [0.5, 1.03, 1.6, -1.0] {
            let mut value = preferences.clone();
            value["terminalLineHeight"] = serde_json::json!(line_height);
            let loaded: UiPreferences = serde_json::from_value(value).unwrap();
            assert_eq!(
                normalize_ui_preferences(loaded).terminal_line_height,
                default_terminal_line_height()
            );
        }

        assert_eq!(preferences["workspaceMode"], "server-management");
        assert_eq!(preferences["compactTabBar"], true);
        assert_eq!(preferences["overviewShowStats"], false);
        assert_eq!(preferences["overviewShowRecent"], false);
        assert_eq!(preferences["overviewShowAllConnections"], true);
        assert_eq!(preferences["overviewShowQuickActions"], false);
        assert_eq!(
            preferences["themeConfig"]["schemaVersion"],
            "codex-theme-v1"
        );
        assert!(preferences["themeConfig"]["theme"]["terminal"]["ansi"]["brightBlack"].is_string());
        assert_eq!(
            preferences["overviewSectionOrder"],
            serde_json::json!(["recent", "allConnections", "stats", "quickActions"])
        );
        assert_eq!(preferences["localTerminalShells"]["win32"], "pwsh.exe");
    }
}

#[cfg(test)]
mod permission_contract_tests {
    use super::{
        parse_remote_permission_mode, PermissionApplyTarget, RemotePermissionChangeOptions,
    };

    #[test]
    fn reads_shared_camel_case_permission_contract() {
        let options: RemotePermissionChangeOptions = serde_json::from_value(serde_json::json!({
            "mode": "0640",
            "recursive": true,
            "applyTo": "files"
        }))
        .expect("shared permission options should deserialize");

        assert_eq!(parse_remote_permission_mode(&options.mode).unwrap(), 0o640);
        assert!(options.recursive);
        assert!(matches!(
            options.apply_to,
            Some(PermissionApplyTarget::Files)
        ));
    }

    #[test]
    fn rejects_legacy_permissions_field_instead_of_defaulting_to_0755() {
        let options = serde_json::from_value::<RemotePermissionChangeOptions>(serde_json::json!({
            "permissions": 384,
            "recursive": false
        }));
        assert!(options.is_err());
    }

    #[test]
    fn validates_octal_permission_modes() {
        assert_eq!(parse_remote_permission_mode("600").unwrap(), 0o600);
        assert_eq!(parse_remote_permission_mode("755").unwrap(), 0o755);
        assert!(parse_remote_permission_mode("888").is_err());
        assert!(parse_remote_permission_mode("75").is_err());
    }
}

#[cfg(test)]
mod serial_port_contract_tests {
    use crate::services::serial_ports::map_serial_port_info;

    #[test]
    fn maps_usb_metadata_without_accessing_hardware() {
        let item = map_serial_port_info(tokio_serial::SerialPortInfo {
            port_name: "/dev/cu.test".to_string(),
            port_type: tokio_serial::SerialPortType::UsbPort(tokio_serial::UsbPortInfo {
                vid: 0x1234,
                pid: 0xabcd,
                serial_number: Some("SN-1".to_string()),
                manufacturer: Some("Test Vendor".to_string()),
                product: Some("Test Adapter".to_string()),
            }),
        });

        assert_eq!(item.port_name, "/dev/cu.test");
        assert_eq!(item.port_type, "usb");
        assert_eq!(item.vendor_id, Some(0x1234));
        assert_eq!(item.product_id, Some(0xabcd));
        assert_eq!(item.manufacturer.as_deref(), Some("Test Vendor"));
        assert_eq!(item.product.as_deref(), Some("Test Adapter"));
        assert_eq!(item.serial_number.as_deref(), Some("SN-1"));

        let serialized = serde_json::to_value(item).expect("serial port item should serialize");
        assert_eq!(serialized["portName"], "/dev/cu.test");
        assert_eq!(serialized["vendorId"], 0x1234);
        assert_eq!(serialized["productId"], 0xabcd);
    }
}

#[cfg(test)]
mod external_url_tests {
    use super::validate_external_url;

    #[test]
    fn external_url_policy_accepts_only_web_links() {
        for allowed in [
            "https://github.com/St0ff3l/fileterm",
            "http://127.0.0.1/docs",
        ] {
            assert!(validate_external_url(allowed).is_ok());
        }
        for denied in [
            "file:///etc/passwd",
            "ssh://example.com",
            "javascript:alert(1)",
        ] {
            assert!(validate_external_url(denied).is_err());
        }
        assert!(validate_external_url("not a url").is_err());
    }
}

#[cfg(test)]
mod background_session_tests {
    use super::{
        attach_background_session_in_tabs, detach_session_to_background_in_tabs,
        next_visible_top_level_tab_id,
    };
    use crate::services::{WorkspaceSessionSource, WorkspaceTab, WorkspaceTabStatus};

    fn tab(id: &str, is_background: bool) -> WorkspaceTab {
        WorkspaceTab {
            id: id.to_string(),
            profile_id: "profile-1".to_string(),
            session_type: "ssh".to_string(),
            title: "Server".to_string(),
            layout: "terminal-file".to_string(),
            status: WorkspaceTabStatus::Connected,
            is_background,
            source: None,
            pane_root: None,
            pane_root_tab_id: None,
        }
    }

    fn external_tab(id: &str, is_background: bool) -> WorkspaceTab {
        let mut tab = tab(id, is_background);
        tab.source = Some(WorkspaceSessionSource::Cli);
        tab
    }

    #[test]
    fn attaching_background_session_only_changes_visibility_and_returns_root_id() {
        let mut tabs = vec![tab("background", true), tab("visible", false)];

        assert_eq!(
            attach_background_session_in_tabs(&mut tabs, "background").unwrap(),
            "background"
        );
        assert!(!tabs[0].is_background);
        assert!(!tabs[1].is_background);
    }

    #[test]
    fn attaching_unknown_session_is_rejected() {
        let mut tabs = vec![tab("background", true)];

        assert!(attach_background_session_in_tabs(&mut tabs, "missing").is_err());
        assert!(tabs[0].is_background);
    }

    #[test]
    fn detaching_external_session_only_changes_visibility() {
        let mut tabs = vec![external_tab("external", false), tab("visible", false)];

        assert_eq!(
            detach_session_to_background_in_tabs(&mut tabs, "external").unwrap(),
            "external"
        );
        assert!(tabs[0].is_background);
        assert_eq!(
            next_visible_top_level_tab_id(&tabs, "external"),
            Some("visible".to_string())
        );
    }

    #[test]
    fn fallback_skips_hidden_tabs_and_split_children() {
        let mut child = tab("child", false);
        child.pane_root_tab_id = Some("visible".into());
        let tabs = vec![tab("visible", false), child, tab("hidden", true)];
        assert_eq!(
            next_visible_top_level_tab_id(&tabs, "closed").as_deref(),
            Some("visible")
        );
        assert_eq!(next_visible_top_level_tab_id(&tabs, "visible"), None);
    }

    #[test]
    fn detaching_gui_session_is_rejected() {
        let mut tabs = vec![tab("gui", false)];

        assert!(detach_session_to_background_in_tabs(&mut tabs, "gui").is_err());
        assert!(!tabs[0].is_background);
    }
}
