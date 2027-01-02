use crate::{
    chrome::HoverButton,
    motion,
    ui::{text, unit},
};
use gpui_kit::base::A11yDisabledExt;
use std::{cell::Cell, rc::Rc};
mod cells;
mod drag;
use cells::Cells;
use drag::SortableRow;

use gpui_kit::{
    AnyElement, AnyWindowHandle, App, BoxShadow, ClickEvent, Context, Div, DragMoveEvent,
    FontWeight, KeyDownEvent, MouseButton, RenderOnce, Role, SharedString, TestSupportExt,
    Transformation, Window, base::transition, component::menu::ContextMenuExt, div, percentage,
    prelude::*,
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

#[derive(IntoElement)]
struct FolderToggle {
    expanded: bool,
    palette: Palette,
}

impl RenderOnce for FolderToggle {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let turn = transition(
            "manager-folder-angle",
            if self.expanded { 0.25f32 } else { 0. },
            motion::hover(),
            w,
            cx,
        );
        icon("manager-app-chevron-right", 12., self.palette.faint)
            .with_transformation(Transformation::rotate(percentage(turn)))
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
        let Some((parent, order)) = tree.manager_target(id, target, position) else {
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
        } else if position == Placement::Inside
            && let Some(parent) = parent
        {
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
        let node_is_root = node.is_none();
        let active = self.manager_at(page, handle).active == id;
        let row = div()
            .id(SharedString::from(format!("nav-{id}")))
            .role(Role::Button)
            .aria_label(format!("{label} ({count})"))
            .aria_selected(active)
            .tab_index(0)
            .min_h(unit(40.))
            .py(unit(8.))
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
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(2.)),
                ])
            })
            .when(active, |row| row.font_weight(FontWeight::MEDIUM))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .w(unit(22.))
                    .justify_center()
                    .pl(unit(depth as f32 * 12.))
                    .child(icon(glyph, 14., p.text)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(unit(2.))
                    .truncate()
                    .child(label.to_owned()),
            )
            .child(
                div()
                    .flex_none()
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
            .drag_over::<Drag>(move |s, drag, _, _| {
                if node_is_root && drag.page == page && drag.handle == handle {
                    s.bg(p.active)
                        .shadow(vec![BoxShadow::new(unit(3.), unit(0.), p.outline).inset()])
                } else {
                    s
                }
            })
            .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                view.move_row(page, handle, drag, &target, Placement::Inside, cx)
            }));
        let row = HoverButton::new(row, move |d, amount| {
            d.bg(if active {
                p.hover
            } else {
                p.hover.opacity(amount)
            })
        });
        if let Some(node) = node {
            div()
                .id(SharedString::from(format!("nav-menu-{id}")))
                .child(row)
                .context_menu(self.node_menu(page, node, cx))
                .into_any_element()
        } else {
            row.into_any_element()
        }
    }

    fn folder_field(
        &self,
        page: Page,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let handle = window.window_handle();
        div()
            .id("manager-folder-editor")
            .test_support()
            .min_w_0()
            .flex_1()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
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
            .child(
                crate::ui::compact_input(
                    &self.manager_at(page, handle).folder_input,
                    self.palette,
                    window,
                    cx,
                    24.,
                )
                .text_size(text(13.))
                .bg(gpui_kit::transparent_black())
                .aria_label(tr(self.zh, "文件夹名称", "Folder Name")),
            )
    }

    pub(super) fn folder_editor(
        &self,
        page: Page,
        window: &Window,
        depth: usize,
        cx: &Context<Self>,
    ) -> Div {
        let commands = page == Page::Commands;
        columns()
            .h(unit(crate::ui::layout(36., 32.)))
            .text_size(text(13.))
            .border_color(self.palette.border)
            .child(
                column(if commands { 1.2 } else { 1.25 })
                    .flex()
                    .items_center()
                    .gap(unit(7.))
                    .pl(unit(depth as f32 * 18.))
                    .child(
                        div()
                            .w(unit(14.))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .child(icon("manager-app-chevron-right", 12., self.palette.faint)),
                    )
                    .child(self.folder_field(page, window, cx))
                    // ManagerInlineFolderRow always reserves a 14px progress slot.
                    .child(div().size(unit(14.)).flex_none()),
            )
            .when(commands, |row| {
                row.child(column(2.5).child("--"))
                    .child(column(1.2).child("--"))
            })
            .when(!commands, |row| {
                row.child(column(1.1).child("--"))
                    .child(fixed(52.).child("--"))
                    .child(column(0.75).child("--"))
                    .child(cells::type_label(self.palette, "FOLDER".into()))
                    .child(column(0.75).child("--"))
            })
            .child(fixed(74.))
    }

    fn row_button(
        &self,
        page: Page,
        node: Node,
        action: RowAction,
        cx: &Context<Self>,
    ) -> impl FnOnce(f32) -> AnyElement + use<> {
        let p = self.palette;
        let kind = node.text("type");
        let caption = action.label(self.zh);
        let label = if action == RowAction::Open && DesktopProtocol::from_kind(kind).is_some() {
            format!("{caption} {}", kind.to_ascii_uppercase())
        } else {
            caption.to_owned()
        };
        let id = node.id.to_owned();
        let danger = action == RowAction::Delete;
        let hover = if danger { p.danger } else { p.text };
        let ring = if danger { p.danger } else { p.focus_ring };
        let disabled =
            page == Page::Connections && action == RowAction::Edit && self.editor_opening;
        let busy = disabled && self.editor.as_ref().and_then(|e| e.profile_id()) == Some(node.id);
        let width = if node.folder() || page == Page::Commands {
            28.
        } else {
            22.
        };
        let glyph = action.icon(kind);
        let spinner = busy.then(|| {
            motion::loading_ring(
                12.,
                p.faint,
                p.card,
                std::time::Duration::from_millis(750),
                cx,
            )
        });
        let button = div()
            .id(SharedString::from(format!("{id}-{caption}")))
            .when(!disabled, |d| d.tab_index(0).cursor_pointer())
            .when(disabled, |d| d.cursor_not_allowed())
            .role(Role::Button)
            .aria_label(format!("{label} {}", node.text("name")))
            .w(unit(width))
            .h(unit(28.))
            .flex_none()
            .rounded(unit(6.))
            .border_1()
            .flex()
            .items_center()
            .justify_center()
            .focus_visible(move |s| {
                s.opacity(1.).shadow(vec![
                    BoxShadow::new(unit(0.), unit(0.), ring).spread_radius(unit(2.)),
                ])
            })
            .tooltip(move |window, cx| crate::ui::compact_tip(label.clone(), window, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, e: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if !disabled && (e.is_keyboard() || e.click_count() == 1) {
                    view.row_action(page, action, &id, window, cx);
                }
            }));
        move |visible| {
            let style = move |d: gpui_kit::Stateful<Div>, amount: f32| {
                let fill = if danger { p.danger_surface } else { p.hover };
                let d = d
                    .opacity(visible * if disabled { 0.35 } else { 0.62 + 0.38 * amount })
                    .border_color(p.hover_color(p.border, p.text, amount))
                    .bg(fill.opacity(amount));
                if let Some(spinner) = spinner {
                    d.child(spinner)
                } else {
                    d.child(icon(glyph, 14., p.hover_color(p.faint, hover, amount)))
                }
            };
            if disabled {
                style(button, 0.)
                    .test_support()
                    .a11y_disabled(true)
                    .into_any_element()
            } else {
                HoverButton::new(button, style).into_any_element()
            }
        }
    }

    pub(super) fn connection_row(
        &self,
        page: Page,
        window: &mut Window,
        node: Node,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let handle = window.window_handle();
        let manager = self.manager_at(page, handle);
        let expanded = manager.expanded.contains(node.id);
        let editing = manager.editing.as_deref() == Some(node.id);
        let folder = node.folder();
        let commands = page == Page::Commands;
        let cells = Rc::new(Cells::new(
            node,
            p,
            commands,
            depth,
            expanded,
            self.store.preferences["maskConnectionAddresses"] == true,
        ));
        let editor = editing.then(|| self.folder_field(page, window, cx).into_any_element());
        let buttons: Vec<_> = RowAction::buttons(folder, commands)
            .iter()
            .map(|&a| self.row_button(page, node, a, cx))
            .collect();
        let id = node.id.to_owned();
        let menu_id = SharedString::from(format!("menu-row-{id}"));
        let target = id.clone();
        let source = id.clone();
        let focus = window
            .use_keyed_state(format!("manager-row-focus-{id}"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let activate = move |view: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if cx.has_active_drag() {
                return;
            }
            if folder {
                let expanded = &mut view.manager_at_mut(page, handle).expanded;
                if !expanded.remove(&id) {
                    expanded.insert(id.clone());
                }
                cx.notify();
            } else if commands {
                view.edit_command(Some(&id), window, cx);
            } else {
                view.open_profile(id.clone(), window, cx);
            }
        };
        let keyboard = activate.clone();
        let row = cells
            .row(Some(node.id), editor, cx)
            .id(SharedString::from(format!("row-{}", node.id)))
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(format!("{} {}", cells.name, cells.host))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(unit(0.), unit(0.), p.text)
                        .spread_radius(unit(1.))
                        .inset(),
                ])
            })
            .cursor_pointer()
            .capture_key_down(cx.listener(move |view, event: &KeyDownEvent, w, cx| {
                if event.keystroke.key == "enter" && focus.is_focused(w) {
                    w.prevent_default();
                    cx.stop_propagation();
                    keyboard(view, w, cx);
                }
            }))
            .on_click(cx.listener(move |view, e: &ClickEvent, window, cx| {
                if !e.is_keyboard() && e.click_count() == if folder { 1 } else { 2 } {
                    activate(view, window, cx);
                }
            }))
            .when(manager.sort.manual(), |row| {
                row.on_drag_move(move |e: &DragMoveEvent<Drag>, _, cx| {
                    if e.bounds.contains(&e.event.position) {
                        let y = e.event.position.y - e.bounds.origin.y;
                        let height = e.bounds.size.height;
                        e.drag(cx).placement.set(drag::placement(folder, y, height));
                    }
                })
                .drag_over::<Drag>(move |style, drag, _, _| {
                    if drag.page != page || drag.handle != handle || source == drag.id {
                        return style;
                    }
                    // An inset marker keeps both text and hit targets still while crossing the midpoint.
                    let (x, y, ink) = match drag.placement.get() {
                        Placement::Before => (0., 2., p.highlight),
                        Placement::After => (0., -2., p.highlight),
                        Placement::Inside => (3., 0., p.outline),
                    };
                    let style = if x > 0. { style.bg(p.active) } else { style };
                    style.shadow(vec![BoxShadow::new(unit(x), unit(y), ink).inset()])
                })
                .on_drop(cx.listener(move |view, drag: &Drag, _, cx| {
                    view.move_row(page, handle, drag, &target, drag.placement.get(), cx)
                }))
            });
        let dragging = cx.has_active_drag();
        let row = HoverButton::new(row, move |row, amount| {
            row.when(!folder, |d| d.bg(p.hover.opacity(amount)))
                .child(
                    fixed(74.)
                        .flex()
                        .items_center()
                        .gap(unit(4.))
                        .when(commands, |d| d.justify_end())
                        .children(buttons.into_iter().map(|button| button(amount))),
                )
                .when(!dragging, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(gpui_kit::relative(0.15))
                            .bottom(gpui_kit::relative(0.15))
                            .w(unit(3.))
                            .rounded_r(unit(2.))
                            .bg(p.text.opacity(amount)),
                    )
                })
        });
        let row = if manager.sort.manual() {
            SortableRow {
                row,
                cells,
                drag: Drag {
                    page,
                    handle,
                    id: node.id.to_owned(),
                    placement: Cell::new(Placement::Before),
                },
            }
            .into_any_element()
        } else {
            row.into_any_element()
        };
        div()
            .id(menu_id)
            .w_full()
            .flex_none()
            .when(depth > 0, |d| {
                d.bg(p.chip)
                    .border_l(unit(depth as f32))
                    .border_color(p.border)
            })
            .child(row)
            .context_menu(self.node_menu(page, node, cx))
    }
}

#[cfg(test)]
mod tests;
