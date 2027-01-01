use super::{Document, WHITESPACE, controls::Action};
use crate::{Workspace, visual::open_workspace};
use gpui_kit::{
    App, Entity, Focusable, VisualTestContext, Window, component::WindowExt, test::TestWindowExt,
};
use serde_json::json;
use std::fs;

fn child(
    ws: &Entity<Workspace>,
    cx: &mut VisualTestContext,
    run: impl FnOnce(Entity<Document>, &mut Window, &mut App),
) {
    cx.update(|_, cx| {
        let window = ws.read(cx).forms[0].handle.unwrap();
        window
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                run(ws.read(cx).forms[0].document().unwrap(), w, cx);
            })
            .unwrap();
    });
}

#[gpui_kit::test]
fn jump_previews_without_moving_then_accepts(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "file.txt".into(), Ok("one\ntwo\nthree".into()), w, cx)
        })
    });
    cx.run_until_parked();
    for key in ["escape", "enter"] {
        child(&ws, cx, |_, w, cx| w.press("ctrl-g", cx));
        cx.run_until_parked();
        child(&ws, cx, |_, w, cx| w.input("3:2", cx));
        cx.run_until_parked();
        child(&ws, cx, |doc, w, cx| {
            assert_eq!(doc.read(cx).jump_row, Some(2));
            assert_eq!(doc.read(cx).input.read(cx).cursor_position().line, 0);
            w.press(key, cx);
        });
        cx.run_until_parked();
        child(&ws, cx, |doc, w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert_eq!(doc.read(cx).jump_row, None);
            assert_eq!(
                doc.read(cx).input.read(cx).cursor_position().line,
                if key == "escape" { 0 } else { 2 }
            );
        });
    }
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn status_menus_guard_dirty_content_and_apply_endings(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "/sample.rs".into(), Ok("text\n".into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        w.click("preferences", cx);
        w.render_frame(cx);
        w.click(("preferences", 0usize), cx);
        w.render_frame(cx);
        assert!(!doc.read(cx).wrap);
        w.find(("preferences", 1usize));
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("file", cx);
        w.render_frame(cx);
        w.click(("file", 1usize), cx);
        w.render_frame(cx);
        w.find("utf-8");
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("editor-status-options").is_none());
        w.click("file-ending", cx);
        w.render_frame(cx);
        w.click("crlf", cx);
        w.render_frame(cx);
        assert!(doc.read(cx).crlf && doc.read(cx).dirty(cx));
        w.click("file-encoding", cx);
        w.render_frame(cx);
        w.click("gbk", cx);
        w.render_frame(cx);
        assert!(!doc.read(cx).loading && doc.read(cx).dirty(cx));
        w.find("editor-status-options");
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("file-language", cx);
        w.render_frame(cx);
        w.click("abap", cx);
        w.render_frame(cx);
        assert_eq!(doc.read(cx).input.read(cx).language_name().as_ref(), "abap");
        assert!(w.try_find("editor-status-options").is_none());
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn cursor_search_replace_endings_whitespace_and_menu_shortcuts(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(
                None,
                "/sample.rs".into(),
                Ok("😀a a\r\nfn f() {}\r\n".into()),
                w,
                cx,
            )
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        assert_eq!(input.read(cx).language_name().as_ref(), "rust");
        assert_eq!(
            doc.read(cx).counts(cx),
            (3, "😀a a\r\nfn f() {}\r\n".encode_utf16().count())
        );
        doc.update(cx, |d, cx| d.jump(0, 2, w, cx));
        assert_eq!(doc.read(cx).cursor(cx), (1, 3));
        doc.update(cx, |d, cx| d.ending(false, w, cx));
        assert!(doc.read(cx).dirty(cx));
        doc.update(cx, |d, cx| d.act(Action::Undo, w, cx));
        assert!(!doc.read(cx).dirty(cx));
        doc.update(cx, |d, cx| d.act(Action::Redo, w, cx));
        assert!(doc.read(cx).dirty(cx));
        for act in [
            Action::Wrap,
            Action::Numbers,
            Action::Whitespace,
            Action::Minimap,
        ] {
            doc.update(cx, |d, cx| d.act(act, w, cx));
        }
        w.render_frame(cx);
        assert!(w.try_find("file-minimap").is_some());
        let d = doc.read(cx);
        assert!(d.whitespace && d.minimap && !d.numbers && !d.wrap);
        assert_eq!(
            fileterm_lib::commands::app_get_ui_state_item(
                ws.read(cx).store.app.clone(),
                WHITESPACE.into()
            )
            .unwrap()
            .as_deref(),
            Some("true")
        );
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-f"
            } else {
                "ctrl-f"
            },
            cx,
        );
        assert!(input.read(cx).search_session().is_active());
        input.update(cx, |state, cx| state.set_search_query("a", false, cx));
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-g"
            } else {
                "f3"
            },
            cx,
        );
        assert!(!w.has_active_dialog(cx));
        let next = input.read(cx).selected_range();
        assert_eq!(input.read(cx).selected_text().to_string(), "a");
        w.press("shift-f3", cx);
        assert_ne!(next, input.read(cx).selected_range());
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-alt-f"
            } else {
                "ctrl-h"
            },
            cx,
        );
        assert!(input.read(cx).search_session().replace_mode);
        input.update(cx, |state, cx| {
            assert!(state.is_replaceable());
            state.set_search_query("a", false, cx);
            assert_eq!(state.replace_all_search_matches("数", w, cx), 2);
            state.close_search(cx);
            state.focus(w, cx);
        });
        assert_eq!(input.read(cx).value().as_ref(), "😀数 数\nfn f() {}\n");
        w.render_frame(cx);
        w.press("ctrl-g", cx);
        assert!(w.has_active_dialog(cx));
        w.close_all_dialogs(cx);
        assert!(doc.read(cx).dirty(cx));
        doc.update(cx, |d, _| d.saving = true);
        ws.update(cx, |ws, cx| ws.close_form(w, cx));
        assert!(!w.has_active_dialog(cx));
        doc.update(cx, |d, cx| {
            d.finish_saving(w, cx);
            d.error = Some("save failed".into());
        });
    });
    cx.run_until_parked();
    child(&ws, cx, |_, w, cx| {
        assert!(w.has_active_dialog(cx));
        w.press("enter", cx);
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert!(doc.read(cx).dirty(cx));
        assert!(!doc.read(cx).close_after_save);
        assert_eq!(doc.read(cx).error.as_deref(), Some("save failed"));
        doc.update(cx, |d, _| d.saving = true);
    });
    cx.update(|w, cx| ws.update(cx, |ws, cx| ws.quit_after_editors(w, cx)));
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(doc.read(cx).quit_after_save);
        assert!(!w.has_active_dialog(cx));
        doc.update(cx, |d, cx| d.finish_saving(w, cx));
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(w.has_active_dialog(cx));
        assert!(!doc.read(cx).quit_after_save);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert!(doc.read(cx).dirty(cx));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn lock_invalidates_save_time_quit_even_after_unlock(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "draft.txt".into(), Ok("draft".into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.read(cx)
            .input
            .clone()
            .update(cx, |s, cx| s.replace_ranges([(0..5, "edit")], w, cx));
        doc.update(cx, |d, _| d.saving = true);
    });
    cx.update(|w, cx| ws.update(cx, |ws, cx| ws.quit_after_editors(w, cx)));
    cx.run_until_parked();
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            assert!(ws.forms[0].document().unwrap().read(cx).quit_after_save);
            ws.store.has_lock_password = true;
            ws.lock(w, cx);
            ws.store.locked = false;
        })
    });
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| d.finish_saving(w, cx))
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert!(doc.read(cx).dirty(cx));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn selected_chinese_conversion_is_undoable_and_busy_is_read_only(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "/sample.txt".into(), Ok("😀头发发展".into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        input.update(cx, |state, cx| state.set_selected_range(4..10, cx));
        doc.update(cx, |d, cx| {
            d.act(Action::Traditional, w, cx);
            assert!(!d.editable(cx));
            d.act(Action::Simplified, w, cx);
            d.save(w, cx);
            assert!(!d.saving);
        });
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        assert_eq!(input.read(cx).value().as_ref(), "😀頭髮发展");
        assert_eq!(input.read(cx).selected_value().as_ref(), "頭髮");
        assert!(doc.read(cx).dirty(cx));
        doc.update(cx, |d, cx| d.act(Action::Undo, w, cx));
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        assert!(!doc.read(cx).dirty(cx));
        doc.update(cx, |d, cx| {
            d.saving = true;
            d.act(Action::Traditional, w, cx);
            assert!(!d.loading);
        });
        ws.update(cx, |ws, cx| ws.close_form(w, cx));
        assert_eq!(ws.read(cx).forms.len(), 1);
        assert!(doc.read(cx).close_after_save);
        doc.update(cx, |d, cx| d.finish_saving(w, cx));
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(ws.read(cx).forms.is_empty()));
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn read_error_retry_lock_and_reconnected_tab_reject_obsolete_documents(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w,cx|ws.update(cx,|ws,cx|{
        ws.sessions.snapshot["sessions"]["synthetic"]=json!({"connected":true,"aiSessionRevision":1,"profileId":"mock","systemMetrics":{"platform":"linux"}});
        ws.open_file_editor(Some("synthetic".into()),"/empty".into(),Err("read failed".into()),w,cx);
    }));
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            assert!(!d.loaded && !d.editable(cx));
            assert!(w.try_find("file-read-encoding").is_some());
            assert!(w.try_find("file-encoding").is_none());
            d.finish_reload(Ok(String::new()), "gbk", w, cx);
            assert!(d.loaded && d.error.is_none() && !d.crlf);
            assert_eq!(d.counts(cx), (1, 0));
            d.finish_reload(Err("wrong encoding".into()), "big5", w, cx);
            assert_eq!(d.encoding, "gbk");
            assert_eq!(d.error.as_deref(), Some("wrong encoding"));
            d.finish_reload(Ok("\u{feff}text\r\n".into()), "utf-8", w, cx);
            assert_eq!(d.encoding, "utf-8-bom");
            assert!(d.crlf && !d.dirty(cx));
            d.loading = true;
        });
        ws.update(cx, |ws, _| ws.store.locked = true);
        doc.update(cx, |d, cx| {
            d.finish_reload(Ok("late".into()), "big5", w, cx)
        });
        ws.update(cx, |ws, _| {
            ws.store.locked = false;
            ws.sessions.snapshot["sessions"]["synthetic"]["aiSessionRevision"] = json!(2);
        });
        doc.update(cx, |d, cx| {
            assert!(!d.editable(cx));
            d.finish_reload(Ok("later".into()), "big5", w, cx);
            assert_eq!(d.input.read(cx).value().as_ref(), "text\n");
            assert_eq!(d.encoding, "utf-8-bom");
            assert!(!d.dirty(cx));
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
pub(crate) fn capture_states(
    app: &mut gpui_kit::HeadlessAppContext,
    view: &Entity<Workspace>,
    dir: &std::path::Path,
) {
    use gpui_kit::{px, size};
    let main = app.update(|cx| view.read(cx).main_window);
    app.update_window(main, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.open_file_editor(None, "app.yaml".into(), Err("读取文件失败".into()), w, cx)
        });
    })
    .unwrap();
    app.run_until_parked();
    let (handle, doc) = app.update(|cx| {
        let form = &view.read(cx).forms[0];
        (form.handle.unwrap(), form.document().unwrap())
    });
    app.update_window(handle, |_, w, _| {
        w.resize(size(px(1200.), px(800.)));
    })
    .unwrap();
    // Headless resize updates the surface. The scale event also refreshes the layout viewport.
    app.simulate_window_scale_factor_change(handle, 1.25);
    for state in [
        "read-error",
        "read-options",
        "read-busy",
        "dirty",
        "find",
        "find-missing",
        "find-invalid",
        "find-replace",
        "find-partial",
        "find-zero",
        "find-class",
        "find-escape",
        "find-range",
        "find-optional",
        "find-flags",
        "find-assertion",
        "find-scope",
        "goto",
        "goto-line",
        "goto-offset",
        "menu-file",
        "menu-edit",
        "menu-search",
        "menu-preferences",
        "menu-encoding",
        "menu-ending",
        "menu-language",
        "saving",
        "failure",
        "discard",
        "find-applied",
    ] {
        app.update_window(handle, |_, w, cx| {
            if doc.read(cx).open_menu.is_some(){
                w.press("escape",cx);
                w.render_frame(cx);
            }
            if state.starts_with("find") {
                doc.update(cx, |d, cx| {
                    if state == "find-partial" {
                        d.input.update(cx,|s,cx|s.set_selected_range(0..8,cx));
                    } else if state == "find-scope" {
                        d.input.update(cx,|s,cx|s.select_all(w,cx));
                    }
                    let action = if matches!(state,"find-replace"|"find-scope"|"find-partial"|"find-applied") { Action::Replace } else { Action::Find };
                    d.act(action, w, cx);
                    if matches!(state,"find-partial"|"find-scope"){d.toggle_find("l",cx);}
                    if state == "find-scope" {
                        d.toggle_find("p",cx);
                        d.search.fields[1].update(cx,|f,cx|{f.set_value("address",w,cx);f.focus(w,cx);});
                    }
                    d.input.update(cx, |input, cx| {
                        let query = match state {
                            "find-partial" => "e",
                            "find-assertion" => r"(?<=0)\.(0)\.\1",
                            "find-applied" => "0",
                            "find-escape" => r"[\x70-\x72]ort:",
                            "find-range" => r"[a-\d]",
                            "find-class" => "p[o&&x]rt:",
                            "find-optional" => r"(?:(host)|port)\1:",
                            "find-flags" => "(?i)host",
                            "find-zero" => "^",
                            "find-invalid" => "[",
                            "find-missing" => "missing",
                            _ => "host",
                        };
                        input.set_search_regex(matches!(state,"find-invalid"|"find-zero"|"find-assertion"|"find-class"|"find-range"|"find-escape"|"find-optional"|"find-flags"), cx);
                        input.set_search_query(query, true, cx);
                        d.search.fields[0].update(cx, |f,cx|f.set_value(query,w,cx));
                    });
                    d.refresh_matches(cx);
                    d.select_nearest(cx);
                    if state == "find-applied" {
                        assert_eq!(d.search.hits(&d.input, cx).len(),6);
                        d.search.fields[1].update(cx,|f,cx|f.set_value("1",w,cx));
                        d.replace_hits(true,w,cx);
                        let input = d.input.read(cx);
                        assert!(input.value().contains("1.1.1.1"));
                        assert_eq!(input.selections().len(),1);
                    }
                });
            }
            if state.starts_with("goto") {
                w.press("ctrl-g", cx);
            }
            if let Some(menu)=state.strip_prefix("menu-"){
                w.click(match menu {"file"=>"file","edit"=>"edit","search"=>"search","preferences"=>"preferences","encoding"=>"file-encoding","ending"=>"file-ending",_=>"file-language"},cx);
            }
            if state == "discard" {
                // The reference confirmation receives keyboard-visible focus.
                w.press("right", cx);
            } else if state == "read-options" {
                w.click("file-read-encoding", cx);
            } else if state == "read-busy" {
                w.press("escape", cx);
            }
            doc.update(cx, |d, cx| {
                match state {
                    "dirty" => {
                        d.finish_reload(Ok("server:\n  host: 0.0.0.0\n  port: 8080\n\nlogging:\n  level: info\n".into()),"utf-8",w,cx);
                        d.baseline=Default::default();
                    }
                    "read-busy" => d.loading = true,
                    "saving" => d.saving = true,
                    "failure" => {
                        d.saving = false;
                        d.error = Some("保存失败".into());
                    }
                    "discard" => {
                        d.error = None;
                        d.close(w, cx);
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .unwrap();
        if matches!(state, "goto-line" | "goto-offset") {
            app.run_until_parked();
            app.update_window(handle, |_, w, cx| {
                w.render_frame(cx);
                w.input(if state == "goto-line" { "3:5" } else { ":10" }, cx);
            })
            .unwrap();
        }
        app.advance_clock(std::time::Duration::from_millis(350));
        app.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(doc.read(cx).dirty(cx), !state.starts_with("read-"));
            assert_eq!(
                w.has_active_dialog(cx),
                state == "discard" || state.starts_with("goto")
            );
            assert_eq!(
                w.try_find("file-read-encoding").is_some(),
                state.starts_with("read-")
            );
            assert_eq!(
                w.try_find(("dropdown-option", 1usize)).is_some(),
                state == "read-options"
            );
            assert_eq!(
                w.try_find("editor-status-options").is_some(),
                state.starts_with("menu-")
            );
            assert_eq!(w.viewport_size(), size(px(1200.), px(800.)));
            if state.starts_with("find") {
                let search = doc.read(cx).input.read(cx).search_session();
                assert!(doc.read(cx).finding(cx));
                w.find("find-close");
                assert_eq!(
                    search.replace_mode,
                    matches!(
                        state,
                        "find-replace" | "find-scope" | "find-partial" | "find-applied"
                    )
                );
                assert_eq!(
                    doc.read(cx).search.error().is_some(),
                    matches!(state, "find-invalid" | "find-flags" | "find-range")
                );
                assert_eq!(
                    doc.read(cx).search.hits(&doc.read(cx).input, cx).len(),
                    match state {
                        "find-zero" => 7,
                        "find-partial" => 2,
                        "find" | "find-replace" | "find-scope" | "find-assertion"
                        | "find-class" | "find-escape" | "find-optional" => 1,
                        _ => 0,
                    }
                );
            }
            let img = w.render_to_image().unwrap();
            assert_eq!(img.dimensions(), (1500, 1000));
            if matches!(state, "failure" | "discard") {
                let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../docs/quality/region-previews")
                    .join(dir.file_name().unwrap())
                    .join(format!("file-editor-{state}.png"));
                let original = image::open(reference).unwrap().to_rgba8();
                // Sample flat fills away from glyphs. Metal and Chromium round alpha differently.
                if state == "failure" {
                    // A matching pill fill alone cannot detect missing or miscolored text.
                    let accent = if dir
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("dark")
                    {
                        [128, 176, 246, 255]
                    } else {
                        [22, 94, 194, 255]
                    };
                    let has_accent = |frame: &image::RgbaImage| {
                        let scale = |n: u32| n * frame.width() / 1200;
                        (scale(10)..scale(32)).any(|y| {
                            (scale(620)..scale(658)).any(|x| frame.get_pixel(x, y).0 == accent)
                        })
                    };
                    assert!(
                        has_accent(&original) && has_accent(&img),
                        "{dir:?}: unsaved label"
                    );
                }
                let points = if state == "failure" {
                    &[(612, 20), (200, 70)][..] // Unsaved badge and error banner
                } else {
                    &[(330, 400), (700, 410), (700, 448)][..] // Border, surface and focused Cancel
                };
                for &(x, y) in points {
                    let expected = original.get_pixel(x, y);
                    let actual = img.get_pixel(x * 5 / 4, y * 5 / 4);
                    assert!(
                        expected
                            .0
                            .iter()
                            .zip(actual.0)
                            .all(|(a, b)| a.abs_diff(b) <= 1),
                        "{dir:?} {state} ({x},{y}) Tauri {expected:?}, GPUI {actual:?}"
                    );
                }
            }
            img.save(dir.join(format!("file-editor-{state}.png")))
                .unwrap();
            if state.starts_with("find") {
                doc.update(cx, |d, cx| {
                    if state == "find-scope" {
                        d.toggle_find("p", cx);
                    }
                    d.close_find(w, cx);
                    d.input.update(cx, |s, cx| s.set_selected_range(0..0, cx));
                });
            }
            if state.starts_with("goto") {
                w.press("escape", cx);
            }
            if state == "discard" {
                w.click("cancel", cx);
            }
        })
        .unwrap();
    }
    app.run_until_parked();
    app.update_window(handle, |_, w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert!(doc.read(cx).dirty(cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn search_seeds_and_option_keys(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(
                None,
                "sample.txt".into(),
                Ok("host HOST hosts\nnext".into()),
                w,
                cx,
            )
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        let mac = cfg!(target_os = "macos");
        doc.update(cx, |d, cx| d.jump(0, 2, w, cx));
        w.press(if mac { "cmd-f" } else { "ctrl-f" }, cx);
        let count = |cx: &App| input.read(cx).search_session().matcher.len();
        assert_eq!(input.read(cx).search_session().query, "host");
        assert_eq!(count(cx), 3);
        w.press(if mac { "cmd-alt-c" } else { "alt-c" }, cx);
        assert_eq!(count(cx), 2);
        w.press(if mac { "cmd-alt-w" } else { "alt-w" }, cx);
        assert_eq!(count(cx), 1);
        w.press(if mac { "cmd-alt-r" } else { "alt-r" }, cx);
        input.update(cx, |s, cx| {
            assert!(s.search_session().is_regex());
            s.set_search_query("[", false, cx);
            assert!(s.search_session().matcher.is_invalid());
            assert_eq!(s.replace_all_search_matches("danger", w, cx), 0);
            s.set_search_query("absent", false, cx);
            assert!(!s.search_session().matcher.is_invalid());
            assert_eq!(s.next_search_match(cx), None);
            s.set_selected_range(0..17, cx);
        });
        doc.update(cx, |d, cx| d.act(Action::Find, w, cx));
        assert_eq!(input.read(cx).search_session().query, "absent");
        input.update(cx, |s, cx| s.set_selected_range(5..9, cx));
        doc.update(cx, |d, cx| d.act(Action::Replace, w, cx));
        assert_eq!(input.read(cx).search_session().query, "absent");
        input.update(cx, |s, cx| s.focus(w, cx));
        doc.update(cx, |d, cx| d.act(Action::Replace, w, cx));
        assert_eq!(input.read(cx).search_session().query, "HOST");
        assert!(!doc.read(cx).dirty(cx));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn scoped_replace_tracks_edits_and_undo(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    let original = "foo\nFoo FOO\nfoo";
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "test.txt".into(), Ok(original.into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        input.update(cx, |s, cx| s.set_selected_range(4..12, cx));
        doc.update(cx, |d, cx| d.open_find(true, w, cx));
        w.render_frame(cx);
        w.click("l", cx);
        w.render_frame(cx);
        w.input("foo", cx);
        w.click("p", cx);
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        assert_eq!(input.read(cx).search_session().query, "foo");
        doc.read(cx).search.fields[1]
            .clone()
            .update(cx, |f, cx| f.set_value("longer", w, cx));
        w.click("find-all", cx);
        assert_eq!(input.read(cx).value().as_ref(), "foo\nLonger LONGER\nfoo");
        doc.update(cx, |d, cx| d.close_find(w, cx));
        w.render_frame(cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        let input = doc.read(cx).input.clone();
        assert_eq!(input.read(cx).value().as_ref(), original);
        input.update(cx, |s, cx| s.set_selected_range(0..3, cx));
        doc.update(cx, |d, cx| d.open_find(true, w, cx));
        w.render_frame(cx);
        w.click("l", cx);
        input.update(cx, |s, cx| s.replace_ranges([(0..3, "")], w, cx));
        doc.update(cx, |d, cx| d.replace_hits(true, w, cx));
        assert_eq!(input.read(cx).value().as_ref(), "\nFoo FOO\nfoo");
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn replace_one_selects_first_and_rechecks_busy_state(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "test.txt".into(), Ok("foo foo".into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            d.open_find(true, w, cx);
            d.input
                .update(cx, |s, cx| s.set_search_query("foo", true, cx));
            d.search.fields[1].update(cx, |s, cx| s.set_value("bar", w, cx));
            d.replace_hits(false, w, cx);
            assert_eq!(d.input.read(cx).selected_range(), 0..3);
            assert_eq!(d.input.read(cx).value().as_ref(), "foo foo");
            d.saving = true;
            d.replace_hits(true, w, cx);
            assert_eq!(d.input.read(cx).value().as_ref(), "foo foo");
            d.saving = false;
            d.replace_hits(false, w, cx);
            assert_eq!(d.input.read(cx).value().as_ref(), "bar foo");
            assert_eq!(d.input.read(cx).selected_range(), 4..7);
        });
        w.render_frame(cx);
        w.press("escape", cx);
        assert!(!doc.read(cx).input.read(cx).search_session().is_active());
        assert!(doc.read(cx).input.read(cx).focus_handle(cx).is_focused(w));
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn assertions_and_backreferences_replace_only_matching_pairs(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(
                None,
                "pairs.txt".into(),
                Ok("x猫猫! x狗狗? y猫猫! x猫狗!".into()),
                w,
                cx,
            )
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            d.open_find(true, w, cx);
            d.input.update(cx, |s, cx| {
                s.set_search_regex(true, cx);
                s.set_search_query(r"(?<=x)(.)\1(?=!)", true, cx);
            });
            d.refresh_matches(cx);
            let hits = d.search.hits(&d.input, cx);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0], 1..7);
            d.search.fields[1].update(cx, |f, cx| f.set_value("<$1>", w, cx));
            d.replace_hits(true, w, cx);
            assert_eq!(
                d.input.read(cx).value().as_ref(),
                "x<猫>! x狗狗? y猫猫! x猫狗!"
            );
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn multi_scope_anchors_keep_captures_through_undo(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    let original = "a猫b a猫b a猫b";
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "multi.txt".into(), Ok(original.into()), w, cx)
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            d.open_find(true, w, cx);
            d.input.update(cx, |s, cx| {
                s.set_selections(vec![(1..4, false), (13..16, true)], cx);
                s.set_search_regex(true, cx);
                s.set_search_query("^(猫)$", true, cx);
            });
            d.toggle_find("l", cx);
            assert!(!d.input.read(cx).search_session().is_active());
            assert_eq!(*d.search.hits(&d.input, cx), [1..4, 13..16]);
            d.search.fields[1].update(cx, |f, cx| f.set_value("<$1>", w, cx));
            d.replace_hits(true, w, cx);
            assert_eq!(d.input.read(cx).value().as_ref(), "a<猫>b a猫b a<猫>b");
            d.input.update(cx, |s, cx| s.focus(w, cx));
        });
        w.render_frame(cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            assert_eq!(d.input.read(cx).value().as_ref(), original);
            assert_eq!(*d.search.hits(&d.input, cx), [1..4, 13..16]);
            d.input
                .update(cx, |s, cx| s.set_search_query("^|$", true, cx));
            d.refresh_matches(cx);
            assert_eq!(*d.search.hits(&d.input, cx), [1..1, 4..4, 13..13, 16..16]);
            d.search.fields[1].update(cx, |f, cx| f.set_value("!", w, cx));
            d.replace_hits(true, w, cx);
            assert_eq!(d.input.read(cx).value().as_ref(), "a!猫!b a猫b a!猫!b");
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn navigation_reveals_only_folds_hiding_the_target(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::component::input::{FoldRange, Position};
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(
                None,
                "fold.rs".into(),
                Ok("fn a() {\n target();\n}\nfn b() {\n other();\n}".into()),
                w,
                cx,
            )
        })
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            d.input.update(cx, |s, cx| {
                s.apply_highlighter_fold_candidates(
                    vec![FoldRange::new(0, 2), FoldRange::new(3, 5)],
                    cx,
                );
                s.fold_all(cx);
                s.set_search_query("target", true, cx);
            });
            d.find_next(false, cx);
            d.input.update(cx, |s, cx| {
                assert_eq!(s.selected_text().to_string(), "target");
                assert!(!s.unfold_at(Position::new(1, 1), cx));
                assert!(s.unfold_at(Position::new(4, 1), cx));
                s.fold_all(cx);
            });
            d.jump(4, 2, w, cx);
            d.input.update(cx, |s, cx| {
                assert_eq!(s.cursor_position(), Position::new(4, 2));
                assert!(s.unfold_at(Position::new(1, 1), cx));
                assert!(!s.unfold_at(Position::new(4, 1), cx));
            });
        });
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn replace_all_tracks_one_selection_across_the_monaco_limit(cx: &mut gpui_kit::TestAppContext) {
    for (count, scoped, expected) in [
        (3, false, 3..4),
        (19_999, false, 2..3),
        (20_001, false, 2..3),
        (20_003, true, 4..5),
    ] {
        let (ws, cx, root) = open_workspace(cx);
        let source = "猫 ".repeat(count);
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                ws.open_file_editor(None, "replace.txt".into(), Ok(source.clone()), w, cx)
            })
        });
        cx.run_until_parked();
        child(&ws, cx, |doc, w, cx| {
            doc.update(cx, |d, cx| {
                d.open_find(true, w, cx);
                d.input.update(cx, |s, cx| {
                    s.set_search_query("猫", false, cx);
                    if scoped {
                        s.set_selected_range(4..source.len() - 4, cx);
                    }
                });
                if scoped {
                    d.toggle_find("l", cx);
                }
                d.input.update(cx, |s, cx| {
                    s.set_selected_range_with_direction(4..7, true, cx);
                });
                d.search.fields[1].update(cx, |s, cx| s.set_value("ab", w, cx));
                d.replace_hits(true, w, cx);
                let state = d.input.read(cx);
                assert_eq!(state.value().len(), count * 3 + if scoped { 2 } else { 0 });
                assert_eq!(state.selections(), vec![(expected.clone(), true)]);
                d.input.update(cx, |s, cx| s.focus(w, cx));
            });
            w.render_frame(cx);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-z"
                } else {
                    "ctrl-z"
                },
                cx,
            );
        });
        cx.run_until_parked();
        child(&ws, cx, |doc, w, cx| {
            let s = doc.read(cx).input.read(cx);
            assert_eq!(s.value().as_ref(), source);
            assert_eq!(s.selections(), vec![(4..7, true)]);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-shift-z"
                } else {
                    "ctrl-y"
                },
                cx,
            );
        });
        cx.run_until_parked();
        child(&ws, cx, |doc, _, cx| {
            let s = doc.read(cx).input.read(cx);
            let result = if scoped {
                format!("猫 {}猫 ", "ab ".repeat(count - 2))
            } else {
                "ab ".repeat(count)
            };
            assert_eq!(s.value().as_ref(), result);
            assert_eq!(s.selections(), vec![(expected, true)]);
        });
        fs::remove_dir_all(root).unwrap();
    }
}

