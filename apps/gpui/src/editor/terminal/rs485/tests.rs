use crate::{Workspace, visual::open_workspace};
use gpui_kit::{
    Entity, ScrollDelta, TestAppContext, VisualTestContext, point, px, size, test::TestWindowExt,
};

fn setup(
    cx: &mut TestAppContext,
) -> (
    Entity<Workspace>,
    &mut VisualTestContext,
    std::path::PathBuf,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.zh = true;
            ws.edit_profile(None, false, w, cx);
            let editor = ws.editor.as_mut().unwrap();
            editor.change("protocol", "serial".into());
            editor.change("devicePath", "fixture-port".into());
        });
        w.render_frame(cx);
        w.scroll(
            "editor-input-devicePath",
            ScrollDelta::Pixels(point(px(0.), px(-280.))),
            cx,
        );
    });
    cx.run_until_parked();
    (view, cx, root)
}

fn choose(cx: &mut VisualTestContext, id: &'static str, index: usize) {
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(id, cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("dropdown-option", index), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        if w.try_find(("dropdown-option", index)).is_some() {
            w.press("escape", cx);
        }
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn serial_grid_honors_bit_count_and_keeps_unsupported_parity_visible(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx);
    cx.update(|w, cx| {
        w.render_frame(cx);
        for (left, right) in [
            ("editor-input-baudRate", "editor-select-dataBits"),
            ("editor-select-stopBits", "editor-select-parity"),
            ("editor-select-flowControl", "editor-select-rs485Mode"),
        ] {
            let a = w.find(left).bounds();
            let b = w.find(right).bounds();
            assert!(
                (a.size.width - b.size.width).abs() <= px(1.),
                "{left} {a:?} {b:?}"
            );
            assert!((a.center().y - b.center().y).abs() <= px(1.));
            assert!((b.left() - a.right() - px(94.)).abs() <= px(1.));
        }
        w.find("serial-parity-hint");
        w.find("serial-rs485-hint");
        assert!(w.try_find("rs485RtsOnSend").is_none());
    });
    choose(cx, "editor-select-stopBits", 1);
    choose(cx, "editor-select-parity", 1);
    choose(cx, "editor-select-dataBits", 2);
    choose(cx, "editor-select-parity", 3);
    cx.update(|_, cx| {
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["stopBits"], 2);
        assert_eq!(form["dataBits"], 7);
        assert_eq!(form["parity"], "mark");
    });
    choose(cx, "editor-select-dataBits", 3);
    cx.update(|w, cx| {
        w.render_frame(cx);
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["parity"], "mark");
        assert_eq!(
            w.try_find("serial-parity-error").is_some(),
            cfg!(target_os = "macos")
        );
    });
    choose(cx, "editor-select-parity", 4);
    cx.update(|_, cx| {
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(
            form["parity"],
            if cfg!(target_os = "macos") {
                "mark"
            } else {
                "space"
            }
        );
    });
    choose(cx, "editor-select-parity", 2);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).editor.as_ref().unwrap().form["parity"],
            "even"
        );
        assert!(w.try_find("serial-parity-error").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn half_duplex_reacts_to_flow_without_losing_delays_or_rts(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx);
    choose(cx, "editor-select-flowControl", 1);
    choose(cx, "editor-select-rs485Mode", 1);
    cx.update(|_, cx| {
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["flowControl"], "hardware");
        assert_eq!(form["rs485Mode"], "none");
    });
    choose(cx, "editor-select-flowControl", 2);
    choose(cx, "editor-select-rs485Mode", 1);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("serial-software-hint");
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(
            form["rs485Mode"],
            if cfg!(windows) { "none" } else { "half-duplex" }
        );
        view.update(cx, |ws, cx| {
            let editor = ws.editor.as_mut().unwrap();
            // A profile synced from another machine can have this mode on Windows.
            if cfg!(windows) {
                editor.change("rs485Mode", "half-duplex".into());
            }
            editor.change("rs485DelayRtsAfterSendMs", 20.into());
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.try_find("serial-rs485-error").is_some(), cfg!(windows));
        let before = w.find("editor-input-rs485DelayRtsBeforeSendMs").bounds();
        let after = w.find("editor-input-rs485DelayRtsAfterSendMs").bounds();
        let rts = w.find("rs485RtsOnSend").bounds();
        let hint = w.find("serial-terminal-hint").bounds();
        assert_eq!(before.left(), after.left());
        assert!(hint.right() < after.left() && after.top() > before.bottom());
        assert!((before.center().y - rts.center().y).abs() <= px(1.));
        w.click("rs485RtsOnSend", cx);
    });
    choose(cx, "editor-select-flowControl", 1);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("serial-software-hint").is_none());
        assert_eq!(
            w.find("serial-rs485-error").label(),
            Some("RS-485 半双工不能与硬件流控同时启用。")
        );
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["rs485Mode"], "half-duplex");
        assert_eq!(form["rs485RtsOnSend"], false);
    });
    choose(cx, "editor-select-rs485Mode", 0);
    cx.update(|w, cx| {
        w.render_frame(cx);
        for key in [
            "rs485RtsOnSend",
            "serial-terminal-hint",
            "serial-rs485-error",
            "editor-input-rs485DelayRtsAfterSendMs",
        ] {
            assert!(w.try_find(key).is_none(), "{key}");
        }
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["rs485DelayRtsAfterSendMs"], 20);
        assert_eq!(form["rs485RtsOnSend"], false);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn localized_half_duplex_grid_stays_in_two_columns(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx);
    for scale in [1., 1.25, 1.5, 2.] {
        for width in [660., 860.] {
            for zh in [true, false] {
                cx.simulate_scale_factor_change(scale);
                cx.simulate_resize(size(px(width), px(680.)));
                cx.update(|w, cx| {
                    view.update(cx, |ws, cx| {
                        ws.zh = zh;
                        let editor = ws.editor.as_mut().unwrap();
                        editor.change("rs485Mode", "half-duplex".into());
                        editor.change("flowControl", "software".into());
                        cx.notify();
                    });
                    w.render_frame(cx);
                    let selector = w.find("editor-select-rs485Mode").bounds();
                    let delay = w.find("editor-input-rs485DelayRtsAfterSendMs").bounds();
                    let hint = w.find("serial-terminal-hint");
                    let software = w.find("serial-software-hint");
                    let flow = w.find("editor-select-flowControl").bounds();
                    assert!(hint.label().unwrap().starts_with(if zh {
                        "仅在服务器"
                    } else {
                        "Sent only"
                    }));
                    assert!(software.bounds().top() > flow.bottom());
                    assert!(software.bounds().bottom() < delay.top());
                    assert!(hint.bounds().right() < delay.left());
                    assert!((selector.left() - delay.left()).abs() <= px(1.));
                    assert!((selector.right() - delay.right()).abs() <= px(1.));
                    assert!(delay.right() < px(width));
                });
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
