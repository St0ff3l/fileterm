mod controls;
mod conversion;
mod languages;
mod location;
mod model;
#[cfg(test)]
mod regression;
#[cfg(all(test, target_os = "macos"))]
pub(crate) use regression::capture_states;
mod search;
mod syntax;
pub(crate) use syntax::DiffSyntax;
mod view;
use crate::ui::unit;
use crate::{Workspace, form_window::Content, tr};
use fileterm_lib::{commands, sessions::local_files};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable,
        button::ButtonVariants,
        input::{Editor, EditorState, InputEvent, Rope},
    },
    prelude::*,
    *,
};
use model::{Endings, Source, WHITESPACE, normalized};
use std::{cell::Cell, rc::Rc};

pub(crate) struct Document {
    owner: WeakEntity<Workspace>,
    tab: Option<String>,
    path: String,
    search: search::Search,
    input: Entity<EditorState>,
    syntax_colors: Rc<Cell<crate::Palette>>,
    original: String,
    baseline: Rope,
    baseline_crlf: bool,
    source: Source,
    endings: Endings,
    crlf: bool,
    encoding: &'static str,
    jump_row: Option<usize>,
    open_menu: Option<&'static str>,
    loading: bool,
    loaded: bool,
    wrap: bool,
    numbers: bool,
    minimap: bool,
    whitespace: bool,
    saved: Option<Task<()>>,
    error: Option<String>,
    pub saving: bool,
    pub(crate) close_after_save: bool,
    pub(crate) quit_after_save: bool,
    pub(crate) discard_quit: std::rc::Weak<Cell<bool>>,
}

impl Workspace {
    pub(crate) fn open_file_editor(
        &mut self,
        tab: Option<String>,
        path: String,
        result: Result<String, String>,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if tab.as_deref() == Some("") || path.is_empty() || self.store.locked {
            return;
        }
        let key = serde_json::json!([tab, path]).to_string();
        let source = Source::capture(self, tab.as_deref());
        let app = self.store.app.clone();
        let palette = self.palette;
        let owner = cx.weak_entity();
        self.open_form(
            "file-editor",
            Some(key),
            path.clone().into(),
            w,
            cx,
            Box::new(move |_, w, cx| {
                let doc = cx.new(|cx| {
                    let (text, error) = match result {
                        Ok(text) => (text, None),
                        Err(e) => (String::new(), Some(e)),
                    };
                    let encoding = if text.starts_with('\u{feff}') {
                        "utf-8-bom"
                    } else {
                        "utf-8"
                    };
                    let crlf = source.crlf(&path, &text);
                    let contents = normalized(&text);
                    let whitespace = commands::app_get_ui_state_item(app, WHITESPACE.into())
                        .ok()
                        .flatten()
                        .as_deref()
                        == Some("true");
                    let language = languages::detect(&path, &contents);
                    let input = cx.new(|cx| {
                        EditorState::new(w, cx)
                            .line_number(true)
                            .tab_size(location::indentation(&contents))
                            .searchable(false)
                            .replaceable(true)
                            .language(language)
                            .show_whitespaces(whitespace)
                            .soft_wrap(true)
                            .default_value(contents)
                    });
                    let baseline = input.read(cx).text().clone();
                    cx.subscribe(&input, |doc: &mut Document, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            doc.changed(cx);
                        }
                    })
                    .detach();
                    let mut last = None;
                    cx.observe(&input, move |_: &mut Document, input, cx| {
                        let state = input.read(cx);
                        let next = Some((
                            state.cursor(),
                            state.visible_row_range(),
                            state.scroll_offset(),
                        ));
                        if last != next {
                            last = next;
                            cx.notify();
                        }
                    })
                    .detach();
                    let syntax_colors = Rc::new(Cell::new(palette));
                    input.update(cx, |i, cx| {
                        i.set_highlighter_factory(syntax::factory(syntax_colors.clone()), cx);
                        i.focus(w, cx);
                    });
                    Document {
                        owner,
                        tab,
                        path,
                        input,
                        search: search::Search::new(w, cx),
                        syntax_colors,
                        original: text,
                        baseline_crlf: crlf,
                        endings: Endings::default(),
                        source,
                        minimap: false,
                        whitespace,
                        baseline,
                        crlf,
                        encoding,
                        jump_row: None,
                        open_menu: None,
                        loading: false,
                        loaded: error.is_none(),
                        wrap: true,
                        numbers: true,
                        saved: None,
                        error,
                        saving: false,
                        close_after_save: false,
                        quit_after_save: false,
                        discard_quit: Default::default(),
                    }
                });
                Content::File(doc)
            }),
        );
    }
}

fn read_encoding(encoding: &str) -> String {
    if matches!(encoding, "utf-8" | "utf-8-bom") {
        "utf-8-preserve-bom"
    } else {
        encoding
    }
    .into()
}

fn save_local(
    path: String,
    expected: &str,
    content: String,
    encoding: &str,
    conflict: &str,
) -> Result<(), String> {
    let current = local_files::app_read_local_file(path.clone(), Some(read_encoding(encoding)))
        .map_err(|e| e.to_string())?;
    if current != expected {
        return Err(conflict.to_string());
    }
    local_files::app_write_local_file(path, content, Some(encoding.into()))
        .map_err(|e| e.to_string())
}

