use super::*;

#[tokio::test]
async fn operation_publishes_connected_state_by_tab() {
    let registry = ConnectionOperationRegistry::default();
    let handle = registry.begin("profile-1").await;
    registry.attach_tab(&handle.id, "tab-1").await.unwrap();
    let mut receiver = registry.info(&handle.id).await.unwrap().receiver;
    registry
        .publish_for_tab("tab-1", ConnectionOperationState::Connected)
        .await;
    receiver.changed().await.unwrap();
    assert_eq!(*receiver.borrow(), ConnectionOperationState::Connected);
}

#[tokio::test]
async fn terminal_operation_state_is_not_overwritten_by_later_disconnect() {
    let registry = ConnectionOperationRegistry::default();
    let handle = registry.begin("profile-1").await;
    registry.attach_tab(&handle.id, "tab-1").await.unwrap();
    let mut receiver = registry.info(&handle.id).await.unwrap().receiver;
    registry
        .publish_for_tab("tab-1", ConnectionOperationState::Connected)
        .await;
    registry
        .fail_for_tab("tab-1", FILETERM_CONNECTION_FAILED)
        .await;
    receiver.changed().await.unwrap();
    assert_eq!(*receiver.borrow(), ConnectionOperationState::Connected);
}

#[tokio::test]
async fn begin_or_join_reuses_one_profile_flight_until_tab_is_forgotten() {
    let registry = ConnectionOperationRegistry::default();
    let (first, first_created) = registry.begin_or_join("profile-1").await;
    let (second, second_created) = registry.begin_or_join("profile-1").await;
    assert!(first_created);
    assert!(!second_created);
    assert_eq!(first.id, second.id);

    registry.attach_tab(&first.id, "tab-1").await.unwrap();
    registry
        .publish_for_tab("tab-1", ConnectionOperationState::Connected)
        .await;
    let (connected, connected_created) = registry.begin_or_join("profile-1").await;
    assert!(!connected_created);
    assert_eq!(connected.id, first.id);

    registry.forget_tab("tab-1").await;
    let (after_close, after_close_created) = registry.begin_or_join("profile-1").await;
    assert!(after_close_created);
    assert_ne!(after_close.id, first.id);
}

#[tokio::test]
async fn failed_profile_flight_can_be_retried() {
    let registry = ConnectionOperationRegistry::default();
    let (first, first_created) = registry.begin_or_join("profile-1").await;
    assert!(first_created);
    registry
        .fail_for_operation(&first.id, FILETERM_CONNECTION_FAILED)
        .await;

    let (retry, retry_created) = registry.begin_or_join("profile-1").await;
    assert!(retry_created);
    assert_ne!(retry.id, first.id);
}

#[tokio::test]
async fn forgetting_pending_tab_notifies_waiters_of_failure() {
    let registry = ConnectionOperationRegistry::default();
    let (handle, _) = registry.begin_or_join("profile-1").await;
    registry.attach_tab(&handle.id, "tab-1").await.unwrap();
    let mut receiver = registry.info(&handle.id).await.unwrap().receiver;

    registry.forget_tab("tab-1").await;
    receiver.changed().await.unwrap();
    assert_eq!(
        *receiver.borrow(),
        ConnectionOperationState::Failed {
            code: FILETERM_CONNECTION_CANCELLED.to_string()
        }
    );
}

#[test]
fn tcp_errors_are_classified_before_formatting_or_localization() {
    use std::io::ErrorKind::*;
    for (kind, code) in [
        (HostUnreachable, SSH_TCP_UNREACHABLE),
        (NetworkUnreachable, SSH_TCP_UNREACHABLE),
        (NetworkDown, SSH_TCP_UNREACHABLE),
        (ConnectionRefused, SSH_TCP_REFUSED),
        (TimedOut, SSH_TCP_TIMEOUT),
        (PermissionDenied, SSH_TCP_PERMISSION_DENIED),
        (Other, SSH_TCP_FAILED),
    ] {
        assert_eq!(ssh_tcp_error_code(kind), code);
    }
    #[cfg(target_os = "macos")]
    assert_eq!(
        ssh_tcp_error_code(std::io::Error::from_raw_os_error(65).kind()),
        SSH_TCP_UNREACHABLE
    );
}

#[test]
fn auto_reconnect_stops_on_authentication_or_interaction_failures() {
    for code in [
        SSH_AUTH_FAILURE,
        SSH_AUTH_INCOMPLETE,
        SSH_CREDENTIALS_CANCELLED,
        SSH_CREDENTIALS_TIMEOUT,
        SSH_CREDENTIALS_NEEDED,
        SSH_INTERACTION_CLOSED,
        SSH_HOST_VERIFICATION_CANCELLED,
        FILETERM_CONNECTION_CANCELLED,
        SSH_TCP_PERMISSION_DENIED,
    ] {
        assert!(!ssh_allows_auto_reconnect(code), "{code}");
    }
    assert!(ssh_allows_auto_reconnect(SSH_TCP_UNREACHABLE));
}
