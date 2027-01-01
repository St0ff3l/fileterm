mod center;
pub(crate) mod editor;
pub(crate) mod layout;
pub(crate) mod library_view;
pub(crate) mod parameters;
pub(crate) use center::belongs;

use fileterm_lib::{AppError, commands};
use gpui_kit::{Context, Window, prelude::*};
use serde_json::{Value, json};

use crate::{Workspace, manager::Manager, store::Store, tr};

pub(crate) struct Commands {
    panels: layout::Panels,
    pub controls: Manager,
    pub folders: Vec<Value>,
    pub templates: Vec<Value>,
}

impl Commands {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        Self {
            panels: layout::Panels::new(cx),
            controls: Manager::for_commands(window, cx, zh),
            folders: Vec::new(),
            templates: Vec::new(),
        }
    }

    pub(crate) fn footer(&self, zh: bool) -> String {
        let folder = self.controls.active_folder(&self.folders).unwrap_or(tr(
            zh,
            "全部命令",
            "All Commands",
        ));
        format!(
            "{} {}   |   {} {}   |   {folder}",
            self.templates.len(),
            tr(zh, "个命令", "commands"),
            self.folders.len(),
            tr(zh, "个文件夹", "folders")
        )
    }

    pub(crate) fn load(&mut self, store: &Store) -> Result<(), String> {
        self.apply(store, commands::app_get_snapshot(store.app.clone()))
    }

    fn apply(
        &mut self,
        store: &Store,
        command: impl Future<Output = Result<Value, AppError>>,
    ) -> Result<(), String> {
        if store.locked {
            return Err("请先解锁 FileTerm".into());
        }
        let mut snapshot = store.runtime.block_on(command).map_err(|e| e.to_string())?;
        let (Value::Array(folders), Value::Array(templates)) = (
            snapshot["commandFolders"].take(),
            snapshot["commandTemplates"].take(),
        ) else {
            return Err("命令数据格式无效".into());
        };
        self.folders = folders;
        self.templates = templates;
        Ok(())
    }

    pub(crate) fn save_folder(
        &mut self,
        store: &Store,
        id: &str,
        name: &str,
    ) -> Result<(), String> {
        let payload = json!({"name":name});
        if id.is_empty() {
            self.apply(
                store,
                commands::app_workspace_mutation(
                    store.app.clone(),
                    "create-command-folder".into(),
                    payload,
                ),
            )
        } else {
            self.apply(
                store,
                commands::app_update_command_folder(store.app.clone(), id.to_owned(), payload),
            )
        }
    }

    pub(crate) fn delete(
        store: &Store,
        id: &str,
        folder: bool,
    ) -> impl Future<Output = Result<Value, AppError>> + use<> {
        let app = store.app.clone();
        let id = id.to_owned();
        async move {
            if folder {
                commands::app_delete_command_folder(app, id).await
            } else {
                commands::app_delete_command_template(app, id).await
            }
        }
    }

    pub(crate) fn move_item(
        &mut self,
        store: &Store,
        id: &str,
        parent: Option<&str>,
        order: f64,
    ) -> Result<(), String> {
        if !order.is_finite() {
            return Err("无效的排序值".into());
        }
        let mut parent_id = parent;
        let mut remaining = self.folders.len();
        while let Some(p) = parent_id {
            if p == id || remaining == 0 {
                return Err("无法将文件夹移入自身或子文件夹".into());
            }
            let folder = self
                .folders
                .iter()
                .find(|f| f["id"] == p)
                .ok_or("文件夹不存在")?;
            parent_id = folder["parentId"].as_str();
            remaining -= 1;
        }
        self.apply(
            store,
            commands::app_update_command_order(
                store.app.clone(),
                id.into(),
                parent.map(str::to_owned),
                order,
            ),
        )
    }

    fn save_checked(
        &mut self,
        store: &Store,
        expected: Option<&Value>,
        input: Value,
        zh: bool,
    ) -> Result<(), String> {
        self.load(store)?;
        if let Some(parent) = input["parentId"].as_str().filter(|id| !id.is_empty())
            && !self.folders.iter().any(|f| f["id"] == parent)
        {
            return Err(tr(
                zh,
                "命令分类已删除，请重新选择。",
                "This folder was removed. Choose a new category.",
            )
            .into());
        }
        let id = expected.and_then(|row| row["id"].as_str());
        if let Some(id) = id
            && self.templates.iter().find(|row| row["id"] == id) != expected
        {
            return Err(tr(
                zh,
                "命令已更改或删除。请先核对原文。",
                "This command changed or was removed. Review it before saving.",
            )
            .into());
        }
        if let (Some(id), Some(expected)) = (id, expected) {
            self.apply(
                store,
                commands::app_update_command_template_checked(
                    store.app.clone(),
                    id.into(),
                    input,
                    expected.clone(),
                ),
            )
        } else {
            self.save(store, id, input)
        }
    }

    fn save(&mut self, store: &Store, id: Option<&str>, input: Value) -> Result<(), String> {
        match id {
            Some(id) => self.apply(
                store,
                commands::app_update_command_template(store.app.clone(), id.into(), input),
            ),
            None => self.apply(
                store,
                commands::app_workspace_mutation(
                    store.app.clone(),
                    "create-command".into(),
                    json!({"input":input}),
                ),
            ),
        }
    }
}

