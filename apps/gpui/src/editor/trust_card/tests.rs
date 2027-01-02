use gpui_kit::{ScrollDelta, TestAppContext, point, px, size, test::TestWindowExt};
use serde_json::json;

#[gpui_kit::test]
fn editing_ssh_can_reset_identity_without_saving_or_reopening_the_form(cx: &mut TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    let id=cx.update(|w,cx|{
        let id=view.update(cx,|ws,cx|{
            let id=ws.store.save_profile(None,json!({"type":"ssh","name":"Example","host":"host.example","username":"deploy","port":22,"remotePath":".","group":"Example","trustedHostFingerprint":"fixture-only"})).unwrap();
            ws.edit_profile(Some(id.clone()),false,w,cx);
            id
        });
        w.render_frame(cx);
        w.scroll("editor-input-host",ScrollDelta::Pixels(point(px(0.),px(-1800.))),cx);
        w.click("verify-host-again",cx);
        let editor=view.read(cx).editor.as_ref().unwrap();
        assert!(editor.pin_clearing && !editor.testing);
        w.render_frame(cx);
        assert!(w.try_find("verify-host-again").is_none());
        w.click("editor-cancel",cx);
        assert!(view.read(cx).editor.is_some());
        id
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("saved-host-card").is_none());
        view.update(cx, |ws, cx| {
            let e = ws.editor.as_ref().unwrap();
            assert!(!e.busy() && e.pin(&ws.store.profiles).is_none());
            ws.close_editor(w, cx);
            ws.store.reload().unwrap();
            ws.edit_profile(Some(id), false, w, cx);
        });
        w.render_frame(cx);
        assert!(w.try_find("saved-host-card").is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui_kit::test]
fn revalidation_card_flows_below_copy_at_680_and_never_appears_on_create(cx: &mut TestAppContext) {
    let (view, cx, dir) = crate::visual::open_workspace(cx);
    cx.update(|w,cx|{
        view.update(cx,|ws,cx|{
            ws.store.profiles.push(json!({"id":"test","type":"sftp","host":"host.example","port":22,"name":"Test","trustedHostFingerprint":"fixture"}));
            ws.edit_profile(Some("test".into()),false,w,cx);
        });
    });
    for (scale, width, zh) in [
        (1., 680., true),
        (1.25, 681., false),
        (1.5, 660., false),
        (2., 860., true),
    ] {
        cx.simulate_scale_factor_change(scale);
        cx.simulate_resize(size(px(width), px(680.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = zh;
                cx.notify();
            });
            w.render_frame(cx);
            let card = w.find("saved-host-card").bounds();
            let button = w.find("verify-host-again").bounds();
            assert!(button.left() > card.left() && button.right() < card.right());
            assert!(button.top() > card.top() && button.bottom() < card.bottom());
            assert_eq!(button.left() < card.center().x, width <= 680.);
            assert!(button.size.width >= px(111.));
        });
    }
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.close_editor(w, cx);
            ws.edit_profile(None, false, w, cx);
            ws.editor.as_mut().unwrap().form["trustedHostFingerprint"] = "fixture".into();
        });
        w.render_frame(cx);
        assert!(w.try_find("saved-host-card").is_none());
    });
    std::fs::remove_dir_all(dir).unwrap();
}
