use super::*;
use crate::ui::{button::Size, confirm, text};
use gpui_kit::{
    AnyWindowHandle, Entity, Role, TestSupportExt,
    component::{Disableable, button::ButtonVariants},
    px,
};

impl Workspace {
    pub(crate) fn preview_import(
        &mut self,
        mut plan: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = plan["id"].as_str().unwrap_or_default().to_owned();
        let items = plan["items"]
            .as_array_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        let zh = self.zh;
        let plans = self
            .store
            .app
            .state::<WorkspaceState>()
            .connection_import_plans
            .clone();
        if self.store.locked || id.is_empty() {
            plans.blocking_write().remove(&id);
            if !self.store.locked {
                self.exchange_notice(
                    window.window_handle(),
                    tr(zh, "未找到连接配置", "No connection profiles found").into(),
                    cx,
                );
            }
            return;
        }
        let selected = items
            .iter()
            .filter_map(ready_id)
            .map(str::to_owned)
            .collect();
        let preview = cx.new(|cx: &mut Context<Preview>| {
            // Closing the dialog (including an idle lock) must release uncommitted inputs.
            cx.on_release(move |preview, _| {
                if let Some(id) = preview.plan_id.take() {
                    plans.blocking_write().remove(&id);
                }
            })
            .detach();
            Preview {
                plan_id: Some(id),
                submitting: false,
                error: None,
                items,
                selected,
                strategy: "skip",
                zh,
                masked: self.store.preferences["maskConnectionAddresses"] == true,
            }
        });
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, w, cx| {
            let state = preview.read(cx);
            let busy = state.submitting;
            let p = *cx.global::<Palette>();
            let selected = state.selected.len();
            let total = state.items.iter().filter_map(ready_id).count();
            let count = if zh {
                format!("已选择 {selected} / {total} 项")
            } else {
                format!("{selected} / {total} selected")
            };
            let title = tr(zh, "导入预览", "Import Preview");
            let label = tr(zh, "确认导入", "Confirm Import");
            let waiting = tr(zh, "正在导入…", "Importing…");
            let caption = if busy { waiting } else { label };
            let width = Size::Panel
                .label(waiting)
                .width(p, w)
                .max(Size::Panel.label(label).width(p, w));
            let submit = preview.clone();
            let owner = owner.clone();
            let header = confirm::heading(p, title, Some("material-preview"))
                .id("import-heading")
                .test_support()
                .mx_0()
                .h(unit(44.))
                .flex_none()
                .child(div().flex_1())
                .child(
                    p.close_button("import-close", false)
                        .accessibility_label(tr(zh, "关闭", "Close"))
                        .disabled(busy)
                        .on_click(|_, w, cx| w.close_dialog(cx)),
                );
            let footer = div()
                .id("import-actions")
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .gap(unit(10.))
                .py(unit(10.))
                .px(unit(20.))
                .child(
                    div()
                        .id("import-count")
                        .test_support()
                        .aria_label(count.clone())
                        .flex_1()
                        .min_w_0()
                        .text_size(text(12.))
                        .text_color(p.faint)
                        .child(count),
                )
                .child(
                    confirm::dialog_button(
                        cx,
                        p,
                        "cancel",
                        tr(zh, "取消", "Cancel"),
                        ButtonVariant::Secondary,
                    )
                    .disabled(busy)
                    .on_click(|_, w, cx| w.close_dialog(cx)),
                )
                .child(
                    p.action_button("ok")
                        .primary()
                        .h(unit(32.))
                        .px(unit(14.))
                        .gap(unit(6.))
                        .min_w(width + unit(30.))
                        .accessibility_label(caption)
                        .disabled(busy || selected == 0 || state.plan_id.is_none())
                        .when(busy, |d| {
                            d.child(crate::motion::loading_ring(
                                12.,
                                p.on_accent.opacity(0.28),
                                p.on_accent,
                                std::time::Duration::from_millis(800),
                                cx,
                            ))
                        })
                        .child(Size::Panel.label(caption))
                        .on_click(move |_, w, cx| {
                            let _ = owner.update(cx, |ws, cx| ws.commit_import(&submit, w, cx));
                        }),
                );
            let body = div()
                .id("import-card")
                .test_support()
                .flex()
                .flex_col()
                .w_full()
                .min_h_0()
                .max_h((w.viewport_size().height - unit(34.)).min(unit(718.)))
                .child(header)
                .child(preview.clone())
                .when_some(state.error.as_ref(), |d, error| {
                    d.child(
                        div()
                            .id("import-error")
                            .test_support()
                            .role(Role::Alert)
                            .aria_label(error.clone())
                            .text_size(text(12.))
                            .text_color(p.danger)
                            .mx(unit(20.))
                            .mt(unit(10.))
                            .whitespace_normal()
                            .child(error.clone()),
                    )
                })
                .child(footer);
            // Tauri's 24px backdrop inset sets the grid origin when the card exceeds its track.
            let shift = ((unit(808.) - w.viewport_size().width) / 2.).clamp(px(0.), unit(8.));
            confirm::panel_dialog(dialog, p, w, 760.)
                .left(shift)
                .rounded(unit(confirm::FORM_RADIUS))
                .p_0()
                .gap_0()
                .overlay_closable(!busy)
                .keyboard(!busy)
                .on_cancel(move |_, _, _| !busy)
                .on_ok(|_, _, _| false)
                .child(body)
        });
    }

    pub(super) fn exchange_notice(
        &mut self,
        source: AnyWindowHandle,
        message: String,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || !self.manager_live(crate::Page::Connections, source) {
            return;
        }
        if source == self.main_window {
            self.show_error(message, cx);
        } else {
            self.manager_notice(source, message, cx);
        }
    }

    fn commit_import(
        &mut self,
        preview: &Entity<Preview>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.manager.exchanging || preview.read(cx).submitting {
            return;
        }
        let Some(dialog) = window.active_dialog(cx) else {
            return;
        };
        let Some(options) = preview.read(cx).options() else {
            return;
        };
        let Some(id) = preview.read(cx).plan_id.clone() else {
            return;
        };
        let source = window.window_handle();
        if !self.manager_live(crate::Page::Connections, source) {
            return;
        }
        preview.update(cx, |state, cx| {
            state.submitting = true;
            state.error = None;
            cx.notify();
        });
        window.refresh();
        cx.notify();
        #[cfg(test)]
        if self.manager.hold_import {
            return;
        }
        self.manager.exchanging = true;
        let plans = self
            .store
            .app
            .state::<WorkspaceState>()
            .connection_import_plans
            .clone();
        let app = self.store.app.clone();
        let task = self.store.runtime.spawn(async move {
            let result =
                commands::app_commit_connection_json_import(app, id.clone(), options).await;
            let retry = result.is_err() && plans.read().await.contains_key(&id);
            (result.map_err(|e| e.to_string()), retry)
        });
        let preview = preview.clone();
        cx.spawn(async move |view, cx| {
            let (result, retry) = task.await.unwrap_or_else(|e| (Err(e.to_string()), false));
            let Ok(Some(result)) = view.update(cx, |ws, cx| {
                ws.manager.exchanging = false;
                cx.notify();
                if ws.store.locked {
                    return None;
                }
                // The service can consume the plan and write some entries before reporting an error.
                let reload = ws.store.reload();
                Some(result.and_then(|r| reload.map(|_| r)))
            }) else {
                return;
            };
            let _ = source.update(cx, |_, w, cx| match result {
                Ok(result) => {
                    w.close_dialog_by_id(dialog, cx);
                    let _ = view.update(cx, |ws, cx| {
                        let message = import_summary(ws.zh, &result);
                        ws.exchange_notice(source, message, cx);
                    });
                }
                Err(error) => {
                    preview.update(cx, |s, cx| {
                        s.submitting = false;
                        if !retry {
                            s.plan_id = None;
                        }
                        s.error = Some(import_error(&error, retry, s.masked, s.zh));
                        cx.notify();
                    });
                    w.refresh();
                }
            });
        })
        .detach();
    }
}

