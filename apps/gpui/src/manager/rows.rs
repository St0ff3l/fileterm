use crate::ui::unit;
use std::cell::Cell;

use gpui_kit::{
    AnyElement, AnyWindowHandle, BoxShadow, ClickEvent, Context, Div, DragMoveEvent, FontWeight,
    KeyboardButton, MouseButton, Role, SharedString, TestSupportExt, Window,
    component::menu::ContextMenuExt, div, prelude::*,
};

use super::{
    actions::{DesktopProtocol, RowAction},
    column, columns, fixed,
    tree::{Node, Placement, Tree},
};
use crate::{Page, Palette, Workspace, icon, summary, tr};

struct Drag {
    page: Page,
    handle: AnyWindowHandle,
    id: String,
    placement: Cell<Placement>,
}

pub(crate) struct Preview(pub(crate) String, pub(crate) Palette);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(unit(10.))
            .py(unit(5.))
            .rounded(unit(6.))
            .shadow_sm()
            .bg(self.1.card)
            .text_color(self.1.text)
            .text_size(crate::ui::text(13.))
            .child(self.0.clone())
    }
}

impl Workspace {
    fn move_row(
        &mut self,
        page: Page,
        handle: AnyWindowHandle,
        drag: &Drag,
        target: &str,
        position: Placement,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || drag.page != page
            || drag.handle != handle
            || !self.manager_live(page, handle)
            || !self.manager_at(page, handle).sort.manual()
        {
            return;
        }
        let id = drag.id.as_str();
        let (items, groups) = self.library(page);
        let tree = Tree::new(items, groups);
        let Some((parent, order)) = tree.target(id, target, position) else {
            return;
        };
        let parent = (!parent.is_empty()).then(|| parent.to_owned());
        let moved = if page == Page::Commands {
            self.commands
                .move_item(&self.store, id, parent.as_deref(), order)
        } else {
            self.store.move_item(id, parent.as_deref(), order)
        };
        if let Err(err) = moved {
            self.show_error(err, cx);
        } else if let Some(parent) = parent {
            self.manager_at_mut(page, handle).expanded.insert(parent);
        }
        cx.notify();
    }

