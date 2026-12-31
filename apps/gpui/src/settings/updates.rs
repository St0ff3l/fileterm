//! Manual checks and route selection. No installer is run by a notification.
use super::{controls::*, *};
use crate::ui::PanelButton as _;
use fileterm_lib::runtime::AppHandle;
use gpui_kit::component::{Disableable, button::ButtonVariants};
use std::{future::Future, pin::Pin};

mod routes;
#[cfg(test)]
mod tests;

type ProbeResult = Pin<Box<dyn Future<Output = Result<Value, String>> + Send>>;
/// services::updates::probe_routes is gated on the desktop updater feature.
pub(crate) struct RouteProbe(pub fn(AppHandle) -> ProbeResult);
impl Global for RouteProbe {}

const RELEASES: &str = "https://github.com/St0ff3l/fileterm/releases";
const STORE: &str = "https://apps.microsoft.com/detail/9P4T134BBDBR";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Status,
    Check,
    Download,
    Install,
    Probe,
}
impl Action {
    fn id(self) -> &'static str {
        match self {
            Self::Status => "read-update",
            Self::Check => "check-update",
            Self::Download => "download-update",
            Self::Install => "install-update",
            Self::Probe => "probe-routes",
        }
    }
    fn allowed(self, status: &Value) -> bool {
        let state = status["state"].as_str().unwrap_or_default();
        match self {
            Self::Status => true,
            Self::Check => {
                matches!(state, "idle" | "error" | "not-available" | "available")
                    && status["releaseUrl"] != STORE
            }
            Self::Download => state == "available" && status["updateMode"] == "in-app",
            Self::Install => state == "downloaded" && status["updateMode"] == "in-app",
            Self::Probe => {
                status["updateMode"] == "in-app"
                    && !matches!(state, "checking" | "downloading" | "unsupported")
            }
        }
    }
}

fn release(status: &Value) -> String {
    let url = status["releaseUrl"].as_str().unwrap_or_default();
    if url == STORE
        || url
            .strip_prefix(RELEASES)
            .and_then(|v| v.strip_prefix("/tag/"))
            .is_some_and(|tag| {
                !tag.is_empty()
                    && tag
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-_+".contains(&c))
            })
    {
        url.into()
    } else {
        RELEASES.into()
    }
}

fn progress(status: &Value) -> f32 {
    status["progress"]
        .as_f64()
        .unwrap_or_default()
        .clamp(0., 100.) as f32
}

fn status_label(status: &Value, zh: bool, auto: bool) -> String {
    let version = status["availableVersion"]
        .as_str()
        .unwrap_or("—")
        .trim_start_matches('v');
    match status["state"].as_str() {
        Some("available") if status["updateMode"] == "release-page" => {
            return if zh {
                format!("发现新版本 v{version}，请打开发布页面下载。")
            } else {
                format!("Version {version} is available. Open the release page to download it.")
            };
        }
        Some("available") => {
            return if zh {
                format!("发现新版本 v{version}，可立即下载。")
            } else {
                format!("Version {version} is available to download.")
            };
        }
        Some("downloaded") => {
            return if zh {
                format!("v{version} 已下载完成，重启后即可完成更新。")
            } else {
                format!("Version {version} is ready. Restart to finish updating.")
            };
        }
        Some("downloading") => {
            let percent = progress(status);
            return if zh {
                format!("正在下载更新（{percent:.0}%）…")
            } else {
                format!("Downloading update ({percent:.0}%)…")
            };
        }
        Some("not-available") => tr(zh, "当前已是最新版本。", "You are up to date."),
        Some("checking") => tr(zh, "正在检查更新…", "Checking for updates…"),
        Some("error") => tr(
            zh,
            "检查或下载更新失败，请检查网络和下载线路。",
            "Unable to check for or download the update. Check connectivity and download routes.",
        ),
        Some("unsupported") => tr(
            zh,
            "当前安装方式不支持应用内更新，请从发布页更新。",
            "This installation does not support in-app updates. Update from the release page.",
        ),
        _ if !auto => tr(
            zh,
            "已关闭启动时自动检查更新。",
            "Automatic update checks at startup are turned off.",
        ),
        _ => tr(
            zh,
            "将在应用启动时自动检查更新。",
            "Updates are checked automatically when the app starts.",
        ),
    }
    .into()
}

