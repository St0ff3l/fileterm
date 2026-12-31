use super::{append_tags, group_names, suggestions};
use crate::visual::open_workspace;
use gpui_kit::{px, size, test::TestWindowExt};
use serde_json::json;

#[test]
fn group_and_tag_choices_include_the_full_library_and_current_form() {
    let folders = json!([{"name":" Bench "},{"name":"Prod"},{"name":"Bench"},{"name":" "}]);
    let profiles = json!([
        {"group":"默认","tags":[" Production ","prod","Production","staging",""]},
        {"group":"Bench","tags":["Profile","Proxy","prod","project","alpha","beta","c","d","e"]},
        {"group":"Unfiled"}
    ]);
    let profiles = profiles.as_array().unwrap();
    assert_eq!(
        group_names(
            false,
            folders.as_array().unwrap(),
            profiles,
            &json!({"group":" Old "})
        ),
        ["Default", "Bench", "Prod", "默认", "Unfiled", "Old"]
    );
    assert_eq!(
        group_names(true, &[], profiles, &json!({"group":"Bench"})),
        ["默认", "Bench", "Unfiled"]
    );
    assert_eq!(
        suggestions(profiles, &["prod".to_string()], " RO "),
        ["Production", "Profile", "project", "Proxy"]
    );
    assert_eq!(suggestions(profiles, &[], "").len(), 8);
    assert_eq!(
        append_tags(
            &json!([" prod ", "", "prod", "Prod"]),
            ",prod， Linux\nalpha\r\n Linux "
        ),
        json!(["prod", "Prod", "Linux", "alpha"])
    );
}

#[gpui_kit::test]
fn tag_suggestions_accept_by_key_or_mouse_and_escape_precedes_dialog_close(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    // GPUI emits InputEvent::Blur only for a previously active window.
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |ws, cx| {
            ws.store.profiles[0]["tags"] = json!(["Production", "Linux", "Proxmox", "Staging"]);
            ws.edit_profile(None, false, w, cx);
        });
        w.render_frame(cx);
        assert_eq!(w.find("editor-tags-shell").expanded(), Some(false));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.click("editor-tags-label", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("editor-tags-shell").expanded(), Some(true));
        assert_eq!(w.find(("editor-tag-option", 0usize)).label(), Some("Linux"));
        w.input("pro", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let shell = w.find("editor-tags-shell").bounds();
        let menu = w.find("editor-tag-suggestions").bounds();
        assert_eq!(shell.size.height, px(36.));
        assert_eq!(
            w.find("editor-tags-inset").bounds().left() - shell.left(),
            px(1.)
        );
        assert_eq!(menu.size.height, px(68.));
        assert_eq!(menu.left(), shell.left());
        assert_eq!(menu.right(), shell.right());
        assert_eq!(menu.top() - shell.bottom(), px(4.));
        assert_eq!(
            w.find(("editor-tag-option", 0usize)).label(),
            Some("Production")
        );
        assert_eq!(
            w.find(("editor-tag-option", 1usize)).label(),
            Some("Proxmox")
        );
        assert!(w.try_find(("editor-tag-option", 2usize)).is_none());
        w.press("up", cx);
        w.render_frame(cx);
        assert_eq!(w.find(("editor-tag-option", 1usize)).selected(), Some(true));
        w.press("down", cx);
        w.render_frame(cx);
        assert_eq!(w.find(("editor-tag-option", 0usize)).selected(), Some(true));
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["Production"])
        );
        assert_eq!(w.find(("editor-tag-option", 0usize)).label(), Some("Linux"));
        w.click(("editor-tag-option", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["Production", "Linux"])
        );
        w.press("backspace", cx);
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["Production"])
        );
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("editor-tag-suggestions").is_none());
        assert!(view.read(cx).editor.is_some());
        w.input("manual", cx);
        w.click("editor-input-name", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["Production", "manual"])
        );
        w.click("editor-remove-tag-0", cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["tags"],
            json!(["manual"])
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn taxonomy_breakpoint_and_wrapped_chips_keep_the_label_on_the_first_line(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.edit_profile(None, false, w, cx);
            ws.editor.as_mut().unwrap().form["tags"] = json!([
                "Production",
                "Linux",
                "Proxmox",
                "Staging",
                "Operations",
                "Network",
                "One",
                "Two"
            ]);
            cx.notify();
        });
    });
    for width in [860., 560., 561.] {
        cx.simulate_resize(size(px(width), px(800.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let group = w.find("editor-select-group").bounds();
            let role = w.find("editor-select-deviceRole").bounds();
            if width <= 560. {
                assert_eq!(group.left(), role.left());
                assert_eq!(role.top() - group.bottom(), px(10.));
            } else {
                assert_eq!(group.top(), role.top());
                assert!((group.size.width - role.size.width).abs() <= px(1.));
            }
            let shell = w.find("editor-tags-shell").bounds();
            let label = w.find("editor-tags-label").bounds();
            assert_eq!(label.top(), shell.top());
            assert_eq!(shell.left() - label.right(), px(6.));
            assert!(shell.size.height > px(36.));
            let chip = w.find(("editor-tag", 0usize)).bounds();
            assert_eq!(chip.size.height, px(24.));
            assert_eq!(
                w.find("editor-remove-tag-0").bounds().size,
                size(px(16.), px(16.))
            );
        });
    }
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.editor.as_mut().unwrap().testing = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("editor-remove-tag-0").is_none());
        assert!(w.try_find("editor-tag-suggestions").is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn group_dropdown_refreshes_after_snapshot_and_retains_the_selected_group(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, dir) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles = vec![json!({"group":"Legacy"})];
            ws.store.folders = vec![json!({"name":"Folder"})];
            ws.edit_profile(None, false, w, cx);
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles[0]["group"] = json!("Renamed");
            cx.notify();
        });
        w.render_frame(cx);
        w.click("editor-select-group", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("dropdown-option", 2usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["group"],
            "Renamed"
        );
        view.update(cx, |ws, cx| {
            ws.store.profiles.clear();
            ws.store.folders.clear();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("editor-select-group", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(("dropdown-option", 2usize)).is_none());
        assert!(
            w.within(("dropdown-option", 1usize))
                .try_find("dropdown-checked")
                .is_some()
        );
    });
    std::fs::remove_dir_all(dir).unwrap();
}
