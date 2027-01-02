use super::{text, tr, unit};
use crate::{Palette, ui};
use gpui_kit::{App, Div, FontWeight, TestSupportExt, div, prelude::*};
use serde_json::Value;

pub(super) use crate::ui::confirm::group;

pub(super) fn general(
    request: &Value,
    description: String,
    caption: String,
    p: Palette,
    zh: bool,
    cx: &App,
) -> Div {
    let row = || {
        div()
            .flex()
            .flex_none()
            .min_w_0()
            .rounded(unit(4.))
            .px(unit(10.))
            .py(unit(8.))
            .border_1()
            .border_color(p.border)
            .bg(p.input)
            .whitespace_normal()
    };
    let meta = |label, value: String| {
        row()
            .flex_wrap()
            .gap(unit(10.))
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(ui::text(12.))
                    .text_color(p.faint)
                    .child(label),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .font(ui::mono(cx))
                    .text_size(ui::text(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value),
            )
    };
    let mfa = request["kind"] == "keyboard-interactive";
    let mut section = group(p, tr(zh, "常规", "General"))
        .when(request["kind"] == "credentials", |d| {
            d.px(unit(17.)).pb(unit(11.))
        })
        .when(mfa || request["kind"] == "key-passphrase", |d| {
            d.gap(unit(12.))
        });
    let notes = if mfa {
        [text(request, "name"), text(request, "instructions")]
    } else {
        [description.as_str(), ""]
    };
    for note in notes.into_iter().filter(|s| !s.is_empty()) {
        section = section.child(
            div()
                .when(request["kind"] == "credentials", |d| d.mt(unit(3.)))
                .text_size(ui::text(12.))
                .line_height(ui::text(18.))
                .text_color(p.muted)
                .whitespace_normal()
                .child(note.to_owned()),
        );
    }
    section = section.child(meta(
        tr(zh, "认证连接", "Authentication connection"),
        caption,
    ));
    if request["kind"] == "key-passphrase" {
        return section.child(meta(
            tr(zh, "密钥", "Key"),
            text(request, "keyName").to_owned(),
        ));
    }
    section = section.child(meta(
        tr(zh, "主机", "Host"),
        format!("{}:{}", text(request, "host"), request["port"]),
    ));
    if mfa && let Some(round) = request["round"].as_u64() {
        section = section.child(
            row()
                .id("challenge-round")
                .text_size(ui::text(12.))
                .text_color(p.faint)
                .child(format!("{} {round}", tr(zh, "验证轮次", "Challenge round")))
                .test_support(),
        );
    }
    section
}

pub(crate) fn field(label: &str, login: bool, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .min_w_0()
        .gap(unit(6.))
        .child(
            div()
                .flex()
                .items_center()
                .font_weight(FontWeight::MEDIUM)
                .when(login, |d| {
                    d.min_h(unit(22.))
                        .text_color(p.muted)
                        .line_height(ui::text(15.6))
                })
                .child(if login {
                    format!("{label}:")
                } else {
                    label.to_owned()
                }),
        )
}

#[cfg(test)]
#[gpui_kit::test]
fn narrow_challenge_keeps_actions_visible(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{px, size, test::TestWindowExt};
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(400.), px(480.)));
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            ws.request_interaction(
                serde_json::json!({
                    "requestId":"challenge-layout","kind":"keyboard-interactive",
                    "name":"Verification","instructions":"Enter both answers. ".repeat(8),
                    "round":2,"host":"example.test","port":22,
                    "prompts":[{"prompt":"One","echo":true},{"prompt":"Two","echo":false}]
                }),
                w,
                cx,
            );
        });
        ws.update(cx, |ws, cx| {
            assert!(ws.interactions.front().unwrap().awaiting_input(cx));
            ws.answer_interaction("challenge-layout", super::Decision::Submit, w, cx);
            let item = ws.interactions.front().unwrap();
            assert!(!item.busy && item.error.is_none());
            item.fields[1]
                .1
                .update(cx, |input, cx| input.set_value("sample", w, cx));
            assert!(!item.awaiting_input(cx));
        });
        w.render_frame(cx);
        let card = w.find("interaction-card").bounds();
        assert!(card.size.width <= px(368.) && card.size.height <= px(432.));
        let submit = w.find("继续连接").bounds();
        assert!(submit.bottom() <= card.bottom() && submit.right() <= card.right());
        assert!(w.find("challenge-round").bounds().top() > w.find("常规").bounds().bottom());
        ws.update(cx, |ws, cx| {
            ws.interactions.front_mut().unwrap().request["round"] = Value::Null;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("challenge-round").is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}