    pub(super) fn folder_link(
        &self,
        page: Page,
        handle: AnyWindowHandle,
        node: Option<Node>,
        depth: usize,
        count: usize,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let (id, label, glyph) = match node {
            Some(node) => (node.id, node.text("name"), "manager-app-folder"),
            None if page == Page::Commands => (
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
        let active = self.manager_at(page, handle).active == id;
        let row = div()
            .id(SharedString::from(format!("nav-{id}")))
            .role(Role::Button)
            .aria_label(format!("{label} ({count})"))
            .aria_selected(active)
            .tab_index(0)
            .h(unit(40.))
            .mb(unit(4.))
            .when(cfg!(target_os = "windows"), |row| row.pt(unit(2.)))
            .px(unit(12.))
            .rounded(unit(8.))
            .text_size(crate::ui::text(13.))
            .line_height(crate::ui::text(18.2))
            .font_weight(FontWeight::NORMAL)
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(p.hover))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(2.)),
                ])
            })
            .when(active, |row| {
                row.bg(p.hover).font_weight(FontWeight::MEDIUM)
            })
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .w(unit(22.))
                    .justify_center()
                    .pl(unit(depth as f32 * 12.))
                    .child(icon(glyph, 14., p.text)),
            )
            .child(div().flex_1().truncate().child(label.to_owned()))
            .child(
                div()
                    .ml(unit(7.))
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.manager_at_mut(page, handle)
                    .enter_folder(click_id.clone());
                cx.notify();
            }))
            .drag_over::<Drag>(move |s, _, _, _| {
                s.bg(p.active).shadow(vec![
                    BoxShadow::new(unit(3.), unit(0.), p.highlight).inset(),
                ])
            })
            .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                view.move_row(page, handle, drag, &target, Placement::Inside, cx)
            }))
            .test_support();
        if let Some(node) = node {
            row.context_menu(self.node_menu(page, node, cx))
                .into_any_element()
        } else {
            row.into_any_element()
        }
    }

    pub(super) fn folder_editor(
        &self,
        page: Page,
        window: &Window,
        depth: usize,
        cx: &Context<Self>,
    ) -> Div {
        let handle = window.window_handle();
        let commands = page == Page::Commands;
        columns()
            .h(unit(crate::ui::layout(36., 32.)))
            .text_size(crate::ui::text(13.))
            .border_color(self.palette.border)
            .child(
                column(if commands { 1.2 } else { 1.25 })
                    .flex()
                    .items_center()
                    .gap(unit(7.))
                    .pl(unit(depth as f32 * 18.))
                    .capture_key_down(cx.listener(
                        move |view, event: &gpui_kit::KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                window.prevent_default();
                                cx.stop_propagation();
                                view.manager_at_mut(page, handle).editing = None;
                                cx.notify();
                            }
                        },
                    ))
                    .child(div().w(unit(14.)).flex().justify_center().child(icon(
                        "manager-app-chevron-right",
                        12.,
                        self.palette.faint,
                    )))
                    .child(
                        div().min_w_0().flex_1().child(
                            crate::ui::compact_input(
                                &self.manager_at(page, handle).folder_input,
                                self.palette,
                                window,
                                cx,
                                24.,
                            )
                            .text_size(crate::ui::text(13.))
                            .aria_label(tr(
                                self.zh,
                                "文件夹名称",
                                "Folder Name",
                            )),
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
            .text_size(crate::ui::text(9.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(kind)
    }

    pub(super) fn connection_row(
        &self,
        page: Page,
        handle: AnyWindowHandle,
        node: Node,
        depth: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let folder = node.folder();
        let commands = page == Page::Commands;
        let kind = node.text("type");
        let serial = kind == "serial";
        let show_summary = serial || kind == "svn";
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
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
        let glyph = match (
            folder,
            self.manager_at(page, handle).expanded.contains(node.id),
        ) {
            (true, true) => "manager-app-chevron-down",
            (true, false) => "manager-app-chevron-right",
            _ if commands => "manager-app-terminal",
            _ => "manager-app-server",
        };

        let mut actions = fixed(74.).flex().items_center().gap(unit(4.));
        for action in RowAction::buttons(folder, commands) {
            let caption = action.label(self.zh);
            let label = if *action == RowAction::Open && DesktopProtocol::from_kind(kind).is_some()
            {
                format!("{caption} {}", kind.to_ascii_uppercase())
            } else {
                caption.to_owned()
            };
            let id = node.id.to_owned();
            let danger = *action == RowAction::Delete;
            let hover = if danger { p.danger } else { p.text };
            let ring = if danger { p.danger } else { p.focus_ring };
            actions = actions.child(
                div()
                    .id(SharedString::from(format!("{id}-{caption}")))
                    .group("manager-action")
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(format!("{label} {name}"))
                    .w(unit(if folder { 28. } else { 22. }))
                    .h(unit(28.))
                    .rounded(unit(6.))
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
                            BoxShadow::new(unit(0.), unit(0.), ring).spread_radius(unit(2.)),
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
                    .tooltip(move |window, cx| crate::ui::compact_tip(label.clone(), window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |view, e: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if e.click_count() == 1 {
                            view.row_action(page, *action, &id, window, cx);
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
            .h(unit(crate::ui::layout(36., 32.)))
            .border_color(p.border)
            .text_size(crate::ui::text(13.))
            .font_weight(FontWeight::NORMAL)
            .when(!folder, |row| row.hover(|s| s.bg(p.hover)))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(unit(0.), unit(0.), p.text)
                        .spread_radius(unit(1.))
                        .inset(),
                ])
            })
            .cursor_pointer()
            .relative()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(unit(5.4))
                    .bottom(unit(5.4))
                    .w(unit(3.))
                    .rounded_r(unit(2.))
                    .group_hover("manager-row", |s| s.bg(p.text)),
            )
            .child(
                column(if commands { 1.2 } else { 1.25 })
                    .flex()
                    .gap(unit(7.))
                    .items_center()
                    .pl(unit(depth as f32 * 18.))
                    .child(
                        div()
                            .w(unit(14.))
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
                        .text_size(crate::ui::text(11.))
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
                let address = column(1.1).child(host.clone());
                let address = if show_summary && (serial || !masked) {
                    address
                        .id(SharedString::from(format!("manager-address-{id}")))
                        .tooltip(move |w, cx| crate::ui::compact_tip(host.clone(), w, cx))
                        .into_any_element()
                } else {
                    address.into_any_element()
                };
                row.child(address)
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
                    let expanded = &mut view.manager_at_mut(page, handle).expanded;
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
            .when(self.manager_at(page, handle).sort.manual(), |row| {
                row.on_drag(
                    Drag {
                        page,
                        handle,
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
                    Placement::Inside => style.bg(p.active).shadow(vec![
                        BoxShadow::new(unit(3.), unit(0.), p.highlight).inset(),
                    ]),
                })
                .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                    view.move_row(page, handle, drag, &target, drag.placement.get(), cx)
                }))
            })
            .test_support()
            .context_menu(self.node_menu(page, node, cx))
    }
}
