use super::{Entry, Operation, Panel, Side, Side::*, icon, tr};
use crate::ui::unit;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, ExternalPaths, FontWeight, MouseButton, MouseDownEvent,
    Role, TestSupportExt, Window,
    component::{menu::ContextMenuExt, scroll::ScrollableElement},
    div,
    prelude::*,
    uniform_list,
};

pub(super) const DEFAULT: [f32; 6] = [260., 100., 100., 150., 100., 100.];
const ROW: f32 = 24.;
fn columns(width: f32, side: Side, custom: Option<[f32; 6]>) -> [f32; 6] {
    let mut columns = custom.unwrap_or(DEFAULT);
    if side == Side::Local {
        return [width, 0., 0., 0., 0., 0.];
    }
    if custom.is_some() {
        return columns;
    }
    let count = if width >= 650. {
        6
    } else if width >= 475. {
        4
    } else if width >= 355. {
        3
    } else if width >= 245. {
        2
    } else {
        1
    };
    columns[count..].fill(0.);
    let scale = width / columns.iter().sum::<f32>().max(1.);
    columns.map(|value| value * scale)
}

use super::gesture::Drag;
pub(super) struct Label(pub(super) String, pub(super) crate::Palette);
impl Render for Label {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(unit(10.))
            .py(unit(6.))
            .bg(self.1.sidebar)
            .border_1()
            .border_color(self.1.border_default)
            .rounded(unit(5.))
            .text_size(crate::ui::text(12.))
            .text_color(self.1.text)
            .child(self.0.clone())
    }
}
pub(super) fn mono() -> &'static str {
    if cfg!(windows) {
        "Consolas"
    } else {
        "JetBrains Mono"
    }
}

