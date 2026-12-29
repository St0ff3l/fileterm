mod canvas_view;
mod codec;
mod details;
mod links;
mod metrics;
mod model;
mod routes;
mod samples;
mod services;
#[cfg(test)]
mod tests;
use crate::ui::unit;
use crate::{Workspace, icon, scroll, tr, ui::select::select};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::{
    component::{
        Disableable, WindowExt,
        button::{ButtonVariant, ButtonVariants},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use model::{Board, KEY, LEGACY, Rect};
use serde_json::{Value, json};

struct Drag {
    id: String,
    start: Point<Pixels>,
    offset: Point<Pixels>,
    preview: Option<(f32, f32)>,
}

pub(crate) struct Topology {
    board: Board,
    routes: routes::Routes,
    samples: samples::Samples,
    services: services::ServiceEditor,
    display_expanded: bool,
    revision: u64,
    scale: f32,
    show_routes: bool,
    stored: Option<String>,
    legacy: Option<String>,
    loaded: bool,
    candidate: String,
    selected: String,
    target: String,
    label: Entity<InputState>,
    memo: Entity<TextareaState>,
    link_name: Entity<InputState>,
    link_draft: Option<Value>,
    zoom: f32,
    pan: Option<Point<Pixels>>,
    space: bool,
    drag: Option<Drag>,
    scroll: ScrollHandle,
    details_width: f32,
    resizing: bool,
}

fn line() -> Div {
    div().flex().items_center().gap(unit(8.))
}
fn name(profiles: &[Value], node: &Value, zh: bool) -> String {
    node["label"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            profiles
                .iter()
                .find(|p| p["id"] == node["id"])
                .and_then(|p| p["name"].as_str())
        })
        .unwrap_or(tr(zh, "连接已不可用", "Connection unavailable"))
        .into()
}
impl Topology {
    pub(crate) fn new(zh: bool, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let label =
            cx.new(|cx| InputState::new(w, cx).validate(|s, _| s.encode_utf16().count() <= 80));
        let memo = cx.new(|cx| TextareaState::new(w, cx).rows(5));
        cx.subscribe(&label, |ws, input, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) || ws.store.locked {
                return;
            }
            let value = input.read(cx).value().to_string();
            let id = ws.topology.selected.clone();
            if ws
                .topology
                .board
                .nodes
                .iter()
                .any(|n| n["id"] == id && n["label"].as_str().unwrap_or_default() != value)
            {
                ws.update_node(
                    &id,
                    |n| {
                        if value.is_empty() {
                            if let Some(fields) = n.as_object_mut() {
                                fields.remove("label");
                            }
                        } else {
                            n["label"] = json!(value);
                        }
                    },
                    cx,
                );
            }
        })
        .detach();
        cx.subscribe(&memo, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify()
            }
        })
        .detach();
        let link_name =
            cx.new(|cx| InputState::new(w, cx).validate(|v, _| v.encode_utf16().count() <= 64));
        cx.subscribe(&link_name, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify()
            }
        })
        .detach();
        let result = Self {
            board: Board::default(),
            revision: 0,
            scale: crate::ui::design(w.rem_size()) / 16.,
            routes: Default::default(),
            samples: Default::default(),
            services: services::ServiceEditor::new(w, cx),
            display_expanded: false,
            show_routes: true,
            stored: None,
            legacy: None,
            loaded: false,
            candidate: String::new(),
            selected: String::new(),
            target: String::new(),
            label,
            memo,
            link_name,
            link_draft: None,
            zoom: 1.,
            pan: None,
            space: false,
            drag: None,
            scroll: ScrollHandle::new(),
            details_width: 264.,
            resizing: false,
        };
        result.set_locale(zh, w, cx);
        result
    }
    pub(crate) fn set_locale(&self, zh: bool, w: &mut Window, cx: &mut App) {
        self.label.update(cx, |s, cx| {
            s.set_placeholder(
                tr(
                    zh,
                    "留空时使用连接名称",
                    "Uses the connection name when empty",
                ),
                w,
                cx,
            )
        });
        self.memo.update(cx, |s, cx| {
            s.set_placeholder(
                tr(
                    zh,
                    "记录这个节点的待办或注意事项…",
                    "Add reminders or notes for this node…",
                ),
                w,
                cx,
            )
        });
    }
    fn visible(&self, node: &Value) -> bool {
        let id = node["id"].as_str().unwrap_or_default();
        (self.show_routes && self.routes.ids.contains(id))
            || (node["routeOnly"] != true && !id.starts_with("topology-proxy:"))
    }
    fn select(&mut self, id: String, w: &mut Window, cx: &mut App) {
        self.drag = None;
        if self.link_draft.take().is_none() && self.selected == id {
            return;
        }
        self.selected = id;
        self.target.clear();
        let n = self
            .board
            .nodes
            .iter()
            .find(|n| n["id"] == self.selected)
            .unwrap_or(&Value::Null);
        self.label.update(cx, |s, cx| {
            s.set_value(n["label"].as_str().unwrap_or_default().to_owned(), w, cx)
        });
        self.memo.update(cx, |s, cx| {
            s.set_value(n["memo"].as_str().unwrap_or_default().to_owned(), w, cx)
        });
        self.link_name.update(cx, |s, cx| s.set_value("", w, cx));
    }
}

