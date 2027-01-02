use super::{Page, RowAction};
use crate::visual::{open_workspace, run_until};
use gpui_kit::{component::WindowExt, test::TestWindowExt};
use std::time::Duration;

#[gpui_kit::test]
fn command_menu_and_row_only_offer_edit_and_delete(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Commands, cx);
            ws.commands.templates = vec![serde_json::json!({
                "id": "example",
                "type": "command-template",
                "command": "ls",
                "name": "Files"
            })];
        });
        w.render_frame(cx);
        w.find("example-编辑");
        w.find("example-删除");
        assert!(w.try_find("example-复制命令").is_none());
        w.right_click("row-example", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let menu = w.within("popup-menu");
        let edit = menu.find_by_label("编辑").bounds();
        let delete = menu.find_by_label("删除").bounds();
        assert!(edit.bottom() < delete.top());
        assert!(menu.try_find_by_label("复制命令").is_none());
        w.click_at(
            "popup-menu",
            delete.center() - w.find("popup-menu").bounds().origin,
            cx,
        );
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(!w.has_active_dialog(cx));
        assert_eq!(view.read(cx).commands.templates.len(), 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn stale_confirmation_stays_open_until_canceled(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.navigate(Page::Connections, cx);
            let id = ws.store.folders[0]["id"].as_str().unwrap().to_owned();
            ws.row_action(Page::Connections, RowAction::Delete, &id, w, cx);
            ws.store.folders[0]["name"] = "renamed".into();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| w.click("ok", cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.find("manager-delete-error");
        assert_eq!(view.read(cx).store.folders[0]["name"], "renamed");
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn deleting_folder_locks_both_buttons_and_promotes_children(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    let (folder, child) = cx.update(|w, cx| {
        view.update(cx, |ws, cx| ws.navigate(Page::Connections, cx));
        w.render_frame(cx);
        let store = &view.read(cx).store;
        let folder = store.folders[0]["id"].as_str().unwrap().to_owned();
        let child = store
            .profiles
            .iter()
            .find(|v| v["parentId"] == folder)
            .unwrap()["id"]
            .clone();
        let row = format!("row-{folder}");
        w.hover(row, cx);
        w.render_frame(cx);
        (folder, child)
    });
    cx.executor().advance_clock(Duration::from_millis(180));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(format!("{folder}-删除"), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let before = w.find("ok").bounds();
        w.click("ok", cx);
        w.render_frame(cx);
        assert_eq!(w.find("ok").bounds(), before);
        for button in ["cancel", "ok"] {
            assert_eq!(w.find(button).disabled(), Some(true));
        }
        w.press("escape", cx);
        assert!(w.has_active_dialog(cx));
    });
    run_until(&view, cx, Duration::from_secs(5), |w, cx| {
        !w.has_active_dialog(cx)
    });
    cx.update(|_, cx| {
        let store = &view.read(cx).store;
        assert!(store.folders.iter().all(|v| v["id"] != folder));
        assert!(
            store
                .profiles
                .iter()
                .any(|v| v["id"] == child && v["parentId"].is_null())
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn folder_actions_keep_search_until_sidebar_target_is_filtered_out(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let page = Page::Connections;
            ws.navigate(page, cx);
            let id = ws.store.folders[0]["id"].as_str().unwrap().to_owned();
            let search = ws.manager.search.clone();
            search.update(cx, |input, cx| input.set_value("开发", w, cx));
            ws.edit_folder(page, "", w, cx);
            assert_eq!(search.read(cx).value().as_ref(), "开发");
            ws.manager.editing = None;
            ws.begin_folder_edit(page, &id, true, w, cx);
            assert_eq!(search.read(cx).value().as_ref(), "开发");
            ws.manager.editing = None;
            search.update(cx, |input, cx| input.set_value("hidden", w, cx));
            ws.begin_folder_edit(page, &id, true, w, cx);
            assert!(search.read(cx).value().is_empty());
            assert_eq!(ws.manager.editing.as_deref(), Some(id.as_str()));
        });
        w.render_frame(cx);
        w.find("manager-folder-editor");
    });
    std::fs::remove_dir_all(root).unwrap();
}
