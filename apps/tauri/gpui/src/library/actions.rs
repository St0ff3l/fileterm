use fileterm_lib::{AppError, commands};
use gpui_kit::{
    ClipboardItem, Context, Window,
    component::{WindowExt, button::ButtonVariant},
    px,
};

use super::field;
use crate::{Page, Workspace, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Attach,
    Reconnect,
    Close,
    Pause,
    Resume,
    Discard,
    Clear,
    StartTunnel,
    StopTunnel,
    DeleteProxy,
    DeleteTunnel,
    EditRoute,
    CopyFingerprint,
    EditNote,
    DeleteKey,
    Details,
}

impl Action {
    pub(super) fn destructive(self) -> bool {
        use Action::*;
        matches!(
            self,
            Close | Discard | Clear | StopTunnel | DeleteProxy | DeleteTunnel | DeleteKey
        )
    }
    pub(super) fn info(self, zh: bool) -> (&'static str, &'static str) {
        use Action::*;
        match self {
            Attach => (tr(zh, "转到前台", "Attach"), "app-window-restore"),
            Reconnect => (tr(zh, "重新连接", "Reconnect"), "app-refresh"),
            Close => (tr(zh, "关闭会话", "Close session"), "app-close"),
            Pause => (tr(zh, "暂停", "Pause"), ""),
            Resume => (tr(zh, "继续传输", "Resume"), "app-play"),
            Discard => (tr(zh, "取消并清理", "Discard transfer"), "app-stop"),
            Clear => (tr(zh, "清除记录", "Clear record"), "app-trash"),
            StartTunnel => (tr(zh, "启动隧道", "Start tunnel"), "app-play"),
            StopTunnel => (tr(zh, "停止隧道", "Stop tunnel"), "app-stop"),
            DeleteKey => (tr(zh, "删除密钥", "Delete key"), "app-trash"),
            DeleteProxy => (tr(zh, "删除代理", "Delete proxy"), "app-trash"),
            DeleteTunnel => (tr(zh, "删除隧道", "Delete tunnel"), "app-trash"),
            EditRoute => (tr(zh, "编辑", "Edit"), "app-edit"),
            CopyFingerprint => (tr(zh, "复制指纹", "Copy fingerprint"), "app-copy"),
            EditNote => (tr(zh, "编辑备注", "Edit note"), "app-edit"),
            Details => (tr(zh, "查看详情", "View details"), "app-eye"),
        }
    }
}

impl Workspace {
    pub(super) fn library_action(
        &mut self,
        action: Action,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || id.is_empty() {
            return;
        }
        if !action.destructive() {
            return self.run_library_action(action, id.to_owned(), w, cx);
        }
        let zh = self.zh;
        let page = self.page;
        let entries = match page {
            Page::Transfers => self.sessions.snapshot["transfers"].as_array(),
            Page::Background => self.sessions.snapshot["tabs"].as_array(),
            _ => Some(&self.library.items),
        };
        let Some(entry) = entries.into_iter().flatten().find(|item| item["id"] == id) else {
            return;
        };
        let name = field(
            entry,
            if page == Page::Background {
                "title"
            } else {
                "name"
            },
        );
        let label = action.info(zh).0;
        let description = if action == Action::Discard {
            format!(
                "{}\n{}",
                name,
                tr(
                    zh,
                    "将丢弃未完成的数据，此操作无法撤销。",
                    "Incomplete data will be discarded. This cannot be undone."
                )
            )
        } else if zh {
            format!("确定要{label}「{name}」吗？")
        } else {
            format!("{label} “{name}”?")
        };
        let view = cx.weak_entity();
        let id = id.to_string();
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let id = id.clone();
            dialog
                .confirm()
                .title(label)
                .description(description.clone())
                .ok_text(label)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if ws.page == page && !ws.store.locked {
                            ws.run_library_action(action, id.clone(), w, cx);
                        }
                    });
                    true
                })
        });
    }

    fn run_library_action(
        &mut self,
        action: Action,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Action::*;
        let zh = self.zh;
        let app = self.store.app.clone();
        let entry = || self.library.items.iter().find(|item| item["id"] == id);
        match action {
            Attach => self.snapshot_task(
                commands::app_attach_background_session(app, id),
                true,
                w,
                cx,
            ),
            Reconnect => self.snapshot_task(commands::app_reconnect_tab(app, id), false, w, cx),
            Close => self.close_session(id, w, cx),
            Pause => self.snapshot_task(commands::app_pause_transfer(app, id), false, w, cx),
            Resume => self.snapshot_task(commands::app_resume_transfer(app, id), false, w, cx),
            Discard => {
                self.snapshot_task(commands::app_discard_transfer(app, id, None), false, w, cx)
            }
            Clear => self.snapshot_task(commands::app_clear_transfers(app, vec![id]), false, w, cx),
            StartTunnel | StopTunnel => self.change_library(
                commands::app_set_standalone_tunnel_running(app, id, action == StartTunnel),
                cx,
            ),
            DeleteProxy => self.change_library(commands::app_delete_proxy_profile(app, id), cx),
            DeleteTunnel => self.change_library(commands::app_delete_tunnel_profile(app, id), cx),
            DeleteKey => self.change_library(async move { super::keys::delete(app, id) }, cx),
            EditRoute => {
                if let Some(item) = entry() {
                    self.edit_route(!item["host"].is_string(), item, w, cx);
                }
            }
            CopyFingerprint => {
                if let Some(item) = entry() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        field(item, "fingerprint").into(),
                    ));
                }
            }
            EditNote => self.key_dialog(Some(&id), w, cx),
            Details => {
                let Some(item) = entry() else {
                    return;
                };
                let mut lines = vec![
                    field(item, "ts").to_string(),
                    format!("{} · {}", field(item, "source"), field(item, "action")),
                    format!(
                        "{} · {} ms",
                        field(item, "approval"),
                        item["durationMs"].as_u64().unwrap_or_default()
                    ),
                ];
                if self.store.preferences["maskConnectionAddresses"] != true {
                    for text in [
                        field(&item["target"], "host"),
                        field(item, "command"),
                        field(item, "error"),
                    ] {
                        if !text.is_empty() {
                            lines.push(text.to_owned());
                        }
                    }
                }
                w.open_alert_dialog(cx, move |dialog, _, _| {
                    dialog
                        .title(tr(zh, "调用详情", "Call details"))
                        .width(px(540.))
                        .description(lines.join("\n"))
                });
            }
        }
    }

    pub(super) fn change_library<T: Send + 'static>(
        &mut self,
        task: impl Future<Output = Result<T, AppError>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let page = self.page;
        let job = self.store.runtime.spawn(task);
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                if ws.store.locked {
                    return;
                }
                if let Err(message) = result {
                    ws.show_error(message, cx);
                }
                if ws.page == page {
                    ws.load_library(cx);
                }
            });
        })
        .detach();
    }
}
