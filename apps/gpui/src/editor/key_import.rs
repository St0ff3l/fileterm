//! Both the connection editor and the SSH challenge own a transient dialog.
//! A unique dialog ID gates every async completion, never just the active window.
mod dialog;
pub(crate) use dialog::FileField;

mod field;
#[cfg(test)]
mod tests;

use super::{Choice, Editor};
use crate::{Workspace, tr};
use fileterm_lib::{commands, storage};
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, PathPromptOptions, Window,
    component::input::{InputEvent, InputState, TextareaState},
    prelude::*,
};
use serde_json::{Value, json};
use std::path::PathBuf;

pub(crate) use field::KeyField;

enum Source {
    File(Option<PathBuf>),
    Text(Entity<TextareaState>),
}
pub(crate) struct KeyImport {
    id: String,
    note: Entity<InputState>,
    source: Source,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
    existing: Option<String>,
    choosing: bool,
    busy: bool,
    revealed: bool,
    error: Option<String>,
}

// Match JS String.trim, including byte-order marks in pasted labels.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub(crate) fn selected_file(file: &Value) -> Option<(PathBuf, Option<String>)> {
    let path = file["sourcePath"]
        .as_str()
        .filter(|path| !path.is_empty())?;
    let note = file["existingKey"].as_object().map(|_| {
        file["existingKey"]["note"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("—")
            .to_owned()
    });
    Some((path.into(), note))
}

impl KeyImport {
    fn input(&self, cx: &App, zh: bool) -> Result<commands::ImportSshKeyInput, &'static str> {
        let note = trimmed(&self.note.read(cx).value()).to_owned();
        if note.is_empty() {
            return Err(tr(zh, "请填写密钥备注", "Enter a key note"));
        }
        let (source_path, content) = match &self.source {
            Source::File(Some(path)) => (Some(path.to_string_lossy().into_owned()), None),
            Source::File(None) => return Err(tr(zh, "请选择私钥文件", "Choose a key file")),
            Source::Text(editor) => {
                let text = editor.read(cx).value();
                if trimmed(&text).is_empty() || text.len() > 1024 * 1024 {
                    return Err(tr(
                        zh,
                        "请输入不超过 1 MB 的私钥文本",
                        "Enter key text up to 1 MB",
                    ));
                }
                (None, Some(text.to_string()))
            }
        };
        Ok(commands::ImportSshKeyInput {
            source_path,
            content,
            note: Some(note),
        })
    }
}

pub(crate) fn key_options(keys: &[Value], zh: bool) -> Vec<Choice> {
    let mut list = vec![Choice(
        String::new(),
        tr(zh, "请选择已导入的密钥", "Choose an imported key").into(),
    )];
    list.extend(keys.iter().filter_map(|k| {
        let mut parts = Vec::new();
        if let Some(note) = k["note"].as_str().filter(|s| !s.trim().is_empty()) {
            parts.push(note.to_string());
        }
        parts.push(k["name"].as_str()?.to_owned());
        if let Some(fp) = k["fingerprint"].as_str().filter(|s| !s.is_empty()) {
            let len = fp.chars().count();
            parts.push(if len > 22 {
                format!(
                    "{}…{}",
                    fp.chars().take(12).collect::<String>(),
                    fp.chars().skip(len - 8).collect::<String>()
                )
            } else {
                fp.into()
            });
        }
        Some(Choice(k["id"].as_str()?.into(), parts.join(" · ")))
    }));
    list
}

fn metadata(k: &Value) -> Value {
    json!({"id":k["id"], "name":k["name"], "fingerprint":k["fingerprint"], "note":k["note"]})
}

pub(crate) fn library(
    result: Result<Vec<Value>, fileterm_lib::AppError>,
) -> (Vec<Value>, Option<Result<String, String>>) {
    match result {
        Ok(rows) => (rows.iter().map(metadata).collect(), None),
        Err(error) => (vec![], Some(Err(error.to_string()))),
    }
}

