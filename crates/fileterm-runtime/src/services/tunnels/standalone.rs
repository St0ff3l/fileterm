use super::{read_tunnels, StoredTunnelProfile, TunnelPaths};
use crate::runtime::AppHandle;
use crate::services::WorkspaceState;
use crate::AppError;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Default)]
pub(crate) struct StandaloneTunnels {
    state: Mutex<TunnelState>,
}

#[derive(Default)]
struct TunnelState {
    shutting_down: bool,
    runs: HashMap<String, TunnelRun>,
}

enum TunnelRun {
    Starting(CancellationToken),
    Running(CancellationToken),
    Stopping,
    Failed(String),
}

impl TunnelRun {
    fn snapshot(&self) -> Value {
        match self {
            Self::Starting(_) => json!({ "status": "starting" }),
            Self::Running(_) => json!({ "status": "running" }),
            Self::Stopping => json!({ "status": "stopping" }),
            Self::Failed(error) => json!({ "status": "error", "error": error }),
        }
    }

    fn active(&self) -> bool {
        !matches!(self, Self::Failed(_))
    }

    fn stop(&mut self) {
        if let Self::Starting(token) | Self::Running(token) = self {
            token.cancel();
            *self = Self::Stopping;
        }
    }
}

impl StandaloneTunnels {
    pub(crate) fn snapshot(&self, id: &str) -> Value {
        self.state
            .lock()
            .unwrap()
            .runs
            .get(id)
            .map(TunnelRun::snapshot)
            .unwrap_or_else(|| json!({ "status": "stopped" }))
    }

    pub(crate) fn ensure_inactive(&self, id: &str) -> Result<(), AppError> {
        if self
            .state
            .lock()
            .unwrap()
            .runs
            .get(id)
            .is_some_and(TunnelRun::active)
        {
            return Err(AppError::Command(
                "Stop the independent SSH tunnel before editing or deleting it".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn forget_failure(&self, id: &str) {
        let mut state = self.state.lock().unwrap();
        if matches!(state.runs.get(id), Some(TunnelRun::Failed(_))) {
            state.runs.remove(id);
        }
    }
}

pub(super) fn read_connection(app: &AppHandle, id: &str) -> Result<Value, AppError> {
    let (profiles, _) = crate::services::profile_ops::read_and_heal_profiles(app)?;
    profiles
        .into_iter()
        .find(|profile| profile["id"].as_str() == Some(id) && profile["type"] == "ssh")
        .ok_or_else(|| AppError::Command("The associated SSH connection no longer exists".into()))
}

pub(crate) fn set_running(app: &AppHandle, id: &str, running: bool) -> Result<Value, AppError> {
    if running {
        let paths = TunnelPaths::for_app(app)?;
        let tunnel = {
            let _guard = paths.lock()?;
            read_tunnels(&paths)?
                .into_iter()
                .find(|tunnel| tunnel.id == id)
                .ok_or_else(|| AppError::Command("Tunnel profile not found".into()))?
        };
        start(app, tunnel, false)?;
    } else {
        let workspace = app.state::<WorkspaceState>();
        let mut state = workspace.standalone_tunnels.state.lock().unwrap();
        if let Some(run) = state.runs.get_mut(id) {
            run.stop();
        }
    }
    let _ = app.emit("tunnels:changed", ());
    Ok(app
        .state::<WorkspaceState>()
        .standalone_tunnels
        .snapshot(id))
}

fn start(app: &AppHandle, tunnel: StoredTunnelProfile, unattended: bool) -> Result<(), AppError> {
    let config = tunnel
        .standalone
        .filter(|_| tunnel.tunnel_type == "ssh")
        .ok_or_else(|| {
            AppError::Command("Choose an SSH connection for this tunnel first".into())
        })?;
    let id = tunnel.id;
    let workspace = app.state::<WorkspaceState>();
    let cancellation = CancellationToken::new();
    {
        let mut state = workspace.standalone_tunnels.state.lock().unwrap();
        if state.shutting_down {
            return Err(AppError::Command("FileTerm is shutting down".into()));
        }
        if state.runs.get(&id).is_some_and(TunnelRun::active) {
            return Ok(());
        }
        state
            .runs
            .insert(id.clone(), TunnelRun::Starting(cancellation.clone()));
    }

    let app = app.clone();
    crate::runtime::spawn(async move {
        let workspace = app.state::<WorkspaceState>();
        let result = async {
            let profile = {
                let _lock = workspace.library_mutation.lock().await;
                let profile = read_connection(&app, &config.connection_id)?;
                crate::commands::resolve_connection_defaults(&app, &profile)?
            };
            crate::sessions::ssh::run_standalone_tunnel(
                &app,
                &profile,
                tunnel.forwards,
                unattended,
                cancellation,
                || {
                    let mut state = workspace.standalone_tunnels.state.lock().unwrap();
                    if let Some(TunnelRun::Starting(token)) = state.runs.get(&id) {
                        let token = token.clone();
                        state.runs.insert(id.clone(), TunnelRun::Running(token));
                        let _ = app.emit("tunnels:changed", ());
                    }
                },
            )
            .await
            .map_err(AppError::Command)
        }
        .await;

        {
            let mut state = workspace.standalone_tunnels.state.lock().unwrap();
            match result {
                Err(error) if !matches!(state.runs.get(&id), Some(TunnelRun::Stopping)) => {
                    state.runs.insert(id, TunnelRun::Failed(error.to_string()));
                }
                _ => {
                    state.runs.remove(&id);
                }
            }
        }
        let _ = app.emit("tunnels:changed", ());
    });
    Ok(())
}

pub fn start_configured(app: &AppHandle) {
    let app = app.clone();
    crate::runtime::spawn(async move {
        let workspace = app.state::<WorkspaceState>();
        let _lock = workspace.library_mutation.lock().await;
        let tunnels = match TunnelPaths::for_app(&app).and_then(|paths| {
            let _guard = paths.lock()?;
            read_tunnels(&paths)
        }) {
            Ok(tunnels) => tunnels,
            Err(error) => {
                crate::services::logging::warn(
                    &app,
                    "tunnel",
                    format!("Unable to load startup tunnels: {error}"),
                );
                return;
            }
        };
        for tunnel in tunnels {
            if tunnel.tunnel_type == "ssh"
                && tunnel
                    .standalone
                    .as_ref()
                    .is_some_and(|config| config.auto_start)
            {
                let _ = start(&app, tunnel, true);
            }
        }
        let _ = app.emit("tunnels:changed", ());
    });
}

pub(crate) fn shutdown(app: &AppHandle) {
    let workspace = app.state::<WorkspaceState>();
    let mut state = workspace.standalone_tunnels.state.lock().unwrap();
    state.shutting_down = true;
    for run in state.runs.values_mut() {
        run.stop();
    }
}
