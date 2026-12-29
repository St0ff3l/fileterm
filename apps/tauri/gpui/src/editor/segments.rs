use super::{
    fields::{Form, field, row},
    indicator::Indicator,
    protocol,
};
use crate::{icon, tr};
use gpui_kit::{
    Div, FontWeight,
    component::{
        Disableable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::*,
    px,
};

impl Form<'_, '_> {
    fn choice_size(&self) -> f32 {
        if self.zh && !cfg!(target_os = "macos") {
            match self.window.scale_factor() {
                1.0 => 13.,
                1.5 => 12.5,
                _ => 12.,
            }
        } else {
            12.
        }
    }

    pub(super) fn target_buttons(&self) -> Div {
        let p = self.palette;
        let current = self.editor.form["deviceMode"].as_str().unwrap_or("server");
        let options = [
            ("server", tr(self.zh, "普通服务器", "Server")),
            ("network-device", tr(self.zh, "网络设备", "Network device")),
            ("auto", tr(self.zh, "自动识别", "Auto-detect")),
        ];
        let index = options
            .iter()
            .position(|(name, _)| *name == current)
            .unwrap_or(0);
        let mut choices = row()
            .relative()
            .child(Indicator::Target(index, p.accent, p.accent_hover))
            .w(px(if self.zh { 264. } else { 295. }))
            .max_w_full()
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .rounded(px(4.))
            .p(px(3.))
            .gap(px(2.));
        for (value, title) in options {
            let selected = current == value;
            let hover = if selected {
                gpui_kit::transparent_black()
            } else {
                p.section
            };
            let fg = if selected { p.on_accent } else { p.muted };
            let button = Button::new(format!("editor-target-{value}"))
                .custom(
                    ButtonCustomVariant::new(self.cx)
                        .foreground(fg)
                        .hover(hover)
                        .active(hover)
                        .hover_foreground(if selected { fg } else { p.text }),
                )
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px(px(2.))
                .rounded(px(2.))
                .child(
                    div()
                        .text_size(px(self.choice_size()))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .accessibility_label(title)
                .aria_selected(selected)
                .disabled(self.editor.testing)
                .on_click(self.cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = &mut view.editor
                        && !selected
                    {
                        editor.change("deviceMode", value.into());
                        cx.notify();
                    }
                }));
            choices = choices.child(button);
        }
        field(tr(self.zh, "连接对象", "Connection target")).child(choices)
    }

    pub(super) fn protocol_buttons(&self) -> Div {
        let p = self.palette;
        let kind = protocol(&self.editor.form);
        let protocols = [
            ("ssh", "SSH", "protocol-app-shield"),
            ("rdp", "RDP", "protocol-app-rdp"),
            ("vnc", "VNC", "protocol-app-vnc"),
            ("telnet", "Telnet", "protocol-app-terminal"),
            (
                "ssh-config",
                tr(self.zh, "其他", "Other"),
                "protocol-app-grid",
            ),
        ];
        let index = protocols
            .iter()
            .position(|(name, _, _)| *name == kind)
            .unwrap_or(4);
        let mut tabs = row()
            .relative()
            .child(Indicator::Protocol(index, p.section))
            .w_auto()
            .mx(px(-2.))
            .bg(p.bg)
            .rounded(px(4.))
            .border_1()
            .border_color(p.border)
            .p(px(3.))
            .gap(px(4.));
        for (i, (value, title, symbol)) in protocols.into_iter().enumerate() {
            let selected = i == index;
            let color = if selected { p.text } else { p.muted };
            let label = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(self.choice_size()))
                .font_weight(FontWeight::MEDIUM)
                .child(icon(symbol, 14., color))
                .child(title);
            tabs = tabs.child(
                Button::new(format!("editor-protocol-{value}"))
                    .custom(
                        ButtonCustomVariant::new(self.cx)
                            .foreground(color)
                            .hover_foreground(p.text),
                    )
                    .flex_1()
                    .min_w_0()
                    .h(px(28.))
                    .px(px(4.))
                    .rounded(px(2.))
                    .child(label)
                    .accessibility_label(title)
                    .aria_selected(selected)
                    .disabled(self.editor.testing)
                    .on_click(self.cx.listener(move |view, _, _, cx| {
                        if let Some(editor) = &mut view.editor
                            && !selected
                        {
                            editor.change("protocol", value.into());
                            cx.notify();
                        }
                    })),
            );
        }
        tabs
    }
}
