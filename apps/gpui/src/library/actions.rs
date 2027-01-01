use fileterm_lib::commands;
use gpui_kit::{
    Context, Window,
    component::{WindowExt, button::ButtonVariant},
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
    ForceDiscard,
    Clear,
    StartTunnel,
    StopTunnel,
    DeleteProxy,
    DeleteTunnel,
    EditRoute,
    TestProxy,
    EditNote,
    DeleteKey,
    Details,
}

impl Action {
    pub(super) fn destructive(self) -> bool {
        use Action::*;
        matches!(
            self,
            Close | Discard | ForceDiscard | Clear | DeleteProxy | DeleteTunnel | DeleteKey
        )
    }
    pub(super) fn info(self, zh: bool) -> (&'static str, &'static str) {
        use Action::*;
        match self {
            Attach => (tr(zh, "打开会话", "Open session"), "app-play"),
            Reconnect => (tr(zh, "重连", "Reconnect"), "app-refresh"),
            Close => (tr(zh, "关闭会话", "Close session"), "app-trash"),
            Pause => (tr(zh, "暂停", "Pause"), ""),
            Resume => (tr(zh, "继续传输", "Resume"), "app-play"),
            Discard => (tr(zh, "取消并清理", "Discard transfer"), "app-stop"),
            ForceDiscard => (tr(zh, "强制丢弃", "Force discard"), "app-stop"),
            Clear => (tr(zh, "清除记录", "Clear record"), "app-trash"),
            StartTunnel => (tr(zh, "启动隧道", "Start tunnel"), "app-play"),
            StopTunnel => (tr(zh, "停止隧道", "Stop tunnel"), "app-stop"),
            DeleteKey => (tr(zh, "删除密钥", "Delete key"), "app-trash"),
            DeleteProxy => (tr(zh, "删除代理", "Delete proxy"), "app-trash"),
            DeleteTunnel => (tr(zh, "删除隧道", "Delete tunnel"), "app-trash"),
            TestProxy => (tr(zh, "测试", "Test"), "app-terminal"),
            EditRoute => (tr(zh, "编辑", "Edit"), "app-edit"),
            EditNote => (tr(zh, "修改备注", "Edit note"), "app-edit"),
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
        if matches!(
            action,
            Action::Pause | Action::Resume | Action::Discard | Action::ForceDiscard | Action::Clear
        ) {
            return self.transfer_action(action, id, w, cx);
        }
        if self.page == Page::Proxies && self.library.tunnel_pending.contains_key(id) {
            return;
        }
        if matches!(action, Action::EditRoute | Action::DeleteTunnel)
            && self
                .library
                .items
                .iter()
                .any(|item| item["id"] == id && super::route_menu::active(item))
        {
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
        if matches!(action, Action::DeleteProxy | Action::DeleteTunnel) {
            if page == Page::Proxies {
                self.confirm_library_delete(
                    action,
                    id.into(),
                    name.into(),
                    super::proxy_order::references(entry),
                    w,
                    cx,
                );
            }
            return;
        }
        if action == Action::DeleteKey {
            if self.can_delete_key(id) {
                self.library.key_tree.delete_error = None;
                self.confirm_library_delete(action, id.into(), name.into(), 0, w, cx);
            }
            return;
        }
        let label = action.info(zh).0;
        debug_assert_eq!(action, Action::Close);
        let description = if zh {
            format!("确定关闭后台会话“{name}”？")
        } else {
            format!("Close the background session “{name}”?")
        };
        let view = cx.weak_entity();
        let id = id.to_string();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let view = view.clone();
            let id = id.clone();
            crate::ui::confirm::action(dialog, cx, label, Some(description.clone()))
                .in_window(w)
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

    fn confirm_library_delete(
        &self,
        action: Action,
        id: String,
        name: String,
        count: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::Palette;
        use gpui_kit::prelude::*;
        use std::{cell::RefCell, rc::Rc};
        #[derive(Default)]
        struct Request {
            busy: bool,
            error: Option<String>,
        }
        let state = Rc::new(RefCell::new(Request::default()));
        let owner = cx.weak_entity();
        let zh = self.zh;
        let label = tr(zh, "删除", "Delete");
        let page = self.page;
        let key = action == Action::DeleteKey;
        let proxy = action == Action::DeleteProxy;
        let kind = if proxy {
            tr(zh, "代理", "proxy")
        } else {
            tr(zh, "隧道", "tunnel")
        };
        let warning = if zh {
            format!("删除后无法恢复；如有连接正在使用，请先在连接设置中解绑该{kind}。")
        } else {
            format!("This cannot be undone. Unlink this {kind} in connection settings first.")
        };
        let message = if !key {
            let mut prompt = if zh {
                format!("确定要删除「{name}」吗？")
            } else {
                format!("Delete “{name}”?")
            };
            if count > 0 {
                prompt.push_str(&if zh {
                    format!("当前正被 {count} 个连接使用。")
                } else {
                    format!(" Used by {count} connections.")
                });
            }
            format!("{prompt}\n\n{warning}")
        } else if zh {
            format!("确定删除 {name} 吗？此操作不会删除原始文件。")
        } else {
            format!("Delete {name}? This does not delete the original file.")
        };
        let referenced_error = if proxy {
            tr(
                zh,
                "代理仍有关联连接，请先解绑。",
                "Unlink connections before deleting the proxy.",
            )
        } else if !key {
            tr(
                zh,
                "隧道仍有关联连接，请先解绑。",
                "Unlink connections before deleting the tunnel.",
            )
        } else {
            tr(
                zh,
                "该密钥仍被连接引用，无法删除",
                "This key is still referenced by a connection and cannot be deleted",
            )
        };
        let changed_error = if !key {
            tr(
                zh,
                "配置已变化，请刷新后重试。",
                "Configuration changed. Refresh and retry.",
            )
        } else {
            tr(
                zh,
                "密钥已变化，请刷新后重试。",
                "The key changed. Refresh and try again.",
            )
        };
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let busy = state.borrow().busy;
            let mut error = state.borrow().error.clone();
            let description = if key {
                message.clone()
            } else {
                error
                    .take()
                    .map_or_else(|| message.clone(), |error| format!("{error}\n\n{warning}"))
            };
            let cancel = state.clone();
            let request = state.clone();
            let owner = owner.clone();
            let id = id.clone();
            let name = name.clone();
            crate::ui::confirm::action(dialog, cx, label, Some(description))
                .in_window(w)
                .ok_text(label)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .submitting(busy)
                .when_some(error, |d, error| {
                    d.child(crate::interaction::modal_error(
                        *cx.global::<Palette>(),
                        error,
                    ))
                })
                .on_cancel(move |_, _, _| !cancel.borrow().busy)
                .on_ok(move |_, w, cx| {
                    let Some(dialog) = w.active_dialog(cx) else {
                        return false;
                    };
                    if request.borrow().busy {
                        return false;
                    }
                    let state = request.clone();
                    let id = id.clone();
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.store.locked || ws.page != page {
                            return;
                        }
                        let current = ws.library.items.iter().find(|item| {
                            item["id"] == id && (key || item["host"].is_string() == proxy)
                        });
                        let referenced =
                            current.is_some_and(|item| super::proxy_order::references(item) > 0);
                        if referenced
                            || ws.library.loading
                            || ws.library.tunnel_pending.contains_key(&id)
                            || current.is_none_or(|item| {
                                item["name"] != name || super::route_menu::active(item)
                            })
                            || (key && !ws.can_delete_key(&id))
                        {
                            let error = if referenced {
                                referenced_error
                            } else {
                                changed_error
                            };
                            if key {
                                ws.library.key_tree.delete_error = Some(error.into());
                                cx.notify();
                            }
                            state.borrow_mut().error = Some(error.into());
                            w.refresh();
                            return;
                        }
                        *state.borrow_mut() = Request {
                            busy: true,
                            error: None,
                        };
                        w.refresh();
                        let app = ws.store.app.clone();
                        let job = if key {
                            ws.store
                                .runtime
                                .spawn_blocking(move || super::keys::delete(app, id))
                        } else {
                            ws.store.runtime.spawn(async move {
                                if proxy {
                                    commands::app_delete_proxy_profile(app, id).await
                                } else {
                                    commands::app_delete_tunnel_profile(app, id).await
                                }
                            })
                        };
                        cx.spawn_in(w, async move |view, cx| {
                            let result = job
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r.map_err(|e| e.to_string()));
                            let _ = view.update_in(cx, |ws, w, cx| {
                                if !ws.store.locked && ws.page == page {
                                    ws.load_library(cx);
                                    if key && let Err(error) = &result {
                                        ws.library.key_tree.delete_error = Some(error.clone());
                                    }
                                }
                                match result {
                                    Ok(()) => {
                                        w.close_dialog_by_id(dialog, cx);
                                    }
                                    Err(error) => {
                                        *state.borrow_mut() = Request {
                                            busy: false,
                                            error: Some(error),
                                        };
                                        w.refresh();
                                    }
                                }
                            });
                        })
                        .detach();
                    });
                    false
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
        // A tab may have been closed or attached by another window while its
        // confirmation was open. Never close a now-foreground tab from here.
        if matches!(action, Attach | Reconnect | Close) && !self.background_can_execute(action, &id)
        {
            return;
        }
        let app = self.store.app.clone();
        let entry = || self.library.items.iter().find(|item| item["id"] == id);
        match action {
            Attach => self.attach_background(id, w, cx),
            Reconnect => self.snapshot_task(commands::app_reconnect_tab(app, id), false, w, cx),
            Close => self.close_session(id, w, cx),
            Pause | Resume | Discard | ForceDiscard | Clear => {
                self.transfer_action(action, &id, w, cx)
            }
            StartTunnel | StopTunnel => self.toggle_tunnel(id, action == StartTunnel, cx),
            DeleteProxy | DeleteTunnel | DeleteKey => {
                unreachable!("deletion owns its confirmation and retry")
            }
            TestProxy => self.test_saved_proxy(&id, cx),
            EditRoute => {
                if let Some(item) = entry().cloned() {
                    self.edit_route(!item["host"].is_string(), &item, w, cx);
                }
            }
            EditNote => self.key_dialog(Some(&id), w, cx),
            Details => {
                let Some(item) = entry() else {
                    return;
                };
                self.open_record_detail(item, w, cx);
            }
        }
    }

    fn toggle_tunnel(&mut self, id: String, start: bool, cx: &mut Context<Self>) {
        use std::rc::Rc;
        if self.page != Page::Proxies
            || self.library.loading
            || !self.library.items.iter().any(|item| {
                item["id"] == id
                    && item["type"] == "ssh"
                    && item["standalone"]["connectionId"].is_string()
                    && item["standaloneStatus"]["status"] != "stopping"
                    && super::route_menu::active(item) != start
            })
        {
            return;
        }
        self.library.tunnel_error = None;
        let token = Rc::new(());
        self.library
            .tunnel_pending
            .insert(id.clone(), token.clone());
        cx.notify();
        if cfg!(test) {
            return;
        }
        let revision = self.library.revision;
        let job = self
            .store
            .runtime
            .spawn(commands::app_set_standalone_tunnel_running(
                self.store.app.clone(),
                id.clone(),
                start,
            ));
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                ws.finish_tunnel_toggle(&id, &token, revision, result, cx);
            });
        })
        .detach();
    }

    pub(super) fn finish_tunnel_toggle(
        &mut self,
        id: &str,
        token: &std::rc::Rc<()>,
        revision: u64,
        result: Result<serde_json::Value, String>,
        cx: &mut Context<Self>,
    ) {
        if !self
            .library
            .tunnel_pending
            .get(id)
            .is_some_and(|current| std::rc::Rc::ptr_eq(token, current))
        {
            return;
        }
        self.library.tunnel_pending.remove(id);
        cx.notify();
        if self.page != Page::Proxies || self.store.locked {
            return;
        }
        match result {
            Err(message) => self.library.tunnel_error = Some(message),
            Ok(status) => {
                if self.library.revision == revision
                    && let Some(item) = self
                        .library
                        .items
                        .iter_mut()
                        .find(|it| it["id"] == id && it["standalone"].is_object())
                {
                    item["standaloneStatus"] = status;
                }
                self.load_library(cx);
            }
        }
    }
}
