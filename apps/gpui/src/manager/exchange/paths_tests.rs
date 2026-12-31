use super::WorkspaceState;
use crate::{
    Page, Workspace,
    visual::{open_workspace, run_until},
};
use gpui_kit::{Entity, VisualTestContext, component::WindowExt, test::TestWindowExt};
use std::{fs, time::Duration};

fn wait_for_exchange(view: &Entity<Workspace>, cx: &mut VisualTestContext) {
    run_until(view, cx, Duration::from_secs(5), |_, cx| {
        !view.read(cx).manager.exchanging
    });
}

#[gpui_kit::test]
fn import_drawer_selects_many_files_or_one_folder_and_cancels_cleanly(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| view.update(cx, |ws, cx| ws.navigate(Page::Connections, cx)));
    for (label, folder, response) in [
        ("导入连接", false, None),
        ("导入文件夹", true, None),
        ("导入连接", false, Some(vec![])),
    ] {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("manager-actions", cx);
            w.click(label, cx);
            assert!(!view.read(cx).manager.drawer);
            assert!(view.read(cx).manager.exchanging);
        });
        cx.simulate_path_prompt_response(|options| {
            assert_eq!(options.files, !folder);
            assert_eq!(options.multiple, !folder);
            assert_eq!(options.directories, folder);
            response
        });
        wait_for_exchange(&view, cx);
        cx.update(|w, cx| {
            assert!(!w.has_active_dialog(cx));
            let ws = view.read(cx);
            assert!(ws.error.is_none());
            assert!(
                ws.store
                    .app
                    .state::<WorkspaceState>()
                    .connection_import_plans
                    .blocking_read()
                    .is_empty()
            );
        });
    }
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn malformed_file_reports_read_scope_and_respects_mask(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let file = root.join("bad.json");
    fs::write(&file, b"{").unwrap();
    for (zh, masked) in [(true, false), (true, true), (false, false)] {
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Connections, cx);
                ws.zh = zh;
                ws.store.preferences["maskConnectionAddresses"] = masked.into();
                ws.import_connections(false, w, cx);
            })
        });
        cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
        wait_for_exchange(&view, cx);
        cx.update(|w, cx| {
            let error = view.read(cx).error.as_deref().unwrap();
            if masked {
                assert_eq!(error, "读取连接配置失败");
            } else if zh {
                assert!(error.starts_with("读取连接配置失败：连接 JSON 无效"));
            } else {
                assert!(
                    error.starts_with(
                        "Read connection configuration failed: Invalid connection JSON:"
                    )
                );
            }
            assert!(!w.has_active_dialog(cx));
        });
    }
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn export_needs_confirmation_then_saves_one_bundle_without_replacing_it(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    let file = root.join("fileterm-connections.fileterm.json");
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Connections, cx));
        w.render_frame(cx);
        w.click("manager-actions", cx);
        w.click("导出连接", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path());
    for response in [None, Some(file.clone())] {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("manager-actions", cx);
            w.click("导出连接", cx);
            w.render_frame(cx);
        });
        // The confirmation must first receive the dialog host's deferred focus.
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
        });
        cx.run_until_parked();
        assert!(cx.did_prompt_for_new_path());
        let canceled = response.is_none();
        cx.simulate_new_path_selection(|_| response);
        wait_for_exchange(&view, cx);
        assert_eq!(file.exists(), !canceled);
        cx.update(|_, cx| assert!(view.read(cx).error.is_none()));
    }
    let bundle: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(bundle["schemaVersion"], 2);
    assert_eq!(bundle["containsSecrets"], true);
    assert!(bundle["generatedAt"].is_string());
    assert_eq!(bundle["profiles"].as_array().unwrap().len(), 3);
    fs::write(&file, b"keep").unwrap();
    cx.update(|w, cx| view.update(cx, |ws, cx| ws.choose_export_path(w, cx)));
    cx.simulate_new_path_selection(|_| Some(file.clone()));
    wait_for_exchange(&view, cx);
    assert_eq!(fs::read(&file).unwrap(), b"keep");
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .error
                .as_deref()
                .unwrap()
                .contains("文件已存在")
        )
    });
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn lock_while_export_snapshot_is_pending_prevents_plaintext_write(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    let file = root.join("pending.json");
    let lock = cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            ws.store.has_lock_password = true;
            ws.choose_export_path(w, cx);
            ws.store
                .app
                .state::<WorkspaceState>()
                .library_mutation
                .clone()
        })
    });
    let guard = lock.blocking_lock();
    cx.simulate_new_path_selection(|_| Some(file.clone()));
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(ws.manager.exchanging);
            ws.lock(w, cx);
            assert!(ws.store.locked);
        })
    });
    drop(guard);
    wait_for_exchange(&view, cx);
    assert!(!file.exists());
    cx.update(|_, cx| assert!(view.read(cx).error.is_none()));
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn files_and_nested_folder_create_only_a_preview(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let dir = root.join("import");
    let nested = dir.join("nested");
    fs::create_dir_all(&nested).unwrap();
    let ssh = nested.join("config");
    let json = dir.join("profiles.JSON");
    fs::write(
        &ssh,
        "Host sample\n HostName sample.example.test\n User demo\nHost *\n User default",
    )
    .unwrap();
    fs::write(
        &json,
        r#"{"type":"ssh","name":"Test","host":"test.example.test","port":22,"username":"demo"}"#,
    )
    .unwrap();
    fs::write(nested.join("unsupported.bin"), b"{").unwrap();
    fs::write(dir.join(".hidden.json"), b"{").unwrap();
    for (folder, paths) in [(true, vec![dir]), (false, vec![ssh, json])] {
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Connections, cx);
                ws.import_connections(folder, w, cx);
            })
        });
        cx.simulate_path_prompt_response(|_| Some(paths));
        wait_for_exchange(&view, cx);
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert_eq!(w.find("import-count").label(), Some("已选择 2 / 2 项"));
            assert_eq!(view.read(cx).store.profiles.len(), 3);
            w.click("cancel", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert_eq!(ws.store.profiles.len(), 3);
            assert!(
                ws.store
                    .app
                    .state::<WorkspaceState>()
                    .connection_import_plans
                    .blocking_read()
                    .is_empty()
            );
        });
    }
    fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn closing_manager_while_choosing_a_file_clears_busy_without_opening_a_preview(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.open_manager_window(Page::Connections, w, cx)
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let child = view.read(cx).forms[0].handle.unwrap();
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                w.click("manager-actions", cx);
                w.click("导入连接", cx);
                assert!(view.read(cx).manager.exchanging);
                w.click("manager-close", cx);
            })
            .unwrap();
        assert!(!view.read(cx).manager_live(Page::Connections, child));
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec![root.join("no-file.json")]));
    wait_for_exchange(&view, cx);
    cx.update(|w, cx| {
        assert!(view.read(cx).error.is_none());
        assert!(!w.has_active_dialog(cx));
    });
    fs::remove_dir_all(root).unwrap();
}