fn update_card(p: Palette) -> Div {
    panel()
        .flex_none()
        .gap(unit(12.))
        .px(unit(16.))
        .py(unit(14.))
        .rounded(unit(6.))
        .border_1()
        .border_color(p.border)
        .bg(p.card)
}

fn update_copy(p: Palette, title: &'static str, detail: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(unit(4.))
        .child(
            div()
                .text_size(crate::ui::text(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(crate::ui::text(17.))
                .child(title),
        )
        .child(hint(p, detail).line_height(crate::ui::text(18.)))
}

fn update_preference(
    p: Palette,
    title: &'static str,
    detail: &'static str,
    picker: crate::ui::select::Dropdown,
) -> Div {
    line()
        .flex_wrap()
        .gap(unit(16.))
        .child(update_copy(p, title, detail).flex_basis(unit(240.)))
        .child(div().w(unit(240.)).max_w_full().ml_auto().child(picker))
}

impl Workspace {
    fn update_active(&self, generation: u64) -> bool {
        self.settings_current(generation) && self.settings.tab == "updates"
    }
    fn update_busy(&self) -> bool {
        self.settings.pending()
            || matches!(
                self.settings.draft["status"]["state"].as_str(),
                Some("checking" | "downloading")
            )
    }
    /// app:update-status is emitted during downloads as well as manual checks.
    pub(crate) fn update_status_changed(&mut self, status: Value, cx: &mut Context<Self>) -> bool {
        if !self.update_active(self.settings.generation)
            || status
                .get("updateChannel")
                .is_some_and(|v| v != &self.store.preferences["updateChannel"])
            || !matches!(
                status["state"].as_str(),
                Some(
                    "idle"
                        | "checking"
                        | "not-available"
                        | "available"
                        | "downloading"
                        | "downloaded"
                        | "error"
                        | "unsupported"
                )
            )
        {
            return false;
        }
        self.settings.draft["status"] = status;
        cx.notify();
        true
    }
    fn update_request(&mut self, action: Action, cx: &mut Context<Self>) {
        let probe = cx.try_global::<RouteProbe>().map(|p| p.0);
        if !self.update_active(self.settings.generation)
            || self.settings.pending()
            || !action.allowed(&self.settings.draft["status"])
            || action == Action::Probe && probe.is_none()
        {
            return;
        }
        let Some(ticket) = self.settings.begin(action.id()) else {
            return;
        };
        cx.notify();
        if cfg!(test) {
            return;
        }
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(async move {
            let result = match action {
                Action::Status => commands::app_get_update_status(app).await,
                Action::Check => commands::app_check_for_updates(app).await,
                Action::Download | Action::Install => {
                    let op = if action == Action::Download {
                        commands::app_download_update(app.clone()).await
                    } else {
                        commands::app_install_update(app.clone()).await
                    };
                    match op {
                        Ok(()) => commands::app_get_update_status(app).await,
                        Err(e) => Err(e),
                    }
                }
                Action::Probe => return probe.expect("registered probe")(app).await,
            };
            result.map_err(|e| e.to_string())
        });
        cx.spawn(async move |view, cx| {
            let reply = job.await.unwrap_or_else(|_| Err(String::new()));
            let _ = view.update(cx, |ws, cx| ws.update_reply(ticket, action, reply, cx));
        })
        .detach();
    }
    fn update_reply(
        &mut self,
        ticket: Ticket,
        action: Action,
        result: Result<Value, String>,
        cx: &mut Context<Self>,
    ) {
        if ticket.action != action.id() || self.settings.pending.get("updates") != Some(&ticket) {
            return;
        }
        let current = self.settings.release(ticket);
        cx.notify();
        if !current || !self.update_active(ticket.generation) {
            return;
        }
        match result {
            Ok(report) if action == Action::Probe => {
                if report["mode"] == self.store.preferences["updateRoutes"]["selected"]
                    && report["channel"] == self.store.preferences["updateChannel"]
                {
                    if !report["selected"].is_string() {
                        self.settings.feedback =
                            Some(tr(self.zh, "没有可用线路。", "No available route.").into());
                    }
                    self.settings.draft["manual"] = report;
                }
            }
            Ok(_) if action == Action::Status && !self.settings.draft["status"].is_null() => {}
            Ok(status) => {
                if !self.update_status_changed(status, cx)
                    && self.settings.draft["status"].is_null()
                {
                    self.settings.draft["status"] =
                        json!({"state":"idle","updateMode":"release-page"});
                }
            }
            Err(_) => {
                if action != Action::Probe && action != Action::Install {
                    self.settings.draft["status"]["state"] = "error".into();
                }
                self.settings.feedback = Some(
                    match action {
                        Action::Install => {
                            tr(self.zh, "安装失败，请重试。", "Install failed. Retry.")
                        }
                        Action::Probe => {
                            tr(self.zh, "测速失败，请重试。", "Route check failed. Retry.")
                        }
                        _ => tr(
                            self.zh,
                            "更新操作失败，请重试。",
                            "Update operation failed. Retry.",
                        ),
                    }
                    .into(),
                );
            }
        }
    }

    fn change_channel(&mut self, v: Value, w: &mut Window, cx: &mut Context<Self>) {
        if self.update_busy()
            || self.store.preferences["updateChannel"] == v
            || (v != "beta" && v != "stable")
            || self.settings.draft["status"]["state"] == "downloaded"
        {
            return;
        }
        if self.persist_preference(json!({"updateChannel":v}), w, cx) {
            self.settings.draft["manual"] = Value::Null;
            self.settings.draft["status"] = json!({"state":"idle","updateChannel":v});
            self.update_request(Action::Check, cx);
        }
    }

    pub(super) fn update_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.settings.draft["status"].is_null() && !self.settings.pending() {
            self.update_request(Action::Status, cx)
        }
        let (p, zh, busy) = (self.palette, self.zh, self.update_busy());
        let generation = self.settings.generation;
        let status = self.settings.draft["status"].clone();
        let state = status["state"].as_str().unwrap_or_default();
        let channel = select(
            "updateChannel",
            self.store.preferences["updateChannel"].clone(),
            vec![
                (json!("stable"), tr(zh, "稳定版", "Stable").into()),
                (
                    json!("beta"),
                    tr(zh, "最新版本（含测试版）", "Latest (including previews)").into(),
                ),
            ],
            p,
            cx,
            move |ws, v, w, cx| {
                if ws.update_active(generation) {
                    ws.change_channel(v, w, cx)
                }
            },
        );
        let auto = self.store.preferences["autoCheckUpdates"] == true;
        let checks = select(
            "autoCheckUpdates",
            json!(auto),
            vec![
                (
                    json!(true),
                    tr(zh, "启动时自动检查", "Check automatically at startup").into(),
                ),
                (
                    json!(false),
                    tr(zh, "不自动更新", "Do not update automatically").into(),
                ),
            ],
            p,
            cx,
            move |ws, v, w, cx| {
                if ws.update_active(generation)
                    && !ws.update_busy()
                    && v.is_boolean()
                    && (ws.store.preferences["autoCheckUpdates"] == true) == auto
                {
                    ws.set_preference(json!({"autoCheckUpdates":v}), w, cx);
                }
            },
        )
        .disabled(busy);
        let check_card = update_preference(
            p,
            tr(zh, "更新检查", "Update checks"),
            tr(
                zh,
                "关闭后不会在启动时检查更新，仍可随时手动检查。",
                "When off, FileTerm skips startup checks. You can still check manually.",
            ),
            checks,
        );
        let channel_card = update_preference(
            p,
            tr(zh, "更新通道", "Update channel"),
            tr(
                zh,
                "稳定版适合日常使用；最新版本会从正式版和 Alpha、Beta、RC 测试版中自动选择版本号最新的一版。",
                "Stable is recommended for daily use. Latest includes stable releases and Alpha, Beta and RC builds.",
            ),
            channel.disabled(busy || state == "downloaded"),
        );
        let prefs = section(p, tr(zh, "应用更新", "App updates"))
            .child(update_card(p).child(check_card))
            .child(update_card(p).child(channel_card));
        let mut body = prefs;
        if status["updateMode"] == "in-app" || status["routeReport"].is_object() {
            body = body.child(self.update_routes(w, cx))
        }
        let dot = match state {
            "available" | "downloaded" => p.highlight,
            "error" => p.danger,
            "checking" | "downloading" => p.warning,
            _ => p.faint,
        };
        let mut feedback = update_copy(
            p,
            tr(zh, "更新状态", "Update status"),
            status_label(&status, zh, auto),
        );
        if matches!(state, "downloading" | "downloaded" | "error")
            && let Some(route) = status["updateRoute"].as_str()
        {
            let label = if status["switchedRoute"] == true {
                tr(zh, "已切换线路", "Route switched")
            } else {
                tr(zh, "当前线路", "Current route")
            };
            feedback = feedback.child(hint(p, format!("{label} · {route}")));
        }
        body = body.child(
            update_card(p).child(
                line()
                    .gap(unit(16.))
                    .child(feedback)
                    .child(div().size(unit(9.)).flex_none().rounded_full().bg(dot)),
            ),
        );
        if state == "downloading" {
            body = body.child(
                div()
                    .h(unit(4.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(p.hover)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(p.highlight)
                            .w(relative(progress(&status) / 100.)),
                    ),
            );
        }
        if cfg!(target_os = "macos") {
            body = body.child(hint(
                p,
                tr(
                    zh,
                    "请将应用放入“应用程序”目录。",
                    "Move the app to Applications before updating.",
                ),
            ));
        } else if cfg!(target_os = "linux") && status["updateMode"] == "in-app" {
            body = body.child(hint(
                p,
                tr(zh, "更新后请重新启动应用。", "Restart after updating."),
            ));
        }
        let mut buttons = line().gap(unit(10.)).flex_wrap();
        if status["updateMode"] == "release-page"
            && (state == "available" || status["releaseUrl"] == STORE)
        {
            let link = release(&status);
            let portable = status["isPortable"] == true && state == "available";
            buttons=buttons.child(p.action_button("release-page").primary().panel_label(tr(zh,"打开下载页面","Open download page")).disabled(busy)
                .on_click(cx.listener(move|ws,_,w,cx|{
                    if !ws.update_active(generation) || ws.update_busy(){return}
                    if portable{
                        let url=link.clone();
                        ws.confirm_settings(tr(zh,"打开发布页","Open releases"),
                            tr(zh,"便携版请下载对应压缩包，退出后替换程序并保留数据目录。","For portable builds, exit before replacing application files. Keep the data directory."),w,cx,
                            move|_,_,cx|if !cfg!(test){cx.open_url(&url)});
                    }else if !cfg!(test){cx.open_url(&link)}
                })));
        }
        let checking = state == "checking"
            || self
                .settings
                .pending
                .get("updates")
                .is_some_and(|t| t.action == Action::Check.id());
        for (action, title) in [
            (Action::Download, tr(zh, "下载更新", "Download update")),
            (Action::Install, tr(zh, "重启并更新", "Restart and update")),
            (
                Action::Check,
                if checking {
                    tr(zh, "正在检查更新…", "Checking for updates…")
                } else {
                    tr(zh, "检查更新", "Check for updates")
                },
            ),
        ] {
            if !action.allowed(&status)
                && !(action == Action::Check && matches!(state, "checking" | "unsupported" | ""))
            {
                continue;
            }
            let pending = self
                .settings
                .pending
                .get("updates")
                .is_some_and(|t| t.action == action.id());
            let expected = status.clone();
            buttons = buttons.child(
                p.action_button(action.id())
                    .when(action != Action::Check, |button| button.primary())
                    .when(action == Action::Check && !checking, |button| {
                        button.child(crate::ui::icon("app-refresh", 14., p.text))
                    })
                    .disabled(busy || !action.allowed(&status))
                    .loading(pending || action == Action::Check && state == "checking")
                    .panel_label(title)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if !ws.update_active(generation)
                            || ws.settings.draft["status"] != expected
                            || ws.update_busy()
                        {
                            return;
                        }
                        if action == Action::Install {
                            let status = expected.clone();
                            ws.confirm_settings(
                                title,
                                tr(
                                    zh,
                                    "请先保存工作。继续将退出并安装已下载的版本。",
                                    "Save your work before restarting to install this version.",
                                ),
                                w,
                                cx,
                                move |ws, _, cx| {
                                    if ws.settings.draft["status"] == status {
                                        ws.update_request(action, cx)
                                    }
                                },
                            );
                        } else {
                            ws.update_request(action, cx)
                        }
                    })),
            );
        }
        body.when(state != "downloading", |d| d.child(buttons))
    }
}
