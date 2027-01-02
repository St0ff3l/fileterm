use super::{FolderToggle, Node, Palette, column, columns, fixed, icon, summary, text, unit};
use gpui_kit::{AnyElement, App, Div, FontWeight, SharedString, div, prelude::*};

pub(super) fn type_label(p: Palette, kind: SharedString) -> Div {
    fixed(64.)
        .text_color(p.faint)
        .text_size(text(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(text(10.8))
        .child(kind)
}

// Only the visible, masked cells enter the drag image. Never clone a connection record.
pub(super) struct Cells {
    pub palette: Palette,
    pub name: SharedString,
    pub host: SharedString,
    pub folder: bool,
    expanded: bool,
    commands: bool,
    depth: usize,
    port: SharedString,
    user: SharedString,
    kind: SharedString,
    note: SharedString,
    command: Option<SharedString>,
    show_summary: bool,
}

impl Cells {
    pub fn new(
        node: Node,
        palette: Palette,
        commands: bool,
        depth: usize,
        expanded: bool,
        masked: bool,
    ) -> Self {
        let folder = node.folder();
        let kind = node.text("type");
        let serial = kind == "serial";
        let show_summary = serial || kind == "svn";
        let name = node.text("name").to_owned();
        let host = if folder || commands {
            "--".to_owned()
        } else if show_summary {
            summary(node.data, masked)
        } else if masked {
            "••••••".to_owned()
        } else {
            node.text("host").to_owned()
        };
        let port = if serial || folder {
            "--".into()
        } else {
            node.data["port"]
                .as_u64()
                .filter(|port| *port != 0)
                .map(|p| p.to_string())
                .unwrap_or_else(|| "--".into())
        };
        let user = if serial || folder {
            "--"
        } else if masked {
            "••••"
        } else {
            node.text("username")
        };
        let note_key = if commands { "description" } else { "note" };
        let note = if folder {
            "--"
        } else if node.text(note_key).is_empty() {
            "/"
        } else {
            node.text(note_key)
        };
        let command = (commands && !folder).then(|| {
            node.text("command")
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .into()
        });
        Self {
            palette,
            expanded,
            depth,
            folder,
            commands,
            name: name.into(),
            host: host.into(),
            port: port.into(),
            user: user.to_owned().into(),
            kind: kind.to_uppercase().into(),
            note: note.to_owned().into(),
            command,
            show_summary: show_summary && (serial || !masked),
        }
    }

    pub fn row(&self, id: Option<&str>, editor: Option<AnyElement>, cx: &App) -> Div {
        let p = self.palette;
        let folder = self.folder;
        let commands = self.commands;
        let depth = self.depth;
        let expanded = self.expanded;
        columns()
            .h(unit(crate::ui::layout(36., 32.)))
            .border_color(p.border)
            .text_size(crate::ui::text(13.))
            .font_weight(FontWeight::NORMAL)
            .relative()
            .child(
                // Indent within the first track. Padding on the flex item itself
                // changes its basis and shifts every following column.
                column(if commands { 1.2 } else { 1.25 }).child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .gap(unit(7.))
                        .items_center()
                        .pl(unit(depth as f32 * 18.))
                        .child(
                            div()
                                .w(unit(14.))
                                .flex_none()
                                .flex()
                                .justify_center()
                                .when(folder, |d| {
                                    d.child(FolderToggle {
                                        expanded,
                                        palette: p,
                                    })
                                })
                                .when(!folder, |d| {
                                    d.child(icon(
                                        if commands {
                                            "manager-app-terminal"
                                        } else {
                                            "manager-app-server"
                                        },
                                        14.,
                                        p.faint,
                                    ))
                                }),
                        )
                        .child(match editor {
                            Some(field) => field,
                            None => div()
                                .min_w_0()
                                .truncate()
                                .child(self.name.clone())
                                .into_any_element(),
                        }),
                ),
            )
            .when(commands, |row| {
                row.child(if let Some(command) = &self.command {
                    column(2.5)
                        .text_size(text(11.))
                        .font(crate::ui::mono(cx))
                        .opacity(0.8)
                        .child(command.clone())
                } else {
                    column(2.5).child("--")
                })
                .child(column(1.2).child(self.note.clone()))
            })
            .when(!commands, |row| {
                let host = self.host.clone();
                let address = column(1.1).child(host.clone());
                let address = if let Some(id) = id.filter(|_| self.show_summary) {
                    address
                        .id(SharedString::from(format!("manager-address-{id}")))
                        .tooltip(move |w, cx| crate::ui::compact_tip(host.to_string(), w, cx))
                        .into_any_element()
                } else {
                    address.into_any_element()
                };
                row.child(address)
                    .child(fixed(52.).child(self.port.clone()))
                    .child(column(0.75).child(self.user.clone()))
                    .child(type_label(p, self.kind.clone()))
                    .child(column(0.75).child(self.note.clone()))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::tree::Tree;
    use serde_json::json;

    #[test]
    fn displayed_cells_and_drag_image_share_redaction_and_fallbacks() {
        let data = [
            json!({"id":"ssh","type":"ssh","host":"server.example","port":22,"username":"deploy"}),
            json!({"id":"svn","type":"svn","remotePath":"https://server.example/private"}),
            json!({"id":"serial","type":"serial","devicePath":"COM3"}),
            json!({"id":"task","type":"command-template","command":"  cd /srv\n\t && ./run  "}),
        ];
        let tree = Tree::new(&data, &[]);
        let nodes = tree.children("");
        for theme in ["fileterm-dark", "fileterm-light"] {
            let palette = Palette::new(theme);
            let make = |i: usize| Cells::new(nodes[i], palette, i == 3, 0, false, true);
            let ssh = make(0);
            assert_eq!(ssh.host.as_ref(), "••••••");
            assert_eq!(ssh.port.as_ref(), "22");
            assert_eq!(ssh.user.as_ref(), "••••");
            assert_eq!(ssh.note.as_ref(), "/");
            let svn = make(1);
            assert!(!svn.show_summary);
            assert!(!svn.host.contains("server.example"));
            let serial = make(2);
            assert!(serial.show_summary);
            assert_eq!(serial.host.as_ref(), "COM3 · 115200 baud · 8N1");
            assert_eq!(serial.port.as_ref(), "--");
            assert_eq!(serial.user.as_ref(), "--");
            assert_eq!(make(3).command.as_deref(), Some("cd /srv && ./run"));
        }
    }
}
