#[cfg(test)]
mod tests {
    use super::{
        configured_device_mode_for_profile, initial_remote_path_for_profile,
        reconnect_mode_for_profile, remote_path_for_session, should_follow_shell_cwd_by_default,
        ConnectionCapabilities, PaneNode, SplitDirection, TransferRunHandle, WorkspaceState,
        WorkspaceTabStatus,
    };
    use crate::runtime::{StreamChannel, TerminalOutputDelivery};
    use std::sync::{Arc, Mutex};

    #[test]
    fn ssh_is_the_only_session_type_with_tunnel_capability() {
        assert!(ConnectionCapabilities::for_session_type("ssh").tunnels);
        assert!(!ConnectionCapabilities::for_session_type("ftp").tunnels);
        assert!(!ConnectionCapabilities::for_session_type("telnet").tunnels);
        assert!(!ConnectionCapabilities::for_session_type("serial").tunnels);
    }

    #[test]
    fn capabilities_serialize_with_the_core_camel_case_shape() {
        let value = serde_json::to_value(ConnectionCapabilities::for_session_type("ssh")).unwrap();

        assert_eq!(value["resourceMonitoring"], true);
        assert_eq!(value["shellIntegration"], true);
        assert_eq!(value["fileAccess"], true);
        assert_eq!(value["tunnels"], true);
    }

    #[test]
    fn network_device_profiles_expose_only_terminal_and_tunnels() {
        let profile = serde_json::json!({
            "type": "ssh",
            "deviceMode": "network-device"
        });

        assert!(ConnectionCapabilities::is_network_device_profile(&profile));
        assert_eq!(
            ConnectionCapabilities::for_profile(&profile),
            ConnectionCapabilities {
                terminal: true,
                files: false,
                resource_monitoring: false,
                shell_integration: false,
                file_access: false,
                tunnels: true,
            }
        );
    }

    #[test]
    fn missing_or_auto_device_mode_keeps_legacy_server_capabilities() {
        for profile in [
            serde_json::json!({ "type": "ssh" }),
            serde_json::json!({ "type": "ssh", "deviceMode": "auto" }),
        ] {
            assert!(!ConnectionCapabilities::is_network_device_profile(&profile));
            assert_eq!(
                ConnectionCapabilities::for_profile(&profile),
                ConnectionCapabilities::for_session_type("ssh")
            );
        }
    }

    #[test]
    fn tab_status_serializes_to_the_core_union_values() {
        let statuses = [
            (WorkspaceTabStatus::Idle, "idle"),
            (WorkspaceTabStatus::Connecting, "connecting"),
            (WorkspaceTabStatus::Connected, "connected"),
            (WorkspaceTabStatus::Error, "error"),
            (WorkspaceTabStatus::Closed, "closed"),
        ];
        for (status, expected) in statuses {
            assert_eq!(serde_json::to_value(status).unwrap(), expected);
        }
    }

    #[test]
    fn local_terminal_capabilities_expose_only_the_terminal_surface() {
        assert_eq!(
            ConnectionCapabilities::for_session_type("local"),
            ConnectionCapabilities {
                terminal: true,
                files: false,
                resource_monitoring: false,
                shell_integration: false,
                file_access: false,
                tunnels: false,
            }
        );
    }

    #[test]
    fn reconnect_mode_is_present_for_network_profiles() {
        assert_eq!(
            reconnect_mode_for_profile(&serde_json::json!({
                "type": "ssh",
                "reconnectMode": "enter"
            })),
            Some("enter".to_string())
        );
        assert_eq!(
            reconnect_mode_for_profile(&serde_json::json!({ "type": "ssh" })),
            Some("none".to_string())
        );
        assert_eq!(
            reconnect_mode_for_profile(
                &serde_json::json!({ "type": "ftp", "reconnectMode": "auto" })
            ),
            Some("auto".to_string())
        );
        assert_eq!(
            reconnect_mode_for_profile(&serde_json::json!({
                "type": "serial",
                "reconnectMode": "auto"
            })),
            Some("auto".to_string())
        );
    }

    #[test]
    fn configured_device_mode_does_not_publish_auto_before_handshake() {
        assert_eq!(
            configured_device_mode_for_profile(&serde_json::json!({
                "type": "ssh",
                "deviceMode": "network-device"
            })),
            Some("network-device".to_string())
        );
        assert_eq!(
            configured_device_mode_for_profile(&serde_json::json!({
                "type": "ssh",
                "deviceMode": "auto"
            })),
            None
        );
        assert_eq!(
            configured_device_mode_for_profile(&serde_json::json!({ "type": "ftp" })),
            None
        );
    }

    #[test]
    fn initial_remote_path_respects_profile_and_protocol_defaults() {
        assert_eq!(
            initial_remote_path_for_profile(&serde_json::json!({
                "type": "ssh",
                "remotePath": "/srv/app"
            })),
            "/srv/app"
        );
        assert_eq!(
            initial_remote_path_for_profile(&serde_json::json!({ "type": "ssh" })),
            "."
        );
        assert_eq!(
            initial_remote_path_for_profile(&serde_json::json!({ "type": "ftp" })),
            "/"
        );
    }

