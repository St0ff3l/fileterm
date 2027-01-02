mod actions;
mod address;
pub(crate) use address::Address;
mod batch;
mod inspector;
mod model;
mod selection;
mod view;
use super::{Tree, column};
use crate::ui::unit;
use crate::{
    Workspace, icon, scroll, summary, tr,
    ui::{segmented::Segments, select::select},
};
use gpui_kit::{
    component::{
        input::{InputEvent, InputState},
        menu::ContextMenuExt,
    },
    prelude::*,
    *,
};
use model::{Order, Row};
pub(crate) use model::{live_tabs, role_info};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) struct Dashboard {
    search: Entity<InputState>,
    batch: batch::Selection,
    status: usize,
    tag: String,
    list: bool,
    selected: Option<String>,
    focus_request: Option<String>,
    last_focus_mode: bool,
    collapsed: bool,
    order: Option<Order>,
    source: (super::Sort, Vec<String>),
    scroll: ScrollHandle,
}
pub(crate) fn placeholder(zh: bool) -> &'static str {
    tr(
        zh,
        "搜索名称、地址、备注或标签",
        "Search by name, address, note, or tag",
    )
}
impl Dashboard {
    pub(crate) fn new(w: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        let search = cx.new(|cx| InputState::new(w, cx).placeholder(placeholder(zh)));
        cx.subscribe(&search, |ws, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                ws.dashboard.scroll.set_offset(Default::default());
            }
            cx.notify();
        })
        .detach();
        Self {
            search,
            batch: Default::default(),
            status: 0,
            tag: String::new(),
            list: false,
            selected: None,
            collapsed: false,
            focus_request: None,
            last_focus_mode: false,
            order: None,
            source: Default::default(),
            scroll: ScrollHandle::new(),
        }
    }
    pub(crate) fn set_locale(&self, zh: bool, w: &mut Window, cx: &mut App) {
        self.search
            .update(cx, |s, cx| s.set_placeholder(placeholder(zh), w, cx));
    }
}

