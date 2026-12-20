//! Platform-specific application updates.
//!
//! Windows installers use Tauri's signed updater and keep a verified package
//! in memory until the user confirms the restart. Portable Windows builds
//! download a separately signed EXE and replace it after exit. macOS uses the
//! same signed download flow with a recoverable app backup. Linux AppImage, DEB
//! and RPM packages use signed, format-specific updates; other builds open Releases.

use crate::runtime::AppHandle;
use semver::Version;
use serde::Deserialize;

use crate::AppError;

#[cfg(all(feature = "desktop", any(test, target_os = "windows")))]
pub mod portable;

#[cfg(all(feature = "desktop", target_os = "macos"))]
mod macos;

#[cfg(all(feature = "desktop", any(target_os = "linux", all(test, unix))))]
mod linux;

const RELEASES_API: &str = "https://api.github.com/repos/St0ff3l/fileterm/releases?per_page=100";
const LATEST_RELEASE_PAGE: &str = "https://github.com/St0ff3l/fileterm/releases/latest";
const ALL_RELEASES_PAGE: &str = "https://github.com/St0ff3l/fileterm/releases";
#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
const RELEASE_DOWNLOAD_BASE: &str = "https://github.com/St0ff3l/fileterm/releases/download";
const DEFAULT_UPDATE_CHANNEL: &str = "beta";
const RELEASE_PAGE_UPDATE_MODE: &str = "release-page";
#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
const IN_APP_UPDATE_MODE: &str = "in-app";

#[derive(Clone, Debug, Deserialize)]
struct GithubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

#[derive(Clone, Debug)]
struct SelectedRelease {
    tag_name: String,
    version: Version,
    html_url: String,
}

#[derive(Clone, Debug)]
struct UpdateSelection {
    channel: String,
    release: SelectedRelease,
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
pub struct DownloadedUpdate {
    update: tauri_plugin_updater::Update,
    bytes: Vec<u8>,
}

fn current_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

fn normalize_update_channel(value: &str) -> &'static str {
    match value {
        "beta" => "beta",
        _ => DEFAULT_UPDATE_CHANNEL,
    }
}

fn update_channel(app: &AppHandle) -> String {
    crate::commands::app_get_ui_preferences(app.clone())
        .map(|preferences| normalize_update_channel(&preferences.update_channel).to_string())
        .unwrap_or_else(|_| DEFAULT_UPDATE_CHANNEL.to_string())
}

#[cfg(any(test, target_os = "windows"))]
fn windows_update_target_for_portable(
    is_portable: bool,
    architecture: &str,
) -> Option<&'static str> {
    if !is_portable {
        return None;
    }

    match architecture {
        "aarch64" => Some("windows-aarch64-portable"),
        _ => Some("windows-x86_64-portable"),
    }
}

#[cfg(target_os = "windows")]
fn is_portable_build() -> bool {
    crate::storage::portable_config_directory().is_some()
}

#[cfg(not(target_os = "windows"))]
const fn is_portable_build() -> bool {
    false
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
fn primary_update_mode(app: &AppHandle) -> &'static str {
    if app.is_web() {
        return RELEASE_PAGE_UPDATE_MODE;
    }
    #[cfg(target_os = "linux")]
    if let Some(tauri_app) = app.tauri() {
        if linux::update_target(tauri_app).is_none() {
            return RELEASE_PAGE_UPDATE_MODE;
        }
    }
    IN_APP_UPDATE_MODE
}

#[cfg(not(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
)))]
const fn primary_update_mode(_: &AppHandle) -> &'static str {
    RELEASE_PAGE_UPDATE_MODE
}

fn initial_update_message(update_mode: &str) -> &'static str {
    if update_mode == RELEASE_PAGE_UPDATE_MODE {
        "检查 GitHub Release；安装将通过发布页完成。"
    } else {
        "下载并验证签名，确认重启后安装更新。"
    }
}

const STORE_BUILD: bool = cfg!(target_os = "windows") && option_env!("FILETERM_MSIX").is_some();

