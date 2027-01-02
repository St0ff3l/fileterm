use super::fields::{Form, row};
use crate::{
    icon, tr,
    ui::{PanelButton as _, text, unit},
};
use gpui_kit::{
    Div, FontWeight, TestSupportExt,
    component::{
        Disableable,
        button::{ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::*,
};

impl Form<'_, '_> {
    pub(super) fn trust_card(&self, body: Div) -> Div {
        let e = self.editor;
        if e.pin_clearing || e.editing_id().is_none() {
            return body;
        }
        let Some(pin) = e.pin(self.profiles).map(str::to_owned) else {
            return body;
        };
        let p = self.palette;
        let title = tr(self.zh, "已保存主机身份", "Saved host identity");
        let label = tr(self.zh, "重新验证", "Verify again");
        let hint = tr(
            self.zh,
            "下次连接时将再次核验主机公钥指纹。仅当服务器重装、更换密钥或你确认身份变化时使用。",
            "The host key will be verified again on the next connection. Use this only after a server rebuild, key rotation, or a confirmed identity change.",
        );
        let revision = e.revision.clone();
        let action = p
            .action_button("verify-host-again")
            .custom(
                ButtonCustomVariant::new(self.cx)
                    .foreground(p.text)
                    .hover(p.hover)
                    .active(p.active),
            )
            .border_1()
            .border_color(p.border)
            .child(icon("material-restart_alt", 15., p.text))
            .regular_label(label)
            // The later .flat-button rule supplies 20px horizontal padding and an 8px gap.
            .min_w(unit(112.))
            .flex_none()
            .disabled(e.busy())
            .on_click(self.cx.listener(move |ws, _, _, cx| {
                if !ws.store.locked
                    && ws.editor.as_ref().is_some_and(|e| {
                        !e.busy()
                            && e.revision == revision
                            && e.pin(&ws.store.profiles) == Some(pin.as_str())
                    })
                {
                    ws.clear_editor_pin(cx);
                }
            }));
        let copy = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(unit(3.))
            .child(
                div()
                    .text_size(text(13.))
                    .line_height(text(19.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(self.hint(hint).whitespace_normal());
        let mut top = row()
            .gap(unit(12.))
            .child(icon("material-fingerprint", 20., p.faint))
            .child(copy);
        let mut card = div()
            .id("saved-host-card")
            .test_support()
            .flex()
            .flex_col()
            .flex_none()
            .gap(unit(12.))
            .min_w_0()
            .py(unit(12.))
            .px(unit(14.))
            .border_1()
            .border_color(p.border)
            .rounded(unit(10.))
            .bg(p.card);
        if self.window.viewport_size().width <= unit(680.) {
            card = card
                .child(top)
                .child(div().flex().ml(unit(32.)).child(action));
        } else {
            top = top.child(action);
            card = card.child(top);
        }
        body.child(card)
    }
}

#[cfg(test)]
mod tests;
