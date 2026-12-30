#[cfg(not(feature = "desktop"))]
pub(super) use super::native::Update;
use super::{
    current_version, get_status, is_newer, is_portable_build, routes, set_status, status_error,
    status_not_available, AppError, AppHandle, DownloadedUpdate, RoutePreferences,
    ALL_RELEASES_PAGE, IN_APP_UPDATE_MODE, RELEASE_PAGE_UPDATE_MODE,
};
use crate::services::workspace::WorkspaceState;
use serde_json::{json, Value};
#[cfg(feature = "desktop")]
pub(super) use tauri_plugin_updater::Update;

pub(super) const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Network,
    Integrity,
}

impl Failure {
    fn permits_retry(self, index: usize, order: &[String]) -> bool {
        self == Self::Network && index + 1 < order.len()
    }
}

fn check_size(received: u64, expected: Option<u64>) -> Result<(), Failure> {
    if received > expected.unwrap_or(MAX_PACKAGE_BYTES).min(MAX_PACKAGE_BYTES) {
        return Err(Failure::Integrity);
    }
    Ok(())
}

pub struct DownloadPlan {
    prefs: RoutePreferences,
    manifest: Value,
    order: Vec<String>,
    update: Update,
    size: Option<u64>,
}

pub(super) async fn prepare(
    app: &AppHandle,
    channel: &str,
    prefs: RoutePreferences,
    report: &routes::Report,
) -> Value {
    let state = app.state::<WorkspaceState>();
    *state.update_plan.lock().await = None;
    let current = current_version(app);
    let fail = |msg: &str| status_error(app, IN_APP_UPDATE_MODE, channel, msg);
    let release_page = |tag: &str, version: &str| {
        json!({
            "state":"available", "currentVersion": current, "updateChannel":channel,
            "updateMode":RELEASE_PAGE_UPDATE_MODE,"isPortable":is_portable_build(),
            "availableVersion":version,"releaseTag":tag,"releaseUrl":format!("{ALL_RELEASES_PAGE}/tag/{tag}")
        })
    };
    let Some(route) = report.order.first() else {
        // Only an official release lacking a manifest can use the manual page.
        if report
            .rows
            .iter()
            .any(|r| r["route"] == "github" && r["state"] == "missing")
        {
            if let Some(release) = &report.release {
                let version = release.version.to_string();
                if is_newer(&version, &current) {
                    return release_page(&release.tag_name, &version);
                }
                return status_not_available(app, IN_APP_UPDATE_MODE, channel);
            }
        }
        return fail("没有可验证的更新线路，请检查网络或切换线路。");
    };
    let Some(manifest) = &report.manifest else {
        return fail("更新清单无效");
    };
    let version = manifest["version"].as_str().unwrap_or_default();
    if !is_newer(version, &current) {
        if channel == "beta" && !report.known_tag {
            return fail("只能确认稳定版，无法确认最新测试版，请稍后重试。");
        }
        return status_not_available(app, IN_APP_UPDATE_MODE, channel);
    }
    let tag = format!("v{version}");
    let signed = manifest.get("filetermManifestVersion").is_some();
    #[cfg(not(feature = "desktop"))]
    let update = match Update::select(app, manifest, version) {
        Ok(Some(update)) => update,
        Ok(None) => return release_page(&tag, version),
        Err(error) => return fail(error),
    };
    #[cfg(feature = "desktop")]
    let update = {
        use super::updater_for_release;
        use tauri_plugin_updater::Error;
        let updater = match updater_for_release(app, &tag) {
            Ok(updater) => updater,
            Err(_) => return release_page(&tag, version),
        };
        // Signed manifests are already authenticated. Restore directly, with
        // Tauri enforcing version-bound package signatures. Legacy packages
        // require an online check against GitHub itself, never a proxy.
        let resolved = if signed {
            updater.restore_update(manifest.clone())
        } else {
            updater.check().await
        };
        match resolved {
            Ok(Some(update)) if update.raw_json == *manifest => update,
            Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => {
                return release_page(&tag, version)
            }
            _ => return fail("无法确认更新清单，请重新检查。"),
        }
    };
    let size = manifest["platforms"]
        .as_object()
        .and_then(|entries| {
            entries.values().find(|entry| {
                entry["url"] == update.download_url.as_str()
                    && entry["signature"] == update.signature
            })
        })
        .and_then(|entry| entry["size"].as_u64());
    if signed && size.is_none() {
        return fail("无法确认更新包大小。");
    }
    let mut status = release_page(&tag, version);
    status["updateMode"] = json!(IN_APP_UPDATE_MODE);
    status["updateRoute"] = json!(route);
    *state.update_plan.lock().await = Some(DownloadPlan {
        prefs,
        manifest: manifest.clone(),
        order: report.order.clone(),
        update,
        size,
    });
    status
}

