use super::rdp_mode;
use crate::{Workspace, visual::open_workspace};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size, test::TestWindowExt};
use serde_json::json;

const PIN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn setup(
    cx: &mut TestAppContext,
    standard: bool,
) -> (
    Entity<Workspace>,
    &mut VisualTestContext,
    std::path::PathBuf,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(860.), px(680.)));
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.store.profiles.push(json!({
                "id":"rdp-fixture","type":"rdp","host":"rdp.example","port":3389,
                "name":"RDP","username":"operator","rdpDomain":"LAB","desktopClipboard":true,
                "rdpStandardSecurity":standard,"rdpFingerprint":PIN
            }));
            ws.edit_profile(Some("rdp-fixture".to_owned()), false, w, cx);
        });
        w.render_frame(cx);
        w.click("editor-section-advanced", cx);
    });
    cx.run_until_parked();
    (view, cx, root)
}

fn choose(cx: &mut VisualTestContext, index: usize) {
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("editor-select-rdpMode", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("dropdown-option", index), cx);
    });
    cx.run_until_parked();
}

#[test]
fn mode_precedence_distinguishes_missing_tls_from_false() {
    for (form, mode) in [
        (json!({}), "auto"),
        (json!({"rdpPromptForLogin":true}), "auto"),
        (json!({"rdpTlsOnly":false,"rdpPromptForLogin":true}), "nla"),
        (json!({"rdpTlsOnly":true}), "tls"),
        (
            json!({"rdpTlsOnly":true,"rdpPromptForLogin":true}),
            "tls-prompt",
        ),
        (
            json!({"rdpStandardSecurity":true,"rdpTlsOnly":true,"rdpPromptForLogin":true}),
            "standard",
        ),
    ] {
        assert_eq!(rdp_mode(&form), mode);
    }
}

#[gpui_kit::test]
fn pin_disables_standard_until_cleared_and_general_tracks_the_mode(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx, false);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("rdp-pin").label(), Some(PIN));
        w.find("rdp-standard-conflict");
        w.find("rdp-clear-hint");
        assert!(w.try_find("rdp-trust-hint").is_none());
    });
    choose(cx, 4);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            rdp_mode(&view.read(cx).editor.as_ref().unwrap().form),
            "auto"
        );
        if w.try_find(("dropdown-option", 4usize)).is_some() {
            w.press("escape", cx);
        }
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("forget-fingerprint", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let ws = view.read(cx);
        assert_eq!(ws.editor.as_ref().unwrap().form["rdpFingerprint"], "");
        assert_eq!(ws.store.profiles.last().unwrap()["rdpFingerprint"], PIN);
        assert!(w.try_find("rdp-standard-conflict").is_none());
        assert!(w.try_find("forget-fingerprint").is_none());
        w.find("rdp-trust-hint");
    });
    choose(cx, 4);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            rdp_mode(&view.read(cx).editor.as_ref().unwrap().form),
            "standard"
        );
        w.find("rdp-standard-hint");
        assert!(w.try_find("rdp-trust-hint").is_none());
        w.click("editor-section-general", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        for key in [
            "editor-input-password",
            "editor-input-username",
            "editor-input-rdpDomain",
            "desktopClipboard",
        ] {
            assert!(w.try_find(key).is_none(), "{key}");
        }
        w.click("editor-section-advanced", cx);
    });
    cx.run_until_parked();
    for (i, mode) in [(1, "nla"), (2, "tls"), (0, "auto"), (3, "tls-prompt")] {
        choose(cx, i);
        cx.update(|w, cx| {
            w.render_frame(cx);
            let form = &view.read(cx).editor.as_ref().unwrap().form;
            assert_eq!(rdp_mode(form), mode);
            w.find("rdp-trust-hint");
            assert!(w.try_find("rdp-standard-hint").is_none());
        });
    }
    cx.update(|w, cx| w.click("editor-section-general", cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("editor-input-username");
        w.find("editor-input-rdpDomain");
        w.find("editor-input-password");
        w.find("desktopClipboard");
        let form = &view.read(cx).editor.as_ref().unwrap().form;
        assert_eq!(form["username"], "operator");
        assert_eq!(form["rdpDomain"], "LAB");
        assert_eq!(form["desktopClipboard"], true);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn keyboard_skips_pinned_standard_on_both_edges(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx, false);
    for (keys, expected) in [
        ("up enter", "tls-prompt"),
        ("end down enter", "auto"),
        ("end enter", "tls-prompt"),
        ("home escape", "tls-prompt"),
    ] {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("editor-select-rdpMode", cx);
            w.render_frame(cx);
            w.render_frame(cx);
        });
        cx.simulate_keystrokes(keys);
        cx.update(|w, cx| {
            w.render_frame(cx);
            let ws = view.read(cx);
            let editor = ws.editor.as_ref().unwrap();
            assert_eq!(rdp_mode(&editor.form), expected, "{keys}");
            assert_eq!(editor.pin(&ws.store.profiles), Some(PIN));
            assert!(w.try_find(("dropdown-option", 4usize)).is_none());
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn legacy_conflict_shows_both_hints_and_retains_pin_until_clear(cx: &mut TestAppContext) {
    let (view, cx, root) = setup(cx, true);
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("rdp-standard-hint");
        w.find("rdp-standard-conflict");
        assert_eq!(w.find("rdp-pin").label(), Some(PIN));
        w.click("forget-fingerprint", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("rdp-standard-hint");
        assert!(w.try_find("rdp-standard-conflict").is_none());
        assert!(w.try_find("rdp-pin").is_none());
        assert!(w.try_find("rdp-trust-hint").is_none());
        assert_eq!(
            view.read(cx).store.profiles.last().unwrap()["rdpFingerprint"],
            PIN
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}