impl Workspace {
    pub(crate) fn dashboard(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tree = Tree::new(&self.store.profiles, &self.store.folders);
        let mut folders = vec![(json!(""), tr(zh, "全部分组", "All folders").into())];
        folders.extend(
            tree.folders()
                .into_iter()
                .map(|(n, d, _)| (json!(n.id), format!("{}{}", "  ".repeat(d), n.text("name")))),
        );
        let root = self
            .hosts
            .folder
            .as_deref()
            .filter(|id| folders.iter().any(|(v, _)| v == id))
            .unwrap_or_default();
        let nodes = tree
            .walk(root, None, self.manager.sort)
            .into_iter()
            .filter(|(n, _)| !n.folder())
            .map(|(n, _)| n)
            .collect::<Vec<_>>();
        let host_width = self.host_width();
        let state = &mut self.dashboard;
        if state.source.0 != self.manager.sort
            || !state
                .source
                .1
                .iter()
                .map(String::as_str)
                .eq(nodes.iter().map(|n| n.id))
        {
            state.source = (
                self.manager.sort,
                nodes.iter().map(|n| n.id.to_string()).collect(),
            );
            state.order = None;
        }
        state.restore_selection(self.focus_mode);
        let query = state.search.read(cx).value().trim().to_lowercase();
        let mut tags = self
            .store
            .profiles
            .iter()
            .filter_map(|v| v["tags"].as_array())
            .flatten()
            .filter_map(Value::as_str)
            .collect::<BTreeSet<_>>();
        if !state.tag.is_empty() {
            tags.insert(&state.tag);
        }
        let statuses = [
            tr(zh, "全部连接", "All connections"),
            tr(zh, "已连接", "Connected"),
            tr(zh, "连接中", "Connecting"),
            tr(zh, "未连接", "Not connected"),
        ];
        let mut counts = [0; 4];
        let live = model::live_tabs(
            self.sessions.server_tabs(),
            &self.sessions.snapshot["sessions"],
        );
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let mut rows = vec![];
        for node in nodes {
            if !model::matches(node.data, &state.tag, &query) {
                continue;
            }
            let (status, tab) = live
                .get(node.id)
                .map(|&(s, t)| (s, Some(t)))
                .unwrap_or((3, None));
            counts[0] += 1;
            counts[status] += 1;
            if state.status != 0 && state.status != status {
                continue;
            }
            let tags = node.data["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            rows.push(Row {
                id: node.id,
                node,
                status,
                tab,
                columns: [
                    node.text("name").into(),
                    summary(node.data, masked),
                    node.text("type").to_uppercase(),
                    statuses[status].into(),
                    tags,
                ],
            });
        }
        state.batch.sync(
            &rows,
            self.sessions.server_tabs(),
            &self.sessions.snapshot["sessions"],
            &self.store.profiles,
        );
        // Sorting is a presentation choice in ServerManagementList. It must
        // not silently change the default inspection or batch preparation target.
        let first = rows.first().map(|r| r.id);
        let batch_rows = (state.list && state.order.is_some()).then(|| rows.clone());
        if state.list {
            model::sort(&mut rows, state.order);
        }
        let selected = match state.selected.as_deref() {
            Some("") => None,
            key => rows
                .iter()
                .find(|r| Some(r.id) == key)
                .or_else(|| rows.iter().find(|row| Some(row.id) == first)),
        };
        let mut filters = div().flex().flex_wrap().gap(unit(6.));
        if folders.len() > 1 {
            filters = filters.child(select(
                "dashboard-folder",
                json!(root),
                folders,
                p,
                cx,
                |ws, v, _, cx| {
                    ws.hosts.folder = v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                    ws.dashboard.scroll.set_offset(Default::default());
                    cx.notify();
                },
            ));
        }
        let status_width = if zh { 364. } else { 510. };
        let free = crate::ui::design(w.viewport_size().width)
            - host_width
            - 48.
            - if state.collapsed || self.focus_mode {
                44.
            } else {
                320.
            };
        if free >= status_width {
            filters = filters.child(
                Segments {
                    neutral: true,
                    key: "dashboard-status",
                    selected: state.status,
                    titles: statuses,
                    font: 12.,
                    palette: p,
                    disabled: [false; 4],
                }
                .counted_control(
                    tr(zh, "连接状态", "Connection status"),
                    [
                        "dashboard-all",
                        "dashboard-online",
                        "dashboard-connecting",
                        "dashboard-offline",
                    ],
                    status_width,
                    [
                        (None, counts[0]),
                        (Some(p.success), counts[1]),
                        (Some(p.warning), counts[2]),
                        (Some(p.faint), counts[3]),
                    ],
                    cx,
                    |ws, i, cx| {
                        ws.dashboard.status = i;
                        ws.dashboard.scroll.set_offset(Default::default());
                        cx.notify();
                    },
                ),
            );
        } else {
            filters = filters.child(select(
                "dashboard-status",
                json!(state.status),
                statuses
                    .iter()
                    .enumerate()
                    .map(|(i, label)| (json!(i), format!("{label}  {}", counts[i])))
                    .collect(),
                p,
                cx,
                |ws, v, _, cx| {
                    ws.dashboard.status = v.as_u64().unwrap_or(0) as usize;
                    ws.dashboard.scroll.set_offset(Default::default());
                    cx.notify();
                },
            ));
        }
        if !tags.is_empty() {
            let mut options = vec![(json!(""), tr(zh, "全部标签", "All tags").into())];
            options.extend(tags.into_iter().map(|t| (json!(t), t.into())));
            filters = filters.child(select(
                "dashboard-tag",
                json!(state.tag),
                options,
                p,
                cx,
                |ws, v, _, cx| {
                    ws.dashboard.tag = v.as_str().unwrap_or_default().into();
                    ws.dashboard.scroll.set_offset(Default::default());
                    cx.notify();
                },
            ));
        }
        let state = &self.dashboard;
        let collapsed = state.collapsed || self.focus_mode;
        let side = crate::ui::segmented::position(
            "dashboard-inspector",
            if collapsed { 44. } else { 320. },
            w,
            cx,
        );
        let width =
            (crate::ui::design(w.viewport_size().width) - self.host_width() - side - 48.).max(1.);
        let control = Segments {
            neutral: true,
            key: "dashboard-view",
            selected: state.list as usize,
            titles: [tr(zh, "卡片", "Cards"), tr(zh, "列表", "List")],
            font: 12.,
            palette: p,
            disabled: [false; 2],
        };
        let buttons = control
            .control(
                tr(zh, "总览视图", "Overview view"),
                ["dashboard-cards", "dashboard-list"],
                108.,
                cx,
                |ws, i, cx| {
                    ws.dashboard.list = i == 1;
                    ws.dashboard.scroll.set_offset(Default::default());
                    cx.notify();
                },
            )
            .flex_none();
        let title = folders_title(&self.store.folders, root, zh);
        let head = div()
            .min_h(unit(36.))
            .flex()
            .items_center()
            .gap(unit(12.))
            .flex_none()
            .child(icon("material-dashboard", 26., p.highlight))
            .child(
                column(1.)
                    .font_weight(FontWeight::NORMAL)
                    .text_size(crate::ui::text(24.))
                    .line_height(crate::ui::text(28.8))
                    .child(title),
            )
            .child(
                p.icon_button("dashboard-create")
                    .size(unit(36.))
                    .accessibility_label(tr(zh, "新建连接", "New connection"))
                    .child(icon("app-plus", 16., p.text))
                    .on_click(cx.listener(|ws, _, w, cx| ws.edit_profile(None, false, w, cx))),
            );
        let mut body = div()
            .id("dashboard-main")
            .size_full()
            .flex()
            .flex_col()
            .px(unit(24.))
            .pt(unit(23.))
            .pb(unit(if state.list { 6. } else { 30. }))
            .gap(unit(16.))
            .overflow_y_scroll()
            .track_scroll(&state.scroll)
            .child(head)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(unit(10.))
                    .child(filters)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(unit(8.))
                            .child(self.workspace_search(
                                &state.search,
                                (width - 116.).max(138.),
                                placeholder(zh),
                                w,
                                cx,
                            ))
                            .child(buttons),
                    ),
            );
        body = body.child(self.batch_tools(batch_rows.as_deref().unwrap_or(&rows), selected, cx));
        if rows.is_empty() {
            body = body.child(div().text_color(p.muted).child(tr(
                zh,
                "没有匹配的服务器",
                "No matching servers",
            )));
        } else {
            let mut grid = if state.list {
                div()
                    .flex()
                    .flex_col()
                    .rounded(unit(6.))
                    .border_1()
                    .border_color(p.border_default)
                    .bg(p.card)
                    .child(self.dashboard_columns(cx))
            } else {
                div()
                    .grid()
                    .grid_cols(((width + 12.) / 257.).max(1.) as u16)
                    .gap(unit(12.))
            };
            let reorder = state.can_reorder(cx);
            for row in &rows {
                let id = row.id.to_owned();
                let active = selected.is_some_and(|r| r.id == row.id);
                let item = if state.list {
                    self.dashboard_line(row, cx)
                } else {
                    self.dashboard_card(row, cx)
                };
                let target = id.clone();
                let keyboard = id.clone();
                let context = id.clone();
                let title = row.columns[0].clone();
                grid = grid.child(
                    item.id(SharedString::from(format!("dashboard-{}", row.id)))
                        .role(Role::Button)
                        .aria_label(row.columns[0].clone())
                        .aria_selected(active)
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .when(active, |d| {
                            d.when(!state.list, |d| {
                                d.border_color(p.highlight).shadow(vec![
                                    BoxShadow::new(unit(0.), unit(0.), p.highlight)
                                        .spread_radius(unit(1.)),
                                ])
                            })
                            .when(state.list, |d| {
                                d.bg(p.hover).child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top(unit(5.))
                                        .bottom(unit(5.))
                                        .w(unit(3.))
                                        .bg(p.text)
                                        .rounded_r(unit(2.)),
                                )
                            })
                        })
                        .when(!active, |d| d.hover(move |s| s.bg(p.hover)))
                        .focus_visible(move |d| d.border_color(p.focus_ring).border_1())
                        .on_click(cx.listener(move |ws, _: &ClickEvent, _, cx| {
                            ws.dashboard.selected = Some(id.clone());
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |ws, _, _, cx| {
                                ws.dashboard.selected = Some(context.clone());
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.modifiers != Modifiers::default() {
                                return;
                            }
                            match e.keystroke.key.as_str() {
                                "enter" | "space" => ws.dashboard.selected = Some(keyboard.clone()),
                                "escape" => ws.dashboard.selected = Some(String::new()),
                                _ => return,
                            }
                            w.prevent_default();
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .when(reorder, |d| {
                            use selection::CardDrag;
                            d.on_drag(CardDrag::new(row.id, root), move |_, _, _, cx| {
                                cx.new(|_| super::Preview(title.clone(), p))
                            })
                            .on_drag_move(|event: &DragMoveEvent<CardDrag>, _, cx| {
                                if event.bounds.contains(&event.event.position) {
                                    event
                                        .drag(cx)
                                        .after
                                        .set(event.event.position.y >= event.bounds.center().y);
                                }
                            })
                            .drag_over::<CardDrag>(move |s, drag, _, _| {
                                if drag.after.get() {
                                    s.border_b_2().border_color(p.highlight)
                                } else {
                                    s.border_t_2().border_color(p.highlight)
                                }
                            })
                            .on_drop(cx.listener(
                                move |ws, drag: &CardDrag, _, cx| {
                                    ws.reorder_dashboard(drag, &target, cx)
                                },
                            ))
                        })
                        .test_support()
                        .context_menu(self.server_menu(row.id, false, cx)),
                );
            }
            body = body.child(
                grid.flex_shrink_0()
                    .when(state.list, |d| d.flex_grow(1.))
                    .id("dashboard-grid")
                    .test_support()
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.dashboard.selected = Some(String::new());
                        cx.notify();
                    })),
            );
        }
        div()
            .flex()
            .size_full()
            .bg(p.bg)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(scroll::vertical(body, &state.scroll, p)),
                    )
                    .child(self.footer(cx)),
            )
            .child(self.dashboard_inspector(selected, collapsed, side, cx))
    }
}

fn folders_title(folders: &[Value], root: &str, zh: bool) -> String {
    folders
        .iter()
        .find(|f| f["id"] == root)
        .and_then(|f| f["name"].as_str())
        .unwrap_or(tr(zh, "服务器总览", "Server overview"))
        .into()
}
