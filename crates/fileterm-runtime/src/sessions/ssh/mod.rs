//! SSH session implementation.
//!
//! Only the APIs consumed by other `sessions` and `commands` modules are
//! exported here. The protocol implementation stays private to this directory.

mod session;

pub(crate) use session::{probe_proxy_target, validate_proxy_credentials};

pub(crate) const SFTP_PATH_NOT_FOUND: &str = "SFTP path not found (no such file)";

#[cfg(feature = "desktop-tools")]
pub(crate) use session::shell_file_path_candidates;
pub(crate) use session::{
    effective_remote_file_type, has_proxy_assignment_jump_conflict, is_sftp_path_not_found_message,
    persist_new_profile_with_ssh_route, probe_ssh_route_policy, resolve_ssh_route,
    run_standalone_tunnel, save_ssh_route_policy, shell_cwd_sftp_path_candidates,
    ssh_route_policy_snapshot, synology_volume_prefix, validate_ssh_route_profile,
};
pub use session::{
    format_unix_ts, list_dir, start_sftp_worker, start_ssh_worker, test_connection,
    test_sftp_connection, SshRoutePolicy, SshRoutePolicySnapshot,
};
#[cfg(feature = "remote-desktop")]
pub(crate) use session::{forward_desktop_stream, request_rdp_certificate_trust, DesktopForward};

/// A possible match for display purposes only. The SFTP worker resolves the actual path.
pub fn is_sftp_cwd_candidate(cwd: &str, remote_path: &str) -> bool {
    shell_cwd_sftp_path_candidates(cwd)
        .iter()
        .any(|candidate| candidate == remote_path)
}