fn initial_status(app: &AppHandle) -> serde_json::Value {
    let channel = update_channel(app);
    if STORE_BUILD {
        let mut status = status_not_available(app, RELEASE_PAGE_UPDATE_MODE, &channel);
        status["releaseUrl"] = serde_json::json!("https://apps.microsoft.com/detail/9P4T134BBDBR");
        status["message"] =
            serde_json::json!("Microsoft Store manages updates for this installation.");
        return status;
    }
    let update_mode = primary_update_mode(app);

    #[cfg(target_os = "windows")]
    if is_portable_build() {
        if let Some(error) = portable::previous_error() {
            return status_error(app, update_mode, &channel, error);
        }
    }

    serde_json::json!({
        "state": "idle",
        "currentVersion": current_version(app),
        "updateMode": update_mode,
        "isPortable": is_portable_build(),
        "updateChannel": channel,
        "message": initial_update_message(update_mode),
    })
}

async fn set_status(app: &AppHandle, status: serde_json::Value) {
    *app.state::<crate::services::workspace::WorkspaceState>()
        .update_status
        .write()
        .await = Some(status.clone());
    let _ = app.emit("app:update-status", status);
}

pub async fn get_status(app: &AppHandle) -> serde_json::Value {
    app.state::<crate::services::workspace::WorkspaceState>()
        .update_status
        .write()
        .await
        .get_or_insert_with(|| initial_status(app))
        .clone()
}

fn parse_version(value: &str) -> Option<Version> {
    Version::parse(value.trim().trim_start_matches(['v', 'V'])).ok()
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
fn fallback_release_page(channel: &str) -> &'static str {
    if channel == "beta" {
        ALL_RELEASES_PAGE
    } else {
        LATEST_RELEASE_PAGE
    }
}

fn status_error(
    app: &AppHandle,
    update_mode: &str,
    channel: &str,
    message: impl Into<String>,
) -> serde_json::Value {
    serde_json::json!({
        "state": "error",
        "currentVersion": current_version(app),
        "updateMode": update_mode,
        "updateChannel": channel,
        "message": message.into(),
    })
}

fn status_not_available(app: &AppHandle, update_mode: &str, channel: &str) -> serde_json::Value {
    serde_json::json!({
        "state": "not-available",
        "currentVersion": current_version(app),
        "updateMode": update_mode,
        "updateChannel": channel,
    })
}

fn select_release(releases: Vec<GithubRelease>, channel: &str) -> Option<SelectedRelease> {
    releases
        .into_iter()
        .filter_map(|release| {
            if release.draft {
                return None;
            }
            let version = parse_version(&release.tag_name)?;
            if channel != "beta" && (release.prerelease || !version.pre.is_empty()) {
                return None;
            }
            let html_url = if release.html_url.trim().is_empty() {
                format!("{ALL_RELEASES_PAGE}/tag/{}", release.tag_name)
            } else {
                release.html_url
            };
            Some(SelectedRelease {
                tag_name: release.tag_name,
                version,
                html_url,
            })
        })
        .max_by(|left, right| {
            left.version
                .cmp(&right.version)
                .then_with(|| left.tag_name.cmp(&right.tag_name))
        })
}

async fn fetch_release_selection(app: &AppHandle) -> Result<UpdateSelection, String> {
    let channel = update_channel(app);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("FileTerm-Tauri")
        .build()
        .map_err(|error| format!("更新检查初始化失败: {error}"))?;
    let response = client
        .get(RELEASES_API)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| format!("更新检查失败: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("更新检查失败 ({})", response.status()));
    }
    let releases: Vec<GithubRelease> = response
        .json()
        .await
        .map_err(|error| format!("更新元数据无效: {error}"))?;
    let release = select_release(releases, &channel)
        .ok_or_else(|| format!("没有找到符合“{channel}”更新通道的 Release"))?;
    Ok(UpdateSelection { channel, release })
}