impl KeyImport {
    pub(crate) fn new(
        path: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Workspace>,
        zh: bool,
    ) -> Self {
        let id = storage::new_id("import");
        let previous = w.focused(cx);
        let note = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(tr(
                    zh,
                    "例如：生产服务器部署密钥",
                    "e.g. Production deployment key",
                ))
                .validate(|s, _| s.encode_utf16().count() <= 120)
        });
        let request = id.clone();
        cx.subscribe_in(&note, w, move |ws, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. })
                && ws.current_import(&request).is_some_and(|d| d.can_save(cx))
            {
                ws.submit_key(&request, w, cx);
            } else if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        note.update(cx, |input, cx| input.focus(w, cx));
        Self {
            id,
            previous,
            focus: cx.focus_handle(),
            note,
            source: Source::File(path),
            choosing: false,
            busy: false,
            revealed: false,
            existing: None,
            error: None,
        }
    }

    fn can_save(&self, cx: &App) -> bool {
        !self.busy
            && !self.choosing
            && !trimmed(&self.note.read(cx).value()).is_empty()
            && match &self.source {
                Source::Text(t) => !trimmed(&t.read(cx).value()).is_empty(),
                Source::File(path) => path.is_some(),
            }
    }

    fn finish_file(&mut self, result: Result<Option<Value>, String>) {
        if !self.choosing {
            return;
        }
        self.choosing = false;
        self.error = None;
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

    pub(crate) fn cancel(
        slot: &mut Option<Self>,
        notice: &mut Option<Result<String, String>>,
        w: &mut Window,
        cx: &mut App,
    ) {
        if slot.as_ref().is_some_and(|d| !d.busy)
            && let Some(d) = slot.take()
        {
            *notice = d.error.map(Err);
            if let Some(previous) = d.previous {
                w.focus(&previous, cx);
            }
        }
    }

    pub(crate) fn finish(
        slot: &mut Option<Self>,
        keys: &mut Vec<Value>,
        notice: &mut Option<Result<String, String>>,
        request: &str,
        result: Result<Option<Value>, String>,
        zh: bool,
    ) -> Option<String> {
        let d = slot.as_mut().filter(|d| d.id == request && d.busy)?;
        d.busy = false;
        let data = match result {
            Ok(Some(data)) => data,
            Ok(None) => {
                *slot = None;
                return None;
            }
            Err(message) => {
                d.error = Some(message);
                return None;
            }
        };
        let key = &data["key"];
        let Some(id) = key["id"].as_str().filter(|s| !s.is_empty()) else {
            d.error = Some(tr(zh, "导入结果缺少密钥标识", "Missing imported key ID").into());
            return None;
        };
        let name = key["name"].as_str().unwrap_or_default();
        let message = if data["duplicate"] == true {
            tr(
                zh,
                "该密钥已存在，已选中“{name}”。",
                "This key already exists. Selected “{name}”.",
            )
        } else {
            tr(
                zh,
                "已导入并选中“{name}”。",
                "Imported and selected “{name}”.",
            )
        };
        keys.retain(|k| k["id"] != id);
        keys.insert(0, metadata(key));
        *slot = None;
        *notice = Some(Ok(message.replace("{name}", name)));
        Some(id.to_owned())
    }
}

impl Editor {
    fn finish_key_import(
        &mut self,
        request: &str,
        result: Result<Option<Value>, String>,
        zh: bool,
    ) {
        let mut notice = None;
        if let Some(id) = KeyImport::finish(
            &mut self.key_import,
            &mut self.keys,
            &mut notice,
            request,
            result,
            zh,
        ) {
            self.change("privateKeyId", id.into());
            self.key_notice = notice;
        }
    }
}

impl Workspace {
    pub(crate) fn retire_key_imports(&mut self) {
        if let Some(e) = self.editor.as_mut() {
            e.key_import = None;
            e.key_notice = None;
        }
        for i in &mut self.interactions {
            *i.login_import() = None;
        }
    }

    pub(crate) fn key_library_changed(&mut self, data: &Value, cx: &mut Context<Self>) {
        let Some(rows) = data.as_array() else {
            return;
        };
        if self.store.locked {
            return;
        }
        self.refresh_key_manager(rows, cx);
        let keys: Vec<_> = rows.iter().map(metadata).collect();
        if let Some(e) = self.editor.as_mut() {
            e.keys.clone_from(&keys);
            if matches!(e.key_notice, Some(Err(_))) {
                e.key_notice = None;
            }
        }
        self.login_library_changed(keys, cx);
        cx.notify();
    }

    fn begin_key_import(&mut self, legacy: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.editor.as_mut() else {
            return;
        };
        if self.store.locked
            || e.busy()
            || e.key_import.is_some()
            || e.form["authType"] != "privateKey"
        {
            return;
        }
        let path = if legacy {
            e.form["privateKeyPath"].as_str().map(PathBuf::from)
        } else {
            None
        };
        e.key_notice = None;
        e.key_import = Some(KeyImport::new(path, w, cx, self.zh));
        cx.notify();
    }

    fn current_import(&mut self, id: &str) -> Option<&mut KeyImport> {
        if self.store.locked {
            return None;
        }
        if let Some(d) = self
            .interactions
            .front_mut()
            .and_then(|item| item.login_import().as_mut())
            .filter(|d| d.id == id)
        {
            return Some(d);
        }
        self.editor
            .as_mut()?
            .key_import
            .as_mut()
            .filter(|d| d.id == id)
    }

    pub(crate) fn cancel_key_import(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        if let Some(item) = self
            .interactions
            .front_mut()
            .filter(|i| i.owner == w.window_handle())
        {
            item.cancel_login_import(w, cx);
        } else if let Some(e) = self.editor.as_mut() {
            KeyImport::cancel(&mut e.key_import, &mut e.key_notice, w, cx);
        }
        cx.notify();
    }

