use crate::{Page, visual::open_workspace};
use gpui_kit::{px, size, test::TestWindowExt};

fn reveal_actions(cx: &mut gpui_kit::VisualTestContext, row: &'static str) {
    cx.update(|w, cx| {
        w.hover(row, cx);
        w.render_frame(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(150));
    cx.update(|w, cx| w.render_frame(cx));
}

#[gpui_kit::test]
fn nested_row_controls_do_not_open_parent_menus_or_toggle_expansion(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Commands, cx);
            let data: serde_json::Value =
                serde_json::from_str(include_str!("../../visual/manager_regions.json")).unwrap();
            ws.commands.folders = data["commandFolders"].as_array().unwrap().clone();
            ws.commands.templates = data["commandTemplates"].as_array().unwrap().clone();
            cx.notify();
        });
        w.render_frame(cx);
        w.double_click("row-ops", cx);
        w.render_frame(cx);
        w.find("row-restart");
        w.press("space", cx);
        w.render_frame(cx);
        w.find("row-restart");
        for expanded in [false, true] {
            for down in [true, false] {
                crate::visual::key_phase(w, cx, "enter", down);
                assert_eq!(w.try_find("row-restart").is_some(), expanded, "down={down}");
            }
        }
    });
    reveal_actions(cx, "row-restart");
    cx.update(|w, cx| {
        assert!(w.try_find("restart-复制命令").is_none());
        let edit = w.find("restart-编辑").bounds();
        let delete = w.find("restart-删除").bounds();
        assert_eq!(edit.size, size(px(28.), px(28.)));
        assert_eq!(delete.left() - edit.right(), px(4.));
        w.right_click("restart-编辑", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("popup-menu").is_none());
        assert!(view.read(cx).commands.controls.expanded.contains("ops"));
    });
    reveal_actions(cx, "row-ops");
    cx.update(|w, cx| {
        w.click("ops-重命名", cx);
        w.render_frame(cx);
        w.find("manager-folder-editor");
        w.find("ops-删除");
        w.find("row-restart");
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("manager-folder-editor").is_none());
        w.find("row-restart");
        w.click("row-restart", cx);
        w.render_frame(cx);
        assert!(view.read(cx).forms.is_empty());
        w.focus_next(cx);
        w.render_frame(cx);
        crate::visual::key_phase(w, cx, "enter", true);
        assert!(view.read(cx).forms.is_empty(), "nested button owns Enter");
        crate::visual::key_phase(w, cx, "enter", false);
        assert_eq!(view.read(cx).forms[0].kind, "command-form");
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn command_row_opens_on_press(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Commands, cx);
            ws.commands.templates =
                vec![serde_json::json!({"id":"sample", "name":"Sample", "command":"echo hello"})];
            cx.notify();
        });
        w.render_frame(cx);
        w.click("row-sample", cx);
        w.render_frame(cx);
        assert!(view.read(cx).forms.is_empty());
        crate::visual::key_phase(w, cx, "enter", true);
        assert_eq!(view.read(cx).forms[0].kind, "command-form");
        crate::visual::key_phase(w, cx, "enter", false);
        assert_eq!(view.read(cx).forms.len(), 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn editing_lock_keeps_connection_buttons_in_place(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    for (zh, scale) in [(true, 1.), (false, 1.25), (true, 1.5), (false, 2.)] {
        cx.simulate_scale_factor_change(scale);
        cx.simulate_resize(size(px(1280.), px(820.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = zh;
                ws.navigate(Page::Connections, cx);
                // Measure the edit lock at rest. The page entrance translates the
                // entire card using wall time, independently of the hover clock.
                ws.entrance = Default::default();
                let samples: serde_json::Value =
                    serde_json::from_str(include_str!("../../visual/manager_regions.json"))
                        .unwrap();
                ws.store.profiles = samples["profiles"].as_array().unwrap().clone();
                ws.store.folders = samples["folders"].as_array().unwrap().clone();
                ws.manager.enter_folder("operations".into());
                ws.editor_opening = false;
                cx.notify();
            });
            w.render_frame(cx);
        });
        reveal_actions(cx, "row-production");
        cx.update(|w, cx| {
            let edit = if zh {
                "production-编辑"
            } else {
                "production-Edit"
            };
            let delete = if zh {
                "production-删除"
            } else {
                "production-Delete"
            };
            let connect = if zh {
                "production-连接"
            } else {
                "production-Connect"
            };
            let before = w.find(edit).bounds();
            assert!((before.size.width - px(22.)).abs() < px(1.));
            assert!((before.size.height - px(28.)).abs() < px(1.));
            assert!(
                w.find(connect).bounds().right() < before.left()
                    && before.right() < w.find(delete).bounds().left()
            );
            view.update(cx, |ws, cx| {
                ws.editor_opening = true;
                cx.notify()
            });
            w.render_frame(cx);
            assert_eq!(w.find(edit).bounds(), before);
            assert_eq!(w.find(edit).disabled(), Some(true));
            assert_ne!(w.find(delete).disabled(), Some(true));
            w.click(edit, cx);
            assert!(view.read(cx).editor.is_none());
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn drag_out_of_folder_and_back_restores_parent_and_group(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            // Drag between stationary row centers, outside the page entrance animation.
            ws.entrance = Default::default();
        });
        let store = &view.read(cx).store;
        let folder = store.folders[0]["id"].as_str().unwrap().to_owned();
        let item = store
            .profiles
            .iter()
            .find(|p| p["parentId"] == folder)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let row = gpui_kit::SharedString::from(format!("row-{item}"));
        let target = gpui_kit::SharedString::from(format!("row-{folder}"));
        w.render_frame(cx);
        w.click(target.clone(), cx);
        w.drag_to(row.clone(), "nav-", cx);
        w.render_frame(cx);
        assert!(
            view.read(cx)
                .store
                .profiles
                .iter()
                .any(|p| p["id"] == item && p["parentId"].is_null())
        );
        w.click(target.clone(), cx);
        w.drag_to(row, target, cx);
        w.render_frame(cx);
        let ws = view.read(cx);
        assert!(ws.manager.expanded.contains(&folder));
        assert!(
            ws.store
                .profiles
                .iter()
                .any(|p| p["id"] == item && p["parentId"] == folder && p["group"] == "开发环境")
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn drop_boundaries_include_the_middle_half_of_a_folder() {
    use super::{Placement::*, drag::placement};
    for (folder, y, expected) in [
        (true, 8., Before),
        (true, 9., Inside),
        (true, 27., Inside),
        (true, 28., After),
        (false, 17., Before),
        (false, 18., After),
    ] {
        assert!(placement(folder, px(y), px(36.)) == expected);
    }
}

#[gpui_kit::test]
fn folder_click_stops_exactly_at_the_pointer_drag_threshold(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            ws.entrance = Default::default();
        });
        let folder = view.read(cx).store.folders[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        w.render_frame(cx);
        let center = w.find(format!("row-{folder}")).bounds().center();
        w.drag(center, center + gpui_kit::point(px(3.), px(3.)), cx);
        assert!(view.read(cx).manager.expanded.contains(&folder));
        w.drag(center, center + gpui_kit::point(px(3.), px(4.)), cx);
        assert!(view.read(cx).manager.expanded.contains(&folder));
        w.click(format!("row-{folder}"), cx);
        assert!(!view.read(cx).manager.expanded.contains(&folder));
    });
    std::fs::remove_dir_all(root).unwrap();
}
