use crate::{
    Workspace, tr,
    ui::{text, unit},
};
use gpui_kit::{prelude::*, *};
use regex::Regex;
use serde_json::Value;
use std::{sync::LazyLock, time::Duration};

const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(crate) struct Notices {
    last: Option<String>,
    manager: Option<(AnyWindowHandle, String, Task<()>)>,
    error_timer: Option<Task<()>>,
    gateway: Option<String>,
    dismissed: Option<String>,
    gateway_timer: Option<Task<()>>,
}

#[derive(Default)]
pub(crate) struct UploadNotices(std::collections::HashMap<String, (String, Option<u64>, String)>);

impl UploadNotices {
    pub(crate) fn retain(&mut self, tasks: &[Value]) {
        if self.0.is_empty() {
            return;
        }
        let retained: std::collections::HashSet<_> = tasks
            .iter()
            .filter_map(|task| task["id"].as_str())
            .collect();
        self.0.retain(|id, _| retained.contains(id.as_str()));
    }

    // Snapshots can arrive before the event that should actually raise the banner.
    pub(crate) fn event(&mut self, task: &Value, zh: bool) -> Option<String> {
        let id = task["id"].as_str()?;
        let state = task["status"].as_str()?;
        if !matches!(state, "failed" | "paused" | "interrupted") {
            self.0.remove(id);
            return None;
        }
        let message = upload(task, zh)?;
        let key = (
            state.to_owned(),
            task["updatedAt"].as_u64(),
            task["message"].as_str()?.to_owned(),
        );
        if self.0.get(id) == Some(&key) {
            return None;
        }
        self.0.insert(id.to_owned(), key);
        Some(message)
    }
}

fn upload(task: &Value, zh: bool) -> Option<String> {
    if task["direction"] != "upload"
        || !matches!(
            task["status"].as_str(),
            Some("failed" | "paused" | "interrupted")
        )
    {
        return None;
    }
    let raw = task["message"].as_str()?;
    let detail = if raw
        .get(..14)
        .is_some_and(|s| s.eq_ignore_ascii_case("command error:"))
    {
        &raw[14..]
    } else {
        raw
    }
    .trim();
    if raw.contains("SFTP REMOVE backup") && raw.contains("目标已更新") {
        return Some(detail.to_owned());
    }
    static DENIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:permission|access)[\s_-]*denied|not[\s_-]*permitted|authorization[\s_-]*failed|\b(?:eacces|eperm)\b|权限不足|没有权限|无权|拒绝访问").unwrap()
    });
    static ROOT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)root\s+(?:文件|上传|写入)|\b(?:su|sudo)\s+|密码|password").unwrap()
    });
    let failed = tr(zh, "上传失败", "Upload Failed");
    if raw.contains("禁止删除模式") {
        return Some(format!("{failed}: {detail}"));
    }
    if DENIED.is_match(raw) {
        let note = tr(
            zh,
            "上传失败：文件操作被拒绝，请检查对应路径的读取、写入、删除或重命名权限。",
            "Upload failed: a file operation was denied. Check read, write, delete or rename permissions for the reported path.",
        );
        return Some(format!("{note} {detail}"));
    }
    ROOT.is_match(raw).then(|| format!("{failed}: {detail}"))
}

