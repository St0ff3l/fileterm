//! A key import belongs to the current editor, never to a serialized profile.
//! Only the selected public key ID survives cancel, protocol change or save.
use super::{
    Choice, Editor,
    fields::{Form, row},
};
use crate::ui::PanelButton as _;
use crate::{Workspace, tr, ui::unit};
use fileterm_lib::{commands, storage};
use gpui_kit::{
    App, Context, Div, Entity, PathPromptOptions, Window,
    component::{
        Disableable, Sizable,
        button::ButtonVariants,
        input::{InputState, TextareaState},
    },
    div,
    prelude::*,
};
use serde_json::Value;
use std::path::PathBuf;

enum Source {
    File(Option<PathBuf>),
    Text(Entity<TextareaState>),
}
pub(super) struct KeyImport {
    id: String,
    note: Entity<InputState>,
    source: Source,
    busy: bool,
    revealed: bool,
    error: Option<String>,
}

impl KeyImport {
    fn input(&self, cx: &App, zh: bool) -> Result<commands::ImportSshKeyInput, &'static str> {
        let note = self.note.read(cx).value().trim().to_owned();
        if note.is_empty() {
            return Err(tr(zh, "请填写密钥备注", "Enter a key note"));
        }
        let (source_path, content) = match &self.source {
            Source::File(Some(path)) => (Some(path.to_string_lossy().into_owned()), None),
            Source::File(None) => return Err(tr(zh, "请选择私钥文件", "Choose a key file")),
            Source::Text(editor) => {
                let text = editor.read(cx).value();
                if text.trim().is_empty() || text.len() > 1024 * 1024 {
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

impl Editor {
    fn key_options(&self, zh: bool) -> Vec<Choice> {
        let mut list = vec![Choice(
            String::new(),
            tr(zh, "选择已导入的私钥", "Choose an imported key").into(),
        )];
        list.extend(self.keys.iter().filter_map(|k| {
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

    fn finish_key_import(
        &mut self,
        request: &str,
        result: Result<Option<Value>, String>,
        zh: bool,
    ) {
        let Some(draft) = self
            .key_import
            .as_mut()
            .filter(|d| d.id == request && d.busy)
        else {
            return;
        };
        draft.busy = false;
        let data = match result {
            Err(message) => {
                draft.error = Some(message);
                return;
            }
            Ok(None) => return,
            Ok(Some(data)) => data,
        };
        let key = &data["key"];
        let Some(id) = key["id"].as_str().filter(|s| !s.is_empty()) else {
            draft.error = Some(tr(zh, "导入结果缺少密钥标识", "Missing imported key ID").into());
            return;
        };
        self.keys.retain(|k| k["id"] != id);
        self.keys.push(serde_json::json!({"id":id,"name":key["name"],"fingerprint":key["fingerprint"],"note":key["note"]}));
        self.key_import = None;
        self.change("privateKeyId", id.into());
        self.revision = storage::new_id("draft");
        self.feedback = Some(Ok(if data["duplicate"] == true {
            tr(zh, "已选中密钥库中已有的私钥", "Selected the existing key")
        } else {
            tr(zh, "已导入并选中私钥", "Imported and selected the key")
        }
        .into()));
    }
}

impl Workspace {
    fn begin_key_import(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if editor.key_import.is_some()
            || self.store.locked
            || editor.testing
            || editor.form["authType"] != "privateKey"
        {
            return;
        }
        let zh = self.zh;
        let note = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(tr(zh, "密钥备注", "Key note"))
                .validate(|s, _| s.encode_utf16().count() <= 120)
        });
        let path = editor.form["privateKeyPath"]
            .as_str()
            .filter(|p| !p.trim().is_empty())
            .map(PathBuf::from);
        editor.key_import = Some(KeyImport {
            id: storage::new_id("import"),
            note,
            source: Source::File(path),
            busy: false,
            revealed: false,
            error: None,
        });
        cx.notify();
    }

    fn choose_key_file(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.editor.as_mut().and_then(|e| e.key_import.as_mut()) else {
            return;
        };
        if self.store.locked || draft.busy || cfg!(test) {
            return;
        }
        draft.busy = true;
        let id = draft.id.clone();
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.notify();
        cx.spawn(async move |ws, cx| {
            let picked = files.await;
            let _ = ws.update(cx, |ws, cx| {
                if ws.store.locked {
                    return;
                }
                let Some(draft) = ws
                    .editor
                    .as_mut()
                    .and_then(|e| e.key_import.as_mut())
                    .filter(|d| d.id == id)
                else {
                    return;
                };
                draft.busy = false;
                match picked {
                    Ok(Ok(Some(paths))) => {
                        draft.source = Source::File(paths.into_iter().next());
                        draft.revealed = false;
                        draft.error = None;
                    }
                    Ok(Err(error)) => draft.error = Some(error.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_editor_key(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.editor.as_mut().and_then(|e| e.key_import.as_mut()) else {
            return;
        };
        if self.store.locked || draft.busy {
            return;
        }
        let input = match draft.input(cx, self.zh) {
            Ok(input) => input,
            Err(error) => {
                draft.error = Some(error.into());
                cx.notify();
                return;
            }
        };
        draft.busy = true;
        draft.error = None;
        draft.revealed = false;
        let id = draft.id.clone();
        cx.notify();
        if cfg!(test) {
            return;
        } // Synthetic completions use finish_key_import directly.
        let app = self.store.app.clone();
        let job = self
            .store
            .runtime
            .spawn_blocking(move || commands::app_import_ssh_key(app, Some(input)));
        cx.spawn(async move |ws, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = ws.update(cx, |ws, cx| {
                if let Some(editor) = &mut ws.editor
                    && !ws.store.locked
                {
                    editor.finish_key_import(&id, result, ws.zh);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Form<'_, '_> {
    pub(super) fn private_key(&mut self) -> Div {
        let zh = self.zh;
        let title = tr(zh, "私钥", "Private key");
        let mut body = div().flex().flex_col().gap(unit(8.)).child(
            row()
                .child(
                    self.choices("privateKeyId", title, self.editor.key_options(zh))
                        .flex_1(),
                )
                .child(
                    self.palette
                        .action_button("editor-key-new")
                        .small()
                        .compact_label(tr(zh, "导入私钥", "Import key"))
                        .disabled(self.editor.testing || self.editor.key_import.is_some())
                        .on_click(self.cx.listener(|ws, _, w, cx| ws.begin_key_import(w, cx))),
                ),
        );
        let Some(draft) = &self.editor.key_import else {
            return body;
        };
        let busy = draft.busy;
        body = body.child(
            crate::ui::form_input(&draft.note, self.palette, self.window, self.cx)
                .id("editor-key-note")
                .aria_label(tr(zh, "密钥备注", "Key note"))
                .disabled(busy),
        );
        let file = match &draft.source {
            Source::File(path) => path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| tr(zh, "未选择文件", "No file selected").to_owned()),
            Source::Text(_) => tr(zh, "私钥文本", "Key text").into(),
        };
        let label = if matches!(&draft.source, Source::File(_)) {
            tr(zh, "粘贴文本", "Paste as text")
        } else if draft.revealed {
            tr(zh, "隐藏文本", "Hide text")
        } else {
            tr(zh, "显示文本", "Show text")
        };
        body = body.child(
            row()
                .child(div().flex_1().min_w_0().truncate().child(file))
                .child(
                    self.palette
                        .action_button("editor-key-file")
                        .small()
                        .compact_label(tr(zh, "选择文件", "Choose file"))
                        .disabled(busy)
                        .on_click(self.cx.listener(|ws, _, _, cx| ws.choose_key_file(cx))),
                )
                .child(
                    self.palette
                        .action_button("editor-key-text")
                        .small()
                        .compact_label(label)
                        .disabled(busy)
                        .on_click(self.cx.listener(|ws, _, w, cx| {
                            if let Some(d) = ws.editor.as_mut().and_then(|e| e.key_import.as_mut())
                                && !d.busy
                                && !ws.store.locked
                            {
                                if matches!(d.source, Source::File(_)) {
                                    d.source = Source::Text(
                                        cx.new(|cx| TextareaState::new(w, cx).rows(4)),
                                    );
                                    d.error = None;
                                } else {
                                    d.revealed = !d.revealed;
                                }
                                cx.notify();
                            }
                        })),
                ),
        );
        if let Source::Text(state) = &draft.source {
            let hidden = !draft.revealed;
            body = body.child(
                div()
                    .relative()
                    .h(unit(110.))
                    .bg(self.palette.input)
                    .rounded(unit(4.))
                    .child(
                        div().size_full().when(hidden, |d| d.opacity(0.)).child(
                            crate::ui::form_textarea(state, self.palette, self.window, self.cx)
                                .h(unit(110.))
                                .disabled(busy)
                                .aria_label(tr(zh, "私钥文本", "Key text")),
                        ),
                    )
                    .when(hidden, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(unit(10.))
                                .top(unit(10.))
                                .text_color(self.palette.muted)
                                .child(tr(
                                    zh,
                                    "在这里粘贴，内容默认隐藏",
                                    "Paste here. Contents are hidden.",
                                )),
                        )
                    }),
            );
        }
        body.when_some(draft.error.clone(), |d, error| {
            d.child(div().text_color(self.palette.danger).child(error))
        })
        .child(
            row()
                .justify_end()
                .child(
                    self.palette
                        .action_button("editor-key-dismiss")
                        .ghost()
                        .small()
                        .compact_label(tr(zh, "取消", "Cancel"))
                        .disabled(busy)
                        .on_click(self.cx.listener(|ws, _, _, cx| {
                            if let Some(e) = &mut ws.editor {
                                e.key_import = None;
                                cx.notify();
                            }
                        })),
                )
                .child(
                    self.palette
                        .action_button("editor-key-submit")
                        .primary()
                        .small()
                        .disabled(busy)
                        .loading(busy)
                        .compact_label(tr(zh, "导入并选择", "Import and select"))
                        .on_click(self.cx.listener(|ws, _, _, cx| ws.import_editor_key(cx))),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Source;
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[gpui_kit::test]
    fn lock_retires_the_temporary_key_import_without_applying_a_late_selection(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        let id = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.edit_profile(None, false, w, cx);
                let e = ws.editor.as_mut().unwrap();
                e.change("authType", "privateKey".into());
                ws.begin_key_import(w, cx);
                let d = ws.editor.as_mut().unwrap().key_import.as_mut().unwrap();
                d.busy = true;
                let id = d.id.clone();
                ws.store.locked = true;
                cx.notify();
                id
            })
        });
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                let e = ws.editor.as_mut().unwrap();
                assert!(e.key_import.is_none());
                e.finish_key_import(&id, Ok(Some(json!({"key":{"id":"late"}}))), false);
                assert_ne!(e.form["privateKeyId"], "late");
                ws.store.locked = false;
                cx.notify();
            });
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn scoped_import_validates_note_deduplicates_and_ignores_stale_results(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
            view.update(cx,|ws,cx|{
                ws.edit_profile(None,false,w,cx);
                let e=ws.editor.as_mut().unwrap();
                e.change("authType","privateKey".into());
                e.change("privateKeyPath","fixture-only".into());
                ws.begin_key_import(w,cx);
                ws.import_editor_key(cx);
                let d=ws.editor.as_mut().unwrap().key_import.as_mut().unwrap();
                assert!(d.error.is_some());
                d.note.update(cx,|input,cx|input.set_value("lab",w,cx));
                assert!(matches!(d.source,Source::File(Some(_))));
                assert!(d.input(cx,false).unwrap().content.is_none());
                ws.import_editor_key(cx);
                let e=ws.editor.as_mut().unwrap();
                let id=e.key_import.as_ref().unwrap().id.clone();
                e.finish_key_import("old",Err("obsolete".into()),false);
                assert!(e.key_import.as_ref().unwrap().busy);
                e.finish_key_import(&id,Err("error".into()),false);
                assert_eq!(e.key_import.as_ref().unwrap().error.as_deref(),Some("error"));
                ws.import_editor_key(cx);
                let e=ws.editor.as_mut().unwrap();
                e.finish_key_import(&id,Ok(Some(json!({"key":{"id":"fixture","name":"only","content":"discard","note":"lab"},"duplicate":true}))),false);
                assert_eq!(e.form["privateKeyId"],"fixture");
                assert!(e.form["privateKeyPath"].is_null());
                assert!(e.keys[0].get("content").is_none());
                assert!(e.key_import.is_none());
                assert_eq!(e.key_options(false)[1].1,"lab · only");
                ws.begin_key_import(w,cx);
                let e=ws.editor.as_mut().unwrap();
                e.change("protocol","telnet".into());
                assert!(e.key_import.is_none());
                e.finish_key_import(&id,Ok(None),false);
                assert!(e.form["privateKeyId"].is_null());
                e.change("protocol","ssh-config".into());
                e.change("host","one".into());
                e.change("host","two".into());
                assert_eq!(e.form["name"],"two");
                e.change("name","Custom".into());
                e.change("host","three".into());
                assert_eq!(e.form["name"],"Custom");
            });
            w.render_frame(cx);
            w.click("editor-cancel",cx);
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
