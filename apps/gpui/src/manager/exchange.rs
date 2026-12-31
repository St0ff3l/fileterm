mod dialog;
#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod paths_tests;

use crate::ui::unit;
use std::{collections::HashSet, fs::OpenOptions, io::Write, path::Path};

use fileterm_lib::{
    commands,
    services::{WorkspaceState, connections},
};
use gpui_kit::{
    Context, PathPromptOptions, Window,
    component::{WindowExt, button::ButtonVariant},
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{Palette, Workspace, tr, ui::select::select};

struct Preview {
    plan_id: Option<String>,
    submitting: bool,
    error: Option<String>,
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
    ignored: Option<String>,
}

impl ItemLabel {
    fn accessible(&self) -> String {
        let mut label = format!("{} · {} · {}", self.name, self.detail, self.status);
        if let Some(ignored) = &self.ignored {
            label.push_str(" · ");
            label.push_str(ignored);
        }
        label
    }

    fn cells(self, index: usize, narrow: bool, invalid: bool, p: Palette) -> impl IntoElement {
        use crate::ui::text;
        use gpui_kit::{FontWeight, TestSupportExt};

        let small = || {
            div()
                .whitespace_normal()
                .text_color(p.faint)
                .text_size(text(11.))
                .line_height(text(15.4))
        };
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(unit(3.))
            .child(
                div()
                    .id(("import-name", index))
                    .test_support()
                    .truncate()
                    .text_size(text(13.))
                    .line_height(text(18.2))
                    .font_weight(FontWeight::BOLD)
                    .child(self.name),
            )
            .child(
                small()
                    .id(("import-detail", index))
                    .test_support()
                    .child(self.detail),
            )
            .when_some(self.ignored, |main, fields| {
                main.child(
                    small()
                        .id(("import-ignored", index))
                        .test_support()
                        .child(fields),
                )
            });

        div()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .gap(unit(11.))
            .child(main)
            .when(!narrow, |d| {
                d.child(
                    small()
                        .id(("import-status", index))
                        .test_support()
                        .flex_basis(unit(0.))
                        .flex_grow(0.6)
                        .min_w(unit(120.))
                        .text_right()
                        .when(invalid, |d| d.text_color(p.danger))
                        .child(self.status),
                )
            })
    }
}

fn item_label(item: &Value, masked: bool, zh: bool) -> ItemLabel {
    let name = item["name"].as_str().unwrap_or_default();
    let kind = item["type"].as_str().unwrap_or_default().to_uppercase();
    // Import plans may carry a source filename in place of a host. Do not
    // expose either source through the visible text or the checkbox name.
    let mut address = if masked {
        "••••".to_owned()
    } else {
        item["host"]
            .as_str()
            .or_else(|| item["sourceLabel"].as_str())
            .unwrap_or("—")
            .to_owned()
    };
    if let Some(port) = item["port"].as_u64().filter(|port| *port > 0) {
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
    let fields = item["unsupportedFields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    ItemLabel {
        name: name.into(),
        detail: format!("{kind} · {address}"),
        status: status.into(),
        ignored: (!fields.is_empty()).then(|| {
            format!(
                "{}{}",
                tr(zh, "忽略字段：", "Ignored fields: "),
                fields.join(", ")
            )
        }),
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
        use crate::ui::{selection::SelectionControl, text};
        use gpui_kit::{FontWeight, TestSupportExt};

        let zh = self.zh;
        let p = *cx.global::<Palette>();
        let narrow = w.viewport_size().width <= unit(600.);
        let choices = [
            ("skip", tr(zh, "跳过重复项", "Skip duplicates")),
            (
                "overwrite",
                tr(
                    zh,
                    "覆盖连接信息（保留未提供的凭据）",
                    "Overwrite connection details (keep credentials not provided)",
                ),
            ),
            (
                "create",
                tr(zh, "另存为新的连接", "Create as a new connection"),
            ),
        ];
        let strategy_label = tr(zh, "发现重复连接时", "When duplicate connections are found");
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
                if !s.submitting
                    && let Some(&(id, _)) = choices.iter().find(|(id, _)| value == *id)
                {
                    s.strategy = id;
                    cx.notify();
                }
            },
        )
        .aria_label(strategy_label)
        .disabled(self.submitting);

        let rows = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let id = ready_id(item).map(str::to_owned);
                let invalid = id.is_none();
                let disabled = invalid || self.submitting;
                let checked = id.as_ref().is_some_and(|id| self.selected.contains(id));
                let label = item_label(item, self.masked, zh);
                let change = cx.listener(move |s, on: &bool, w, cx| {
                    let Some(id) = &id else {
                        return;
                    };
                    if s.submitting {
                        return;
                    }
                    if *on {
                        s.selected.insert(id.clone());
                    } else {
                        s.selected.remove(id);
                    }
                    w.refresh();
                    cx.notify();
                });
                let checkbox = SelectionControl::new(("connection-import-item", index))
                    .label(label.accessible())
                    .checked(checked)
                    .disabled(disabled)
                    .into_checkbox(w, cx, change);
                let cells = label.cells(index, narrow, invalid, p);
                let row = div()
                    .id(("import-row", index))
                    .test_support()
                    .w_full()
                    .flex_none()
                    .when(index + 1 < self.items.len(), |d| {
                        d.border_b_1().border_color(p.border)
                    });
                if disabled {
                    // Only the control is dimmed during commit. Invalid rows additionally
                    // dim all content, independently of the disabled indicator.
                    row.flex()
                        .items_center()
                        .gap(unit(11.))
                        .px(unit(20.))
                        .py(unit(11.))
                        .when(invalid, |d| d.opacity(0.66))
                        .child(checkbox.flex_none())
                        .child(cells)
                } else {
                    row.child(
                        checkbox
                            .w_full()
                            .items_center()
                            .gap(unit(11.))
                            .px(unit(20.))
                            .py(unit(11.))
                            .child(cells),
                    )
                }
            })
            .collect::<Vec<_>>();

        let hint = tr(
            zh,
            "密码、私钥和代理密码不会显示在此预览中；它们只在确认后由主进程写入本地 secret storage。",
            "Passwords, private keys, and proxy passwords are hidden here; after confirmation they are written by the main process to local secret storage.",
        );
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .min_w_0()
            .text_size(text(12.))
            .line_height(text(16.8))
            .text_color(p.text)
            .font_weight(FontWeight::NORMAL)
            .child(
                div()
                    .id("import-hint")
                    .test_support()
                    .flex_none()
                    .mx(unit(20.))
                    .mt(unit(16.))
                    .mb(unit(8.))
                    .text_color(p.faint)
                    .line_height(text(18.6))
                    .whitespace_normal()
                    .child(hint),
            )
            .child(
                div()
                    .id("import-strategy-row")
                    .test_support()
                    .flex()
                    .flex_none()
                    .gap(unit(12.))
                    .mx(unit(20.))
                    .mt(unit(8.))
                    .mb(unit(12.))
                    .when_else(
                        narrow,
                        |d| d.flex_col().items_start(),
                        |d| d.items_center().justify_between(),
                    )
                    .child(div().flex_none().whitespace_nowrap().child(strategy_label))
                    .child(
                        div()
                            .min_w_0()
                            .when_else(narrow, |d| d.w_full(), |d| d.flex_1())
                            .child(strategy),
                    ),
            )
            .child(
                div()
                    .id("import-list")
                    .test_support()
                    .w_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_b_1()
                    .border_color(p.border)
                    .child(crate::scroll::bounded(
                        "import-scroll",
                        720.,
                        div().w_full().flex().flex_col().children(rows),
                        p,
                    )),
            )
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
                // A successful portal response may contain no local file URLs.
                Ok(Ok(Some(paths))) if paths.is_empty() => Ok(None),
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
                        Err(error) => {
                            let error = crate::editor::localize_connection_error(&error, ws.zh);
                            let message = if ws.store.preferences["maskConnectionAddresses"] == true
                            {
                                tr(
                                    ws.zh,
                                    "读取连接配置失败",
                                    "Read connection configuration failed",
                                )
                                .to_owned()
                            } else if ws.zh {
                                format!("读取连接配置失败：{error}")
                            } else {
                                let error = error
                                    .replace("连接 JSON 无效:", "Invalid connection JSON:")
                                    .replace(
                                        "连接 JSON 必须是对象或数组",
                                        "Connection JSON must be an object or array",
                                    );
                                format!("Read connection configuration failed: {error}")
                            };
                            ws.exchange_notice(source, message, cx);
                        }
                        Ok(None) => {}
                    })
                    .is_ok();
            if !shown && let Some(id) = pending {
                plans.blocking_write().remove(&id);
            }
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
        let source = window.window_handle();
        if self.store.locked
            || self.manager.exchanging
            || !self.manager_live(crate::Page::Connections, source)
        {
            return;
        }
        let dir = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let path = cx.prompt_for_new_path(&dir, Some("fileterm-connections.fileterm.json"));
        let zh = self.zh;
        let app = self.store.app.clone();
        self.manager.exchanging = true;
        cx.spawn_in(window, async move |view, cx| {
            let live = |ws: &Self, _: &gpui_kit::App| {
                !ws.store.locked && ws.manager_live(crate::Page::Connections, source)
            };
            let result = async {
                let path = match path.await {
                    Ok(Ok(Some(path))) if view.read_with(cx, live).unwrap_or(false) => path,
                    Ok(Err(error)) => return Err(std::io::Error::other(error)),
                    _ => return Ok(()),
                };
                let bytes = cx
                    .background_executor()
                    .spawn(async move {
                        let lock = app.state::<WorkspaceState>().library_mutation.clone();
                        let _guard = lock.lock().await;
                        connections::export_bundle(&app, "fileterm").map_err(std::io::Error::other)
                    })
                    .await?;
                // The library lock may have delayed the snapshot past an idle lock
                // or the close of the manager that authorized this plaintext export.
                if !view.read_with(cx, live).unwrap_or(false) {
                    return Ok(());
                }
                cx.background_executor()
                    .spawn(async move { write_export(&path, &bytes) })
                    .await
                    .map_err(|error| {
                        let reason = tr(zh, "无法写入导出文件", "Cannot write export file");
                        std::io::Error::new(error.kind(), format!("{reason}: {error}"))
                    })
            }
            .await;
            let _ = view.update(cx, |ws, cx| {
                ws.manager.exchanging = false;
                if live(ws, cx)
                    && let Err(error) = result
                {
                    let message = if error.kind() == std::io::ErrorKind::AlreadyExists {
                        tr(
                            ws.zh,
                            "导出连接失败：文件已存在，请选择其他文件名。",
                            "Export connections failed: The file already exists. Choose another name.",
                        )
                        .to_owned()
                    } else if ws.store.preferences["maskConnectionAddresses"] == true {
                        tr(ws.zh, "导出连接失败", "Export connections failed").to_owned()
                    } else {
                        let reason = crate::editor::localize_connection_error(&error.to_string(), ws.zh);
                        format!("{}{reason}", tr(ws.zh, "导出连接失败：", "Export connections failed: "))
                    };
                    ws.exchange_notice(source, message, cx);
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
            submitting: false,
            error: None,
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
