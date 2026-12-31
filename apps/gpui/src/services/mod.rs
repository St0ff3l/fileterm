pub(crate) mod terminal;

use crate::{
    Workspace,
    editor::{
        interfaces::NetworkInterfaces,
        routing::{Request, RouteService},
        shared_routes::EditSavedRoute,
    },
    settings::agent::{AgentHost, AgentLaunch},
};
use fileterm_lib::{commands, sessions::local_terminal::LocalTerminalLaunchOptions};
use gpui_kit::{App, Context, Window};

pub(crate) fn register(cx: &mut App) {
    cx.set_global(NetworkInterfaces(|| {
        commands::app_list_ssh_network_interfaces()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|item| serde_json::to_value(item).map_err(|e| e.to_string()))
            .collect()
    }));
    cx.set_global(EditSavedRoute(Workspace::open_route));
    cx.set_global(RouteService(|app, request| {
        Box::pin(async move {
            let snapshot = match request {
                Request::Read => commands::app_get_ssh_route_policy(app),
                Request::Save { expected, policy } => {
                    commands::app_save_ssh_route_policy(
                        app,
                        serde_json::from_value(expected).map_err(|e| e.to_string())?,
                        serde_json::from_value(policy).map_err(|e| e.to_string())?,
                    )
                    .await
                }
                Request::Probe { profile_id } => {
                    commands::app_probe_ssh_route_policy(app, profile_id).await
                }
            }
            .map_err(|e| e.to_string())?;
            serde_json::to_value(snapshot).map_err(|e| e.to_string())
        })
    }));
    cx.set_global(AgentHost {
        cli_supported: true,
        launch: Some(launch_agent),
    });
    #[cfg(windows)]
    cx.set_global(crate::settings::updates::RouteProbe(|app| {
        Box::pin(async move {
            fileterm_lib::services::updates::probe_routes(&app)
                .await
                .map_err(|e| e.to_string())
        })
    }));
}

fn launch_agent(
    ws: &mut Workspace,
    request: AgentLaunch,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let app = ws.store.app.clone();
    let options = LocalTerminalLaunchOptions {
        title: Some(request.title),
        ..Default::default()
    };
    ws.snapshot_task(
        async move {
            let (id, snapshot) =
                commands::open_local_terminal_with_id(app.clone(), Some(options)).await?;
            commands::app_write_terminal(app, id, format!("{}\r", request.command), None, None)
                .await?;
            Ok(snapshot)
        },
        true,
        w,
        cx,
    );
}