    fn switch_source(&mut self, id: &str, text: bool, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let Some(d) = self.current_import(id) else {
            return;
        };
        if d.busy || d.choosing || matches!(d.source, Source::Text(_)) == text {
            return;
        }
        d.existing = None;
        d.revealed = false;
        d.source = if text {
            let state = cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(7)
                    .soft_wrap(false)
                    .placeholder(tr(
                        zh,
                        "粘贴 -----BEGIN OPENSSH PRIVATE KEY----- …",
                        "Paste -----BEGIN OPENSSH PRIVATE KEY----- …",
                    ))
            });
            cx.subscribe(&state, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            w.focus(&state.read(cx).focus_handle(cx), cx);
            Source::Text(state)
        } else {
            Source::File(None)
        };
        cx.notify();
    }

    fn choose_key_file(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(d) = self.current_import(id) else {
            return;
        };
        if d.busy || d.choosing || !matches!(d.source, Source::File(_)) {
            return;
        }
        d.choosing = true;
        cx.notify();
        if cfg!(test) {
            return;
        }
        let id = id.to_owned();
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |ws, cx| {
            let result = match files.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => {
                    let Some(job) = ws
                        .update(cx, |ws, _| {
                            ws.current_import(&id).filter(|d| d.choosing)?;
                            let app = ws.store.app.clone();
                            let path = paths.remove(0);
                            Some(ws.store.runtime.spawn_blocking(move || {
                                fileterm_lib::services::ssh_keys::inspect_file_for_selection(
                                    &app, path,
                                )
                            }))
                        })
                        .ok()
                        .flatten()
                    else {
                        return;
                    };
                    job.await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map(Some).map_err(|e| e.to_string()))
                }
                Ok(Err(e)) => Err(e.to_string()),
                _ => Ok(None),
            };
            let _ = ws.update(cx, |ws, cx| {
                if let Some(d) = ws.current_import(&id) {
                    d.finish_file(result);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn submit_key(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let Some(d) = self.current_import(id) else {
            return;
        };
        if d.busy || d.choosing {
            return;
        }
        let input = match d.input(cx, zh) {
            Ok(input) => input,
            Err(error) => {
                d.error = Some(error.into());
                cx.notify();
                return;
            }
        };
        d.busy = true;
        d.error = None;
        d.revealed = false;
        let id = id.to_owned();
        cx.notify();
        if cfg!(test) {
            return;
        }
        let app = self.store.app.clone();
        let job = self
            .store
            .runtime
            .spawn_blocking(move || commands::app_import_ssh_key(app, Some(input)));
        cx.spawn_in(w, async move |ws, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = ws.update_in(cx, |ws, w, cx| {
                ws.complete_key(&id, result, w, cx);
            });
        })
        .detach();
    }

    fn complete_key(
        &mut self,
        id: &str,
        result: Result<Option<Value>, String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = self.current_import(id).filter(|d| d.busy) else {
            return;
        };
        let previous = d.previous.clone();
        if let Some(e) = self
            .editor
            .as_mut()
            .filter(|e| e.key_import.as_ref().is_some_and(|d| d.id == id))
        {
            e.finish_key_import(id, result, self.zh);
        } else if let Some(item) = self
            .interactions
            .front_mut()
            .filter(|i| i.owner == w.window_handle())
        {
            item.finish_login_import(id, result, self.zh, w, cx);
        }
        if self.current_import(id).is_none()
            && let Some(previous) = previous
        {
            w.focus(&previous, cx);
        }
        cx.notify();
    }
}

#[cfg(all(test, target_os = "macos"))]
impl Workspace {
    pub(crate) fn preview_file(&mut self, data: &Value, duplicate: bool, cx: &mut Context<Self>) {
        let draft = self
            .interactions
            .front_mut()
            .and_then(|i| i.login_import().as_mut())
            .or_else(|| self.editor.as_mut()?.key_import.as_mut())
            .unwrap();
        assert!(draft.choosing);
        draft.finish_file(Ok(Some(json!({"sourcePath":"/fixture/demo_ed25519","existingKey":duplicate.then_some(&data["key"])}))));
        cx.notify();
    }

    pub(crate) fn preview_login_import(
        &mut self,
        data: &Value,
        state: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = self
            .interactions
            .front_mut()
            .and_then(|i| i.login_import().as_mut())
            .or_else(|| self.editor.as_mut()?.key_import.as_mut())
            .unwrap();
        assert!(draft.busy);
        let id = draft.id.clone();
        let result = match state {
            "import-error" => Err(data["error"].as_str().unwrap().to_owned()),
            "imported" | "existing" => Ok(Some(
                json!({"key":data["key"],"duplicate":state=="existing"}),
            )),
            _ => panic!("unknown preview state {state}"),
        };
        self.complete_key(&id, result, w, cx);
    }
}