#[gpui_kit::test]
fn long_line_scopes_skip_the_middle_hit_in_both_directions(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    let pad = "ab".repeat(6000);
    let original = format!("猫{pad}猫{pad}猫");
    let first = 0.."猫".len();
    let last = original.len() - "猫".len()..original.len();
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_file_editor(None, "wide.txt".into(), Ok(original), w, cx)
        });
    });
    cx.run_until_parked();
    child(&ws, cx, |doc, w, cx| {
        doc.update(cx, |d, cx| {
            d.open_find(false, w, cx);
            d.input.update(cx, |s, cx| {
                s.set_selections(vec![(first.clone(), false), (last.clone(), true)], cx);
                s.set_search_regex(true, cx);
                s.set_search_query(r"\u{732b}", true, cx);
            });
            d.toggle_find("l", cx);
            assert_eq!(*d.search.hits(&d.input, cx), [first.clone(), last.clone()]);
        });
        w.render_frame(cx);
        for back in [false, true] {
            let before = doc.read(cx).input.read(cx).selected_range();
            doc.update(cx, |d, cx| d.find_next(back, cx));
            w.render_frame(cx);
            let d = doc.read(cx);
            let selected = d.input.read(cx).selected_range();
            assert_ne!(before, selected);
            assert!(selected == first || selected == last);
            assert_eq!(*d.search.hits(&d.input, cx), [first.clone(), last.clone()]);
        }
    });
    let _ = fs::remove_dir_all(root);
}
