use std::cell::Cell;

use gpui_kit::{
    AnyElement, BoxShadow, ClickEvent, Context, Div, DragMoveEvent, FontWeight, KeyboardButton,
    MouseButton, Role, SharedString, TestSupportExt, Window,
    component::{input::Input, menu::ContextMenuExt, tooltip::Tooltip},
    div,
    prelude::*,
    px,
};

use super::{
    actions::RowAction,
    column, columns, fixed,
    tree::{Node, Placement, Tree},
};
use crate::{Page, Palette, Workspace, icon, summary, tr};

struct Drag {
    id: String,
    placement: Cell<Placement>,
}

struct Preview(String, Palette);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(5.))
            .rounded(px(6.))
            .shadow_sm()
            .bg(self.1.card)
            .text_color(self.1.text)
            .text_size(px(13.))
            .child(self.0.clone())
    }
}

impl Workspace {
    fn move_row(&mut self, id: &str, target: &str, position: Placement, cx: &mut Context<Self>) {
        if !self.manager_state().sort.manual() {
            return;
        }
        let (items, groups) = self.library(self.page);
        let tree = Tree::new(items, groups);
        let Some((parent, order)) = tree.target(id, target, position) else {
            return;
        };
        let parent = (!parent.is_empty()).then(|| parent.to_owned());
        let moved = if self.page == Page::Commands {
            self.commands
                .move_item(&self.store, id, parent.as_deref(), order)
        } else {
            self.store.move_item(id, parent.as_deref(), order)
        };
        if let Err(err) = moved {
            self.show_error(err, cx);
        } else if let Some(parent) = parent {
            self.manager_mut(self.page).expanded.insert(parent);
        }
        cx.notify();
    }