impl Workspace {
    pub(crate) fn observe_notices(&mut self, cx: &mut Context<Self>) {
        let n = &mut self.notices;
        if self.store.locked
            || n.manager
                .as_ref()
                .is_some_and(|(handle, _, _)| !self.forms.iter().any(|f| f.handle == Some(*handle)))
        {
            n.manager = None;
        }
        if n.last != self.error {
            n.last.clone_from(&self.error);
            n.error_timer = self.error.as_ref().map(|_| {
                cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(TIMEOUT).await;
                    let _ = view.update(cx, |ws, cx| {
                        ws.error = None;
                        cx.notify();
                    });
                })
            });
        }
        let active = self.sessions.active.as_ref().filter(|_| !self.store.locked);
        let route = active.filter(|id| {
            self.sessions.snapshot["sessions"][id.as_str()]["resourceMonitoringUnavailableReason"]
                == "interactive-gateway-target-route-required"
        });
        if route.is_none() && active.is_some() && active == n.dismissed.as_ref() {
            n.dismissed = None;
        }
        if n.gateway.as_ref() != route {
            n.gateway = route.cloned();
            n.gateway_timer = route.map(|_| {
                cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(TIMEOUT).await;
                    let _ = view.update(cx, |ws, cx| {
                        ws.notices.dismissed.clone_from(&ws.notices.gateway);
                        cx.notify();
                    });
                })
            });
        }
    }

    pub(crate) fn error_details(&self, message: String, w: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::confirm;
        use gpui_kit::component::WindowExt;
        let owner = cx.weak_entity();
        let zh = self.zh;
        let p = self.palette;
        w.open_alert_dialog(cx, move |d, w, cx| {
            let owner = owner.clone();
            confirm::form_with_header(
                d,
                w,
                cx,
                confirm::heading(p, tr(zh, "应用遇到错误", "Application error"), None),
                440.,
                false,
            )
            .child(div().text_size(text(13.)).text_color(p.muted).child(tr(
                zh,
                "操作遇到错误，请重新加载工作区。",
                "An operation failed. Reload the workspace.",
            )))
            .child(crate::scroll::bounded(
                "error-message",
                220.,
                div()
                    .font(crate::ui::mono(cx))
                    .text_size(text(12.))
                    .whitespace_normal()
                    .child(message.clone()),
                p,
            ))
            .cancel_text("")
            .ok_text(tr(zh, "重新加载", "Reload"))
            .on_ok(move |_, w, cx| {
                let _ = owner.update(cx, |ws, cx| {
                    if !ws.store.locked {
                        ws.error = None;
                        ws.snapshot_task(
                            fileterm_lib::commands::app_get_snapshot(ws.store.app.clone()),
                            false,
                            w,
                            cx,
                        );
                        cx.notify();
                    }
                });
                true
            })
        });
    }

    pub(crate) fn status_banner(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let message = if let Some(error) = &self.error {
            error.clone()
        } else if !self.store.locked
            && self.notices.gateway.is_some()
            && self.notices.gateway != self.notices.dismissed
        {
            tr(self.zh,"已进入 JumpServer 资产菜单 当前前台终端可以继续使用，但资源监控和 SFTP 未启动，因为菜单选择没有同步到后台通道。请编辑连接，使用堡垒机提供的直连用户名或 JMS-... 连接令牌；如果直连后仍出现 Opt>，请让堡垒机管理员提供可用的资产路由格式。",
            "JumpServer asset menu detected The foreground terminal is still usable, but resource monitoring and SFTP are paused because the menu selection is not available to auxiliary channels. Edit the connection and use the bastion-supported direct username or a JMS-... connection token. If Opt> still appears, ask the bastion administrator for the supported asset route format.").to_owned()
        } else {
            return None;
        };
        Some(self.banner(message, self.error.is_some(), false, cx))
    }

    pub(crate) fn manager_notice(
        &mut self,
        source: AnyWindowHandle,
        message: String,
        cx: &mut Context<Self>,
    ) {
        let timer = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(TIMEOUT).await;
            let _ = view.update(cx, |ws, cx| {
                ws.notices.manager = None;
                cx.notify();
            });
        });
        self.notices.manager = Some((source, message, timer));
        cx.notify();
    }

    pub(crate) fn manager_banner(
        &self,
        source: AnyWindowHandle,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (handle, message, _) = self.notices.manager.as_ref()?;
        if *handle != source || self.store.locked {
            return None;
        }
        Some(self.banner(message.clone(), true, true, cx))
    }

    fn banner(
        &self,
        message: String,
        alert: bool,
        manager: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let color = if p.dark { p.warning_text } else { p.warning };
        let close = tr(self.zh, "关闭", "Close");
        div()
            .id("status-message")
            .role(if alert { Role::Alert } else { Role::Status })
            .aria_label(message.clone())
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .occlude()
            .flex()
            .items_center()
            .gap(unit(12.))
            .py(unit(7.))
            .px(unit(12.))
            .border_b_1()
            .border_color(if p.dark {
                p.bg.blend(p.warning.opacity(0.14))
            } else {
                p.border
            })
            .bg(p.bg.blend(p.warning_surface))
            .text_size(text(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .id("error-details")
                    .when(alert && !manager && !self.store.locked, |d| {
                        d.cursor_pointer().role(Role::Button).on_click(cx.listener(
                            |ws, _, w, cx| {
                                if let Some(message) = ws.error.clone() {
                                    ws.error_details(message, w, cx);
                                }
                            },
                        ))
                    })
                    .child(message),
            )
            .child(
                p.close_button("dismiss-error", true)
                    .accessibility_label(close)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if manager {
                            ws.notices.manager = None;
                        } else if ws.error.take().is_none() {
                            ws.notices.dismissed.clone_from(&ws.notices.gateway);
                        }
                        cx.notify();
                    })),
            )
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn transfer_warning_precedence() {
        let mut t = json!({"direction":"upload","status":"interrupted","message":"COMMAND ERROR: SFTP REMOVE backup 目标已更新 permission denied"});
        assert_eq!(
            super::upload(&t, true).unwrap(),
            "SFTP REMOVE backup 目标已更新 permission denied"
        );
        t["message"] = "command error: 禁止删除模式 permission denied".into();
        assert_eq!(
            super::upload(&t, false).unwrap(),
            "Upload Failed: 禁止删除模式 permission denied"
        );
        t["message"] = "command error: sudo permission_denied".into();
        let message = super::upload(&t, false).unwrap();
        assert!(
            message.starts_with("Upload failed: a file operation")
                && message.ends_with("sudo permission_denied")
        );
        t["direction"] = "download".into();
        assert!(super::upload(&t, false).is_none());
    }

    #[gpui_kit::test]
    fn gateway_notice_resets_when_route_becomes_available(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let route = |pending: bool, cx: &mut gpui_kit::App| {
            view.update(cx,|ws,cx|{
                ws.sessions.active=Some("demo".into());
                ws.sessions.snapshot=json!({"sessions":{"demo":{
                    "resourceMonitoringUnavailableReason":pending.then_some("interactive-gateway-target-route-required")
                }}});
                ws.observe_notices(cx);
                ws.status_banner(cx).is_some()
            })
        };
        cx.update(|_, cx| {
            assert!(route(true, cx));
            view.update(cx, |ws, _| ws.notices.dismissed = Some("demo".into()));
            assert!(!route(true, cx));
            assert!(!route(false, cx));
            assert!(route(true, cx));
            view.update(cx, |ws, _| ws.store.locked = true);
            assert!(!route(true, cx));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn snapshot_before_upload_event_does_not_swallow_first_warning(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_,cx| view.update(cx,|ws,cx|{
            let task=json!({"id":"demo","direction":"upload","status":"failed","updatedAt":7,"message":"EACCES"});
            ws.sessions.apply(json!({"workspaceRevision":1,"transfers":[task]}),cx);
            assert_eq!(ws.sessions.snapshot["transfers"][0],task);
            ws.update_transfer(task.clone(),cx);
            assert!(ws.error.take().unwrap().ends_with("EACCES"));
            let mut stale=task.clone();
            stale["updatedAt"]=6.into();
            stale["status"]="running".into();
            ws.update_transfer(stale,cx);
            ws.update_transfer(task.clone(),cx);
            assert!(ws.error.is_none());
            ws.update_transfer(json!({"id":"demo","status":"running","updatedAt":7}),cx);
            ws.update_transfer(task.clone(),cx);
            assert!(ws.error.take().is_some());
            ws.sessions.apply(json!({"workspaceRevision":u64::MAX,"transfers":[]}),cx);
            ws.update_transfer(task,cx);
            assert!(ws.error.is_some());
        }));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn upload_event_before_initial_snapshot_is_replayed_only_once(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| view.update(cx, |ws, cx| {
            let task = json!({"id":"early","direction":"upload","status":"failed","updatedAt":7,"message":"EACCES"});
            ws.update_transfer(task.clone(), cx);
            assert!(ws.error.take().unwrap().ends_with("EACCES"));
            ws.sessions.apply(json!({"workspaceRevision":1,"transfers":[]}), cx);
            assert_eq!(ws.sessions.snapshot["transfers"], json!([task]));
            ws.update_transfer(task.clone(), cx);
            assert!(ws.error.is_none());
            ws.sessions.apply(json!({"workspaceRevision":2,"transfers":[]}), cx);
            assert_eq!(ws.sessions.snapshot["transfers"], json!([]));
            ws.update_transfer(task, cx);
            assert!(ws.error.is_some());
        }));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn banner_replacement_and_duplicate_events(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let task = json!({"id":"transfer-demo","direction":"upload","status":"failed","updatedAt":7,"message":"EACCES"});
        cx.update(|_, cx| view.update(cx, |ws, cx| ws.show_error("first".to_owned(), cx)));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.update(|_, cx| view.update(cx, |ws, cx| ws.update_transfer(task.clone(), cx)));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(view.read(cx).error.as_deref().unwrap().ends_with("EACCES"));
            w.render_frame(cx);
            assert_eq!(
                w.find("dismiss-error").bounds().size.width,
                super::unit(24.)
            );
            assert!(w.find("status-message").bounds().size.width > super::unit(490.));
        });
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                assert!(ws.error.is_none());
                ws.update_transfer(task.clone(), cx);
                assert!(ws.error.is_none());
                ws.store.locked = true;
                let mut newer = task;
                newer["updatedAt"] = 8.into();
                ws.update_transfer(newer.clone(), cx);
                assert!(ws.error.is_none());
                ws.store.locked = false;
                ws.update_transfer(newer, cx);
                assert!(ws.error.is_none());
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
