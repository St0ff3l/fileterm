mod controls;
use crate::ui::unit;
use crate::{Workspace, form_window::Content, icon, tr};
use fileterm_lib::{commands, sessions::local_files};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable,
        button::ButtonVariants,
        input::{Editor, EditorState, InputEvent},
    },
    prelude::*,
    *,
};

pub(crate) struct Document {
    owner: WeakEntity<Workspace>,
    tab: Option<String>,
    path: String,
    input: Entity<EditorState>,
    original: String,
    baseline: SharedString,
    crlf: bool,
    encoding: &'static str,
    loading: bool,
    loaded: bool,
    wrap: bool,
    numbers: bool,
    saved: bool,
    counts: (usize, usize),
    error: Option<String>,
    pub saving: bool,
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
                    let crlf = text.contains("\r\n");
                    let contents = text
                        .strip_prefix('\u{feff}')
                        .unwrap_or(&text)
                        .replace("\r\n", "\n");
                    let input = cx.new(|cx| {
                        EditorState::new(w, cx)
                            .line_number(true)
                            .searchable(true)
                            .soft_wrap(true)
                            .default_value(contents)
                    });
                    let baseline = input.read(cx).value();
                    cx.subscribe(
                        &input,
                        |doc: &mut Document, input, event: &InputEvent, cx| {
                            if matches!(event, InputEvent::Change) {
                                doc.saved = false;
                                doc.counts = counts(&input.read(cx).value());
                                cx.notify()
                            }
                        },
                    )
                    .detach();
                    input.update(cx, |i, cx| i.focus(w, cx));
                    Document {
                        owner,
                        tab,
                        path,
                        input,
                        original: text,
                        counts: counts(&baseline),
                        baseline,
                        crlf,
                        encoding,
                        loading: false,
                        loaded: error.is_none(),
                        wrap: true,
                        numbers: true,
                        saved: false,
                        error,
                        saving: false,
                    }
                });
                Content::File(doc)
            }),
        );
    }
}

fn counts(text: &str) -> (usize, usize) {
    (
        text.bytes().filter(|b| *b == b'\n').count() + 1,
        text.encode_utf16().count(),
    )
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
        self.input.read(cx).value() != self.baseline || self.crlf != self.original.contains("\r\n")
    }

    fn close(&self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = self.owner.clone();
        w.defer(cx, move |w, cx| {
            let _ = owner.update(cx, |ws, cx| ws.close_form(w, cx));
        });
    }

    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded || self.loading || self.saving || !self.dirty(cx) {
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
        let baseline = self.input.read(cx).value();
        let content = if self.crlf {
            baseline.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            baseline.to_string()
        };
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
        self.saving = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |doc, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = doc.update(cx, |doc, cx| {
                doc.saving = false;
                match result {
                    Err(e) => doc.error = Some(e),
                    Ok((snapshot, mut content)) => {
                        if doc.encoding == "utf-8-bom" {
                            content.insert(0, '\u{feff}')
                        }
                        doc.original = content;
                        doc.baseline = baseline;
                        doc.saved = true;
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

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        let ws = owner.read(cx);
        if ws.store.locked {
            return div();
        }
        let zh = ws.zh;
        let p = ws.palette;
        let dirty = self.dirty(cx);
        let cursor = self.input.read(cx).cursor_position();
        let name = self
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&self.path)
            .to_owned();
        let status = if self.saving {
            tr(zh, "保存中…", "Saving…")
        } else if dirty {
            tr(zh, "未保存", "Unsaved")
        } else {
            tr(zh, "已保存", "Saved")
        };
        let code = cx.theme().mono_font_family.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .capture_key_down(cx.listener(|doc, e: &KeyDownEvent, w, cx| {
                let key = &e.keystroke;
                if key.key == "s"
                    && key.modifiers
                        == if cfg!(target_os = "macos") {
                            Modifiers::command()
                        } else {
                            Modifiers::control()
                        }
                {
                    cx.stop_propagation();
                    w.prevent_default();
                    doc.save(w, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(unit(48.))
                    .px(unit(16.))
                    .gap(unit(10.))
                    .bg(p.sidebar)
                    .child(self.menu_bar(p, zh, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .window_control_area(WindowControlArea::Drag)
                            .child(name),
                    )
                    .when(dirty || self.saved || self.saving, |d| {
                        d.child(
                            p.action_button("file-save")
                                .h(unit(28.))
                                .label(status)
                                .accessibility_label(tr(zh, "保存", "Save"))
                                .disabled(!dirty || self.saving)
                                .on_click(cx.listener(|doc, _, w, cx| doc.save(w, cx))),
                        )
                    })
                    .child(
                        p.icon_button("file-close")
                            .ghost()
                            .size(unit(28.))
                            .p_0()
                            .disabled(self.saving)
                            .accessibility_label(tr(zh, "关闭", "Close"))
                            .child(icon("material-close", 18., p.faint))
                            .on_click(cx.listener(|doc, _, w, cx| doc.close(w, cx))),
                    ),
            )
            .when_some(self.error.clone(), |d, error| {
                d.child(div().text_color(p.danger).child(error))
            })
            .child(
                div().flex_1().min_h_0().overflow_hidden().child(
                    Editor::new(&self.input)
                        .readonly(!self.loaded || self.loading)
                        .aria_label(self.path.clone())
                        .appearance(false)
                        .bordered(false)
                        .font_family(code)
                        .text_size(crate::ui::text(13.))
                        .h(relative(1.)),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(unit(30.))
                    .px(unit(12.))
                    .gap(unit(12.))
                    .items_center()
                    .justify_end()
                    .bg(p.sidebar)
                    .text_color(p.muted)
                    .child(if self.loading {
                        tr(zh, "读取中…", "Loading…")
                    } else {
                        tr(zh, "就绪", "Ready")
                    })
                    .child(format!("{} {}", tr(zh, "行数", "Lines"), self.counts.0))
                    .child(format!(
                        "{} {}",
                        tr(zh, "字符", "Characters"),
                        self.counts.1 + if self.crlf { self.counts.0 - 1 } else { 0 }
                    ))
                    .child(format!(
                        "{} {}:{}",
                        tr(zh, "光标", "Cursor"),
                        cursor.line + 1,
                        cursor.character + 1
                    ))
                    .child(div().flex_1())
                    .child(self.encoding_menu(p, dirty, cx))
                    .child(
                        p.action_button("file-ending")
                            .ghost()
                            .label(if self.crlf { "CRLF" } else { "LF" })
                            .disabled(self.saving || self.loading || !self.loaded)
                            .on_click(cx.listener(|doc, _, _, cx| {
                                doc.saved = false;
                                doc.crlf = !doc.crlf;
                                cx.notify();
                            })),
                    ),
            )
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
