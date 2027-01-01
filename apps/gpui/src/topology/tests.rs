use super::model::KEY;
use crate::{Page, visual::open_workspace};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

#[gpui_kit::test]
fn selected_facts_reveal_only_the_hovered_endpoint_and_reset_on_lock(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx| {
        w.activate_window();
        view.update(cx,|ws,cx| {
            ws.set_preference(json!({"workspaceMode":"server-management","maskConnectionAddresses":true}),w,cx);
            ws.store.profiles=vec![
                json!({"id":"a","type":"ssh","name":"A","host":"alpha.test","port":22,"tags":["demo"],"note":"first"}),
                json!({"id":"b","type":"serial","name":"B","devicePath":"COM1","baudRate":9600})
            ];
            ws.navigate(Page::Topology,cx);
            let mut board=ws.topology.board.clone();
            board.add("a",1.);
            board.add("b",1.);
            assert!(ws.save_board(board,cx));
            ws.select_topology_node("a".into(),w,cx);
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        for id in [
            "topology-profile-status",
            "topology-tags",
            "topology-note",
            "topology-fact-port",
        ] {
            assert!(w.try_find(id).is_some(), "{id}");
        }
        assert_eq!(w.find("topology-host").label(), Some("••••••••"));
        w.hover("topology-host", cx);
        w.render_frame(cx);
        assert_eq!(w.find("topology-host").label(), Some("alpha.test"));
        w.hover("topology-node-b", cx);
        w.render_frame(cx);
        assert_eq!(w.find("topology-host").label(), Some("••••••••"));
        w.hover("topology-host", cx);
        w.render_frame(cx);
        view.update(cx, |ws, cx| {
            ws.store.locked = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("topology-host").is_none());
        view.update(cx, |ws, cx| {
            ws.store.locked = false;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("topology-host").label(), Some("••••••••"));
        w.click("topology-node-b", cx);
        w.render_frame(cx);
        assert!(w.try_find("topology-host").is_none());
        assert!(w.try_find("topology-fact-baud").is_some());
        assert!(w.try_find("topology-fact-device").is_some());
    });
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn topology_persists_without_overwriting_external_updates(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            ws.store.profiles = vec![json!({"id":"a","name":"Server A","type":"ssh"})];
            ws.navigate(Page::Topology, cx);
            ws.topology.candidate = "a".into();
        });
        w.render_frame(cx);
        w.click("topology-add", cx);
        w.render_frame(cx);
        assert_eq!(w.find("topology-node-a").selected(), Some(true));
        view.update(cx, |ws, cx| {
            ws.topology
                .memo
                .update(cx, |input, cx| input.set_value("audit", w, cx));
        });
        w.render_frame(cx);
        assert_eq!(
            w.find("topology-save").bounds().size.height,
            gpui_kit::px(32.)
        );
        w.click("topology-save", cx);
        view.update(cx, |ws, cx| {
            ws.topology
                .label
                .update(cx, |s, cx| s.replace_all("Alias", w, cx));
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).topology.board.nodes[0]["label"], "Alias");
        w.click("topology-restore-label", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(view.read(cx).topology.board.nodes[0].get("label").is_none());
        view.update(cx, |ws, cx| {
            ws.topology.loaded = false;
            ws.topology.board.nodes.clear();
            ws.load_topology(cx);
            assert_eq!(ws.topology.board.nodes[0]["memo"], "audit");
            let other = r#"{"nodes":[],"links":[]}"#;
            app_set_ui_state_item(ws.store.app.clone(), KEY.into(), other.into()).unwrap();
            ws.update_node("a", |n| n["memo"] = json!("lost"), cx);
            assert!(ws.topology.save_failed && ws.error.is_none());
            assert_eq!(ws.topology.board.nodes[0]["memo"], "audit");
            assert_eq!(
                app_get_ui_state_item(ws.store.app.clone(), KEY.into())
                    .unwrap()
                    .as_deref(),
                Some(other)
            );
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn host_and_topology_context_menus_separate_profile_deletion_from_node_removal(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::component::WindowExt;
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1522.), gpui_kit::px(920.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            ws.store.profiles = vec![
                json!({"id":"a","type":"ssh","name":"A","host":"alpha.test","port":22}),
                json!({"id":"b","type":"ssh","name":"B","host":"beta.test","port":22}),
            ];
            ws.navigate(Page::Overview, cx);
        });
        w.render_frame(cx);
        w.click("dashboard-list", cx);
        w.render_frame(cx);
        w.right_click("dashboard-b", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let zh = view.read(cx).zh;
        assert_eq!(w.find("dashboard-b").selected(), Some(true));
        let menu = w.within("popup-menu");
        assert!(
            menu.try_find_by_label(crate::tr(zh, "删除连接", "Delete connection"))
                .is_some()
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "移除节点", "Remove node"))
                .is_none()
        );
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Topology, cx);
            let mut board = ws.topology.board.clone();
            board.add("a", 1.);
            board.add("b", 1.);
            assert!(ws.save_board(board, cx));
            ws.select_topology_node("b".into(), w, cx);
        });
        w.render_frame(cx);
        w.right_click("topology-node-a", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("topology-node-a").selected(), Some(true));
        let zh = view.read(cx).zh;
        let menu = w.within("popup-menu");
        assert!(
            menu.try_find_by_label(crate::tr(zh, "移除节点", "Remove node"))
                .is_some()
        );
        assert!(
            menu.try_find_by_label(crate::tr(zh, "删除连接", "Delete connection"))
                .is_none()
        );
        w.press("end", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        view.update(cx, |ws, cx| {
            ws.store.profiles[1]["jumpProfileIds"] = json!(["a"]);
            ws.refresh_routes(cx);
            assert!(!ws.topology_removable("a"));
        });
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(view.read(cx).topology.board.nodes.len(), 2);
        assert_eq!(view.read(cx).store.profiles.len(), 2);
        assert!(view.read(cx).topology.focus["a"].is_focused(w));
        view.update(cx, |ws, cx| {
            ws.apply_routes(ws.topology.revision, None, cx);
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("topology-proxy-error").is_some());
        w.click("topology-routes", cx);
        w.render_frame(cx);
        assert!(w.try_find("topology-proxy-error").is_none());
        view.update(cx, |ws, cx| ws.select_topology_node("a".into(), w, cx));
        w.render_frame(cx);
        w.click("topology-routes", cx);
        w.render_frame(cx);
        assert!(view.read(cx).topology.selected.is_empty());
        assert!(w.try_find("topology-proxy-error").is_some());
    });
    cx.run_until_parked();
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn canvas_keys_resize_cancel_zoom_and_pointer_up_use_drag_origin(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::{point, px};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            ws.store.profiles = vec![json!({"id":"a","name":"Alpha","type":"ssh"})];
            ws.navigate(Page::Topology, cx);
            let mut board = ws.topology.board.clone();
            assert!(board.add("a", 1.));
            assert!(ws.save_board(board, cx));
        });
        w.render_frame(cx);
        w.click("topology-node-a", cx);
        w.render_frame(cx);
        w.press("right", cx);
        assert_eq!(view.read(cx).topology.board.nodes[0]["x"], json!(32.));
        w.press("escape", cx);
        assert!(view.read(cx).topology.selected.is_empty());
        w.render_frame(cx);
        w.click("topology-resize", cx);
        w.press("left", cx);
        assert_eq!(view.read(cx).topology.details_width, 276.);
        w.render_frame(cx);
        w.press("end", cx);
        assert!(view.read(cx).topology.details_width > 276.);
        w.render_frame(cx);
        w.press("home", cx);
        assert_eq!(view.read(cx).topology.details_width, 264.);
        w.render_frame(cx);
        w.click("zoom-fit", cx);
        assert!((0.35..=2.5).contains(&view.read(cx).topology.zoom));
        view.update(cx, |ws, cx| {
            ws.select_topology_node("a".into(), w, cx);
            let t = &mut ws.topology;
            let start = point(px(10.), px(10.));
            let drag = || super::Drag {
                id: "a".into(),
                start,
                offset: point(px(0.), px(0.)),
                origin: (32., 20.),
                zoom: 2.,
                preview: None,
            };
            t.zoom = 1.;
            t.scroll.set_offset(point(px(0.), px(0.)));
            t.drag = Some(drag());
            assert!(!t.preview_move(point(px(15.), px(10.)), 500.));
            assert!(t.preview_move(point(px(16.), px(10.)), 500.));
            assert_eq!(t.drag.as_ref().unwrap().preview, Some((35., 20.)));
            t.cancel_gestures();
            ws.finish_drag(point(px(100.), px(60.)), 500., cx);
            assert_eq!(ws.topology.board.nodes[0]["x"], json!(32.));
            ws.topology.drag = Some(drag());
            ws.topology.scroll.set_offset(point(px(-10.), px(0.)));
            ws.finish_drag(point(px(100.), px(-70.)), 500., cx);
            assert_eq!(ws.topology.board.nodes[0]["x"], json!(82.));
            assert_eq!(ws.topology.board.nodes[0]["y"], json!(0.));
            assert!(ws.topology.drag.is_none());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn configured_routes_are_read_only_and_manual_links_pin_their_endpoints(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx|view.update(cx,|ws,cx|{
        ws.store.profiles=vec![
            json!({"id":"a","name":"A","type":"ssh","proxy":{"type":"http","host":"p.example.test","port":8000}}),
            json!({"id":"b","name":"B","type":"ssh","jumpProfileIds":["a"]})
        ];
        ws.page=Page::Topology;
        ws.load_topology(cx);
        assert!(!ws.topology_removable("a"));
        assert!(!ws.topology_removable("b"));
        let proxy=ws.topology.routes.names.keys().next().unwrap().clone();
        assert!(!ws.topology_removable(&proxy));
        ws.select_topology_node("a".into(),w,cx);
        ws.topology.target=proxy;
        assert!(ws.topology.manual_link().is_none());
        ws.topology.target="b".into();
        let mut board=ws.topology.manual_link().unwrap();
        board.node_mut("b").unwrap()["label"]=json!("  Alias ");
        board.links[0]["direction"]=json!("reverse");
        assert!(ws.save_board(board,cx));
        assert_eq!(ws.topology.related("a").len(),2);
        assert_eq!(ws.endpoints_label(&ws.topology.board.links[0]),"A ← Alias");
        ws.topology.show_routes=false;
        assert_eq!(ws.topology.related("a").len(),1);
        assert!(ws.topology_removable("b"));
        assert!(ws.topology.manual_link().is_none());
        ws.topology.show_routes=true;
        let proxy=ws.topology.routes.names.keys().next().unwrap().clone();
        ws.store.preferences["maskConnectionAddresses"]=json!(true);
        ws.select_topology_node(proxy,w,cx);
        cx.notify();
    }));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("topology-proxy-facts").is_some());
        assert_eq!(w.find("proxy-endpoint").label(), Some("••••••••"));
        assert!(w.try_find("topology-fact-username").is_none());
        assert!(w.try_find("topology-link-target").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn changing_node_role_preserves_profile_fields_and_rejects_stale_selection(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let p = ws
                .store
                .profiles
                .iter()
                .find(|p| p["type"] == "ssh")
                .unwrap()
                .clone();
            let id = p["id"].as_str().unwrap();
            ws.page = Page::Topology;
            ws.load_topology(cx);
            let mut board = ws.topology.board.clone();
            assert!(board.add(id, 1.));
            assert!(ws.save_board(board, cx));
            ws.select_topology_node(id.into(), w, cx);
            ws.topology_role(id, json!("database"), cx);
            let changed = ws.store.profiles.iter().find(|p| p["id"] == id).unwrap();
            for k in [
                "host",
                "name",
                "port",
                "username",
                "group",
                "type",
                "remotePath",
            ] {
                assert_eq!(changed[k], p[k]);
            }
            assert_eq!(changed["deviceRole"], "database");
            ws.topology.select(String::new(), w, cx);
            ws.topology_role(id, json!("server"), cx);
            assert_eq!(ws.topology.board.nodes[0]["role"], "database");
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn invalid_v2_never_falls_back_or_overwrites_and_legacy_conflicts_are_guarded(
    cx: &mut gpui_kit::TestAppContext,
) {
    use super::model::{Board, LEGACY};
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let app = ws.store.app.clone();
            let old =
                json!({"nodes":[{"id":"a","row":1,"column":0}],"links":[],"custom":17}).to_string();
            let malformed =
                json!({"nodes":[{"id":"a","x":0,"y":0,"services":[{"port":0}]}],"links":[]})
                    .to_string();
            app_set_ui_state_item(app.clone(), LEGACY.into(), old.clone()).unwrap();
            app_set_ui_state_item(app.clone(), KEY.into(), malformed.clone()).unwrap();
            ws.load_topology(cx);
            assert!(!ws.topology.loaded);
            assert!(!ws.save_board(Board::default(), cx));
            assert_eq!(
                app_get_ui_state_item(app.clone(), KEY.into()).unwrap(),
                Some(malformed)
            );
            fileterm_lib::commands::app_remove_ui_state_item(app.clone(), KEY.into()).unwrap();
            ws.load_topology(cx);
            assert!(ws.topology.loaded);
            assert_eq!(ws.topology.board.nodes[0]["x"], 20.);
            app_set_ui_state_item(
                app.clone(),
                LEGACY.into(),
                json!({"nodes":[],"links":[]}).to_string(),
            )
            .unwrap();
            assert!(!ws.save_board(Board::default(), cx));
            assert!(
                app_get_ui_state_item(app.clone(), KEY.into())
                    .unwrap()
                    .is_none()
            );
            app_set_ui_state_item(app.clone(), LEGACY.into(), old.clone()).unwrap();
            ws.update_node("a", |n| n["memo"] = "updated".into(), cx);
            let saved = app_get_ui_state_item(app.clone(), KEY.into())
                .unwrap()
                .unwrap();
            let data: serde_json::Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(data["custom"], 17);
            assert_eq!(data["nodes"][0]["memo"], "updated");
            assert_eq!(
                app_get_ui_state_item(app, LEGACY.into()).unwrap(),
                Some(old)
            );
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn link_details_save_together_and_preserve_extra_fields(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.set_preference(json!({"workspaceMode":"server-management"}),w,cx);
            ws.store.profiles=vec![json!({"id":"a","name":"Alpha","type":"ssh"}),json!({"id":"b","name":"Beta","type":"ssh"})];
            ws.navigate(Page::Topology,cx);
            let mut board=ws.topology.board.clone();
            assert!(board.add("a",1.));
            assert!(board.add("b",1.));
            board.nodes[1]["x"]=json!(360);
            board.links.push(json!({"from":"a","to":"b","kind":"dependency","direction":"both","name":"old","custom":42}));
            assert!(ws.save_board(board,cx));
        });
        w.render_frame(cx);
        w.click(("topology-edge",0usize),cx);
        w.render_frame(cx);
        assert_eq!(w.find(("topology-edge",0usize)).selected(),Some(true));
        view.update(cx,|ws,cx|{
            let t=&mut ws.topology;
            t.link_name.update(cx,|s,cx|s.replace_all("  new  ",w,cx));
            t.link_draft.as_mut().unwrap()["kind"]=json!("traffic");
            assert_eq!(t.board.links[0]["kind"],"dependency");
            cx.notify();
        });
        w.render_frame(cx);
        w.click("topology-save-link",cx);
        let link=&view.read(cx).topology.board.links[0];
        assert_eq!(link["name"],"new");
        assert_eq!(link["kind"],"traffic");
        assert_eq!(link["custom"],42);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn removal_retries_storage_conflict_and_preserves_the_link_picker(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::component::WindowExt;
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles = vec![
                json!({"id":"a","type":"ssh","name":"A"}),
                json!({"id":"b","type":"ssh","name":"B"}),
            ];
            ws.page = Page::Topology;
            ws.load_topology(cx);
            let mut board = ws.topology.board.clone();
            board.add("a", 1.);
            board.add("b", 1.);
            assert!(ws.save_board(board, cx));
            ws.select_topology_node("a".into(), w, cx);
            ws.topology.target = "b".into();
            let board = ws.topology.manual_link().unwrap();
            assert!(ws.save_board(board, cx));
            ws.confirm_topology_removal(true, w, cx);
            app_set_ui_state_item(ws.store.app.clone(), KEY.into(), "changed".into()).unwrap();
        });
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        let ws = view.read(cx);
        assert_eq!(ws.topology.board.links.len(), 1);
        assert!(ws.topology.save_failed && ws.error.is_none());
        app_set_ui_state_item(
            ws.store.app.clone(),
            KEY.into(),
            ws.topology.stored.clone().unwrap(),
        )
        .unwrap();
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        view.update(cx, |ws, cx| {
            assert!(ws.topology.board.links.is_empty());
            assert!(!ws.topology.save_failed);
            assert_eq!(ws.topology.target, "b");
            ws.confirm_topology_removal(false, w, cx);
        });
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert!(view.read(cx).topology_removable("a"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders topology removal dialogs with Metal"]
fn mac_topology_removal_previews() {
    use crate::visual::region_previews::render_regions;
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    render_regions(Some(|app, view, dir| {
        let main = app.update(|cx| view.read(cx).main_window);
        app.simulate_window_scale_factor_change(main, 1.25);
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../visual/server_regions.json")).unwrap();
        app.update_window(main, |_, w, cx| {
            cx.set_reduce_motion(true);
            w.resize(gpui_kit::size(gpui_kit::px(1280.), gpui_kit::px(792.)));
            view.update(cx, |ws, cx| {
                ws.store.preferences["workspaceMode"] = "server-management".into();
                ws.store.profiles = data["profiles"].as_array().unwrap().clone();
                ws.navigate(Page::Topology, cx);
                ws.preview_board(&data["board"], cx);
                ws.topology.select(String::new(), w, cx);
                ws.apply_routes(ws.topology.revision, None, cx);
            });
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(std::time::Duration::from_millis(500));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("topology-proxy-error").is_some());
            let img = w.render_to_image().unwrap();
            image::imageops::crop_imm(&img, 0, 45, 1600, 945)
                .to_image()
                .save(dir.join("server-topology-proxy-error.png"))
                .unwrap();
            view.update(cx, |ws, cx| {
                ws.apply_routes(ws.topology.revision, Some(Vec::new()), cx);
                ws.select_topology_node("host0".into(), w, cx);
            });
        })
        .unwrap();
        for (link, name) in [
            (false, "server-topology-node-remove"),
            (true, "server-topology-link-remove"),
        ] {
            app.update_window(main, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    if link {
                        ws.topology.select_link(0, w, cx);
                    }
                    ws.confirm_topology_removal(link, w, cx);
                });
                w.render_frame(cx);
            })
            .unwrap();
            app.advance_clock(std::time::Duration::from_millis(500));
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                assert!(w.has_active_dialog(cx));
                w.render_frame(cx);
                let shot = |name: &str, w: &mut gpui_kit::Window| {
                    let img = w.render_to_image().unwrap();
                    assert_eq!(img.dimensions(), (1600, 990));
                    image::imageops::crop_imm(&img, 0, 45, 1600, 945)
                        .to_image()
                        .save(dir.join(format!("{name}.png")))
                        .unwrap();
                };
                shot(name, w);
                if link {
                    let app = view.read(cx).store.app.clone();
                    app_set_ui_state_item(app, KEY.into(), "changed".into()).unwrap();
                    w.click("ok", cx);
                    w.render_frame(cx);
                    assert!(w.has_active_dialog(cx));
                    assert!(view.read(cx).topology.save_failed && view.read(cx).error.is_none());
                    shot("server-topology-link-failed", w);
                }
                w.press("escape", cx);
            })
            .unwrap();
            app.advance_clock(std::time::Duration::from_millis(500));
            app.run_until_parked();
        }
    }));
}

#[gpui_kit::test]
fn proxy_refresh_retains_display_routes_until_a_current_success(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|_,cx|view.update(cx,|ws,cx|{
        ws.store.profiles=vec![json!({"id":"a","type":"ssh","proxyProfileId":"edge"})];
        ws.page=Page::Topology;
        ws.load_topology(cx);
        let revision=ws.topology.revision;
        let proxy=json!({"id":"edge","host":"proxy.invalid","port":9000,"type":"http","password":"fixture"});
        ws.apply_routes(revision,Some(vec![proxy]),cx);
        assert!(ws.topology.routes.ids.contains("a"));
        assert!(ws.topology.route_proxies[0].get("password").is_none());
        ws.apply_routes(revision,None,cx);
        assert!(ws.topology.proxy_failed && ws.topology.routes.ids.contains("a"));
        ws.apply_routes(revision-1,Some(vec![]),cx);
        assert!(ws.topology.proxy_failed && ws.topology.routes.ids.contains("a"));
        ws.apply_routes(revision,Some(vec![]),cx);
        assert!(!ws.topology.proxy_failed && ws.topology.routes.ids.is_empty());
    }));
    std::fs::remove_dir_all(root).unwrap();
}
