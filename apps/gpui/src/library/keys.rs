use crate::ui::PanelButton as _;
use crate::ui::{text as font_size, unit};
use fileterm_lib::{AppError, commands, runtime::AppHandle};
use gpui_kit::{
    App, Context, Entity, PathPromptOptions, WeakEntity, Window,
    component::{
        Disableable, Sizable, WindowExt,
        button::ButtonVariants,
        input::{InputEvent, InputState, TextareaState},
        select::SelectState,
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use super::field;
use crate::{
    Page, Palette, Workspace, tr,
    ui::select::{Choice, MenuItems},
};

pub(super) const UI_KEY: &str = "ssh-key-manager-ui";
const MAX_KEY_BYTES: usize = 1024 * 1024;

pub(super) fn read_state(app: AppHandle) -> Result<Value, AppError> {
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

pub(super) fn folders(state: &Value) -> impl Iterator<Item = (&str, &str)> {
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
    let keys = commands::app_list_ssh_keys(app.clone())?;
    let state = read_state(app)?;
    Ok(super::Loaded::Keys(keys, state))
}

fn delete(app: AppHandle, id: String) -> Result<(), AppError> {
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

fn save_change(app: AppHandle, change: Change, folder: Option<&str>) -> Result<(), AppError> {
    let id = match change {
        Change::Note(id, note) => {
            commands::app_update_ssh_key_note(app.clone(), id.clone(), note)?;
            id
        }
        Change::Import(input) => {
            let Some(data) = commands::app_import_ssh_key(app.clone(), Some(input))? else {
                return Ok(());
            };
            field(&data["key"], "id").to_owned()
        }
    };
    if let Some(folder) = folder {
        assign(app, &id, folder)?;
    }
    Ok(())
}

struct KeyDialog {
    app: AppHandle,
    runtime: tokio::runtime::Handle,
    existing: Option<String>,
    zh: bool,
    palette: Palette,
    note: Entity<InputState>,
    folder: Option<Entity<SelectState<MenuItems>>>,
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
                .placeholder(tr(
                    zh,
                    "例如：生产服务器部署密钥",
                    "e.g. Production deployment key",
                ))
                .validate(|text, _| text.encode_utf16().count() <= 120)
        });
        cx.subscribe_in(&note, w, |_, _, event: &InputEvent, w, _| {
            if matches!(event, InputEvent::Change) {
                w.refresh();
            }
        })
        .detach();
        let mut choices = vec![Choice(String::new(), tr(zh, "全部密钥", "All Keys").into())];
        choices.extend(folders(state).map(|(id, name)| Choice(id.into(), name.into())));
        let group = key
            .map(|k| field(&state["assignments"], field(k, "id")))
            .unwrap_or(&ws.library.active);
        let index = choices
            .iter()
            .position(|choice| choice.0 == group)
            .unwrap_or_default();
        let folder = (choices.len() > 1).then(|| {
            cx.new(|cx| {
                SelectState::new(
                    MenuItems::from(choices),
                    Some(MenuItems::index(index)),
                    w,
                    cx,
                )
            })
        });
        let source = match key {
            Some(key) => Source::Edit(field(key, "id").into()),
            None => Source::File(None),
        };
        Self {
            zh,
            app: ws.store.app.clone(),
            runtime: ws.store.runtime.handle().clone(),
            existing: None,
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
        self.existing = None;
        self.reveal = false;
        self.source = if to_text {
            let editor = cx.new(|cx| {
                TextareaState::new(w, cx).rows(5).placeholder(tr(
                    self.zh,
                    "粘贴 -----BEGIN OPENSSH PRIVATE KEY----- …",
                    "Paste -----BEGIN OPENSSH PRIVATE KEY----- …",
                ))
            });
            cx.subscribe_in(&editor, w, |form, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::Change) {
                    w.refresh();
                }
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
        if self.choosing || self.saving || !matches!(self.source, Source::File(_)) {
            return;
        }
        self.error = None;
        self.choosing = true;
        w.refresh();
        cx.notify();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(w, async move |form, cx| {
            let result = match paths.await {
                Ok(Ok(Some(mut files))) if !files.is_empty() => {
                    let path = files.remove(0);
                    let Ok(job) = form.update(cx, |dialog, _| {
                        let app = dialog.app.clone();
                        dialog.runtime.spawn_blocking(move || {
                            fileterm_lib::services::ssh_keys::inspect_file_for_selection(&app, path)
                        })
                    }) else {
                        return;
                    };
                    job.await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map(Some).map_err(|e| e.to_string()))
                }
                Ok(Err(e)) => Err(e.to_string()),
                _ => Ok(None),
            };
            let _ = form.update_in(cx, |dialog, w, cx| {
                dialog.finish_file(result);
                w.refresh();
                cx.notify();
            });
        })
        .detach();
    }

    fn finish_file(&mut self, result: Result<Option<Value>, String>) {
        self.choosing = false;
        match result {
            Ok(Some(file)) => {
                if let Some((path, note)) = crate::editor::key_import::selected_file(&file) {
                    self.source = Source::File(Some(path));
                    self.existing = note;
                }
            }
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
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

    fn submit_disabled(&self, cx: &App) -> bool {
        self.saving
            || self.choosing
            || self.note.read(cx).value().trim().is_empty()
            || match &self.source {
                Source::File(path) => path.is_none(),
                Source::Text(input) => input.read(cx).value().trim().is_empty(),
                Source::Edit(_) => false,
            }
    }

    fn submit(
        &mut self,
        ws: &Workspace,
        view: WeakEntity<Workspace>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.submit_disabled(cx) || ws.store.locked || ws.page != Page::Keys {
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
        let job = ws
            .store
            .runtime
            .spawn_blocking(move || save_change(app, change, folder.as_deref()));
        let dialog = w.active_dialog(cx);
        cx.spawn_in(w, async move |form, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                if ws.page == Page::Keys {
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
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<crate::ui::Palette>();
        let zh = self.zh;
        let busy = self.saving || self.choosing;
        let note = tr(zh, "备注信息", "Note");
        let folder = tr(zh, "分类文件夹", "Folder");
        let mut body = div()
            .py(unit(8.))
            .line_height(font_size(19.5))
            .flex()
            .flex_col()
            .gap(unit(6.))
            .text_size(crate::ui::text(13.))
            .w_full()
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(note),
            )
            .child(
                crate::ui::form_input(&self.note, p, w, cx)
                    .aria_label(note)
                    .accessibility_id("key-note")
                    .disabled(busy),
            )
            .child(
                div()
                    .text_size(font_size(12.))
                    .text_color(p.muted)
                    .child(tr(
                        zh,
                        "备注用于在连接表单中优先识别密钥，不能为空。",
                        "The note helps identify this key in connection forms and cannot be empty.",
                    )),
            )
            .when_some(self.folder.as_ref(), |body, choice| {
                body.child(
                    div()
                        .mt(unit(8.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(folder),
                )
                .child(crate::ui::select::form_field(
                    choice,
                    self.palette,
                    folder,
                    "",
                    busy,
                ))
                .child(
                    div()
                        .text_size(font_size(12.))
                        .text_color(p.muted)
                        .child(tr(
                            zh,
                            "可将密钥归入文件夹，也可以保留在全部密钥中。",
                            "Put the key in a folder or leave it in All Keys.",
                        )),
                )
            });
        if !matches!(self.source, Source::Edit(_)) {
            let text = matches!(self.source, Source::Text(_));
            use crate::ui::segmented::{SegmentShape, Segments};
            let modes = Segments {
                neutral: true,
                key: "key-manager-source",
                selected: usize::from(text),
                font: 12.,
                titles: [
                    tr(zh, "选择文件", "Choose file"),
                    tr(zh, "填写文本", "Enter text"),
                ],
                palette: p,
                disabled: [busy; 2],
            }
            .decorated_control(
                tr(zh, "私钥来源", "Private key source"),
                ["key-file-mode", "key-text-mode"],
                (
                    Some(if zh { 196. } else { 222. }),
                    28.,
                    3.,
                    4.,
                    SegmentShape::Control,
                ),
                (Some(["app-folder", "app-edit"]), None),
                cx,
                |form, index, w, cx| form.switch(index == 1, w, cx),
            );
            body = body.child(div().flex().mt(unit(8.)).child(modes));
        }
        body = match &self.source {
            Source::Edit(_) => body,
            Source::File(selected) => body.child(
                div().mt(unit(8.)).child(
                    crate::editor::key_import::FileField {
                        path: selected.as_deref(),
                        existing: self.existing.as_deref(),
                        busy: self.saving,
                        choosing: self.choosing,
                        id: "key-choose-file",
                    }
                    .render(
                        p,
                        zh,
                        w,
                        cx.listener(|form, _, w, cx| form.choose_file(w, cx)),
                    ),
                ),
            ),
            Source::Text(state) => {
                // GPUI's password mask collapses line breaks. Keep the real editor
                // multiline and cover its contents until the user opts to see them.
                let filled = !state.read(cx).value().is_empty();
                let hidden = filled && !self.reveal;
                body.child(div().mt(unit(8.)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child(tr(zh,"私钥文本","Private key text"))).child(
                    div()
                        .relative()
                        .font(crate::ui::mono(cx))
                        .w_full()
                        .h(unit(176.))
                        .child(
                            div().size_full().when(hidden, |d| d.opacity(0.)).child(
                                crate::ui::form_textarea(state, p, w, cx)
                                    .rounded(unit(4.))
                                    .h(unit(176.))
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
                                    .rounded(unit(4.))
                                    .p(unit(10.))
                                    .text_color(self.palette.muted)
                                    .child("••••••••••••"),
                            )
                        }),
                )
                .when(filled, |d| {
                    d.child(
                        p.action_button("key-visibility")
                            .small()
                            .ghost()
                            .compact_label(if self.reveal {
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
                            "支持 OpenSSH、PEM 或兼容格式；内容只会短暂用于导入，不会写入连接配置。",
                            "OpenSSH, PEM, and compatible formats are supported; the text is only used during import and is not saved in the connection profile.",
                        )),
                )
            }
        };
        body.when_some(self.error.clone(), |d, e| {
            d.child(crate::interaction::modal_error(p, e))
        })
    }
}

impl Workspace {
    pub(super) fn confirm_key_delete(
        &self,
        id: String,
        name: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        let message = if zh {
            format!("确定删除 {name} 吗？此操作不会删除原始文件。")
        } else {
            format!("Delete {name}? This does not delete the original file.")
        };
        let referenced_error = tr(
            zh,
            "该密钥仍被连接引用，无法删除",
            "This key is still referenced by a connection and cannot be deleted",
        );
        let changed_error = tr(
            zh,
            "密钥已变化，请刷新后重试。",
            "The key changed. Refresh and try again.",
        );
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let busy = state.borrow().busy;
            let error = state.borrow().error.clone();
            let cancel = state.clone();
            let request = state.clone();
            let owner = owner.clone();
            let id = id.clone();
            let name = name.clone();
            crate::ui::confirm::action(dialog, cx, label, Some(message.clone()))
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
                        if ws.store.locked || ws.page != Page::Keys {
                            return;
                        }
                        if !ws.can_delete_key(&id)
                            || !ws
                                .library
                                .items
                                .iter()
                                .any(|k| k["id"] == id && k["name"] == name)
                        {
                            let referenced = ws.library.items.iter().any(|k| {
                                k["id"] == id && k["usageCount"].as_u64().unwrap_or_default() > 0
                            });
                            state.borrow_mut().error = Some(
                                if referenced {
                                    referenced_error
                                } else {
                                    changed_error
                                }
                                .into(),
                            );
                            w.refresh();
                            return;
                        }
                        *state.borrow_mut() = Request {
                            busy: true,
                            error: None,
                        };
                        w.refresh();
                        let app = ws.store.app.clone();
                        let job = ws.store.runtime.spawn_blocking(move || delete(app, id));
                        cx.spawn_in(w, async move |view, cx| {
                            let result = job
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r.map_err(|e| e.to_string()));
                            let _ = view.update_in(cx, |ws, w, cx| {
                                if !ws.store.locked && ws.page == Page::Keys {
                                    ws.load_library(cx);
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

    pub(super) fn key_dialog(
        &mut self,
        key_id: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.page != Page::Keys {
            return;
        }
        let state = match read_state(self.store.app.clone()) {
            Ok(state) => state,
            Err(e) => {
                self.show_error(e.to_string(), cx);
                return;
            }
        };
        self.open_key_form(key_id, &state, w, cx);
    }

    fn open_key_form(
        &self,
        key_id: Option<&str>,
        state: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<KeyDialog>> {
        let zh = self.zh;
        let key = key_id.and_then(|id| self.library.items.iter().find(|item| item["id"] == id));
        if key_id.is_some() && key.is_none() {
            return None;
        }
        let title = if key.is_some() {
            tr(zh, "修改密钥备注", "Edit Key Note")
        } else {
            tr(zh, "导入 SSH 私钥", "Import SSH Private Key")
        };
        let form = cx.new(|cx| KeyDialog::new(self, key, state, w, cx));
        let handle = form.clone();
        let view = cx.weak_entity();
        let weak_form = form.downgrade();
        cx.subscribe_in(
            &form.read(cx).note.clone(),
            w,
            move |ws, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let owner = cx.weak_entity();
                    let _ = weak_form.update(cx, |draft, cx| draft.submit(ws, owner, w, cx));
                }
            },
        )
        .detach();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let (form, view) = (form.clone(), view.clone());
            let cancel = form.clone();
            let draft = form.read(cx);
            crate::ui::confirm::form_with_header(
                dialog,
                w,
                cx,
                crate::ui::confirm::heading(*cx.global::<Palette>(), title, Some("app-key")),
                if crate::ui::design(w.viewport_size().width) <= 640. {
                    360.
                } else {
                    540.
                },
                draft.saving,
            )
            .confirmation_corners(w)
            .submitting(draft.saving)
            .ok_disabled(draft.submit_disabled(cx))
            .child({
                use gpui_kit::component::scroll::ScrollableElement;
                div()
                    .min_h_0()
                    .max_h((w.viewport_size().height - unit(164.)).max(unit(80.)))
                    .child(form.clone())
                    .overflow_y_scrollbar()
                    .id("key-dialog-scroll")
            })
            .ok_text(if matches!(draft.source, Source::Edit(_)) {
                tr(zh, "保存备注", "Save Note")
            } else {
                tr(zh, "保存", "Save")
            })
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
        Some(handle)
    }

    #[cfg(all(test, any(windows, target_os = "macos")))]
    pub(super) fn preview_isolated_key_form(
        &mut self,
        name: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state =
            json!({"folders":[{"id":"servers","name":"Servers"}],"assignments":{"k0":"servers"}});
        self.library.items = vec![json!({"id":"k0","note":"production-api"})];
        self.library.active = "servers".into();
        let form = self
            .open_key_form((name == "key-note").then_some("k0"), &state, w, cx)
            .unwrap();
        if name == "key-import" {
            form.update(cx, |form, cx| {
                form.note
                    .update(cx, |input, cx| input.set_value("production-api", w, cx));
                form.finish_file(Ok(Some(
                    json!({"sourcePath":"/Users/demo/.ssh/id_ed25519"}),
                )));
                cx.notify();
            });
        }
    }

    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn preview_key_form(&self, state: &str, w: &mut Window, cx: &mut Context<Self>) {
        let fixture: Value =
            serde_json::from_str(include_str!("../visual/key_regions.json")).unwrap();
        let form = self
            .open_key_form((state == "note").then_some("k0"), &fixture["state"], w, cx)
            .unwrap();
        if state == "duplicate" {
            form.update(cx, |form, cx| {
                form.finish_file(Ok(Some(
                    json!({"sourcePath":"/fixture/id_ed25519","existingKey":fixture["keys"][0]}),
                )));
                cx.notify();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[test]
    fn duplicate_file_reuses_original_note_and_retries_a_failed_folder_assignment() {
        use ssh_key::{LineEnding, PrivateKey, private::Ed25519Keypair};
        let (store, root) = crate::visual::fixture();
        let app = store.app.clone();
        let file = root.join("demo-test-key");
        let key = PrivateKey::new(Ed25519Keypair::from_seed(&[42; 32]).into(), "fixture").unwrap();
        std::fs::write(&file, key.to_openssh(LineEnding::LF).unwrap().as_bytes()).unwrap();
        let import = |note: &str| {
            Change::Import(commands::ImportSshKeyInput {
                note: Some(note.into()),
                source_path: Some(file.to_string_lossy().into_owned()),
                content: None,
            })
        };
        assert!(save_change(app.clone(), import("original"), Some("removed")).is_err());
        let inspected =
            fileterm_lib::services::ssh_keys::inspect_file_for_selection(&app, file.clone())
                .unwrap();
        let (path, note) = crate::editor::key_import::selected_file(&inspected).unwrap();
        assert_eq!(path, file);
        assert_eq!(note.as_deref(), Some("original"));
        commands::app_set_ui_state_item(
            app.clone(),
            UI_KEY.into(),
            json!({"folders":[{"id":"demo","name":"example"}],"assignments":{}}).to_string(),
        )
        .unwrap();
        save_change(app.clone(), import("second"), Some("demo")).unwrap();
        let keys = commands::app_list_ssh_keys(app.clone()).unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0]["note"], "original");
        let id = field(&keys[0], "id");
        assert_eq!(read_state(app.clone()).unwrap()["assignments"][id], "demo");
        save_change(app.clone(), import("third"), Some("")).unwrap();
        assert!(read_state(app).unwrap()["assignments"][id].is_null());
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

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
                form.finish_file(Ok(Some(
                    json!({"sourcePath":"/fixture/demo","existingKey":{"note":"Demo"}}),
                )));
                form.finish_file(Ok(None));
                assert_eq!(form.existing.as_deref(), Some("Demo"));
                assert!(form.change(cx).is_ok());
                form.switch(true, w, cx);
                assert!(form.existing.is_none());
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
