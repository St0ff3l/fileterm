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

struct KeyDialog {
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
                    "Example: Production deployment key",
                ))
                .validate(|text, _| text.encode_utf16().count() <= 120)
        });
        cx.subscribe_in(&note, w, |_, _, event: &InputEvent, w, _| {
            if matches!(event, InputEvent::Change) {
                w.refresh();
            }
        })
        .detach();
        let mut choices = vec![Choice(String::new(), tr(zh, "全部密钥", "All keys").into())];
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
            let _ = form.update_in(cx, |dialog, w, cx| {
                w.refresh();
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
        let folder = tr(zh, "文件夹", "Folder");
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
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
                        "备注用于在连接菜单中优先识别密钥，不能为空。",
                        "A note is required to identify this key in the connection menu.",
                    )),
            )
            .when_some(self.folder.as_ref(), |body, choice| {
                body.child(folder).child(crate::ui::select::form_field(
                    choice,
                    self.palette,
                    folder,
                    "",
                    busy,
                ))
            });
        if !matches!(self.source, Source::Edit(_)) {
            let text = matches!(self.source, Source::Text(_));
            let mode = |id: &'static str, label: &'static str, glyph, to_text| {
                p.flat_button(id, cx)
                    .rounded(unit(4.))
                    .h(unit(28.))
                    .px(unit(10.))
                    .gap(unit(6.))
                    .when(text == to_text, |b| b.bg(p.sidebar))
                    .accessibility_label(label)
                    .child(crate::icon(glyph, 14., p.text))
                    .child(div().text_size(font_size(12.)).child(label))
                    .disabled(busy)
                    .on_click(cx.listener(move |form, _, w, cx| form.switch(to_text, w, cx)))
            };
            body = body.child(
                div().flex().mt(unit(6.)).child(
                    div()
                        .flex()
                        .p(unit(3.))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border)
                        .rounded(unit(4.))
                        .child(mode(
                            "key-file-mode",
                            tr(zh, "选择文件", "Choose file"),
                            "manager-app-folder",
                            false,
                        ))
                        .child(mode(
                            "key-text-mode",
                            tr(zh, "填写文本", "Enter text"),
                            "app-edit",
                            true,
                        )),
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
                    .unwrap_or_else(|| {
                        tr(zh, "尚未选择私钥文件", "No private key selected").to_owned()
                    });
                body.child(
                    div()
                        .mt(unit(6.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(tr(zh, "选择密钥文件", "Private key file")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(8.))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap(unit(8.))
                                .h(unit(36.))
                                .bg(p.input)
                                .rounded(unit(8.))
                                .border_1()
                                .border_color(p.border)
                                .px(unit(10.))
                                .when(selected.is_none(), |d| d.text_color(p.muted))
                                .child(crate::icon("app-file", 18., p.muted))
                                .child(div().min_w_0().truncate().child(file)),
                        )
                        .child(
                            p.action_button("key-choose-file")
                                .h(unit(36.))
                                .min_w(unit(112.))
                                .child(crate::icon("manager-app-folder", 16., p.muted))
                                .regular_label(tr(zh, "选择文件", "Choose file"))
                                .disabled(busy)
                                .on_click(cx.listener(|form, _, w, cx| form.choose_file(w, cx))),
                        ),
                )
                .child(
                    div()
                        .text_size(font_size(12.))
                        .text_color(p.muted)
                        .child(tr(
                            zh,
                            "支持所有文件；保存时会校验是否为有效的 SSH 私钥。",
                            "Any file type is accepted. The SSH key is validated when saved.",
                        )),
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
                                crate::ui::form_textarea(state, p, w, cx)
                                    .rounded(unit(4.))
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
                                    .rounded(unit(4.))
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
            tr(zh, "导入 SSH 私钥", "Import SSH private key")
        };
        let form = cx.new(|cx| KeyDialog::new(self, key, &state, w, cx));
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let (form, view) = (form.clone(), view.clone());
            let cancel = form.clone();
            let draft = form.read(cx);
            let disabled = draft.saving
                || draft.choosing
                || draft.note.read(cx).value().trim().is_empty()
                || match &draft.source {
                    Source::File(path) => path.is_none(),
                    Source::Text(input) => input.read(cx).value().trim().is_empty(),
                    Source::Edit(_) => false,
                };
            crate::ui::confirm::form(
                dialog,
                w,
                cx,
                title,
                Some("app-key"),
                540.,
                draft.saving || draft.choosing,
            )
            .confirmation_corners(w)
            .ok_disabled(disabled)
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