async fn attempt(
    app: &AppHandle,
    plan: &DownloadPlan,
    route: &str,
    status: &Value,
) -> Result<Vec<u8>, Failure> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent("FileTerm-Tauri")
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|_| Failure::Network)?;
    let url = routes::routed(route, plan.update.download_url.as_str());
    let mut response = client.get(url).send().await.map_err(|_| Failure::Network)?;
    if !response.status().is_success() {
        return Err(Failure::Network);
    }
    if let Some(len) = response.content_length() {
        check_size(len, plan.size)?;
    }
    let total = plan.size.or(response.content_length()).filter(|n| *n > 0);
    let mut bytes = Vec::new();
    let mut progress_status = status.clone();
    let mut last = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Network)? {
        let received = bytes.len() as u64 + chunk.len() as u64;
        check_size(received, plan.size)?;
        bytes.extend_from_slice(&chunk);
        let progress = total.map_or(0, |n| (received * 100 / n).min(99));
        if progress != last {
            last = progress;
            progress_status["progress"] = json!(progress);
            set_status(app, progress_status.clone()).await;
        }
    }
    if plan.size.is_some_and(|n| n != bytes.len() as u64) {
        return Err(Failure::Integrity);
    }
    plan.update.verify(&bytes).map_err(|_| Failure::Integrity)?;
    Ok(bytes)
}

pub(super) async fn run(app: &AppHandle) -> Result<(), AppError> {
    let state = app.state::<WorkspaceState>();
    let _guard = state.update_operation.lock().await;
    let mut status = get_status(app).await;
    if status["state"] != "available" {
        return Ok(());
    }
    if super::current_update_mode(&status) == RELEASE_PAGE_UPDATE_MODE {
        return super::open_release_page(app).await;
    }
    let prefs = match crate::commands::app_get_ui_preferences(app.clone()) {
        Ok(prefs) => prefs,
        Err(_) => {
            set_status(
                app,
                status_error(
                    app,
                    IN_APP_UPDATE_MODE,
                    &super::update_channel(app),
                    "读取更新线路失败，请重新检查。",
                ),
            )
            .await;
            return Ok(());
        }
    };
    let channel = &prefs.update_channel;
    let fail = |msg: &str| status_error(app, IN_APP_UPDATE_MODE, channel, msg);
    let Some(mut plan) = state.update_plan.lock().await.take() else {
        set_status(app, fail("下载计划已失效，请重新检查。")).await;
        return Ok(());
    };
    if status["updateChannel"] != *channel {
        set_status(app, fail("更新通道已更改，请重新检查更新。")).await;
        return Ok(());
    }
    status["state"] = json!("downloading");
    status["progress"] = json!(0);
    if prefs.update_routes != plan.prefs {
        status["updateRoute"] = Value::Null;
        set_status(app, status.clone()).await;
        match routes::measure(app, &prefs.update_routes, channel).await {
            Ok(report)
                if report.manifest.as_ref() == Some(&plan.manifest) && !report.order.is_empty() =>
            {
                status["routeReport"] = report.snapshot(channel);
                plan.order = report.order;
            }
            _ => {
                set_status(app, fail("新线路无法验证原更新，请重新检查。")).await;
                return Ok(());
            }
        }
    }
    for (index, route) in plan.order.iter().enumerate() {
        status["progress"] = json!(0);
        status["updateRoute"] = json!(route);
        status["switchedRoute"] = json!(index > 0);
        set_status(app, status.clone()).await;
        match attempt(app, &plan, route, &status).await {
            Ok(bytes) => {
                let pending = DownloadedUpdate {
                    update: plan.update,
                    bytes,
                };
                *state.downloaded_update.lock().await = Some(pending);
                status["state"] = json!("downloaded");
                status["progress"] = json!(100);
                set_status(app, status).await;
                crate::services::logging::info(
                    app,
                    "update",
                    "signed update downloaded and verified",
                );
                return Ok(());
            }
            Err(failure) if failure.permits_retry(index, &plan.order) => continue,
            Err(failure) => {
                status["state"] = json!("error");
                status["message"] = json!(if failure == Failure::Network {
                    "下载线路不可用，请重新检查或切换线路。"
                } else {
                    "更新清单或安装包校验失败，已停止下载。"
                });
                set_status(app, status).await;
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_network_errors_can_advance_to_a_remaining_route() {
        let routes = vec![String::from("mirror"), String::from("github")];
        assert!(Failure::Network.permits_retry(0, &routes));
        assert!(!Failure::Network.permits_retry(1, &routes));
        assert!(!Failure::Network.permits_retry(0, &routes[..1]));
        assert!(!Failure::Integrity.permits_retry(0, &routes));
    }
    #[test]
    fn rejects_excess_data_before_buffering() {
        assert_eq!(check_size(12, Some(12)), Ok(()));
        assert_eq!(check_size(13, Some(12)), Err(Failure::Integrity));
        assert_eq!(
            check_size(MAX_PACKAGE_BYTES + 1, None),
            Err(Failure::Integrity)
        );
    }
}
