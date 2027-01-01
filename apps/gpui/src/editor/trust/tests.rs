use super::{SSH_KEY, Workspace};
use crate::visual::open_workspace;
use gpui_kit::{Context, Window};
use serde_json::{Value, json};

const RDP_KEY: &str = "rdpFingerprint";

#[test]
fn explicitly_bypassing_a_legacy_jump_invalidates_its_trust() {
    let before = json!({"type":"ssh","host":"example.test","port":22,"jumpProfileId":"jump"});
    let mut direct = before.clone();
    direct["jumpProfileIds"] = json!([]);
    assert!(!super::same_endpoint(&before, &direct));
    assert!(super::draft::endpoint_changed(
        &before,
        "jumpProfileIds",
        &json!([])
    ));
}

fn open(ws: &mut Workspace, kind: &str, w: &mut Window, cx: &mut Context<Workspace>) -> String {
    let mut source = json!({
        "name": "Test", "type": kind, "host": "::1",
        "port": if kind == "rdp" {3389} else {22},
        "group":"开发环境", "remotePath":".", "username":"example"
    });
    source[if kind == "rdp" { RDP_KEY } else { SSH_KEY }] = "first".into();
    let id = ws.store.save_profile(None, source).unwrap();
    ws.edit_profile(Some(id.clone()), false, w, cx);
    assert_eq!(pin(ws), Some("first"));
    id
}

fn pin(ws: &Workspace) -> Option<&str> {
    ws.editor.as_ref().unwrap().pin(&ws.store.profiles)
}

fn profile<'a>(ws: &'a Workspace, id: &str) -> &'a Value {
    ws.store.profiles.iter().find(|p| p["id"] == id).unwrap()
}

fn accept(ws: &mut Workspace, id: &str, kind: &str) {
    let e = ws.editor.as_mut().unwrap();
    e.testing = true;
    e.test_id = Some("connection-test-1".into());
    e.accept_test_fingerprint(&json!({
        "kind":"host-verification","protocol":kind, "tabId":"connection-test-1",
        "profileId":id,"host":e.form["host"], "port":e.form["port"], "fingerprint":"second",
    }));
    e.testing = false;
    e.test_id = None;
    assert_eq!(pin(ws), Some("second"));
}

