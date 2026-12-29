use super::*;
use crate::ui::unit;
use std::collections::HashMap;

impl Topology {
    fn zoom_at(&mut self, zoom: f32, pointer: Option<Point<Pixels>>) {
        let zoom = zoom.clamp(0.35, 2.5);
        let bounds = self.scroll.bounds();
        let anchor = pointer.unwrap_or_else(|| bounds.center()) - bounds.origin;
        self.scroll
            .set_offset(anchor - (anchor - self.scroll.offset()) * (zoom / self.zoom));
        self.zoom = zoom;
    }
}

impl Workspace {
    pub(super) fn finish_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(Drag {
            id,
            preview: Some((x, y)),
            ..
        }) = self.topology.drag.take()
        {
            self.update_node(
                &id,
                |n| {
                    n["x"] = json!(x);
                    n["y"] = json!(y);
                },
                cx,
            );
        }
    }
    pub(super) fn topology_canvas(&self, scale: f32, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let state = &self.topology;
        let z = state.zoom;
        let mut rects = HashMap::new();
        let (mut width, mut height) = (320f32, 200f32);
        for node in state.board.nodes.iter().filter(|n| state.visible(n)) {
            let mut rect = Rect::new(node, scale);
            if let Some(drag) = &state.drag
                && node["id"] == drag.id
                && let Some((x, y)) = drag.preview
            {
                rect.x = x;
                rect.y = y;
            }
            width = width.max(rect.x + rect.w + 40.);
            height = height.max(rect.y + rect.h + 40.);
            rects.insert(node["id"].as_str().unwrap_or_default(), rect);
        }
        let mut plane = self.link_plane(&rects, width, height, cx);
        for node in &state.board.nodes {
            let id = node["id"].as_str().unwrap_or_default();
            if !state.visible(node) {
                continue;
            }
            let rect = rects[id];
            let label = state
                .routes
                .names
                .get(id)
                .cloned()
                .unwrap_or_else(|| name(&self.store.profiles, node, zh));
            let profile = self.store.profiles.iter().find(|pr| pr["id"] == id);
            let selected = state.link_draft.is_none() && state.selected == id;
            let key = id.to_owned();
            let move_id = key.clone();
            let mut card = div()
                .id(SharedString::from(format!("topology-node-{id}")))
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .absolute()
                .left(unit(rect.x * z))
                .top(unit(rect.y * z))
                .w(unit(rect.w * z))
                .h(unit(rect.h * z))
                .p(unit(10. * z))
                .flex()
                .flex_col()
                .gap(unit(5. * z))
                .overflow_hidden()
                .rounded(unit(10. * z))
                .border_1()
                .border_color(if selected {
                    p.highlight
                } else {
                    p.border_default
                })
                .bg(p.card)
                .cursor_grab()
                .text_size(crate::ui::text(12. * z))
                .line_height(crate::ui::text(15. * z))
                .child(
                    line().child(icon("app-server", 16. * z, p.muted)).child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |ws, e: &MouseDownEvent, w, cx| {
                        if ws.topology.space {
                            return;
                        }
                        ws.select_topology_node(key.clone(), w, cx);
                        ws.topology.drag = Some(Drag {
                            id: key.clone(),
                            start: e.position,
                            offset: ws.topology.scroll.offset(),
                            preview: None,
                        });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers != Modifiers::default() {
                        return;
                    }
                    let (dx, dy) = match e.keystroke.key.as_str() {
                        "enter" | "space" => {
                            ws.select_topology_node(move_id.clone(), w, cx);
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        "left" => (-12., 0.),
                        "right" => (12., 0.),
                        "up" => (0., -12.),
                        "down" => (0., 12.),
                        _ => return,
                    };
                    ws.select_topology_node(move_id.clone(), w, cx);
                    ws.update_node(
                        &move_id,
                        |n| {
                            n["x"] = json!((rect.x + dx).clamp(0., 200000.));
                            n["y"] = json!((rect.y + dy).clamp(0., 200000.));
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }));
            if profile.is_some() {
                let sessions = &self.sessions.snapshot["sessions"];
                let connected = self
                    .sessions
                    .tabs
                    .iter()
                    .filter(|t| t["profileId"] == id)
                    .filter_map(|t| t["id"].as_str())
                    .find(|t| sessions[*t]["connected"] == true);
                let metrics = connected
                    .map(|t| &crate::session::monitor_source(sessions, t).1["systemMetrics"])
                    .unwrap_or(&Value::Null);
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(6. * z))
                        .child(p.status_indicator(
                            if connected.is_some() {
                                "connected"
                            } else {
                                "idle"
                            },
                            z,
                        ))
                        .text_color(if connected.is_some() {
                            p.success
                        } else {
                            p.muted
                        })
                        .child(if connected.is_some() {
                            tr(zh, "已连接", "Connected")
                        } else {
                            tr(zh, "未连接", "Not connected")
                        }),
                );
                for metric in node["metrics"]
                    .as_array()
                    .filter(|_| profile.is_some_and(super::services::supports_metrics))
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    for (title, value) in super::metrics::values(
                        metric,
                        metrics,
                        node,
                        self.store.preferences["maskConnectionAddresses"] == true,
                        zh,
                    ) {
                        card = card.child(
                            line()
                                .justify_between()
                                .child(div().truncate().child(title))
                                .child(div().truncate().child(value)),
                        );
                    }
                }
            }
            card = card.children(self.topology_service_rows(node, z));
            plane = plane.child(card.test_support());
        }
        if rects.is_empty() {
            plane = plane.child(
                div()
                    .pt(unit(80.))
                    .pl(unit(20.))
                    .text_color(p.muted)
                    .child(tr(
                        zh,
                        "选择一个已保存的连接，再点「+」添加节点。",
                        "Choose a saved connection and click + to add a node.",
                    )),
            );
        }
        let mut zoom = line().absolute().top(unit(10.)).right(unit(14.));
        for (id, title, next) in [
            ("zoom-out", "−".into(), z / 1.2),
            ("zoom-reset", format!("{:.0}%", z * 100.), 1.),
            ("zoom-in", "+".into(), z * 1.2),
        ] {
            zoom = zoom.child(p.action_button(id).label(title).on_click(cx.listener(
                move |ws, _, _, cx| {
                    ws.topology.zoom_at(next, None);
                    cx.notify();
                },
            )));
        }
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .id("topology-viewport")
                    .focusable()
                    .tab_stop(true)
                    .on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                        let k = &e.keystroke;
                        if k.key == "escape" {
                            ws.topology.select(String::new(), w, cx);
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        if k.key == "space" {
                            ws.topology.space = true;
                            cx.stop_propagation();
                            return;
                        }
                        if !(if cfg!(target_os = "macos") {
                            k.modifiers.platform
                        } else {
                            k.modifiers.control
                        }) {
                            return;
                        }
                        let z = ws.topology.zoom;
                        let next = match k.key.as_str() {
                            "=" | "+" => z * 1.2,
                            "-" => z / 1.2,
                            "0" => 1.,
                            _ => return,
                        };
                        ws.topology.zoom_at(next, None);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .on_key_up(cx.listener(|ws, e: &KeyUpEvent, _, _| {
                        if e.keystroke.key == "space" {
                            ws.topology.space = false;
                        }
                    }))
                    .on_scroll(cx.listener(|ws, e: &ScrollEvent, _, cx| {
                        let delta = e.delta.pixel_delta(unit(16.));
                        if e.modifiers.control
                            || (cfg!(target_os = "macos") && e.modifiers.platform)
                        {
                            let next = ws.topology.zoom * (f32::from(delta.y) * 0.002).exp();
                            ws.topology.zoom_at(next, Some(e.position));
                        } else if e.modifiers.shift {
                            let scroll = &ws.topology.scroll;
                            let dx = if delta.y == unit(0.) {
                                delta.x
                            } else {
                                delta.y
                            };
                            scroll.set_offset(scroll.offset() + point(dx, unit(0.)));
                        } else {
                            return;
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|ws, e: &MouseDownEvent, _, cx| {
                            ws.topology.pan = Some(e.position - ws.topology.scroll.offset());
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(|ws, _, _, _| ws.topology.pan = None),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|ws, _, _, _| ws.topology.pan = None),
                    )
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&state.scroll)
                    .child(plane)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|ws, e: &MouseDownEvent, w, cx| {
                            if ws.topology.space {
                                ws.topology.pan = Some(e.position - ws.topology.scroll.offset());
                                return;
                            }
                            ws.topology.pan = None;
                            ws.topology.select(String::new(), w, cx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |ws, e: &MouseMoveEvent, _, cx| {
                        if e.pressed_button.is_none() {
                            ws.topology.pan = None;
                        }
                        if let Some(start) = ws.topology.pan {
                            ws.topology.scroll.set_offset(e.position - start);
                            cx.notify();
                            return;
                        }
                        if !e.dragging() {
                            ws.topology.drag = None;
                            return;
                        }
                        let Some(drag) = &mut ws.topology.drag else {
                            return;
                        };
                        let delta =
                            e.position - drag.start + drag.offset - ws.topology.scroll.offset();
                        let (dx, dy) = (
                            crate::ui::design(delta.x) / z,
                            crate::ui::design(delta.y) / z,
                        );
                        if drag.preview.is_none() && dx.hypot(dy) < 3. {
                            return;
                        }
                        if let Some(n) = ws.topology.board.node_mut(&drag.id) {
                            let r = Rect::new(n, scale);
                            drag.preview = Some((
                                (r.x + dx).clamp(0., 200000.),
                                (r.y + dy).clamp(0., 200000.),
                            ));
                            cx.notify();
                        }
                    })),
            )
            .child(zoom)
    }
}
