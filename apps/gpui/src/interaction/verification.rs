use super::{text, tr, unit};
use crate::{Palette, ui};
use gpui_kit::{App, Div, FontWeight, TestSupportExt, div, prelude::*};
use serde_json::Value;

use super::layout::{general, group};

pub(super) fn body(
    request: &Value,
    description: String,
    caption: String,
    p: Palette,
    zh: bool,
    cx: &App,
) -> Div {
    let current = if request["protocol"] == "rdp" {
        tr(zh, "证书 SHA-256 指纹", "Certificate SHA-256 fingerprint")
    } else {
        tr(zh, "主机公钥指纹", "Host Key Fingerprint")
    };
    let known = text(request, "knownFingerprint");
    let row = || {
        div()
            .flex()
            .flex_none()
            .min_w_0()
            .rounded(unit(4.))
            .px(unit(10.))
            .py(unit(8.))
            .bg(p.input)
            .whitespace_normal()
    };
    let fingerprint = |id: &'static str, label, value: &str| {
        row()
            .flex_col()
            .gap(unit(8.))
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_size(ui::text(12.))
                    .text_color(p.faint)
                    .child(label),
            )
            .child(
                div()
                    .id(id)
                    .min_w_0()
                    .font(ui::mono(cx))
                    .line_height(ui::text(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value.to_owned())
                    .test_support(),
            )
    };
    div().flex().flex_col().w_full().gap(unit(18.)).p(unit(16.))
        .child(general(request, description, caption, p, zh,cx))
        .when(!known.is_empty(), |body| body.child(
            div().id("fingerprint-warning")
                .bg(p.danger.opacity(0.08))
                .border_1().border_color(p.danger.opacity(0.3))
                .rounded(unit(4.)).p(unit(14.))
                .text_size(ui::text(12.)).line_height(ui::text(19.))
                .text_color(p.danger).whitespace_normal().child(tr(
                zh, "检测到该主机保存过的指纹与当前返回值不一致，请谨慎确认。",
                "The saved fingerprint for this host does not match the current value. Please verify carefully.",
            )).test_support()))
        .child(group(p, current)
            .child(fingerprint("current-fingerprint", current, text(request,"fingerprint")))
            .when(!known.is_empty(), |g| g.child(fingerprint(
                "saved-fingerprint", tr(zh, "已保存指纹", "Saved Fingerprint"), known))))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{px, size, test::TestWindowExt};
    use serde_json::json;

    #[gpui_kit::test]
    fn narrow_verification_keeps_both_fingerprints_and_actions(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(400.), px(640.)));
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                ws.request_interaction(
                    json!({
                        "requestId":"verify", "kind":"host-verification", "protocol":"rdp",
                        "host":"example.test","port":3389, "fingerprint":"A".repeat(64),
                        "knownFingerprint":"B".repeat(64)
                    }),
                    w,
                    cx,
                );
            });
            w.render_frame(cx);
            let warning = w.find("fingerprint-warning").bounds();
            let current = w.find("current-fingerprint").bounds();
            let saved = w.find("saved-fingerprint").bounds();
            assert!(warning.bottom() <= current.top() && current.bottom() < saved.top());
            assert!(current.size.height >= px(36.) && saved.size.height >= px(36.));
            let accept = w.find("接受并保存").bounds();
            assert!(accept.bottom() <= w.viewport_size().height && accept.left() >= px(0.));
            assert_eq!(accept.size.height, px(32.));
            ws.update(cx, |ws, cx| {
                ws.zh = false;
                ws.store.preferences["uiFontScalePercent"] = 150.into();
                ws.refresh_palette(w, cx);
                ws.interactions.front_mut().unwrap().request["tabId"] = "temporary-ssh-test".into();
                cx.notify();
            });
            w.render_frame(cx);
            let legend = w.find("Certificate SHA-256 fingerprint").bounds();
            assert!(legend.bottom() < w.find("current-fingerprint").bounds().top());
            assert!(w.try_find("Accept and Save").is_none());
            let once = w.find("Accept Once").bounds();
            assert!(once.bottom() <= w.viewport_size().height && once.left() >= px(0.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