impl Document {
    pub fn dirty(&self, cx: &App) -> bool {
        self.crlf != self.baseline_crlf || *self.input.read(cx).text() != self.baseline
    }

    fn close(&self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = self.owner.clone();
        w.defer(cx, move |w, cx| {
            let _ = owner.update(cx, |ws, cx| ws.close_form(w, cx));
        });
    }

    fn finish_saving(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.saving = false;
        // The deferred close rechecks the updated baseline or shows the discard prompt.
        let quitting = std::mem::take(&mut self.quit_after_save);
        if std::mem::take(&mut self.close_after_save) && self.source_available(cx) {
            if quitting {
                let owner = self.owner.clone();
                w.defer(cx, move |_, cx| {
                    let _ = owner.update(cx, |ws, cx| ws.resume_editor_quit(cx));
                });
            } else {
                self.close(w, cx);
            }
        }
    }

    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable(cx) || !self.dirty(cx) {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if ws.store.locked {
            return;
        }
        let tab = self.tab.clone();
        let path = self.path.clone();
        let baseline = self.input.read(cx).text().clone();
        let crlf = self.crlf;
        let mut content = baseline.to_string();
        if crlf {
            content = content.replace('\n', "\r\n");
        }
        let original = self.original.clone();
        let app = ws.store.app.clone();
        let conflict = tr(
            ws.zh,
            "文件已在其他位置更改。请先比较内容。",
            "File changed elsewhere. Compare the contents before saving.",
        );
        let encoding = self.encoding;
        let job = ws.store.runtime.spawn(async move {
            let read = Some(read_encoding(encoding));
            let snapshot = if let Some(id) = tab {
                let current =
                    commands::app_read_remote_file(app.clone(), id.clone(), path.clone(), read)
                        .await
                        .map_err(|e| e.to_string())?;
                if current != original {
                    return Err(conflict.to_string());
                }
                Some(
                    commands::app_write_remote_file(
                        app,
                        id,
                        path,
                        content.clone(),
                        Some(encoding.into()),
                    )
                    .await
                    .map_err(|e| e.to_string())?,
                )
            } else {
                let value = content.clone();
                tokio::task::spawn_blocking(move || {
                    save_local(path, &original, value, encoding, conflict)
                })
                .await
                .map_err(|e| e.to_string())??;
                None
            };
            Ok((snapshot, content))
        });
        self.saved = None;
        self.saving = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |doc, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = doc.update_in(cx, |doc, w, cx| {
                doc.finish_saving(w, cx);
                if !doc.source_available(cx) {
                    cx.notify();
                    return;
                }
                match result {
                    Err(e) => doc.error = Some(e),
                    Ok((snapshot, mut content)) => {
                        if doc.encoding == "utf-8-bom" {
                            content.insert(0, '\u{feff}')
                        }
                        doc.original = content;
                        doc.baseline = baseline;
                        doc.baseline_crlf = crlf;
                        if !doc.dirty(cx) {
                            doc.show_saved(cx);
                        }
                        if let Some(snapshot) = snapshot {
                            owner.update(cx, |ws, cx| {
                                if !ws.store.locked {
                                    ws.sessions.apply(snapshot, cx)
                                }
                            });
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::save_local;
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use std::fs;

    #[test]
    fn local_save_preserves_marker_and_refuses_changed_content() {
        let path = std::env::temp_dir().join(fileterm_lib::storage::new_id("gpui-editor"));
        let name = path.to_str().unwrap().to_owned();
        let original = "\u{feff}a\r\n";
        fs::write(&path, original).unwrap();
        save_local(
            name.clone(),
            original,
            "中文\r\n".into(),
            "utf-8-bom",
            "conflict",
        )
        .unwrap();
        assert_eq!(
            save_local(name, original, "stale".into(), "utf-8-bom", "conflict").unwrap_err(),
            "conflict"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}中文\r\n");
        fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn documents_reuse_only_matching_source_and_protect_changes(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                for tab in [None, None, Some("a"), Some("b")] {
                    ws.open_file_editor(
                        tab.map(str::to_owned),
                        "/same.txt".into(),
                        Ok("initial\r\n".into()),
                        w,
                        cx,
                    );
                }
                assert_eq!(ws.forms.len(), 3);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let child = workspace.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let doc = workspace.read(cx).forms[0].document().unwrap();
                    assert!(!doc.read(cx).dirty(cx));
                    w.click("file-ending", cx);
                    w.press("down", cx);
                    w.press("enter", cx);
                    assert!(doc.read(cx).dirty(cx));
                    workspace.update(cx, |ws, cx| ws.close_form(w, cx));
                    assert!(w.has_active_dialog(cx));
                    w.close_all_dialogs(cx);
                    assert!(doc.read(cx).dirty(cx));
                })
                .unwrap();
            workspace.update(cx, |ws, cx| assert!(!ws.allow_main_close(cx)));
        });
        fs::remove_dir_all(root).unwrap();
    }
}