    pub(super) fn folder_link(
        &self,
        node: Option<Node>,
        depth: usize,
        count: usize,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let (id, label, glyph) = match node {
            Some(node) => (node.id, node.text("name"), "manager-app-folder"),
            None if self.page == Page::Commands => (
                "",
                tr(self.zh, "全部命令", "All Commands"),
                "manager-app-terminal",
            ),
            None => (
                "",
                tr(self.zh, "全部连接", "All Connections"),
                "manager-app-connections",
            ),
        };
        let click_id = id.to_owned();
        let target = click_id.clone();
        let active = self.manager_state().active == id;
        let row = div()
            .id(SharedString::from(format!("nav-{id}")))
            .role(Role::Button)
            .aria_label(format!("{label} ({count})"))
            .aria_selected(active)
            .tab_index(0)
            .h(px(40.))
            .mb(px(4.))
            .when(cfg!(target_os = "windows"), |row| row.pt(px(2.)))
            .px(px(12.))
            .rounded(px(8.))
            .text_size(px(13.))
            .line_height(px(18.2))
            .font_weight(FontWeight::NORMAL)
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(p.hover))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), p.focus_ring).spread_radius(px(2.)),
                ])
            })
            .when(active, |row| {
                row.bg(p.hover).font_weight(FontWeight::MEDIUM)
            })
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .w(px(22.))
                    .justify_center()
                    .pl(px(depth as f32 * 12.))
                    .child(icon(glyph, 14., p.text)),
            )
            .child(div().flex_1().truncate().child(label.to_owned()))
            .child(
                div()
                    .ml(px(7.))
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.manager_mut(view.page).enter_folder(click_id.clone());
                cx.notify();
            }))
            .drag_over::<Drag>(move |s, _, _, _| {
                s.bg(p.active)
                    .shadow(vec![BoxShadow::new(px(3.), px(0.), p.highlight).inset()])
            })
            .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                view.move_row(&drag.id, &target, Placement::Inside, cx)
            }))
            .test_support();
        if let Some(node) = node {
            row.context_menu(self.node_menu(node, cx))
                .into_any_element()
        } else {
            row.into_any_element()
        }
    }

    pub(super) fn folder_editor(&self, depth: usize, cx: &Context<Self>) -> Div {
        let commands = self.page == Page::Commands;
        columns()
            .h(px(36.))
            .text_size(px(13.))
            .border_color(self.palette.border)
            .child(
                column(if commands { 1.2 } else { 1.25 })
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .pl(px(depth as f32 * 18.))
                    .capture_key_down(cx.listener(
                        |view, event: &gpui_kit::KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                window.prevent_default();
                                cx.stop_propagation();
                                view.manager_mut(view.page).editing = None;
                                cx.notify();
                            }
                        },
                    ))
                    .child(div().w(px(14.)).flex().justify_center().child(icon(
                        "manager-app-chevron-right",
                        12.,
                        self.palette.faint,
                    )))
                    .child(
                        div().min_w_0().flex_1().child(
                            Input::new(&self.manager_state().folder_input)
                                .aria_label(tr(self.zh, "文件夹名称", "Folder Name"))
                                .min_h(px(24.))
                                .max_h(px(24.))
                                .px(px(6.))
                                .rounded(px(4.))
                                .border_color(self.palette.border)
                                .bg(self.palette.card)
                                .text_size(px(13.)),
                        ),
                    ),
            )
            .when(commands, |row| {
                row.child(column(2.5).child("--"))
                    .child(column(1.2).child("--"))
            })
            .when(!commands, |row| {
                row.child(column(1.1).child("--"))
                    .child(fixed(52.).child("--"))
                    .child(column(0.75).child("--"))
                    .child(self.type_label("FOLDER".into()))
                    .child(column(0.75).child("--"))
            })
            .child(fixed(74.))
    }

    fn type_label(&self, kind: String) -> Div {
        fixed(64.)
            .text_color(self.palette.faint)
            .text_size(px(9.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(kind)
    }

    pub(super) fn connection_row(
        &self,
        node: Node,
        depth: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let folder = node.folder();
        let commands = self.page == Page::Commands;
        let serial = node.text("type") == "serial";
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let name = node.text("name").to_owned();
        let host = if folder || commands {
            "--".to_owned()
        } else if serial {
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
                .map(|p| p.to_string())
                .unwrap_or_default()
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
        let glyph = match (folder, self.manager_state().expanded.contains(node.id)) {
            (true, true) => "manager-app-chevron-down",
            (true, false) => "manager-app-chevron-right",
            _ if commands => "manager-app-terminal",
            _ => "manager-app-server",
        };

        let mut actions = fixed(74.).flex().items_center().gap(px(4.));
        for action in RowAction::buttons(folder, commands) {
            let label = action.label(self.zh);
            let id = node.id.to_owned();
            let danger = *action == RowAction::Delete;
            let hover = if danger { p.danger } else { p.text };
            let ring = if danger { p.danger } else { p.focus_ring };
            actions = actions.child(
                div()
                    .id(SharedString::from(format!("{id}-{label}")))
                    .group("manager-action")
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(format!("{label} {name}"))
                    .w(px(if folder { 28. } else { 22. }))
                    .h(px(28.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .opacity(0.)
                    .group_hover("manager-row", |s| s.opacity(0.62))
                    .focus_visible(|s| {
                        s.opacity(1.).shadow(vec![
                            BoxShadow::new(px(0.), px(0.), ring).spread_radius(px(2.)),
                        ])
                    })
                    .hover(|s| {
                        s.opacity(1.).border_color(p.text).bg(if danger {
                            p.danger.opacity(if p.dark { 0.12 } else { 0.1 })
                        } else {
                            p.hover
                        })
                    })
                    .child(
                        icon(action.icon(node.text("type")), 14., p.faint)
                            .group_hover("manager-action", |s| s.text_color(hover)),
                    )
                    .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |view, e: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if e.click_count() == 1 {
                            view.row_action(*action, &id, window, cx);
                        }
                    })),
            );
        }
        let id = node.id.to_owned();
        let target = id.clone();
        let preview = name.clone();
        columns()
            .id(SharedString::from(format!("row-{id}")))
            .group("manager-row")
            .tab_index(0)
            .role(Role::Button)
            .aria_label(format!("{name} {host}"))
            .h(px(36.))
            .border_color(p.border)
            .text_size(px(13.))
            .font_weight(FontWeight::NORMAL)
            .when(!folder, |row| row.hover(|s| s.bg(p.hover)))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), p.text)
                        .spread_radius(px(1.))
                        .inset(),
                ])
            })
            .cursor_pointer()
            .relative()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(5.4))
                    .bottom(px(5.4))
                    .w(px(3.))
                    .rounded_r(px(2.))
                    .group_hover("manager-row", |s| s.bg(p.text)),
            )
            .child(
                column(if commands { 1.2 } else { 1.25 })
                    .flex()
                    .gap(px(7.))
                    .items_center()
                    .pl(px(depth as f32 * 18.))
                    .child(
                        div()
                            .w(px(14.))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .child(icon(glyph, if folder { 12. } else { 14. }, p.faint)),
                    )
                    .child(div().truncate().child(name)),
            )
            .when(commands, |row| {
                row.child(
                    column(2.5)
                        .text_size(px(11.))
                        .font_family("JetBrains Mono")
                        .text_color(p.muted)
                        .child(if folder {
                            "--".to_owned()
                        } else {
                            node.text("command").replace(['\r', '\n'], " ")
                        }),
                )
                .child(column(1.2).child(note.to_owned()))
            })
            .when(!commands, |row| {
                row.child(column(1.1).child(host))
                    .child(fixed(52.).child(port))
                    .child(column(0.75).child(user.to_owned()))
                    .child(self.type_label(node.text("type").to_uppercase()))
                    .child(column(0.75).child(note.to_owned()))
            })
            .child(actions)
            .on_click(cx.listener(move |view, e: &ClickEvent, window, cx| {
                // The row uses Enter only. Its nested action buttons also accept Space.
                if matches!(e, ClickEvent::Keyboard(key) if key.button != KeyboardButton::Enter) {
                    return;
                }
                if folder && e.click_count() == 1 {
                    let expanded = &mut view.manager_mut(view.page).expanded;
                    if !expanded.remove(&id) {
                        expanded.insert(id.clone());
                    }
                    cx.notify();
                } else if !folder && (e.click_count() == 2 || e.is_keyboard()) {
                    if commands {
                        view.edit_command(Some(&id), window, cx);
                    } else {
                        view.open_profile(id.clone(), window, cx);
                    }
                }
            }))
            .when(self.manager_state().sort.manual(), |row| {
                row.on_drag(
                    Drag {
                        id: node.id.to_owned(),
                        placement: Cell::new(Placement::Before),
                    },
                    move |_, _, _, cx| cx.new(|_| Preview(preview.clone(), p)),
                )
                .on_drag_move(move |e: &DragMoveEvent<Drag>, _, cx| {
                    if e.bounds.contains(&e.event.position) {
                        let y = e.event.position.y - e.bounds.origin.y;
                        let height = e.bounds.size.height;
                        e.drag(cx).placement.set(
                            if folder && y >= height * 0.25 && y <= height * 0.75 {
                                Placement::Inside
                            } else if y < height * 0.5 {
                                Placement::Before
                            } else {
                                Placement::After
                            },
                        );
                    }
                })
                .drag_over::<Drag>(move |style, drag, _, _| match drag.placement.get() {
                    Placement::Before => style.border_t_2().border_color(p.highlight),
                    Placement::After => style.border_b_2().border_color(p.highlight),
                    Placement::Inside => style
                        .bg(p.active)
                        .shadow(vec![BoxShadow::new(px(3.), px(0.), p.highlight).inset()]),
                })
                .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                    view.move_row(&drag.id, &target, drag.placement.get(), cx)
                }))
            })
            .test_support()
            .context_menu(self.node_menu(node, cx))
    }
}
