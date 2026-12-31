use super::{Page, RowAction, Workspace, tr, unit};
use crate::{
    commands::Commands,
    ui::{confirm, text},
};
use gpui_kit::{
    Context, Role, TestSupportExt, Window,
    component::{WindowExt, button::ButtonVariant},
    div,
    prelude::*,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Request {
    submitting: bool,
    error: Option<String>,
}

impl Workspace {
    pub(super) fn confirm_manager_delete(
        &self,
        page: Page,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (items, folders) = self.library(page);
        let Some(node) = folders.iter().chain(items).find(|n| n["id"] == id) else {
            return;
        };
        let handle = window.window_handle();
        let commands = page == Page::Commands;
        let folder = node["type"] == "folder" || node["type"] == "command-folder";
        let zh = self.zh;
        let name = node["name"].as_str().unwrap_or_default();
        // Both shared delete-folder services promote children rather than deleting them.
        let description = match (zh, folder, commands) {
            (true, true, true) => {
                format!("确定删除文件夹“{name}”吗？其中的命令和子文件夹将移至上一级。")
            }
            (false, true, true) => {
                format!("Delete “{name}”? Commands and subfolders will move up one level.")
            }
            (true, true, false) => {
                format!("确定删除文件夹“{name}”吗？其中的连接和子文件夹将移至上一级。")
            }
            (false, true, false) => {
                format!("Delete “{name}”? Connections and subfolders will move up one level.")
            }
            (true, false, _) => format!("确定删除 {name} 吗？"),
            (false, false, _) => format!("Delete {name}?"),
        };
        let expected = Rc::new(node.clone());
        let owner = cx.weak_entity();
        let title = RowAction::Delete.label(zh);
        let request = Rc::new(RefCell::new(Request::default()));
        window.open_alert_dialog(cx, move |dialog, w, cx| {
            let request = request.clone();
            let cancel = request.clone();
            let owner = owner.clone();
            let expected = expected.clone();
            let busy = request.borrow().submitting;
            let error = request.borrow().error.clone();
            let p = *cx.global::<crate::Palette>();
            confirm::action(dialog, cx, title, Some(description.clone()))
                .in_window(w)
                .ok_text(title)
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .submitting(busy)
                .when_some(error, |d, message| {
                    d.child(
                        div()
                            .id("manager-delete-error")
                            .test_support()
                            .role(Role::Alert)
                            .aria_label(message.clone())
                            // Header gap (10) + error margin (12), less the dialog gap (12).
                            .mt(unit(10.))
                            .px(unit(14.))
                            .py(unit(12.))
                            .text_size(text(13.))
                            .line_height(text(19.5))
                            .text_color(p.danger)
                            .rounded(unit(4.))
                            .bg(p.danger_surface)
                            .border_1()
                            .border_color(p.danger)
                            .child(message),
                    )
                })
                .on_cancel(move |_, _, _| !cancel.borrow().submitting)
                .on_ok(move |_, w, cx| {
                    let Some(dialog) = w.active_dialog(cx) else {
                        return false;
                    };
                    if request.borrow().submitting {
                        return false;
                    }
                    let request = request.clone();
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.store.locked || !ws.manager_live(page, handle) {
                            return;
                        }
                        let rows = ws.library(page);
                        let rows = if folder { rows.1 } else { rows.0 };
                        if !rows.contains(expected.as_ref()) {
                            request.borrow_mut().error = Some(
                                tr(
                                    zh,
                                    "项目已更改，请重新核对。",
                                    "The item changed. Review it before deleting.",
                                )
                                .to_owned(),
                            );
                            w.refresh();
                            return;
                        }
                        let id = expected["id"].as_str().unwrap().to_owned();
                        *request.borrow_mut() = Request {
                            submitting: true,
                            error: None,
                        };
                        w.refresh();
                        #[cfg(test)]
                        if ws.manager_state(page).hold_delete {
                            return;
                        }
                        let task = if commands {
                            ws.store
                                .runtime
                                .spawn(Commands::delete(&ws.store, &id, folder))
                        } else if folder {
                            ws.store.runtime.spawn(ws.store.delete_folder(&id))
                        } else {
                            ws.store.runtime.spawn(ws.store.delete_profile(&id))
                        };
                        cx.spawn(async move |owner, cx| {
                            let result = task
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r.map_err(|e| e.to_string()));
                            let Ok(Some(result)) = owner.update(cx, |ws, cx| {
                                if ws.store.locked {
                                    return None;
                                }
                                // The main and standalone managers can mutate the same library.
                                // Read the latest data instead of applying an older command reply.
                                let result = result.and_then(|_| {
                                    if commands {
                                        ws.commands.load(&ws.store)
                                    } else {
                                        ws.store.reload()
                                    }
                                });
                                if result.is_ok() && ws.manager_live(page, handle) {
                                    ws.manager_at_mut(page, handle).expanded.remove(&id);
                                }
                                cx.notify();
                                Some(result)
                            }) else {
                                return;
                            };
                            let _ = handle.update(cx, |_, w, cx| match result {
                                Ok(()) => {
                                    w.close_dialog_by_id(dialog, cx);
                                }
                                Err(message) => {
                                    *request.borrow_mut() = Request {
                                        submitting: false,
                                        error: Some(message),
                                    };
                                    w.refresh();
                                }
                            });
                        })
                        .detach();
                    });
                    false
                })
        });
    }
}