#[gpui_kit::test]
fn ssh_forgets_immediately_across_alias_drafts_without_saving_other_edits(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    let id = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "ssh", w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("name", "Unsaved".into());
            e.change("protocol", "ssh-config".into());
            assert_eq!(pin(ws), Some("first"));
            ws.clear_editor_pin(cx);
            assert!(ws.editor.as_ref().unwrap().busy());
            ws.clear_editor_pin(cx);
            ws.submit_editor(false, cx);
            ws.close_editor(w, cx);
            assert!(ws.editor.is_some());
            id
        })
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(!ws.editor.as_ref().unwrap().busy());
            assert_eq!(pin(ws), None);
            ws.editor.as_mut().unwrap().change("protocol", "ssh".into());
            assert_eq!(pin(ws), None);
            assert_eq!(ws.editor.as_ref().unwrap().form["name"], "Unsaved");
            ws.close_editor(w, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "");
            assert_eq!(profile(ws, &id)["name"], "Test");
            ws.edit_profile(Some(id.clone()), false, w, cx);
            assert_eq!(pin(ws), None);
            accept(ws, &id, "ssh");
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "second");
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn sftp_clear_is_local_and_the_runtime_preserves_a_redacted_key_on_save(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "sftp", w, cx);
            ws.clear_editor_pin(cx);
            assert_eq!(pin(ws), None);
            assert!(!ws.editor.as_ref().unwrap().busy());
            assert_eq!(profile(ws, &id)[SSH_KEY], "first");
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "first");
            assert_eq!(pin(ws), Some("first"));
            ws.clear_editor_pin(cx);
            accept(ws, &id, "sftp");
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "second");
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn rdp_clear_cancel_and_accept_do_not_write_until_saved(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "rdp", w, cx);
            ws.editor.as_mut().unwrap().change(RDP_KEY, "".into());
            assert_eq!(pin(ws), None);
            ws.close_editor(w, cx);
            ws.store.reload().unwrap();
            ws.edit_profile(Some(id.clone()), false, w, cx);
            assert_eq!(pin(ws), Some("first"));
            let e = ws.editor.as_mut().unwrap();
            e.change(RDP_KEY, "".into());
            e.change("protocol", "vnc".into());
            e.change("protocol", "rdp".into());
            assert_eq!(pin(ws), None);
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[RDP_KEY], "");
            accept(ws, &id, "rdp");
            assert_eq!(profile(ws, &id)[RDP_KEY], "");
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[RDP_KEY], "second");
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn ssh_clear_rejects_a_replaced_key_on_disk_and_allows_retry(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = open_workspace(cx);
    let id = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "ssh", w, cx);
            ws.store
                .runtime
                .block_on(
                    fileterm_lib::services::profile_ops::update_trusted_host_fingerprint(
                        &ws.store.app,
                        &id,
                        "other",
                        "::1",
                        22,
                    ),
                )
                .unwrap();
            ws.clear_editor_pin(cx);
            id
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_ref().unwrap();
            assert!(!e.busy());
            assert!(matches!(e.feedback, Some(Err(_))));
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "other");
            assert_eq!(pin(ws), Some("other"));
            ws.clear_editor_pin(cx);
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "");
            assert!(ws.editor.as_ref().unwrap().feedback.is_none());
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn a_lock_while_the_clear_is_queued_prevents_the_write(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = open_workspace(cx);
    let (id, guard) = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "ssh", w, cx);
            let guard = ws
                .store
                .app
                .state::<super::WorkspaceState>()
                .library_mutation
                .clone()
                .try_lock_owned()
                .unwrap();
            ws.clear_editor_pin(cx);
            ws.store.locked = true;
            (id, guard)
        })
    });
    cx.run_until_parked();
    drop(guard);
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            ws.store.locked = false;
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "first");
            assert!(!ws.editor.as_ref().unwrap().busy());
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn changed_endpoint_or_new_profile_must_not_clear_an_existing_ssh_key(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "ssh", w, cx);
            let e = ws.editor.as_mut().unwrap();
            e.change("host", "[::1]".into());
            e.change("port", "".into());
            e.change("jumpProfileIds", json!([]));
            assert_eq!(pin(ws), Some("first"));
            ws.editor.as_mut().unwrap().change("port", 2222.into());
            assert_eq!(pin(ws), None);
            accept(ws, &id, "ssh");
            ws.clear_editor_pin(cx);
            assert_eq!(pin(ws), None);
            assert_eq!(profile(ws, &id)[SSH_KEY], "first");
            ws.close_editor(w, cx);
            ws.edit_profile(Some(id.clone()), true, w, cx);
            assert_eq!(pin(ws), None);
            accept(ws, "", "ssh");
            ws.clear_editor_pin(cx);
            assert_eq!(pin(ws), Some("second"));
            ws.close_editor(w, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[SSH_KEY], "first");
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn rdp_clear_rejects_a_certificate_changed_since_open(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "rdp", w, cx);
            ws.editor.as_mut().unwrap().change(RDP_KEY, "".into());
            ws.store
                .save_profile(Some(&id), json!({"rdpFingerprint":"replacement"}))
                .unwrap();
            ws.submit_editor(false, cx);
            assert!(matches!(ws.editor.as_ref().unwrap().feedback, Some(Err(_))));
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)[RDP_KEY], "replacement");
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn set_name_does_not_overwrite_a_key_saved_by_the_worker_during_edit(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let id = open(ws, "ssh", w, cx);
            ws.store
                .runtime
                .block_on(
                    fileterm_lib::services::profile_ops::update_trusted_host_fingerprint(
                        &ws.store.app,
                        &id,
                        "new-on-disk",
                        "::1",
                        22,
                    ),
                )
                .unwrap();
            ws.editor.as_mut().unwrap().change("name", "Renamed".into());
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert_eq!(profile(ws, &id)["name"], "Renamed");
            assert_eq!(profile(ws, &id)[SSH_KEY], "new-on-disk");
            ws.editor
                .as_mut()
                .unwrap()
                .change("host", "different.example".into());
            ws.submit_editor(false, cx);
            ws.store.reload().unwrap();
            assert!(profile(ws, &id)[SSH_KEY].is_null());
        })
    });
    std::fs::remove_dir_all(dir).unwrap();
}