impl Workspace {
    pub(crate) fn command_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.manager(crate::Page::Commands, window, cx)
    }

    pub(crate) fn edit_command(
        &mut self,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = id
            .and_then(|id| self.commands.templates.iter().find(|row| row["id"] == id))
            .cloned();
        if id.is_some() && source.is_none() {
            self.show_error(tr(self.zh, "命令已删除", "Command was removed").into(), cx);
            return;
        }
        self.open_command_form(source, window, cx);
    }

    pub(crate) fn open_command_form(
        &mut self,
        source: Option<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let id = source
            .as_ref()
            .and_then(|v| v["id"].as_str())
            .map(str::to_owned);
        let title = match source.as_ref().filter(|_| id.is_some()) {
            Some(command) => format!(
                "{} - {}",
                tr(zh, "编辑命令", "Edit Command"),
                command["name"].as_str().unwrap_or_default()
            ),
            None => tr(zh, "新建命令", "New Command").to_owned(),
        };

        self.open_form(
            "command-form",
            id.clone(),
            title.into(),
            window,
            cx,
            Box::new(move |ws, w, cx| {
                let form = cx.new(|cx| {
                    editor::CommandForm::new(source.as_ref(), &ws.commands.folders, ws.zh, w, cx)
                });
                crate::form_window::Content::Form {
                    footer: Some(Box::new({
                        let form = form.clone();
                        move |cx| editor::footer(&form, cx)
                    })),
                    body: form.clone().into(),
                    busy: Box::new(|_| false),
                    save: std::rc::Rc::new(move |ws, w, cx| {
                        let result = form.read(cx).input(cx).and_then(|input| {
                            ws.commands.save_checked(
                                &ws.store,
                                source.as_ref().filter(|_| id.is_some()),
                                input,
                                ws.zh,
                            )
                        });
                        match result {
                            Ok(()) => ws.close_form(w, cx),
                            Err(error) => form.update(cx, |form, cx| {
                                form.error = Some(error);
                                cx.notify();
                            }),
                        }
                    }),
                }
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::{Page, visual::open_workspace};
    use gpui_kit::{px, test::TestWindowExt};
    use serde_json::json;

    #[gpui_kit::test]
    fn create_move_edit_delete_command(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            workspace.update(cx, |view, cx| {
                view.navigate(Page::Commands, cx);
                let store = &view.store;
                let commands = &mut view.commands;
                commands.save_folder(store, "", "ops").unwrap();
                let folder = commands.folders[0]["id"].as_str().unwrap().to_owned();
                assert!(
                    commands
                        .move_item(store, &folder, Some(&folder), 1000.)
                        .is_err()
                );
                let mut template =
                    json!({"name":"test","command":"echo [p#1]","appendCarriageReturn":false});
                commands.save(store, None, template.clone()).unwrap();
                let id = commands.templates[0]["id"].as_str().unwrap().to_owned();
                commands.move_item(store, &id, Some(&folder), 500.).unwrap();
                commands.load(store).unwrap();
                assert_eq!(commands.templates[0]["parentId"], folder);
                assert_eq!(commands.templates[0]["appendCarriageReturn"], false);
                let before = commands.templates[0].clone();
                template["parentId"] = folder.clone().into();
                template["command"] = "echo [p#2]".into();
                commands.save(store, Some(&id), template).unwrap();
                assert!(
                    commands
                        .save_checked(store, Some(&before), before.clone(), true)
                        .is_err()
                );
                commands
                    .apply(store, super::Commands::delete(store, &folder, true))
                    .unwrap();
                assert!(commands.templates[0]["parentId"].is_null());
                assert_eq!(commands.templates[0]["command"], "echo [p#2]");
                commands
                    .apply(store, super::Commands::delete(store, &id, false))
                    .unwrap();
                assert!(commands.templates.is_empty());
                assert!(commands.folders.is_empty());
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find("manager-actions").bounds().size.height, px(42.));
            w.click("manager-actions", cx);
            assert!(w.try_find("导出连接").is_none());
            w.click("新建命令", cx);
            assert_eq!(workspace.read(cx).forms[0].kind, "command-form");
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let child = workspace.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("form-save", cx);
                    assert_eq!(workspace.read(cx).forms.len(), 1);
                    for i in [5usize, 2, 5] {
                        w.click(("insert-param", i), cx);
                    }
                    w.render_frame(cx);
                    assert_eq!(w.find_all(("command-detected", 5usize)).len(), 1);
                    assert!(w.try_find(("command-detected", 2usize)).is_some());
                    w.click("form-cancel", cx);
                })
                .unwrap();
            assert!(workspace.read(cx).forms.is_empty());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
