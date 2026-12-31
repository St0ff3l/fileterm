use super::{
    fields::{Form, field},
    protocol,
};
use crate::{tr, ui::unit};
use gpui_kit::{Div, Stateful, prelude::*};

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

    pub(super) fn protocol_buttons(&self) -> Stateful<Div> {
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
        crate::ui::segmented::Segments {
            neutral: true,
            key: "protocol-indicator",
            selected: index,
            titles: protocols.map(|(_, title, _)| title),
            font: self.choice_size(),
            palette: p,
            disabled: [self.editor.testing; 5],
        }
        .layout_control(
            tr(self.zh, "协议", "Protocol"),
            [
                "editor-protocol-ssh",
                "editor-protocol-rdp",
                "editor-protocol-vnc",
                "editor-protocol-telnet",
                "editor-protocol-ssh-config",
            ],
            (
                None,
                28.,
                3.,
                4.,
                crate::ui::segmented::SegmentShape::Control,
            ),
            Some(protocols.map(|(_, _, symbol)| symbol)),
            self.cx,
            move |view, i, cx| {
                if let Some(editor) = &mut view.editor
                    && !editor.testing
                {
                    editor.change("protocol", protocols[i].0.into());
                    view.watch_endpoints(cx);
                    cx.notify();
                }
            },
        )
        .w_auto()
        .mx(unit(-2.))
    }
}
