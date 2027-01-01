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
            ws.begin_key_import(false, w, cx);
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
            ws.begin_key_import(false,w,cx);
            assert!(matches!(ws.editor.as_ref().unwrap().key_import.as_ref().unwrap().source, Source::File(None)));
            ws.cancel_key_import(w,cx);
            ws.begin_key_import(true,w,cx);
            let id=ws.editor.as_ref().unwrap().key_import.as_ref().unwrap().id.clone();
            ws.submit_key(&id,w,cx);
            let d=ws.current_import(&id).unwrap();
            assert!(d.error.is_some());
            d.note.update(cx,|input,cx|input.set_value("lab",w,cx));
            assert!(matches!(d.source,Source::File(Some(_))));
            assert!(d.input(cx,false).unwrap().content.is_none());
            ws.submit_key(&id,w,cx);
            let e=ws.editor.as_mut().unwrap();
            e.finish_key_import("old",Err("obsolete".into()),false);
            assert!(e.key_import.as_ref().unwrap().busy);
            e.finish_key_import(&id,Err("error".into()),false);
            assert_eq!(e.key_import.as_ref().unwrap().error.as_deref(),Some("error"));
            ws.submit_key(&id,w,cx);
            let e=ws.editor.as_mut().unwrap();
            let duplicate=json!({"key":{"id":"fixture","name":"only","content":"discard","note":"lab"},"duplicate":true});
            e.finish_key_import(&id,Ok(Some(duplicate)),false);
            assert_eq!(e.form["privateKeyId"],"fixture");
            assert!(e.form["privateKeyPath"].is_null());
            assert!(e.keys[0].get("content").is_none());
            assert!(e.key_import.is_none());
            assert_eq!(super::key_options(&e.keys,false)[1].1,"lab · only");
            assert_eq!(e.key_notice.as_ref().unwrap().as_ref().unwrap(),"This key already exists. Selected “only”.");
            ws.begin_key_import(false,w,cx);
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

#[gpui_kit::test]
fn text_is_scoped_to_one_dialog_and_retry_does_not_leak_into_editor(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    let id = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor
                .as_mut()
                .unwrap()
                .change("authType", "privateKey".into());
            ws.begin_key_import(false, w, cx);
            ws.editor
                .as_ref()
                .unwrap()
                .key_import
                .as_ref()
                .unwrap()
                .id
                .clone()
        })
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("editor-key-text", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let d = ws.current_import(&id).unwrap();
            assert!(!d.can_save(cx));
            let Source::Text(input) = &d.source else {
                panic!("text source missing");
            };
            d.note
                .update(cx, |state, cx| state.set_value(" \u{feff} note  ", w, cx));
            input.update(cx, |state, cx| state.set_value("  \n", w, cx));
            assert!(!d.can_save(cx));
            input.update(cx, |state, cx| {
                state.set_value("fixture text only\n", w, cx)
            });
            assert!(d.can_save(cx));
            let submitted = d.input(cx, false).unwrap();
            assert_eq!(submitted.note.as_deref(), Some("note"));
            assert_eq!(submitted.content.as_deref(), Some("fixture text only\n"));
            assert!(submitted.source_path.is_none());
            assert!(!d.revealed);
            cx.notify();
        });
        w.render_frame(cx);
        w.click("editor-key-reveal", cx);
        view.update(cx, |ws, cx| {
            assert!(ws.current_import(&id).unwrap().revealed);
            ws.submit_key(&id, w, cx);
            ws.cancel_key_import(w, cx);
            let d = ws.current_import(&id).unwrap();
            assert!(d.busy && !d.revealed && !d.can_save(cx));
            ws.complete_key(&id, Err("invalid fixture".into()), w, cx);
            let d = ws.current_import(&id).unwrap();
            assert!(d.can_save(cx));
            assert_eq!(d.error.as_deref(), Some("invalid fixture"));
            ws.switch_source(&id, false, w, cx);
            let d = ws.current_import(&id).unwrap();
            assert!(matches!(d.source, Source::File(None)));
            ws.cancel_key_import(w, cx);
            assert!(ws.current_import(&id).is_none());
            let e = ws.editor.as_ref().unwrap();
            assert!(!e.form.to_string().contains("fixture text only"));
            assert!(matches!(&e.key_notice,Some(Err(message)) if message=="invalid fixture"));
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn cancel_file_picker_retains_selection_and_cancel_dialog_retires_file_callback(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor
                .as_mut()
                .unwrap()
                .change("authType", "privateKey".into());
            ws.begin_key_import(false, w, cx);
            let id = ws
                .editor
                .as_ref()
                .unwrap()
                .key_import
                .as_ref()
                .unwrap()
                .id
                .clone();
            ws.choose_key_file(&id, cx);
            let d = ws.current_import(&id).unwrap();
            d.note
                .update(cx, |state, cx| state.set_value("fixture", w, cx));
            assert!(!d.can_save(cx));
            d.finish_file(Ok(Some(
                json!({"sourcePath":"/fixture/file","existingKey":{"note":""}}),
            )));
            assert_eq!(d.existing.as_deref(), Some("—"));
            assert!(d.can_save(cx));
            ws.choose_key_file(&id, cx);
            ws.current_import(&id)
                .unwrap()
                .finish_file(Err("unreadable".into()));
            ws.choose_key_file(&id, cx);
            let d = ws.current_import(&id).unwrap();
            d.finish_file(Ok(None));
            assert!(d.error.is_none());
            assert_eq!(
                d.input(cx, false).unwrap().source_path.as_deref(),
                Some("/fixture/file")
            );
            ws.choose_key_file(&id, cx);
            ws.cancel_key_import(w, cx);
            ws.begin_key_import(false, w, cx);
            assert!(ws.current_import(&id).is_none());
            assert!(matches!(
                ws.editor
                    .as_ref()
                    .unwrap()
                    .key_import
                    .as_ref()
                    .unwrap()
                    .source,
                Source::File(None)
            ));
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}
