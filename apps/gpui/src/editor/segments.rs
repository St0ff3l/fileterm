use super::{
    fields::{Form, field, row},
    indicator::Indicator,
    protocol,
};
use crate::ui::unit;
use crate::{icon, tr};
use gpui_kit::{
    Div, FontWeight,
    component::{
        Disableable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::*,
};

impl Form<'_, '_> {
    pub(super) fn choice_size(&self) -> f32 {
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
        let control = crate::ui::segmented::Segments {
            neutral: false,
            key: "target-indicator",
            selected: index,
            titles: options.map(|(_, title)| title),
            font: self.choice_size(),
            palette: p,
            disabled: [self.editor.testing; 3],
        };
        let title = tr(self.zh, "连接对象", "Connection target");
        field(title).child(control.control(
            title,
            [
                "editor-target-server",
                "editor-target-network-device",
                "editor-target-auto",
            ],
            if self.zh { 264. } else { 295. },
            self.cx,
            move |view, i, cx| {
                if let Some(editor) = &mut view.editor {
                    editor.change("deviceMode", options[i].0.into());
                    cx.notify();
                }
            },
        ))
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
            .mx(unit(-2.))
            .bg(p.bg)
            .rounded(unit(4.))
            .border_1()
            .border_color(p.border)
            .p(unit(3.))
            .gap(unit(4.));
        for (i, (value, title, symbol)) in protocols.into_iter().enumerate() {
            let selected = i == index;
            let color = if selected { p.text } else { p.muted };
            let label = div()
                .flex()
                .items_center()
                .gap(unit(6.))
                .text_size(crate::ui::text(self.choice_size()))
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
                    .h(unit(28.))
                    .px(unit(4.))
                    .rounded(unit(2.))
                    .child(label)
                    .accessibility_label(title)
                    .aria_selected(selected)
                    .disabled(self.editor.testing)
                    .on_click(self.cx.listener(move |view, _, _, cx| {
                        if let Some(editor) = &mut view.editor
                            && !selected
                        {
                            editor.change("protocol", value.into());
                            view.watch_endpoints(cx);
                            cx.notify();
                        }
                    })),
            );
        }
        tabs
    }
}
