use crate::ui::unit;
use std::{collections::HashSet, fs::OpenOptions, io::Write, path::Path};

use fileterm_lib::{
    commands,
    services::{WorkspaceState, connections},
};
use gpui_kit::{
    Context, PathPromptOptions, Window,
    component::{WindowExt, button::ButtonVariant, scroll::ScrollableElement},
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{Palette, Workspace, tr, ui::select::select};

struct Preview {
    plan_id: Option<String>,
    items: Vec<Value>,
    selected: HashSet<String>,
    strategy: &'static str,
    zh: bool,
    masked: bool,
}

fn ready_id(item: &Value) -> Option<&str> {
    if item["status"] != "ready" {
        return None;
    }
    item["id"].as_str().filter(|id| !id.trim().is_empty())
}

struct ItemLabel {
    name: String,
    detail: String,
    status: String,
    ignored: String,
}
impl ItemLabel {
    fn accessible(&self) -> String {
        format!(
            "{} · {} · {} {}",
            self.name, self.detail, self.status, self.ignored
        )
    }
}
fn item_label(item: &Value, masked: bool, zh: bool) -> ItemLabel {
    let name = item["name"].as_str().unwrap_or_default();
    let kind = item["type"].as_str().unwrap_or_default().to_uppercase();
    let mut address = if masked {
        "••••".to_owned()
    } else {
        item["host"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| item["sourceLabel"].as_str())
            .unwrap_or("—")
            .to_owned()
    };
    if let Some(port) = item["port"].as_u64() {
        address.push_str(&format!(":{port}"));
    }
    if !masked && let Some(user) = item["username"].as_str().filter(|s| !s.is_empty()) {
        address.push_str(&format!(" · {user}"));
    }
    let status = if ready_id(item).is_none() {
        item["reason"]
            .as_str()
            .unwrap_or(tr(zh, "无效配置", "Invalid configuration"))
    } else if item["conflictProfileId"]
        .as_str()
        .is_some_and(|id| !id.is_empty())
    {
        tr(zh, "检测到重复项", "Duplicate detected")
    } else {
        tr(zh, "可导入", "Ready to import")
    };
    let mut label = String::new();
    let ignored = item["unsupportedFields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    if !ignored.is_empty() {
        label.push_str(&format!(
            "   {}{}",
            tr(zh, "忽略字段：", "Ignored fields: "),
            ignored.join(", ")
        ));
    }
    ItemLabel {
        name: name.into(),
        detail: format!("{kind} · {address}"),
        status: status.into(),
        ignored: label.trim().into(),
    }
}

impl Preview {
    fn options(&self) -> Option<Value> {
        self.plan_id.as_deref().filter(|id| !id.is_empty())?;
        let selected: Vec<_> = self
            .items
            .iter()
            .filter_map(ready_id)
            .filter(|id| self.selected.contains(*id))
            .collect();
        if selected.is_empty() {
            return None;
        }
        Some(json!({"selectedItemIds":selected,"conflictStrategy":self.strategy}))
    }
}

impl Render for Preview {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let p = *cx.global::<Palette>();
        let choices = [
            ("skip", tr(zh, "跳过重复项", "Skip duplicates")),
            (
                "overwrite",
                tr(
                    zh,
                    "覆盖连接信息（保留未提供的凭据）",
                    "Overwrite connection details (keep omitted credentials)",
                ),
            ),
            (
                "create",
                tr(zh, "另存为新的连接", "Create as a new connection"),
            ),
        ];
        use crate::ui::text;
        use gpui_kit::FontWeight;
        let rows = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let id = ready_id(item).map(str::to_owned);
                let label = item_label(item, self.masked, zh);
                let invalid = id.is_none();
                let status = div()
                    .max_w(gpui_kit::relative(0.42))
                    .whitespace_normal()
                    .text_size(text(11.))
                    .text_color(if invalid { p.danger } else { p.faint })
                    .child(label.status.clone());
                let checked = id.as_ref().is_some_and(|id| self.selected.contains(id));
                let on_change = cx.listener(move |s, on: &bool, w, cx| {
                    let Some(id) = id.as_ref() else {
                        return;
                    };
                    if *on {
                        s.selected.insert(id.clone());
                    } else {
                        s.selected.remove(id);
                    }
                    w.refresh();
                    cx.notify();
                });
                crate::ui::selection::SelectionControl::new(("connection-import-item", index))
                    .label(label.accessible())
                    .checked(checked)
                    .disabled(invalid)
                    .into_checkbox(w, cx, on_change)
                    .w_full()
                    .flex_none()
                    .gap(unit(12.))
                    .items_center()
                    .px(unit(20.))
                    .py(unit(12.))
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(unit(4.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(label.name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_color(p.faint)
                                    .text_size(text(11.))
                                    .child(label.detail),
                            )
                            .when(!label.ignored.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(text(11.))
                                        .text_color(p.faint)
                                        .whitespace_normal()
                                        .child(label.ignored),
                                )
                            }),
                    )
                    .child(status)
            })
            .collect::<Vec<_>>();
        let strategy = select(
            "import-strategy",
            json!(self.strategy),
            choices
                .iter()
                .map(|&(id, label)| (json!(id), label.into()))
                .collect(),
            p,
            cx,
            move |s, value, _, cx| {
                if let Some(&(id, _)) = choices.iter().find(|(id, _)| value == *id) {
                    s.strategy = id;
                    cx.notify();
                }
            },
        );
        let narrow = w.viewport_size().width < unit(520.);
        div().flex().flex_col().gap(unit(12.)).text_size(text(12.)).line_height(text(17.)).mx(-unit(16.))
            .child(div().px(unit(20.)).text_color(p.faint).whitespace_normal().child(tr(
                zh,
                "密码、私钥和代理密码不会显示在此预览中，它们只在确认后由主进程写入本地 secret storage。",
                "Passwords, private keys and proxy passwords are hidden. Credentials are stored locally after confirmation.",
            )))
            .child(div().flex().items_center().gap(unit(12.)).px(unit(20.))
                .when(narrow, |d| d.flex_col().items_start())
                .child(tr(zh, "发现重复连接时", "When duplicate connections are found"))
                .child(div().when(!narrow,|d|d.flex_1()).min_w_0().w_full().child(strategy)))
            .child(div().flex().flex_col().max_h(unit(284.)).children(rows).overflow_y_scrollbar())
    }
}