pub(super) fn labels(zh: bool) -> [&'static str; 6] {
    [
        tr(zh, "文件名", "File name"),
        tr(zh, "大小", "Size"),
        tr(zh, "类型", "Type"),
        tr(zh, "修改时间", "Modified"),
        tr(zh, "权限", "Permissions"),
        tr(zh, "用户/用户组", "Owner / Group"),
    ]
}
impl Panel {
    pub(super) fn pane(&self, side: Side, width: f32, cover: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let pane = &self[side];
        let loading = match side {
            Local => pane.loading,
            Remote => {
                self.remote_state.is_none()
                    && (self.opening_remote || (pane.loading && !self.syncing_current_dir))
            }
        };
        let state = if side == Remote && self.remote_state.is_some() {
            self.remote_state.clone()
        } else if loading {
            None
        } else if pane.visible.is_empty() {
            Some(
                if !pane.query.is_empty() {
                    tr(zh, "没有匹配的文件", "No matching files")
                } else {
                    tr(zh, "此目录为空", "This directory is empty")
                }
                .to_string(),
            )
        } else {
            None
        };
        let widths = columns(
            width,
            side,
            self.column_widths
                .values
                .as_deref()
                .and_then(|v| v.try_into().ok()),
        );
        let header = self.table_head(side, widths, cx);
        let mut body = div()
            .id(format!("{}-listing", side.name()))
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, event: &MouseDownEvent, w, cx| {
                    panel.active = side;
                    panel.focus.focus(w, cx);
                    panel.begin_selection(side, None, event.modifiers);
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |panel, _, w, cx| {
                    panel.active = side;
                    panel.focus.focus(w, cx);
                    panel[side].clear();
                    cx.notify();
                }),
            )
            .on_drop(cx.listener(move |panel, drag: &Drag, w, cx| {
                panel.drop_items(side, None, drag, w, cx);
            }))
            .when(side == Remote, |d| {
                d.child(self.upload_zone(self.remote.path.clone(), cx))
                    .on_drop(cx.listener(|panel, paths: &ExternalPaths, w, cx| {
                        panel.drop_upload(paths, panel.remote.path.clone(), w, cx);
                    }))
            });
        if let Some(state) = state {
            body = body.child(
                div()
                    .id(if side == Local {
                        "local-state"
                    } else {
                        "remote-state"
                    })
                    .aria_label(state.clone())
                    .flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(11.))
                    .child(div().truncate().child(state))
                    .test_support(),
            );
        } else {
            let list = uniform_list(
                if side == Local {
                    "local-list"
                } else {
                    "remote-list"
                },
                pane.visible.len() + 4,
                cx.processor(move |panel, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|i| {
                            let pane = &panel[side];
                            if let Some(e) = pane.visible.get(i).and_then(|&x| pane.items.get(x)) {
                                panel.item(side, i, e, widths, cx)
                            } else {
                                div().h(unit(ROW)).into_any_element()
                            }
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .size_full()
            .track_scroll(&pane.scroll);
            body = body.child(list);
        }
        let listing = body
            .vertical_scrollbar(&pane.scroll)
            .context_menu(self.menu(side, None, cx));
        div()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .relative()
            .when(!self.tree_mode, |d| d.child(self.header(side, width, cx)))
            .child(
                div()
                    .id(format!("{}-columns", side.name()))
                    .flex_1()
                    .min_h_0()
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .w(unit(widths.iter().sum::<f32>().max(width)))
                            .child(header)
                            .child(listing),
                    ),
            )
            .when(!cover && loading, |d| {
                d.child(self.loading_mask(
                    if side == Local {
                        "local-loading"
                    } else {
                        "remote-loading"
                    },
                    cx,
                ))
            })
    }
    fn table_head(&self, side: Side, widths: [f32; 6], cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let labels = labels(zh);
        let mut head = div()
            .flex()
            .items_center()
            .h(unit(ROW))
            .flex_shrink_0()
            .bg(p.bg)
            .text_color(p.muted)
            .font_weight(FontWeight::MEDIUM)
            .text_size(crate::ui::text(10.))
            .line_height(crate::ui::text(13.));
        for (i, width) in widths.iter().enumerate() {
            if *width <= 0. {
                continue;
            }
            let sorted = self[side].sort.filter(|(field, _)| *field == i);
            let cell = div()
                .id((
                    if side == Remote {
                        "remote-column"
                    } else {
                        "local-column"
                    },
                    i,
                ))
                .relative()
                .flex()
                .items_center()
                .gap(unit(6.))
                .px(unit(10.))
                .when(i > 0, |cell| {
                    cell.border_l_1()
                        .border_color(p.border.opacity(0.22))
                        .pl(unit(9.))
                })
                .h_full()
                .w(unit(*width))
                .flex_shrink_0()
                .child(div().truncate().child(labels[i]))
                .when_some(sorted, |cell, (_, desc)| {
                    cell.text_color(p.text).child(icon(
                        if desc {
                            "app-arrow-down"
                        } else {
                            "app-arrow-up"
                        },
                        11.,
                        p.faint,
                    ))
                })
                .when(side == Remote, |d| {
                    d.cursor_pointer()
                        .role(Role::Button)
                        .aria_label(labels[i])
                        .tab_index(0)
                        .hover(|s| s.bg(p.hover))
                        .on_click(cx.listener(move |panel, _, _, cx| {
                            let pane = &mut panel[side];
                            pane.sort = Some((i, pane.sort == Some((i, false))));
                            pane.rebuild();
                            cx.notify();
                        }))
                })
                .when(i < 5 && widths[i + 1] > 0., |d| {
                    // Invisible responsive columns keep their last full width.
                    let mut drag = widths;
                    for (field, width) in drag.iter_mut().enumerate() {
                        if *width == 0. {
                            *width = DEFAULT[field]
                        }
                    }
                    d.child(
                        div()
                            .id(("remote-resize", i))
                            .role(Role::Splitter)
                            .aria_label(labels[i])
                            .track_focus(&self.column_widths.handles[i])
                            .focus_visible(move |s| s.bg(p.focus_ring))
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .on_key_down(cx.listener(
                                move |panel, e: &gpui_kit::KeyDownEvent, w, cx| {
                                    let sign = match e.keystroke.key.as_str() {
                                        "left" => -1.,
                                        "right" => 1.,
                                        _ => return,
                                    };
                                    panel.column_widths.resize(
                                        &drag,
                                        i,
                                        sign * if e.keystroke.modifiers.shift {
                                            20.
                                        } else {
                                            10.
                                        },
                                    );
                                    panel.commit_columns(cx);
                                    w.prevent_default();
                                    cx.stop_propagation();
                                    cx.notify();
                                },
                            ))
                            .absolute()
                            .top_0()
                            .right_0()
                            .w(unit(6.))
                            .h_full()
                            .cursor_col_resize()
                            .hover(|s| s.bg(p.highlight.opacity(0.4)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |panel, e: &MouseDownEvent, w, cx| {
                                    panel.column_widths.handles[i].focus(w, cx);
                                    panel.resizing_column =
                                        Some((i, crate::ui::design(e.position.x), drag));
                                    cx.stop_propagation();
                                }),
                            )
                            .test_support(),
                    )
                })
                .test_support();
            head = head.child(cell)
        }
        head
    }
    fn item(
        &self,
        side: Side,
        i: usize,
        file: &Entry,
        widths: [f32; 6],
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let selected = self[side].selected.contains(&file.path);
        let cut = self.clipboard.as_ref().is_some_and(|(s, cut, entries)| {
            *s == side && *cut && entries.iter().any(|e| e.path == file.path)
        });
        let bg = if selected {
            p.active
        } else if i % 2 == 1 {
            p.sidebar
        } else {
            p.card
        };
        let folder = file.folder;
        let path = file.path.clone();
        let target = path.clone();
        let name_target = path.clone();
        let owner = cx.entity();
        let glyph = p.file_icon(&file.name, folder, false, 14.);
        let mut row = div()
            .id((
                if side == Remote {
                    "remote-item"
                } else {
                    "local-item"
                },
                i,
            ))
            .role(Role::ListBoxOption)
            .aria_selected(selected)
            .aria_label(file.name.clone())
            .h(unit(ROW))
            .w_full()
            .flex()
            .items_center()
            .bg(bg)
            .font_weight(FontWeight::NORMAL)
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(13.))
            .text_color(p.text)
            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
            .when(cut, |d| d.opacity(if selected { 0.78 } else { 0.52 }))
            .child(
                div()
                    // Keep path typography out of the row's nested context menus.
                    .font_family(mono())
                    .w(unit(widths[0]))
                    .flex_shrink_0()
                    .min_w_0()
                    .px(unit(10.))
                    .gap(unit(7.))
                    .flex()
                    .items_center()
                    .child(glyph)
                    .child(div().truncate().child(file.name.clone()))
                    .id((
                        if side == Remote {
                            "remote-name"
                        } else {
                            "local-name"
                        },
                        i,
                    ))
                    .when(file.regular(), |name| {
                        name.h_full()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |panel, _, w, cx| {
                                    cx.stop_propagation();
                                    panel.active = side;
                                    panel.selection = None;
                                    panel.focus.focus(w, cx);
                                }),
                            )
                            .on_click(cx.listener(move |panel, event: &ClickEvent, w, cx| {
                                cx.stop_propagation();
                                if panel[side]
                                    .visible_entries()
                                    .nth(i)
                                    .is_some_and(|e| e.path == name_target)
                                {
                                    panel[side].select(i, event.modifiers());
                                    if event.click_count() == 2 {
                                        panel.open_item(side, &name_target, w, cx);
                                    }
                                    cx.notify();
                                }
                            }))
                            .on_drag(
                                Drag::new(self, side, &file.path),
                                move |drag, offset, _, cx| drag.start(&owner, offset, cx),
                            )
                    })
                    .test_support(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, event: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    panel.active = side;
                    panel.focus.focus(w, cx);
                    panel.begin_selection(side, Some(i), event.modifiers);
                    cx.notify();
                }),
            )
            .on_mouse_move(
                cx.listener(move |panel, event: &gpui_kit::MouseMoveEvent, _, cx| {
                    if event.dragging() && !cx.has_active_drag() && panel.extend_selection(side, i)
                    {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |panel, _, w, cx| {
                    // Let the row's context_menu consume the press before the list sees it.
                    panel.active = side;
                    panel.focus.focus(w, cx);
                    if !panel[side].selected.contains(&path) {
                        panel[side].select(i, Default::default());
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(move |panel, event: &ClickEvent, w, cx| {
                cx.stop_propagation();
                if event.click_count() == 2 {
                    panel.open_item(side, &target, w, cx);
                }
            }));
        for (index, value) in [
            file.size.as_str(),
            &file.kind(self.zh),
            &file.modified,
            &file.permission,
            &file.owner,
        ]
        .into_iter()
        .enumerate()
        {
            if widths[index + 1] <= 0. {
                break;
            }
            row = row.child(
                div()
                    .font_family(mono())
                    .border_l_1()
                    .border_color(p.card.opacity(0.24))
                    .pl(unit(9.))
                    .pr(unit(10.))
                    .h_full()
                    .line_height(crate::ui::text(ROW))
                    .w(unit(widths[index + 1]))
                    .flex_shrink_0()
                    .truncate()
                    .child(value.to_owned()),
            );
        }
        if file.regular() && folder {
            let path = file.path.clone();
            if side == Remote {
                let folder = path.clone();
                row = row
                    .relative()
                    .child(self.upload_zone(folder.clone(), cx))
                    .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(p.active))
                    .on_drop(cx.listener(move |panel, paths: &ExternalPaths, w, cx| {
                        cx.stop_propagation();
                        panel.drop_upload(paths, folder.clone(), w, cx);
                    }));
            }
            let name = file.name.clone();
            row = row
                .on_drag_move(move |event, _, cx| Drag::hint(event, Some((side, &name)), cx))
                .drag_over::<Drag>(
                    move |s, drag, _, _| if drag.side != side { s.bg(p.active) } else { s },
                )
                .on_drop(cx.listener(move |panel, drag: &Drag, w, cx| {
                    panel.drop_items(side, Some(path.clone()), drag, w, cx);
                    cx.stop_propagation()
                }));
        }
        row.test_support()
            .context_menu(self.menu(side, Some(file.clone()), cx))
            .into_any_element()
    }
    fn drop_items(
        &self,
        side: Side,
        target: Option<String>,
        drag: &Drag,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(paths) = drag.paths(self, side)
            && self
                .owner
                .upgrade()
                .is_some_and(|owner| self.current(owner.read(cx)))
        {
            let dest = target.unwrap_or_else(|| self[side].path.clone());
            self.confirm_drop(drag.side, paths, dest, w, cx)
        }
    }
    pub(super) fn open_item(
        &mut self,
        side: Side,
        path: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self[side].items.iter().find(|e| e.path == path) else {
            return;
        };
        if entry.folder {
            self.open_path(side, path.into(), w, cx)
        } else {
            self.run(Operation::Read(side, entry.clone()), w, cx)
        }
    }
}
