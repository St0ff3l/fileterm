pub(super) mod client;

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::{
    runtime::AppHandle,
    services::{workspace::WorkspaceState, WorkspaceTabStatus},
};

use super::terminal::set_terminal_state;

// Keep credentials and the original repository together even if a saved profile is edited.
pub(crate) struct Session {
    profile: Value,
    cancel: CancellationToken,
    operation: Mutex<()>,
}

pub(crate) use client::{executable, test_connection};

pub(crate) fn start(tab_id: String, profile: Value, app: AppHandle, cancel: CancellationToken) {
    crate::runtime::spawn(async move {
        let result = tokio::select! {
            biased;
            _ = cancel.cancelled() => return,
            result = test_connection(&profile) => result,
        };
        if let Err(error) = result {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => (),
                _ = set_terminal_state(&app, &tab_id, error, WorkspaceTabStatus::Error) => (),
            }
            return;
        }
        let state = app.state::<WorkspaceState>();
        let url = profile["remotePath"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let session = Arc::new(Session {
            profile,
            cancel,
            operation: Mutex::new(()),
        });
        {
            let mut sessions = state.svn_sessions.write().await;
            if session.cancel.is_cancelled() {
                return;
            }
            sessions.insert(tab_id.clone(), session.clone());
        }
        tokio::select! {
            biased;
            _ = session.cancel.cancelled() => (),
            _ = set_terminal_state(&app, &tab_id, url, WorkspaceTabStatus::Connected) => {
                session.cancel.cancelled().await;
            }
        }
        let mut sessions = state.svn_sessions.write().await;
        if sessions
            .get(&tab_id)
            .is_some_and(|current| Arc::ptr_eq(current, &session))
        {
            sessions.remove(&tab_id);
        }
    });
}

pub(crate) async fn execute(
    app: &AppHandle,
    tab_id: &str,
    request: Value,
) -> Result<Value, String> {
    let session = app
        .state::<WorkspaceState>()
        .svn_sessions
        .read()
        .await
        .get(tab_id)
        .cloned()
        .ok_or("SVN session is disconnected")?;
    let request = serde_json::from_value(request).map_err(|_| "Invalid SVN operation")?;
    let _guard = session
        .operation
        .try_lock()
        .map_err(|_| "SVN operation already running")?;
    tokio::select! {
        biased;
        _ = session.cancel.cancelled() => Err("SVN session is disconnected".into()),
        result = client::run(&session.profile, request) => result,
    }
}