async fn check_release_page_update(app: &AppHandle) -> serde_json::Value {
    let selection = match fetch_release_selection(app).await {
        Ok(selection) => selection,
        Err(error) => {
            let channel = update_channel(app);
            return status_error(app, "release-page", &channel, error);
        }
    };
    let current = current_version(app);
    let version = selection.release.version.to_string();
    if !is_newer(&version, &current) {
        return status_not_available(app, "release-page", &selection.channel);
    }
    serde_json::json!({
        "state": "available",
        "currentVersion": current,
        "updateMode": RELEASE_PAGE_UPDATE_MODE,
        "isPortable": is_portable_build(),
        "updateChannel": selection.channel,
        "availableVersion": version,
        "releaseTag": selection.release.tag_name,
        "releaseUrl": selection.release.html_url,
    })
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
fn updater_manifest_url(tag: &str) -> Result<url::Url, String> {
    let mut endpoint =
        url::Url::parse(RELEASE_DOWNLOAD_BASE).map_err(|error| format!("更新地址无效: {error}"))?;
    {
        let mut segments = endpoint
            .path_segments_mut()
            .map_err(|_| "更新地址不支持路径追加".to_string())?;
        segments.push(tag).push("latest.json");
    }
    Ok(endpoint)
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
fn updater_for_release(
    app: &AppHandle,
    tag: &str,
) -> Result<tauri_plugin_updater::Updater, String> {
    use tauri_plugin_updater::UpdaterExt;

    let tauri_app = app
        .tauri()
        .ok_or_else(|| "当前运行环境不支持应用内更新".to_string())?;
    let endpoint = updater_manifest_url(tag)?;
    let builder = tauri_app.updater_builder();
    #[cfg(target_os = "windows")]
    let builder =
        match windows_update_target_for_portable(is_portable_build(), std::env::consts::ARCH) {
            Some(target) => builder.target(target),
            None => builder,
        };
    #[cfg(target_os = "linux")]
    let builder =
        builder.target(linux::update_target(tauri_app).ok_or("当前安装格式不支持应用内更新")?);
    let updater = builder
        .timeout(std::time::Duration::from_secs(20))
        .configure_client(|client| {
            client
                .connect_timeout(std::time::Duration::from_secs(15))
                .read_timeout(std::time::Duration::from_secs(60))
        })
        .endpoints(vec![endpoint])
        .map_err(|error| format!("更新地址配置失败: {error}"))?
        .build()
        .map_err(|error| format!("自动更新初始化失败: {error}"))?;
    Ok(updater)
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
async fn check_signed_update(app: &AppHandle) -> serde_json::Value {
    let selection = match fetch_release_selection(app).await {
        Ok(selection) => selection,
        Err(error) => {
            let channel = update_channel(app);
            return status_error(app, "in-app", &channel, error);
        }
    };
    let current = current_version(app);
    let version = selection.release.version.to_string();
    if !is_newer(&version, &current) {
        return status_not_available(app, "in-app", &selection.channel);
    }

    let updater = match updater_for_release(app, &selection.release.tag_name) {
        Ok(updater) => updater,
        Err(error) => {
            crate::services::logging::warn(
                app,
                "update",
                format!("in-app updater unavailable, using release page fallback: {error}"),
            );
            let mut fallback = check_release_page_update(app).await;
            if fallback.get("state").and_then(serde_json::Value::as_str) == Some("available") {
                fallback["message"] = serde_json::Value::String(
                    "自动更新暂不可用，已切换到 GitHub 下载。".to_string(),
                );
            }
            return fallback;
        }
    };

    match updater.check().await {
        Ok(Some(update)) => serde_json::json!({
            "state": "available",
            "currentVersion": current,
            "updateMode": "in-app",
            "updateChannel": selection.channel,
            "availableVersion": update.version,
            "releaseTag": selection.release.tag_name,
            "releaseUrl": selection.release.html_url,
        }),
        Ok(None) => status_not_available(app, "in-app", &selection.channel),
        Err(error) => {
            crate::services::logging::warn(
                app,
                "update",
                format!("in-app update check failed, using release page fallback: {error}"),
            );
            let mut fallback = check_release_page_update(app).await;
            if fallback.get("state").and_then(serde_json::Value::as_str) == Some("available") {
                fallback["message"] = serde_json::Value::String(
                    "自动更新暂不可用，已切换到 GitHub 下载。".to_string(),
                );
            }
            fallback
        }
    }
}

pub async fn check(app: &AppHandle) -> Result<serde_json::Value, AppError> {
    if STORE_BUILD {
        return Ok(get_status(app).await);
    }
    let update_check = app
        .state::<crate::services::workspace::WorkspaceState>()
        .update_check
        .clone();
    let check_guard = match update_check.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            // Another window already started the network request. Wait for it
            // instead of issuing a duplicate release/updater request.
            let guard = update_check.lock().await;
            drop(guard);
            return Ok(get_status(app).await);
        }
    };

    let operation = app
        .state::<crate::services::workspace::WorkspaceState>()
        .update_operation
        .clone();
    let _operation_guard = operation.lock().await;

    #[cfg(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    ))]
    {
        app.state::<crate::services::workspace::WorkspaceState>()
            .downloaded_update
            .lock()
            .await
            .take();
    }

    crate::services::logging::info(app, "update", "check started");
    let channel = update_channel(app);
    set_status(
        app,
        serde_json::json!({
            "state": "checking",
            "currentVersion": current_version(app),
            "updateMode": primary_update_mode(app),
            "updateChannel": channel,
        }),
    )
    .await;

    #[cfg(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    ))]
    let status = if primary_update_mode(app) == IN_APP_UPDATE_MODE {
        check_signed_update(app).await
    } else {
        check_release_page_update(app).await
    };
    #[cfg(not(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    )))]
    let status = check_release_page_update(app).await;

    let state = status
        .get("state")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");
    if state == "error" {
        crate::services::logging::warn(app, "update", "check completed state=error");
    } else {
        crate::services::logging::info(app, "update", format!("check completed state={state}"));
    }
    set_status(app, status.clone()).await;
    drop(check_guard);
    Ok(status)
}

pub async fn open_release_page(app: &AppHandle) -> Result<(), AppError> {
    let status = get_status(app).await;
    let url = status
        .get("releaseUrl")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(LATEST_RELEASE_PAGE);
    let result = super::external_links::open_url(app, url).await;
    match &result {
        Ok(()) => crate::services::logging::info(app, "update", "release page opened"),
        Err(error) => crate::services::logging::error(
            app,
            "update",
            format!("open release page failed: {error}"),
        ),
    }
    result
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
fn current_update_mode(status: &serde_json::Value) -> &str {
    status
        .get("updateMode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("in-app")
}

#[cfg(all(
    feature = "desktop",
    any(target_os = "windows", target_os = "macos", target_os = "linux")
))]
async fn download_signed_update(app: &AppHandle) -> Result<(), AppError> {
    let update_operation = app
        .state::<crate::services::workspace::WorkspaceState>()
        .update_operation
        .clone();
    let _operation_guard = update_operation.lock().await;
    let existing_status = get_status(app).await;
    if primary_update_mode(app) == RELEASE_PAGE_UPDATE_MODE
        || current_update_mode(&existing_status) == RELEASE_PAGE_UPDATE_MODE
    {
        return open_release_page(app).await;
    }

    let channel = update_channel(app);
    let status_channel = existing_status
        .get("updateChannel")
        .and_then(serde_json::Value::as_str);
    let status_tag = existing_status
        .get("releaseTag")
        .and_then(serde_json::Value::as_str)
        .filter(|_| status_channel == Some(channel.as_str()))
        .map(str::to_string);
    let status_release_url = existing_status
        .get("releaseUrl")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let (release_tag, release_url) = match status_tag {
        Some(tag) => (
            tag,
            status_release_url.unwrap_or_else(|| fallback_release_page(&channel).to_string()),
        ),
        None => match fetch_release_selection(app).await {
            Ok(selection) => (selection.release.tag_name, selection.release.html_url),
            Err(error) => {
                set_status(app, status_error(app, "in-app", &channel, error)).await;
                return Ok(());
            }
        },
    };

    let updater = match updater_for_release(app, &release_tag) {
        Ok(updater) => updater,
        Err(error) => {
            set_status(app, status_error(app, "in-app", &channel, error)).await;
            return Ok(());
        }
    };
    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => {
            let status = status_not_available(app, "in-app", &channel);
            set_status(app, status).await;
            return Ok(());
        }
        Err(error) => {
            let status = status_error(
                app,
                "in-app",
                &channel,
                format!("重新检查更新失败: {error}"),
            );
            set_status(app, status).await;
            return Ok(());
        }
    };

    let version = update.version.clone();
    let current = current_version(app);
    set_status(
        app,
        serde_json::json!({
            "state": "downloading", "currentVersion": current, "updateMode": "in-app",
            "updateChannel": channel.clone(), "availableVersion": version, "releaseTag": release_tag.clone(),
            "releaseUrl": release_url.clone(), "progress": 0,
        }),
    )
    .await;

    let app_for_progress = app.clone();
    let status_store = app
        .state::<crate::services::workspace::WorkspaceState>()
        .update_status
        .clone();
    let progress_current = current_version(app);
    let progress_version = version.clone();
    let progress_channel = channel.clone();
    let progress_tag = release_tag.clone();
    let progress_url = release_url.clone();
    let mut received = 0_u64;
    let mut last_progress = 0_u64;
    let bytes = update
        .download(
            move |chunk_length, content_length| {
                received = received.saturating_add(chunk_length as u64);
                let progress = content_length
                    .filter(|total| *total > 0)
                    .map(|total| (received.saturating_mul(100) / total).min(100))
                    .unwrap_or(0);
                if progress == last_progress && progress != 100 {
                    return;
                }
                last_progress = progress;
                let status = serde_json::json!({
                    "state": "downloading", "currentVersion": progress_current.clone(),
                    "updateMode": "in-app", "updateChannel": progress_channel.clone(),
                    "availableVersion": progress_version.clone(), "releaseTag": progress_tag.clone(),
                    "releaseUrl": progress_url.clone(),
                    "progress": progress,
                });
                if let Ok(mut current_status) = status_store.try_write() {
                    *current_status = Some(status.clone());
                }
                let _ = app_for_progress.emit("app:update-status", status);
            },
            || {},
        )
        .await;

    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(error) => {
            let status = serde_json::json!({
                "state": "error", "currentVersion": current_version(app), "updateMode": "in-app",
                "updateChannel": channel, "availableVersion": version, "releaseTag": release_tag,
                "releaseUrl": release_url,
                "message": format!("更新包下载或签名验证失败: {error}"),
            });
            set_status(app, status).await;
            crate::services::logging::warn(
                app,
                "update",
                "download or signature verification failed",
            );
            return Ok(());
        }
    };

    *app.state::<crate::services::workspace::WorkspaceState>()
        .downloaded_update
        .lock()
        .await = Some(DownloadedUpdate { update, bytes });
    let status = serde_json::json!({
        "state": "downloaded", "currentVersion": current_version(app), "updateMode": "in-app",
        "updateChannel": channel, "availableVersion": version, "releaseTag": release_tag,
        "releaseUrl": release_url,
    });
    set_status(app, status).await;
    crate::services::logging::info(app, "update", "signed update downloaded and verified");
    Ok(())
}

