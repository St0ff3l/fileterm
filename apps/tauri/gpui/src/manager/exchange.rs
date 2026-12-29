use crate::ui::unit;
use std::{collections::HashSet, fs::OpenOptions, io::Write, path::Path};

use fileterm_lib::{
    commands,
    services::{WorkspaceState, connections},
};
use gpui_kit::{
    Context, PathPromptOptions, SharedString, Window,
    component::{
        Disableable, WindowExt, button::ButtonVariant, checkbox::Checkbox, radio::Radio,
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{Workspace, summary, tr};

struct Preview {
    plan_id: Option<String>,
    items: Vec<Value>,
    selected: HashSet<String>,
    strategy: &'static str,
    zh: bool,
    masked: bool,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let choices = [
            ("skip", tr(zh, "跳过重复项", "Skip duplicates")),
            (
                "overwrite",
                tr(zh, "覆盖连接信息", "Overwrite connection details"),
            ),
            (
                "create",
                tr(zh, "另存为新的连接", "Create a new connection"),
            ),
        ];
        div()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .text_size(crate::ui::text(13.))
            .w_full()
            .child(tr(
                zh,
                "发现重复连接时",
                "When duplicate connections are found",
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(unit(12.))
                    .children(choices.into_iter().map(|(key, label)| {
                        Radio::new(key)
                            .label(label)
                            .checked(self.strategy == key)
                            .on_change(cx.listener(move |this, _, _, cx| {
                                this.strategy = key;
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(8.))
                    .max_h(unit(248.))
                    .py(unit(8.))
                    .children(self.items.iter().map(|item| {
                        let id = item["id"].as_str().unwrap_or_default().to_owned();
                        let ready = item["status"] == "ready" && !id.is_empty();
                        let name = item["name"].as_str().unwrap_or_default();
                        let address = if ready {
                            summary(item, self.masked)
                        } else {
                            String::new()
                        };
                        let status = if !ready {
                            item["reason"].as_str().unwrap_or(tr(
                                zh,
                                "无效配置",
                                "Invalid configuration",
                            ))
                        } else if item["conflictProfileId"].is_string() {
                            tr(zh, "检测到重复项", "Duplicate detected")
                        } else {
                            tr(zh, "可导入", "Ready to import")
                        };
                        Checkbox::new(SharedString::from(id.clone()))
                            .label(format!("{name}   {address}   ·   {status}"))
                            .checked(self.selected.contains(&id))
                            .disabled(!ready)
                            .flex_shrink_0()
                            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                                if *checked {
                                    this.selected.insert(id.clone());
                                } else {
                                    this.selected.remove(&id);
                                }
                                cx.notify();
                            }))
                    }))
                    .overflow_y_scrollbar(),
            )
            .child(format!(
                "{} {} / {}",
                tr(zh, "已选择", "Selected"),
                self.selected.len(),
                self.items.len()
            ))
    }
}

impl Workspace {
    pub(super) fn import_connections(
        &mut self,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: None,
        });
        let runtime = self.store.runtime.handle().clone();
        let app = self.store.app.clone();
        self.manager.exchanging = true;
        cx.spawn_in(window, async move |view, cx| {
            let result = match paths.await {
                Ok(Ok(Some(paths)))
                    if view.update(cx, |ws, _| !ws.store.locked).unwrap_or(false) =>
                {
                    runtime
                        .spawn(async move {
                            connections::create_import_plan_from_paths(&app, paths).await
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map(Some).map_err(|e| e.to_string()))
                }
                Ok(Err(e)) => Err(e.to_string()),
                _ => Ok(None),
            };
            let _ = view.update_in(cx, |ws, window, cx| {
                ws.manager.exchanging = false;
                match result {
                    Ok(Some(plan)) => ws.preview_import(plan, window, cx),
                    Err(error) => ws.show_error(error, cx),
                    Ok(None) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn preview_import(&mut self, mut plan: Value, window: &mut Window, cx: &mut Context<Self>) {
        let id = plan["id"].as_str().unwrap_or_default().to_owned();
        let Some(items) = plan["items"].as_array_mut().map(std::mem::take) else {
            return;
        };
        let zh = self.zh;
        let plans = self
            .store
            .app
            .state::<WorkspaceState>()
            .connection_import_plans
            .clone();
        if self.store.locked || items.is_empty() {
            plans.blocking_write().remove(&id);
            if !self.store.locked {
                self.show_error(
                    tr(zh, "未找到连接配置", "No connection profiles found").into(),
                    cx,
                );
            }
            return;
        }
        let selected = items
            .iter()
            .filter(|item| item["status"] == "ready")
            .filter_map(|item| item["id"].as_str().map(str::to_owned))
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
                items,
                selected,
                strategy: "skip",
                zh,
                masked: self.store.preferences["maskConnectionAddresses"] == true,
            }
        });
        let view = cx.weak_entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let preview = preview.clone();
            let view = view.clone();
            dialog
                .confirm()
                .width(unit(630.))
                .title(tr(zh, "导入预览", "Import Preview"))
                .ok_text(tr(zh, "确认导入", "Confirm Import"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .child(preview.clone())
                .on_ok(move |_, window, cx| {
                    let selected = preview.read(cx);
                    if selected.selected.is_empty() {
                        return false;
                    }
                    let options = json!({
                        "selectedItemIds": selected.selected,
                        "conflictStrategy": selected.strategy,
                    });
                    let _ = view.update(cx, |ws, cx| {
                        if ws.store.locked || ws.manager.exchanging {
                            return;
                        }
                        if let Some(id) = preview.update(cx, |preview, _| preview.plan_id.take()) {
                            ws.commit_import(id, options, window, cx);
                        }
                    });
                    true
                })
        });
    }

    fn commit_import(
        &mut self,
        id: String,
        options: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.manager.exchanging = true;
        let task = self
            .store
            .runtime
            .spawn(commands::app_commit_connection_json_import(
                self.store.app.clone(),
                id,
                options,
            ));
        cx.spawn_in(window, async move |view, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, window, cx| {
                ws.manager.exchanging = false;
                if ws.store.locked {
                    return;
                }
                let reload = ws.store.reload();
                match result.and_then(|r| reload.map(|_| r)) {
                    Err(err) => ws.show_error(err, cx),
                    Ok(result) => {
                        let zh = ws.zh;
                        let counts = format!(
                            "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                            tr(zh, "已导入", "Imported"),
                            result["imported"],
                            tr(zh, "已覆盖", "Updated"),
                            result["overwritten"],
                            tr(zh, "已跳过", "Skipped"),
                            result["skipped"],
                            tr(zh, "失败", "Failed"),
                            result["failed"]
                        );
                        window.open_alert_dialog(cx, move |dialog, _, _| {
                            dialog
                                .title(tr(zh, "导入结果", "Import results"))
                                .description(counts.clone())
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn export_connections(&self, window: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let view = cx.weak_entity();
        let description = tr(
            zh,
            "FileTerm JSON 文件包含所有连接和明文凭据。请将它保存到安全位置。",
            "The FileTerm JSON file includes all connections and plaintext credentials. Save it in a secure location.",
        );
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "导出连接", "Export Connections"),
                Some(description),
            )
            .ok_text(tr(zh, "选择保存位置", "Choose location"))
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(tr(zh, "取消", "Cancel"))
            .on_ok(move |_, window, cx| {
                let _ = view.update(cx, |ws, cx| ws.choose_export_path(window, cx));
                true
            })
        });
    }

    fn choose_export_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || self.manager.exchanging {
            return;
        }
        let dir = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let path = cx.prompt_for_new_path(&dir, Some("fileterm-connections.fileterm.json"));
        let app = self.store.app.clone();
        let runtime = self.store.runtime.handle().clone();
        self.manager.exchanging = true;
        cx.spawn_in(window, async move |view, cx| {
            let result = match path.await {
                Ok(Ok(Some(path)))
                    if view.update(cx, |ws, _| !ws.store.locked).unwrap_or(false) =>
                {
                    runtime
                        .spawn_blocking(move || {
                            let lock = app.state::<WorkspaceState>().library_mutation.clone();
                            let bytes = {
                                let _guard = lock.blocking_lock();
                                connections::export_bundle(&app, "fileterm")
                                    .map_err(|e| e.to_string())?
                            };
                            write_export(&path, &bytes).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r)
                }
                Ok(Err(error)) => Err(error.to_string()),
                _ => Ok(()),
            };
            let _ = view.update(cx, |ws, cx| {
                ws.manager.exchanging = false;
                if let Err(error) = result {
                    ws.show_error(error, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub(crate) fn write_export(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::write_export;
    use fileterm_lib::services::{WorkspaceState, connections};
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use std::{fs, io::ErrorKind};

    #[gpui_kit::test]
    fn dismissing_exported_profiles_preview_discards_plan(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        let path = root.join("connections.fileterm.json");
        cx.update(|window, cx| {
            workspace.update(cx, |ws, cx| {
                let app = &ws.store.app;
                write_export(&path, &connections::export_bundle(app, "fileterm").unwrap()).unwrap();
                let plan = ws
                    .store
                    .runtime
                    .block_on(connections::create_import_plan_from_paths(app, vec![path]))
                    .unwrap();
                assert_eq!(
                    plan["items"].as_array().unwrap().len(),
                    ws.store.profiles.len()
                );
                ws.preview_import(plan, window, cx);
            });
            window.render_frame(cx);
            assert!(window.has_active_dialog(cx));
            window.close_all_dialogs(cx);
            window.render_frame(cx);
        });
        cx.update(|_, cx| {
            let ws = workspace.read(cx);
            let plans = &ws
                .store
                .app
                .state::<WorkspaceState>()
                .connection_import_plans;
            assert!(plans.blocking_read().is_empty());
            assert_eq!(ws.store.profiles.len(), 3);
        });
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn export_does_not_overwrite_existing_files() {
        let path = std::env::temp_dir().join(fileterm_lib::storage::new_id("export"));
        write_export(&path, b"first").unwrap();
        assert_eq!(
            write_export(&path, b"second").unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), b"first");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
        fs::remove_file(path).unwrap();
    }
}