impl Workspace {
    pub(crate) fn load_topology(&mut self, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        self.topology.drag = None;
        self.topology.pan = None;
        self.topology.space = false;
        self.topology.resizing = false;
        if self.topology.loaded {
            self.refresh_routes(cx);
            self.sync_topology_samples(true, cx);
            return;
        }
        let read = |key: &str| {
            app_get_ui_state_item(self.store.app.clone(), key.into()).map_err(|e| e.to_string())
        };
        let result = (|| {
            let v2 = read(KEY)?;
            let legacy = if v2.is_none() { read(LEGACY)? } else { None };
            let board = match v2.as_ref().or(legacy.as_ref()) {
                None => Board::default(),
                Some(s) => Board::decode(s, self.topology.scale).ok_or_else(|| {
                    tr(
                        self.zh,
                        "无法读取本地画板。",
                        "Unable to read the local board.",
                    )
                    .to_owned()
                })?,
            };
            Ok((board, v2, legacy))
        })();
        match result {
            Ok((board, v2, legacy)) => {
                self.topology.board = board;
                self.topology.stored = v2;
                self.topology.legacy = legacy;
                self.topology.loaded = true;
                self.topology.services.expanded =
                    read(services::SERVICES).ok().flatten().as_deref() == Some("true");
                self.topology.display_expanded =
                    read(services::DISPLAY).ok().flatten().as_deref() == Some("true");
                self.refresh_routes(cx);
                self.sync_topology_samples(true, cx);
            }
            Err(e) => self.show_error(e, cx),
        }
    }
    fn save_board(&mut self, board: Board, cx: &mut Context<Self>) -> bool {
        if self.store.locked || !self.topology.loaded {
            return false;
        }
        let data = board.encode();
        if Board::decode(&data, self.topology.scale).is_none() {
            self.show_error(
                tr(
                    self.zh,
                    "画板数据无效，未保存。",
                    "Invalid board. Changes were not saved.",
                )
                .into(),
                cx,
            );
            return false;
        }
        let result = app_get_ui_state_item(self.store.app.clone(), KEY.into())
            .map_err(|e| e.to_string())
            .and_then(|raw| {
                if raw != self.topology.stored
                    || (raw.is_none()
                        && app_get_ui_state_item(self.store.app.clone(), LEGACY.into())
                            .map_err(|e| e.to_string())?
                            != self.topology.legacy)
                {
                    return Err(tr(
                        self.zh,
                        "画板已在其他窗口修改，未覆盖。",
                        "Another window changed the board. Changes were not saved.",
                    )
                    .into());
                }
                app_set_ui_state_item(self.store.app.clone(), KEY.into(), data.clone())
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = result {
            self.show_error(e, cx);
            return false;
        }
        self.topology.stored = Some(data);
        self.topology.legacy = None;
        self.topology.board = board;
        self.sync_topology_samples(false, cx);
        cx.notify();
        true
    }
    fn update_node(&mut self, id: &str, change: impl FnOnce(&mut Value), cx: &mut Context<Self>) {
        let mut board = self.topology.board.clone();
        if let Some(node) = board.node_mut(id) {
            change(node);
            self.save_board(board, cx);
        }
    }
    pub(crate) fn topology_page(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let state = &self.topology;
        if !state.loaded {
            return line()
                .child(tr(
                    zh,
                    "无法读取本地画板。",
                    "Unable to read the local board.",
                ))
                .child(
                    p.action_button("topology-retry")
                        .label(tr(zh, "重新读取", "Retry"))
                        .on_click(cx.listener(|ws, _, _, cx| {
                            ws.load_topology(cx);
                            cx.notify();
                        })),
                );
        }
        let scale = crate::ui::design(w.rem_size()) / 16.;
        let mut options = vec![(
            json!(""),
            tr(zh, "选择连接以添加…", "Choose a connection…").into(),
        )];
        for profile in &self.store.profiles {
            if !state
                .board
                .nodes
                .iter()
                .any(|n| n["id"] == profile["id"] && n["routeOnly"] != true)
            {
                options.push((
                    profile["id"].clone(),
                    profile["name"].as_str().unwrap_or_default().into(),
                ));
            }
        }
        let add = tr(zh, "添加节点", "Add node");
        let enabled =
            !state.candidate.is_empty() && options.iter().any(|(id, _)| id == &state.candidate);
        let header = line()
            .px(unit(24.))
            .py(unit(16.))
            .flex_none()
            .child(icon("material-edit_note", 20., p.text))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(crate::ui::text(18.))
                    .child(tr(zh, "拓扑画板", "Topology board")),
            )
            .child(
                p.action_button("topology-routes")
                    .label(tr(zh, "代理和跳板连线", "Proxy and jump routes"))
                    .aria_selected(state.show_routes)
                    .when(state.show_routes, |d| d.bg(p.selected))
                    .on_click(cx.listener(|ws, _, w, cx| {
                        let state = &mut ws.topology;
                        state.show_routes = !state.show_routes;
                        if !state.show_routes {
                            state.select(String::new(), w, cx);
                        }
                        cx.notify();
                    })),
            )
            .child(div().w(unit(206.)).child(select(
                "topology-candidate",
                json!(state.candidate),
                options,
                p,
                cx,
                |ws, v, _, cx| {
                    ws.topology.candidate = v.as_str().unwrap_or_default().into();
                    cx.notify();
                },
            )))
            .child(
                p.icon_button("topology-add")
                    .size(unit(32.))
                    .disabled(!enabled)
                    .accessibility_label(add)
                    .tooltip(add)
                    .child(icon("app-plus", 16., p.text))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        let mut board = ws.topology.board.clone();
                        let id = ws.topology.candidate.clone();
                        let added = if let Some(node) = board.node_mut(&id) {
                            if let Some(fields) = node.as_object_mut() {
                                fields.remove("routeOnly");
                            }
                            true
                        } else {
                            board.add(&id, scale)
                        };
                        if added && ws.save_board(board, cx) {
                            ws.topology.candidate.clear();
                            ws.select_topology_node(id, w, cx);
                        }
                    })),
            );
        let available =
            (crate::ui::design(w.viewport_size().width) - self.host_width() - 326.).max(264.);
        let width = state.details_width.min(available);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.topology_canvas(scale, cx))
                    .child(
                        div()
                            .id("topology-resize")
                            .w(unit(6.))
                            .cursor_col_resize()
                            .hover(move |s| s.bg(p.hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|ws, _, _, _| ws.topology.resizing = true),
                            ),
                    )
                    .child(
                        div()
                            .w(unit(width))
                            .flex_none()
                            .h_full()
                            .bg(p.sidebar)
                            .child(scroll::pane(
                                "topology-details".into(),
                                self.topology_details(w, cx),
                                p,
                            )),
                    ),
            )
            .on_mouse_move(cx.listener(move |ws, e: &MouseMoveEvent, w, cx| {
                if ws.topology.resizing && e.dragging() {
                    ws.topology.details_width =
                        crate::ui::design(w.viewport_size().width - e.position.x)
                            .clamp(264., available);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|ws, _, _, cx| {
                    ws.topology.resizing = false;
                    ws.finish_drag(cx)
                }),
            )
    }
}