    #[test]
    fn explicit_remote_path_disables_automatic_shell_cwd_following() {
        assert!(!should_follow_shell_cwd_by_default(&serde_json::json!({
            "remotePath": "/srv/app"
        })));
        for remote_path in ["", ".", "/"] {
            assert!(should_follow_shell_cwd_by_default(&serde_json::json!({
                "remotePath": remote_path
            })));
        }
        assert!(should_follow_shell_cwd_by_default(&serde_json::json!({})));
        assert!(should_follow_shell_cwd_by_default(&serde_json::json!({
            "remotePath": "/srv/app", "followShellCwd": true
        })));
        assert!(!should_follow_shell_cwd_by_default(&serde_json::json!({
            "remotePath": "/", "followShellCwd": false
        })));
        assert_eq!(initial_remote_path_for_profile(&serde_json::json!({
            "type": "ssh", "remotePath": "/srv/app", "followShellCwd": true
        })), ".");
        assert_eq!(initial_remote_path_for_profile(&serde_json::json!({
            "type": "ssh", "remotePath": "/", "followShellCwd": false
        })), "/");
    }

    #[test]
    fn explicit_remote_path_takes_precedence_over_reconnected_session_path() {
        assert_eq!(
            remote_path_for_session(
                &serde_json::json!({ "remotePath": "/srv/app" }),
                Some("/home/user"),
            ),
            "/srv/app"
        );
        assert_eq!(
            remote_path_for_session(
                &serde_json::json!({ "remotePath": "." }),
                Some("/home/user"),
            ),
            "/home/user"
        );
    }

    #[tokio::test]
    async fn terminal_output_channel_preserves_stream_order_under_load() {
        let received = Arc::new(Mutex::new(Vec::new()));
        let received_messages = Arc::clone(&received);
        let state = Arc::new(WorkspaceState::default());
        let receiver_state = Arc::clone(&state);
        let channel_id = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let receiver_id = Arc::clone(&channel_id);
        let channel = StreamChannel::from_test_callback(move |payload: TerminalOutputDelivery| {
            receiver_state.ack_terminal_output(
                "main",
                receiver_id.load(std::sync::atomic::Ordering::Relaxed),
                payload.delivery_id,
            );
            received_messages.lock().unwrap().push(payload);
            Ok(())
        });
        channel_id.store(channel.id(), std::sync::atomic::Ordering::Relaxed);
        state.register_terminal_output_channel("main", channel);

        for index in 0..2_000 {
            state.publish_terminal_output("tab-load", &format!("{index}\r\n"));
            while received.lock().unwrap().len() <= index { tokio::task::yield_now().await; }
        }

        let messages = received.lock().unwrap();
        assert_eq!(messages.len(), 2_000);
        for (index, payload) in messages.iter().enumerate() {
            assert_eq!(payload.tab_id, "tab-load");
            assert_eq!(payload.chunk, format!("{index}\r\n"));
        }
    }

    #[tokio::test]
    async fn ai_session_revision_ignores_output_and_changes_on_target_transition() {
        let state = WorkspaceState::default();

        state.publish_terminal_output("tab-target", "prompt\r\n");
        assert_eq!(state.ai_session_revision("tab-target").await, 0);

        assert_eq!(state.touch_ai_session_revision("tab-target").await, 1);
        state.publish_terminal_output("tab-target", "command output\r\n");
        assert_eq!(state.ai_session_revision("tab-target").await, 1);

        assert_eq!(state.touch_ai_session_revision("tab-target").await, 2);
    }

    #[test]
    fn split_weights_update_only_the_targeted_nested_split() {
        let mut pane_root = PaneNode::Split {
            direction: SplitDirection::Row,
            weights: vec![0.5, 0.5],
            children: vec![
                PaneNode::Leaf {
                    tab_id: "left".to_string(),
                },
                PaneNode::Split {
                    direction: SplitDirection::Column,
                    weights: vec![0.5, 0.5],
                    children: vec![
                        PaneNode::Leaf {
                            tab_id: "top-right".to_string(),
                        },
                        PaneNode::Leaf {
                            tab_id: "bottom-right".to_string(),
                        },
                    ],
                },
            ],
        };

        let before = serde_json::to_value(&pane_root).unwrap();
        for invalid in [
            [-1.0, 2.0],
            [0.0, 1.0],
            [f32::NAN, 1.0],
            [f32::MAX, f32::MAX],
            [f32::MIN_POSITIVE, f32::MAX],
        ] {
            assert!(!pane_root.set_split_weights_at_path(&[1], &invalid));
            assert_eq!(serde_json::to_value(&pane_root).unwrap(), before);
        }
        assert!(pane_root.set_split_weights_at_path(&[1], &[1.0, 3.0]));

        let PaneNode::Split {
            weights, children, ..
        } = pane_root
        else {
            panic!("root should remain a split");
        };
        assert_eq!(weights, vec![0.5, 0.5]);
        let PaneNode::Split {
            weights: nested_weights,
            ..
        } = &children[1]
        else {
            panic!("right pane should remain a split");
        };
        assert_eq!(nested_weights, &vec![0.25, 0.75]);
    }

    #[test]
    fn pane_nodes_serialize_with_the_core_camel_case_shape() {
        let value = serde_json::to_value(PaneNode::Leaf {
            tab_id: "pane-1".to_string(),
        })
        .unwrap();

        assert_eq!(value["kind"], "leaf");
        assert_eq!(value["tabId"], "pane-1");
        assert!(value.get("tab_id").is_none());
    }

    #[tokio::test]
    async fn transfer_run_handle_exposes_cancel_and_waits_for_settlement() {
        let cancel = tokio_util::sync::CancellationToken::new();
        let (settled_tx, settled_rx) = tokio::sync::watch::channel(false);
        let handle = TransferRunHandle {
            generation: 7,
            cancel: cancel.clone(),
            settled: settled_rx,
        };

        handle.cancel.cancel();
        assert!(cancel.is_cancelled());
        tokio::spawn(async move {
            tokio::task::yield_now().await;
            let _ = settled_tx.send(true);
        });

        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            handle.wait_until_settled(),
        )
        .await
        .expect("run settlement should wake all waiters");
    }
}