impl Workspace {
    pub(super) fn import_connections(
        &mut self,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.manager.exchanging {
            return;
        }
        let source = window.window_handle();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: None,
        });
        let runtime = self.store.runtime.handle().clone();
        let app = self.store.app.clone();
        let plans = app
            .state::<WorkspaceState>()
            .connection_import_plans
            .clone();
        self.manager.exchanging = true;
        cx.spawn_in(window, async move |view, cx| {
            let result = match paths.await {
                Ok(Ok(Some(paths)))
                    if view
                        .update(cx, |ws, _| {
                            !ws.store.locked && ws.manager_live(crate::Page::Connections, source)
                        })
                        .unwrap_or(false) =>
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
            // A picker can finish after its standalone window has disappeared.
            // Release the global busy state even if update_in has no target.
            let live = view
                .update(cx, |ws, cx| {
                    ws.manager.exchanging = false;
                    cx.notify();
                    !ws.store.locked && ws.manager_live(crate::Page::Connections, source)
                })
                .unwrap_or(false);
            let pending = result
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .and_then(|plan| plan["id"].as_str())
                .map(str::to_owned);
            let shown = live
                && view
                    .update_in(cx, |ws, window, cx| match result {
                        Ok(Some(plan)) => ws.preview_import(plan, window, cx),
                        Err(error) => ws.show_error(error, cx),
                        Ok(None) => {}
                    })
                    .is_ok();
            if !shown && let Some(id) = pending {
                plans.blocking_write().remove(&id);
            }
        })
        .detach();
    }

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
        if self.store.locked || items.is_empty() || id.is_empty() {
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
                items,
                selected,
                strategy: "skip",
                zh,
                masked: self.store.preferences["maskConnectionAddresses"] == true,
            }
        });
        let view = cx.weak_entity();
        window.open_alert_dialog(cx, move |dialog, w, cx| {
            let preview = preview.clone();
            let state = preview.read(cx);
            let disabled = state.options().is_none();
            let count = format!(
                "{} {} / {}{}",
                tr(zh, "已选择", "Selected"),
                state.selected.len(),
                state.items.iter().filter_map(ready_id).count(),
                tr(zh, " 项", "")
            );
            let view = view.clone();
            crate::ui::confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "导入预览", "Import Preview"),
                Some("app-eye"),
                760.,
                false,
            )
            .leading(
                div()
                    .flex_1()
                    .text_color(cx.global::<Palette>().faint)
                    .text_size(crate::ui::text(12.))
                    .child(count),
            )
            .ok_disabled(disabled)
            .ok_text(tr(zh, "确认导入", "Confirm Import"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .child(preview.clone())
            .on_ok(move |_, window, cx| {
                let Some(options) = preview.read(cx).options() else {
                    return false;
                };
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
            let Ok(Some(result)) = view.update(cx, |ws, cx| {
                ws.manager.exchanging = false;
                cx.notify();
                if ws.store.locked {
                    return None;
                }
                let reload = ws.store.reload();
                Some(result.and_then(|r| reload.map(|_| r)))
            }) else {
                return;
            };
            let _ = view.update_in(cx, |ws, window, cx| {
                if ws.store.locked {
                    return;
                }
                match result {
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
                        window.open_alert_dialog(cx, move |dialog, _, cx| {
                            crate::ui::confirm::action(
                                dialog,
                                cx,
                                tr(zh, "导入结果", "Import results"),
                                Some(counts.clone()),
                            )
                            .cancel_text("")
                            .ok_text(tr(zh, "确定", "OK"))
                            .on_ok(|_, _, _| true)
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn export_connections(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || self.manager.exchanging {
            return;
        }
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
        let source = window.window_handle();
        let path = cx.prompt_for_new_path(&dir, Some("fileterm-connections.fileterm.json"));
        let app = self.store.app.clone();
        let runtime = self.store.runtime.handle().clone();
        self.manager.exchanging = true;
        cx.spawn_in(window, async move |view, cx| {
            let result = match path.await {
                Ok(Ok(Some(path)))
                    if view
                        .update(cx, |ws, _| {
                            !ws.store.locked && ws.manager_live(crate::Page::Connections, source)
                        })
                        .unwrap_or(false) =>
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
                if !ws.store.locked
                    && let Err(error) = result
                {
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

    #[test]
    fn preview_selects_only_valid_ids_in_source_order_and_never_displays_secret_fields() {
        use super::{Preview, item_label, ready_id};
        use serde_json::json;
        let items = vec![
            json!({"id":"b","status":"ready","name":"First","host":"demo.test","username":"synthetic","password":"forbidden-marker","type":"ssh","port":22,"unsupportedFields":["legacy"]}),
            json!({"id":"invalid","status":"invalid","reason":"bad port"}),
            json!({"id":"","status":"ready"}),
            json!({"id":"a","status":"ready","name":"Second","sourceLabel":"source","type":"rdp","conflictProfileId":"mock"}),
        ];
        let label = item_label(&items[0], false, false).accessible();
        assert!(
            label.contains("SSH") && label.contains("demo.test:22") && label.contains("legacy")
        );
        assert!(!label.contains("forbidden-marker"));
        let hidden = item_label(&items[0], true, true).accessible();
        assert!(!hidden.contains("demo.test") && !hidden.contains("synthetic"));
        assert!(
            item_label(&items[1], false, false)
                .accessible()
                .contains("bad port")
        );
        assert!(
            item_label(&items[3], false, false)
                .accessible()
                .contains("Duplicate")
        );
        let selected = items
            .iter()
            .filter_map(ready_id)
            .map(str::to_owned)
            .collect();
        let mut preview = Preview {
            plan_id: Some("test".into()),
            items,
            selected,
            strategy: "skip",
            zh: false,
            masked: false,
        };
        assert_eq!(
            preview.options().unwrap(),
            json!({"selectedItemIds":["b","a"],"conflictStrategy":"skip"})
        );
        preview.selected.clear();
        assert!(preview.options().is_none());
        preview.selected.insert("invalid".into());
        assert!(preview.options().is_none());
    }

    #[test]
    fn isolated_import_honors_selection_conflict_policy_and_single_use_plans() {
        use fileterm_lib::commands::app_commit_connection_json_import;
        use serde_json::json;
        let (mut store, root) = crate::visual::fixture();
        let text=json!([
            {"name":"Mock","host":"demo.example.test","type":"ssh","port":22,"username":"demo","remotePath":"/"},
            {"name":"Excluded","host":"excluded.example.test","type":"ssh","port":22,"username":"demo"},
            {"name":"Invalid","host":"","port":0}
        ]).to_string();
        let app = store.app.clone();
        for (strategy, key) in [
            ("skip", "imported"),
            ("skip", "skipped"),
            ("overwrite", "overwritten"),
            ("create", "imported"),
        ] {
            let plan = store
                .runtime
                .block_on(connections::create_import_plan(
                    &app,
                    &text,
                    "synthetic.json",
                ))
                .unwrap();
            let id = plan["id"].as_str().unwrap().to_owned();
            assert_eq!(plan["items"][2]["status"], "invalid");
            let options =
                json!({"selectedItemIds":[plan["items"][0]["id"]],"conflictStrategy":strategy});
            let result = store
                .runtime
                .block_on(app_commit_connection_json_import(
                    app.clone(),
                    id.clone(),
                    options.clone(),
                ))
                .unwrap();
            assert_eq!(result[key], 1);
            assert!(
                store
                    .runtime
                    .block_on(app_commit_connection_json_import(app.clone(), id, options))
                    .is_err()
            );
        }
        store.reload().unwrap();
        assert_eq!(
            store
                .profiles
                .iter()
                .filter(|p| p["host"] == "demo.example.test")
                .count(),
            2
        );
        assert!(
            store
                .profiles
                .iter()
                .all(|p| p["name"] != "Excluded" && p["name"] != "Invalid")
        );
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
}
