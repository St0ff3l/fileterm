use super::{Form, group, rdp_mode, tr, unit};
use crate::ui::{self, PanelButton as _, select::select, text};
use gpui_kit::{
    Div, FontWeight, Role, TestSupportExt,
    component::{Disableable, button::ButtonVariants},
    div,
    prelude::*,
    px,
};
use serde_json::Value;

fn modes(zh: bool) -> Vec<(Value, String)> {
    [
        ("auto", tr(zh, "自动（NLA / TLS）", "Auto (NLA / TLS)")),
        ("nla", "NLA (CredSSP)"),
        ("tls", "TLS"),
        (
            "tls-prompt",
            tr(zh, "TLS（显示远端登录窗口）", "TLS (show remote sign-in)"),
        ),
        (
            "standard",
            tr(zh, "传统 RDP（远端登录）", "Standard RDP (remote sign-in)"),
        ),
    ]
    .into_iter()
    .map(|(mode, label)| (mode.into(), label.into()))
    .collect()
}

impl Form<'_, '_> {
    pub(super) fn rdp_security(&self) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let mode = rdp_mode(&self.editor.form);
        let pin = self.editor.pin(self.profiles);
        let title = tr(zh, "安全模式", "Security mode");
        let revision = self.editor.revision.clone();
        let picker = select(
            "editor-select-rdpMode",
            mode.into(),
            modes(zh),
            p,
            self.cx,
            move |ws, value, _, cx| {
                if ws.store.locked {
                    return;
                }
                if let Some(editor) = &mut ws.editor
                    && editor.revision == revision
                    && editor.form["type"] == "rdp"
                    && !editor.busy()
                    && (value != "standard" || editor.pin(&ws.store.profiles).is_none())
                {
                    editor.change("rdpMode", value);
                    cx.notify();
                }
            },
        )
        .aria_label(title)
        .unavailable(if pin.is_some() {
            vec!["standard".into()]
        } else {
            Vec::new()
        })
        .disabled(self.editor.busy());
        let cjk = zh && cfg!(target_os = "macos");
        let half_legend = text(if cjk { 10. } else { 8. }).to_pixels(self.window.rem_size());
        // The fieldset gap includes half the following legend. Snap the
        // combined space once to avoid losing two partial pixels at 125%.
        let scale = self.window.scale_factor();
        let snap = |v| px((f32::from(v) * scale).round() / scale);
        let section = |title| {
            group(p, title)
                .mt_0()
                .pt(unit(10.) + half_legend)
                .px(unit(11.))
                .gap_0()
        };
        let hint = |id: &'static str, title: &'static str| {
            self.hint(title)
                .min_w_0()
                .whitespace_normal()
                .ml(unit(24.))
                .mt(unit(6.))
                .mb(text(12.))
                .line_height(text(19.2))
                .id(id)
                .test_support()
                .role(Role::Status)
                .aria_label(title)
        };
        let security = section(title)
            .child(picker)
            .when(mode == "standard", |d| {
                d.child(hint("rdp-standard-hint", super::rdp_standard_hint(zh)))
            })
            .when(pin.is_some(), |d| {
                let conflict = tr(
                    zh,
                    "已固定 TLS 证书的连接无法使用传统 RDP。请为旧服务器单独新建连接。",
                    "A pinned TLS certificate prevents Standard RDP. Create a separate connection for the legacy server.",
                );
                d.child(hint("rdp-standard-conflict", conflict))
            });
        let page = div()
            .flex()
            .flex_col()
            .pt(snap(half_legend))
            .gap(snap(unit(10.) + half_legend))
            .min_w_0()
            .child(security);
        // Also handle legacy data with both flags set: the user must still be
        // able to inspect the pin and opt into re-verification.
        if mode == "standard" && pin.is_none() {
            return page;
        }
        let certificate = section(tr(zh, "服务器证书", "Server certificate"));
        let Some(pin) = pin else {
            return page
                .child(certificate.child(hint("rdp-trust-hint", super::rdp_trust_hint(zh))));
        };
        let revision = self.editor.revision.clone();
        let expected = pin.to_owned();
        let clear = p
            .action_button("forget-fingerprint")
            .secondary()
            .regular_label(tr(zh, "重新验证", "Verify again"))
            .border_1()
            .border_color(p.secondary_border())
            .disabled(self.editor.busy())
            .on_click(self.cx.listener(move |ws, _, _, cx| {
                if ws.store.locked {
                    return;
                }
                if let Some(editor) = &mut ws.editor
                    && editor.revision == revision
                    && editor.form["type"] == "rdp"
                    && !editor.busy()
                    && editor.pin(&ws.store.profiles) == Some(expected.as_str())
                {
                    editor.change("rdpFingerprint", "".into());
                    cx.notify();
                }
            }));
        let fingerprint = div()
            .id("rdp-pin")
            .test_support()
            .aria_label(pin.to_owned())
            .min_w_0()
            .whitespace_normal()
            .text_color(p.text)
            .font(ui::mono(self.cx))
            .font_weight(FontWeight::BOLD)
            .text_size(text(13.))
            .line_height(text(20.))
            .child(pin.to_owned());
        let verification = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .min_w_0()
            .px(unit(10.))
            .py(unit(8.))
            .rounded(unit(4.))
            .bg(p.input)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_color(p.faint)
                    .text_size(text(12.))
                    .line_height(text(if cjk { 17. } else { 16. }))
                    .child(tr(
                        zh,
                        "证书 SHA-256 指纹",
                        "Certificate SHA-256 fingerprint",
                    )),
            )
            .child(fingerprint);
        let save_hint = tr(
            zh,
            "保存此更改后，下次连接将重新验证服务器证书。",
            "Save this change to verify the server certificate again the next time you connect.",
        );
        page.child(
            certificate
                .child(verification)
                .child(hint("rdp-clear-hint", save_hint))
                .child(div().flex().child(clear)),
        )
    }
}