#[cfg(all(feature = "desktop", target_os = "windows"))]
async fn install_windows_update(app: &AppHandle) -> Result<(), AppError> {
    if primary_update_mode(app) == RELEASE_PAGE_UPDATE_MODE {
        return open_release_page(app).await;
    }

    let update_operation = app
        .state::<crate::services::workspace::WorkspaceState>()
        .update_operation
        .clone();
    let _operation_guard = update_operation.lock().await;
    let Some(tauri_app) = app.tauri() else {
        return open_release_page(app).await;
    };
    if is_portable_build() && !crate::request_file_editors_for_quit(tauri_app).await? {
        return Ok(());
    }
    let pending = app
        .state::<crate::services::workspace::WorkspaceState>()
        .downloaded_update
        .lock()
        .await
        .take();
    let Some(pending) = pending else {
        let status = serde_json::json!({
            "state": "error", "currentVersion": current_version(app), "updateMode": "in-app",
            "message": "没有已验证的更新包，请重新检查更新。",
        });
        set_status(app, status).await;
        return Ok(());
    };

    let result = if is_portable_build() {
        async {
            let prepared = portable::install(&pending.bytes, &pending.update.version).await?;
            // Match normal quit: persist resumable transfer checkpoints and
            // stop session workers before the helper replaces the executable.
            crate::services::transfers::shutdown(app)
                .await
                .map_err(|error| error.to_string())?;
            crate::commands::shutdown_session_workers(app).await;
            prepared.commit();
            Ok(())
        }
        .await
    } else {
        pending
            .update
            .install(pending.bytes)
            .map_err(|error| error.to_string())
    };
    if let Err(error) = result {
        let status = serde_json::json!({
            "state": "error", "currentVersion": current_version(app), "updateMode": "in-app",
            "message": format!("启动更新失败: {error}"),
        });
        set_status(app, status).await;
    } else if is_portable_build() {
        crate::services::logging::info(app, "update", "portable helper ready; exiting for update");
        tauri_app.exit(0);
    }
    Ok(())
}

pub async fn download(app: &AppHandle) -> Result<(), AppError> {
    if STORE_BUILD || app.is_web() {
        return open_release_page(app).await;
    }
    #[cfg(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    ))]
    {
        return download_signed_update(app).await;
    }
    #[cfg(not(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    )))]
    {
        open_release_page(app).await
    }
}

pub async fn install(app: &AppHandle) -> Result<(), AppError> {
    if STORE_BUILD || app.is_web() {
        return open_release_page(app).await;
    }
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    {
        return macos::install(app).await;
    }
    #[cfg(all(feature = "desktop", target_os = "windows"))]
    {
        return install_windows_update(app).await;
    }
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    {
        return linux::install(app).await;
    }
    #[cfg(not(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    )))]
    {
        open_release_page(app).await
    }
}

#[cfg(test)]
mod tests;
