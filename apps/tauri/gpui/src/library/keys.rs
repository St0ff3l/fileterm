use crate::ui::unit;
use fileterm_lib::{AppError, commands, runtime::AppHandle};
use gpui_kit::{
    App, Context, Entity, PathPromptOptions, WeakEntity, Window,
    component::{
        Disableable, IndexPath, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        select::SelectState,
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use super::field;
use crate::{Page, Palette, Workspace, tr, ui::select::Choice};

const UI_KEY: &str = "ssh-key-manager-ui";
const MAX_KEY_BYTES: usize = 1024 * 1024;

fn read_state(app: AppHandle) -> Result<Value, AppError> {
    match commands::app_get_ui_state_item(app, UI_KEY.into())? {
        None => Ok(json!({"folders":[],"assignments":{}})),
        Some(raw) => serde_json::from_str::<Value>(&raw)
            .map_err(|e| AppError::Serialization(e.to_string()))
            .and_then(|value| {
                if value.is_object()
                    && (value["assignments"].is_null() || value["assignments"].is_object())
                {
                    Ok(value)
                } else {
                    Err(AppError::Serialization(
                        "Invalid key folder metadata".into(),
                    ))
                }
            }),
    }
}

fn folders(state: &Value) -> impl Iterator<Item = (&str, &str)> {
    state["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| Some((v["id"].as_str()?, v["name"].as_str()?)))
}

fn assign(app: AppHandle, key: &str, folder: &str) -> Result<(), AppError> {
    let mut state = read_state(app.clone())?;
    if field(&state["assignments"], key) == folder {
        return Ok(());
    }
    if folder.is_empty() {
        if let Some(entries) = state["assignments"].as_object_mut() {
            entries.remove(key);
        }
    } else if folders(&state).any(|(id, _)| id == folder) {
        state["assignments"][key] = folder.into();
    } else {
        return Err(AppError::Command(
            "The selected key folder no longer exists.".into(),
        ));
    }
    commands::app_set_ui_state_item(app, UI_KEY.into(), state.to_string())
}

pub(super) fn list(app: AppHandle) -> Result<super::Loaded, AppError> {
    let mut keys = commands::app_list_ssh_keys(app.clone())?;
    let state = read_state(app)?;
    for key in &mut keys {
        let group = field(&state["assignments"], field(key, "id"));
        if let Some((_, name)) = folders(&state).find(|(id, _)| *id == group) {
            key["folderName"] = name.into();
            key["folderId"] = group.into();
        }
    }
    let groups = folders(&state)
        .map(|(id, name)| (id.to_owned(), name.to_owned()))
        .collect();
    Ok(super::Loaded::Keys(keys, groups))
}

fn add_folder(app: AppHandle, name: &str, zh: bool) -> Result<String, AppError> {
    let mut state = read_state(app.clone())?;
    if name.is_empty() || folders(&state).any(|(_, existing)| existing == name) {
        return Err(AppError::Command(
            tr(zh, "请填写未使用的文件夹名称", "Enter a unique folder name").into(),
        ));
    }
    if state["folders"].is_null() {
        state["folders"] = json!([])
    }
    let id = fileterm_lib::storage::new_id("ssh-folder");
    let groups = state["folders"]
        .as_array_mut()
        .ok_or_else(|| AppError::Serialization("Invalid folder list".into()))?;
    groups.push(json!({"id":id,"name":name}));
    commands::app_set_ui_state_item(app, UI_KEY.into(), state.to_string())?;
    Ok(id)
}

pub(super) fn delete(app: AppHandle, id: String) -> Result<(), AppError> {
    commands::app_delete_ssh_key(app.clone(), id.clone())?;
    assign(app, &id, "")
}

enum Source {
    File(Option<std::path::PathBuf>),
    Text(Entity<TextareaState>),
    Edit(String),
}

enum Change {
    Import(commands::ImportSshKeyInput),
    Note(String, String),
}

struct KeyDialog {
    zh: bool,
    palette: Palette,
    note: Entity<InputState>,
    folder: Option<Entity<SelectState<Vec<Choice>>>>,
    source: Source,
    error: Option<String>,
    choosing: bool,
    reveal: bool,
    saving: bool,
}

impl KeyDialog {
    fn new(
        ws: &Workspace,
        key: Option<&Value>,
        state: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zh = ws.zh;
        let initial = key.map(|k| field(k, "note")).unwrap_or_default().to_owned();
        let note = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(initial)
                .placeholder(tr(zh, "请输入密钥备注", "Enter a key note"))
                .validate(|text, _| text.chars().count() <= 120)
        });
        let mut choices = vec![Choice(String::new(), tr(zh, "全部密钥", "All keys").into())];
        choices.extend(folders(state).map(|(id, name)| Choice(id.into(), name.into())));
        let group = key
            .map(|k| field(&state["assignments"], field(k, "id")))
            .unwrap_or(&ws.library.active);
        let index = choices
            .iter()
            .position(|choice| choice.0 == group)
            .unwrap_or_default();
        let folder = (choices.len() > 1)
            .then(|| cx.new(|cx| SelectState::new(choices, Some(IndexPath::new(index)), w, cx)));
        let source = match key {
            Some(key) => Source::Edit(field(key, "id").into()),
            None => Source::File(None),
        };
        Self {
            zh,
            palette: ws.palette,
            note,
            folder,
            source,
            error: None,
            choosing: false,
            reveal: false,
            saving: false,
        }
    }

    fn switch(&mut self, to_text: bool, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.source, Source::Text(_)) == to_text
            || self.saving
            || self.choosing
            || matches!(self.source, Source::Edit(_))
        {
            return;
        }
        self.error = None;
        self.reveal = false;
        self.source = if to_text {
            let editor = cx.new(|cx| {
                TextareaState::new(w, cx).rows(5).placeholder(tr(
                    self.zh,
                    "粘贴完整的 SSH 私钥",
                    "Paste the complete SSH private key",
                ))
            });
            cx.subscribe(&editor, |form, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Blur) {
                    form.reveal = false;
                }
                cx.notify();
            })
            .detach();
            editor.update(cx, |state, cx| state.focus(w, cx));
            Source::Text(editor)
        } else {
            Source::File(None)
        };
        cx.notify();
    }

    fn choose_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.choosing || self.saving {
            return;
        }
        self.error = None;
        self.choosing = true;
        cx.notify();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(w, async move |form, cx| {
            let result = paths.await;
            let _ = form.update_in(cx, |dialog, _, cx| {
                dialog.choosing = false;
                match result {
                    Ok(Ok(Some(files))) => dialog.source = Source::File(files.into_iter().next()),
                    Ok(Err(e)) => dialog.error = Some(e.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn change(&self, cx: &App) -> Result<Change, &'static str> {
        let zh = self.zh;
        let note = self.note.read(cx).value().trim().to_string();
        if note.is_empty() {
            return Err(tr(zh, "请输入密钥备注。", "Enter a key note."));
        }
        let (source_path, content) = match &self.source {
            Source::Edit(id) => return Ok(Change::Note(id.clone(), note)),
            Source::File(None) => {
                return Err(tr(zh, "请选择密钥文件。", "Choose a private key file."));
            }
            Source::File(Some(path)) => (Some(path.to_string_lossy().into_owned()), None),
            Source::Text(input) => {
                let text = input.read(cx).value();
                if text.trim().is_empty() || text.len() > MAX_KEY_BYTES {
                    return Err(tr(
                        zh,
                        "请粘贴不超过 1 MB 的 SSH 私钥。",
                        "Paste an SSH private key up to 1 MB.",
                    ));
                }
                (None, Some(text.to_string()))
            }
        };
        Ok(Change::Import(commands::ImportSshKeyInput {
            source_path,
            content,
            note: Some(note),
        }))
    }

    fn submit(
        &mut self,
        ws: &Workspace,
        view: WeakEntity<Workspace>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.choosing || self.saving || ws.store.locked || ws.page != Page::Keys {
            return;
        }
        let change = match self.change(cx) {
            Ok(change) => change,
            Err(message) => {
                self.error = Some(message.into());
                cx.notify();
                return;
            }
        };
        let folder = self
            .folder
            .as_ref()
            .and_then(|c| c.read(cx).selected_value().cloned());
        self.error = None;
        self.saving = true;
        cx.notify();
        let app = ws.store.app.clone();
        let zh = self.zh;
        let job = ws.store.runtime.spawn_blocking(move || {
            let id = match change {
                Change::Note(id, note) => {
                    commands::app_update_ssh_key_note(app.clone(), id.clone(), note)?;
                    id
                }
                Change::Import(input) => {
                    let Some(data) = commands::app_import_ssh_key(app.clone(), Some(input))? else {
                        return Ok(());
                    };
                    if data["duplicate"] == true {
                        return Err(AppError::Command(
                            tr(zh, "该密钥已存在。", "This key already exists.").into(),
                        ));
                    }
                    field(&data["key"], "id").to_owned()
                }
            };
            if let Some(folder) = folder {
                assign(app, &id, &folder)?;
            }
            Ok(())
        });
        let dialog = w.active_dialog(cx);
        cx.spawn_in(w, async move |form, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                if ws.page == Page::Keys && !ws.store.locked {
                    ws.load_library(cx);
                }
            });
            let _ = form.update_in(cx, |form, w, cx| {
                form.saving = false;
                match result {
                    Ok(()) => {
                        if let Some(id) = dialog {
                            w.close_dialog_by_id(id, cx);
                        }
                    }
                    Err(message) => form.error = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for KeyDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let busy = self.saving || self.choosing;
        let note = tr(zh, "备注", "Note");
        let folder = tr(zh, "文件夹", "Folder");
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .text_size(crate::ui::text(13.))
            .w_full()
            .child(note)
            .child(
                Input::new(&self.note)
                    .aria_label(note)
                    .accessibility_id("key-note")
                    .disabled(busy),
            )
            .when_some(self.folder.as_ref(), |body, choice| {
                body.child(folder).child(
                    crate::ui::select::field(choice, self.palette)
                        .accessibility_label(folder)
                        .disabled(busy),
                )
            });
        if !matches!(self.source, Source::Edit(_)) {
            let text = matches!(self.source, Source::Text(_));
            body = body.child(
                div()
                    .flex()
                    .gap(unit(6.))
                    .mt(unit(4.))
                    .child(
                        Button::new("key-file-mode")
                            .small()
                            .label(tr(zh, "文件", "File"))
                            .when(!text, |b| b.primary())
                            .disabled(busy)
                            .on_click(cx.listener(|form, _, w, cx| form.switch(false, w, cx))),
                    )
                    .child(
                        Button::new("key-text-mode")
                            .small()
                            .label(tr(zh, "私钥文本", "Private key text"))
                            .when(text, |b| b.primary())
                            .disabled(busy)
                            .on_click(cx.listener(|form, _, w, cx| form.switch(true, w, cx))),
                    ),
            );
        }
        body = match &self.source {
            Source::Edit(_) => body,
            Source::File(selected) => {
                let file = selected
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| tr(zh, "未选择文件", "No file selected").to_owned());
                body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(8.))
                        .child(div().min_w_0().flex_1().truncate().child(file))
                        .child(
                            Button::new("key-choose-file")
                                .label(tr(zh, "选择文件", "Choose file"))
                                .disabled(busy)
                                .on_click(cx.listener(|form, _, w, cx| form.choose_file(w, cx))),
                        ),
                )
            }
            Source::Text(state) => {
                // GPUI's password mask collapses line breaks. Keep the real editor
                // multiline and cover its contents until the user opts to see them.
                let filled = !state.read(cx).value().is_empty();
                let hidden = !self.reveal;
                body.child(
                    div()
                        .relative()
                        .w_full()
                        .h(unit(134.))
                        .child(
                            div().size_full().when(hidden, |d| d.opacity(0.)).child(
                                Textarea::new(state)
                                    .h(unit(134.))
                                    .disabled(busy)
                                    .aria_label(tr(zh, "私钥文本", "Private key text")),
                            ),
                        )
                        .when(hidden, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border_1()
                                    .border_color(self.palette.border)
                                    .rounded(unit(6.))
                                    .p(unit(10.))
                                    .text_color(self.palette.muted)
                                    .child(if filled {
                                        "••••••••••••"
                                    } else {
                                        tr(
                                            zh,
                                            "粘贴完整的 SSH 私钥",
                                            "Paste the complete SSH private key",
                                        )
                                    }),
                            )
                        }),
                )
                .when(filled, |d| {
                    d.child(
                        Button::new("key-visibility")
                            .small()
                            .ghost()
                            .label(if self.reveal {
                                tr(zh, "隐藏文本", "Hide text")
                            } else {
                                tr(zh, "显示文本", "Show text")
                            })
                            .disabled(busy)
                            .on_click(cx.listener(|form, _, _, cx| {
                                form.reveal = !form.reveal;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    div()
                        .text_color(self.palette.muted)
                        .text_size(crate::ui::text(12.))
                        .child(tr(
                            zh,
                            "不超过 1 MB，切换到文件会清空文本。",
                            "Up to 1 MB. Switching to a file clears the text.",
                        )),
                )
            }
        };
        body.when_some(self.error.clone(), |d, e| {
            d.child(div().text_color(self.palette.danger).child(e))
        })
    }
}

impl Workspace {
    pub(super) fn key_folder_dialog(&self, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let name = tr(zh, "文件夹名称", "Folder name");
        let field = cx.new(|cx| InputState::new(w, cx).placeholder(name));
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let field = field.clone();
            let view = view.clone();
            dialog
                .confirm()
                .title(tr(zh, "新建文件夹", "New folder"))
                .child(Input::new(&field).aria_label(name))
                .ok_text(tr(zh, "创建", "Create"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, _, cx| {
                    let name = field.read(cx).value();
                    view.update(cx, |ws, cx| {
                        if ws.store.locked || ws.page != Page::Keys {
                            return false;
                        }
                        match add_folder(ws.store.app.clone(), name.trim(), zh) {
                            Ok(id) => {
                                ws.library.active = id;
                                ws.load_library(cx);
                                true
                            }
                            Err(e) => {
                                ws.show_error(e.to_string(), cx);
                                false
                            }
                        }
                    })
                    .unwrap_or(false)
                })
        });
    }

    pub(super) fn key_dialog(
        &mut self,
        key_id: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.page != Page::Keys {
            return;
        }
        let zh = self.zh;
        let state = match read_state(self.store.app.clone()) {
            Ok(state) => state,
            Err(e) => {
                self.show_error(e.to_string(), cx);
                return;
            }
        };
        let key = key_id.and_then(|id| self.library.items.iter().find(|item| item["id"] == id));
        if key_id.is_some() && key.is_none() {
            return;
        }
        let title = if key.is_some() {
            tr(zh, "编辑备注", "Edit note")
        } else {
            tr(zh, "导入私钥", "Import key")
        };
        let form = cx.new(|cx| KeyDialog::new(self, key, &state, w, cx));
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let (form, view) = (form.clone(), view.clone());
            let cancel = form.clone();
            dialog
                .confirm()
                .title(title)
                .width(unit(490.))
                .child(form.clone())
                .ok_text(tr(zh, "保存", "Save"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_cancel(move |_, _, cx| !cancel.read(cx).saving)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        let view = cx.weak_entity();
                        form.update(cx, |form, cx| form.submit(ws, view, w, cx));
                    });
                    false
                })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn import_source_is_exclusive_and_text_is_ephemeral(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let state = json!({"folders":[{"id":"test","name":"Examples"}]});
            let form = workspace.update(cx, |ws, cx| {
                ws.page = Page::Keys;
                cx.notify();
                cx.new(|cx| KeyDialog::new(ws, None, &state, w, cx))
            });
            let content = "first line\nsecond line\n";
            form.update(cx, |form, cx| {
                form.note
                    .update(cx, |input, cx| input.set_value("Example", w, cx));
                assert!(form.change(cx).is_err());
                form.switch(true, w, cx);
                let Source::Text(input) = &form.source else {
                    panic!("text field expected");
                };
                assert!(!form.reveal);
                input.update(cx, |input, cx| input.set_value(content, w, cx));
                let Change::Import(payload) = form.change(cx).unwrap() else {
                    panic!("import expected");
                };
                assert!(payload.source_path.is_none());
                assert_eq!(payload.content.as_deref(), Some(content));
                form.switch(false, w, cx);
                assert!(form.change(cx).is_err());
                form.switch(true, w, cx);
                assert!(form.change(cx).is_err());
            });
            w.render_frame(cx);
            w.click("manager-actions", cx);
            w.click("新建密钥", cx);
            w.click("key-text-mode", cx);
            w.render_frame(cx);
            assert!(w.try_find("key-choose-file").is_none());
            w.input(content, cx);
            w.render_frame(cx);
            w.click("key-file-mode", cx);
            w.render_frame(cx);
            assert!(w.try_find("key-choose-file").is_some());
            w.close_all_dialogs(cx);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