fn import_summary(zh: bool, result: &Value) -> String {
    let [added, changed, skipped, failed] = ["imported", "overwritten", "skipped", "failed"]
        .map(|k| result[k].as_u64().unwrap_or_default());
    if zh {
        format!("连接导入：新增 {added}，覆盖 {changed}，跳过 {skipped}，失败 {failed}")
    } else {
        format!(
            "Connection import: {added} added, {changed} overwritten, {skipped} skipped, {failed} failed"
        )
    }
}

fn import_error(error: &str, retry: bool, masked: bool, zh: bool) -> String {
    let mut message = tr(zh, "导入连接失败", "Import connections failed").to_owned();
    if !masked {
        let detail = crate::editor::localize_connection_error(error, zh);
        message.push_str(if zh { "：" } else { ": " });
        if !zh && detail == "导入计划已过期，请重新选择文件" {
            message.push_str("The import plan expired. Select the file again.");
            return message;
        } else {
            message.push_str(&detail);
        }
    }
    if !retry && !message.contains("重新选择文件") {
        message.push_str(tr(
            zh,
            " 请核对已导入的连接并重新选择文件。",
            " Review imported connections and select the file again.",
        ));
    }
    message
}

#[test]
fn failed_import_respects_mask_and_retry_state() {
    let error = "command error: 导入计划已过期，请重新选择文件";
    assert_eq!(
        import_error(error, false, false, true),
        "导入连接失败：导入计划已过期，请重新选择文件"
    );
    assert_eq!(
        import_error(error, false, false, false),
        "Import connections failed: The import plan expired. Select the file again."
    );
    assert_eq!(
        import_error("server.example", true, true, false),
        "Import connections failed"
    );
    assert_eq!(
        import_error("server.example", false, true, true),
        "导入连接失败 请核对已导入的连接并重新选择文件。"
    );
}
