use super::model::KEY;
use crate::{Page, visual::open_workspace};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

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
            assert!(ws.error.is_some());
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
