use super::*;
use crate::manager::dashboard::Address;
use crate::ui::unit;
use gpui_kit::component::menu::ContextMenuExt;
use std::collections::HashMap;

impl Topology {
    pub(super) fn cancel_gestures(&mut self) {
        self.drag = None;
        self.pan = None;
        self.space = false;
        if let Some((_, width)) = self.resizing.take() {
            self.details_width = width;
        }
    }
    pub(super) fn preview_move(&mut self, pos: Point<Pixels>, available: f32) -> bool {
        if let Some((start, width)) = self.resizing {
            self.details_width = (width + crate::ui::design(start - pos.x)).clamp(264., available);
            return true;
        }
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        let d = pos - drag.start + drag.offset - self.scroll.offset();
        let dx = crate::ui::design(d.x) / drag.zoom;
        let dy = crate::ui::design(d.y) / drag.zoom;
        if drag.preview.is_none() && dx.hypot(dy) < 3. {
            return false;
        }
        drag.preview = Some((
            (drag.origin.0 + dx).clamp(0., 200000.),
            (drag.origin.1 + dy).clamp(0., 200000.),
        ));
        true
    }
    fn fit_view(&mut self, width: f32, height: f32) {
        let size = self.scroll.bounds().size;
        let client = (
            crate::ui::design(size.width),
            crate::ui::design(size.height),
        );
        if client.0 <= 0. || client.1 <= 0. {
            return;
        }
        self.zoom = ((client.0 - 40.) / width)
            .min((client.1 - 40.) / height)
            .clamp(0.35, 2.5);
        self.scroll.set_offset(point(
            unit((client.0 - width * self.zoom).min(0.) * 0.5),
            unit((client.1 - height * self.zoom).min(0.) * 0.5),
        ));
    }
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
    pub(super) fn finish_drag(
        &mut self,
        pos: Point<Pixels>,
        available: f32,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.topology;
        if state.drag.is_none() && state.resizing.is_none() && state.pan.is_none() {
            return;
        }
        state.pan = None;
        state.preview_move(pos, available);
        state.resizing = None;
        cx.notify();
        if let Some(Drag {
            id,
            preview: Some((x, y)),
            ..
        }) = state.drag.take()
            && !self.store.locked
            && self.page == crate::Page::Topology
            && id == state.selected
            && state
                .board
                .nodes
                .iter()
                .any(|n| n["id"] == id && state.visible(n))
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
        let sessions = &self.sessions.snapshot["sessions"];
        let now = chrono::Utc::now().timestamp_millis();
        let live = crate::manager::dashboard::live_tabs(self.sessions.server_tabs(), sessions);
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
            let label = self.topology_title(node);
            let profile = self.store.profiles.iter().find(|pr| pr["id"] == id);
            let role = if state.routes.names.contains_key(id) {
                "proxy"
            } else {
                profile
                    .and_then(|p| p["deviceRole"].as_str())
                    .or_else(|| node["role"].as_str())
                    .unwrap_or("server")
            };
            let (device, role_label) = crate::manager::dashboard::role_info(role, zh);
            let protocol = profile
                .map(super::facts::protocol)
                .or_else(|| state.routes.protocols.get(id).cloned())
                .unwrap_or_default();
            let masked = self.store.preferences["maskConnectionAddresses"] == true;
            let details = profile
                .map(|p| crate::summary(p, false))
                .or_else(|| state.routes.addresses.get(id).cloned());
            let (status, tab) = live.get(id).copied().unwrap_or_default();
            let selected = state.link_draft.is_none() && state.selected == id;
            let key = id.to_owned();
            let move_id = key.clone();
            let mut card = div()
                .id(SharedString::from(format!("topology-node-{id}")))
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_selected(selected)
                .when_some(state.focus.get(id), |d, focus| d.track_focus(focus))
                .focus_visible(move |d| d.border_color(p.focus_ring))
                .absolute()
                .left(unit(rect.x * z))
                .top(unit(rect.y * z))
                .w(unit(rect.w * z))
                .h(unit(rect.h * z))
                .px(unit(9. * z))
                .py(unit(6. * z))
                .flex()
                .flex_col()
                .gap(unit(3. * z))
                .overflow_hidden()
                .rounded(unit(6. * z))
                .border_1()
                .border_color(if selected {
                    p.highlight
                } else {
                    p.border_default
                })
                .bg(p.selected)
                .when(selected, |d| {
                    d.shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), p.highlight).spread_radius(unit(1.)),
                    ])
                })
                .when(!selected, |d| {
                    d.hover(move |s| s.border_color(p.border_strong))
                })
                .cursor_grab()
                .text_size(crate::ui::text(11. * z))
                .line_height(crate::ui::text(13.2 * z))
                .child(
                    line()
                        .gap(unit(5. * z))
                        .text_color(p.muted)
                        .text_size(crate::ui::text(10. * z))
                        .line_height(crate::ui::text(12. * z))
                        .child(icon(
                            if protocol == "SERIAL" {
                                "material-usb"
                            } else {
                                device
                            },
                            12. * z,
                            p.highlight,
                        ))
                        .child(
                            div()
                                .text_color(p.highlight)
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(role_label),
                        )
                        .child(div().flex_1().truncate().child(protocol))
                        .when(profile.is_some(), |d| {
                            d.child(p.status_indicator(
                                match status {
                                    1 => "connected",
                                    2 => "connecting",
                                    _ => "idle",
                                },
                                z,
                            ))
                        }),
                )
                .child(
                    div()
                        .truncate()
                        .mt(unit(1. * z))
                        .font_weight(FontWeight::BOLD)
                        .text_size(crate::ui::text(13. * z))
                        .line_height(crate::ui::text(15.6 * z))
                        .child(label),
                )
                .when_some(details, |d, s| {
                    let hide = masked && !profile.is_some_and(|p| p["type"] == "serial");
                    d.child(
                        div()
                            .text_color(p.muted)
                            .truncate()
                            .child(Address::new("node-address", s, hide, p).passive()),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |ws, e: &MouseDownEvent, w, cx| {
                        if ws.topology.space {
                            return;
                        }
                        if let Some(focus) = ws.topology.focus.get(&key) {
                            focus.focus(w, cx);
                        }
                        ws.select_topology_node(key.clone(), w, cx);
                        ws.topology.drag = Some(Drag {
                            id: key.clone(),
                            start: e.position,
                            offset: ws.topology.scroll.offset(),
                            zoom: z,
                            origin: (rect.x, rect.y),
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
                let connected = (status == 1).then_some(tab);
                let metrics = connected
                    .map(|t| crate::session::insights::live_metrics(sessions, t, id, now))
                    .unwrap_or(&Value::Null);
                for metric in node["metrics"]
                    .as_array()
                    .filter(|_| profile.is_some_and(super::services::supports_metrics))
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    for (title, value) in super::metrics::values(metric, metrics, node, masked, zh)
                    {
                        card =
                            card.child(
                                line()
                                    .justify_between()
                                    .text_size(crate::ui::text(10. * z))
                                    .line_height(crate::ui::text(13. * z))
                                    .child(div().text_color(p.muted).truncate().child(title))
                                    .child(
                                        if metric == "ip"
                                            && masked
                                            && let Some(ip) =
                                                metrics["ip"].as_str().filter(|v| !v.is_empty())
                                        {
                                            div().min_w_0().flex_1().truncate().text_right().child(
                                                Address::new("node-ip", ip, true, p).passive(),
                                            )
                                        } else {
                                            div().min_w_0().truncate().child(value)
                                        },
                                    ),
                            );
                    }
                }
            }
            card = card.children(self.topology_service_rows(node, z));
            let right_id = id.to_owned();
            plane = plane.child(
                card.test_support()
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |ws, _, w, cx| {
                            if let Some(focus) = ws.topology.focus.get(&right_id) {
                                focus.focus(w, cx);
                            }
                            ws.select_topology_node(right_id.clone(), w, cx);
                            cx.notify();
                        }),
                    )
                    .context_menu(self.server_menu(id, true, cx)),
            );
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
            ("zoom-reset", format!("{:.0}%", z * 100.), 1.),
            ("zoom-out", "−".into(), z / 1.2),
            ("zoom-in", "+".into(), z * 1.2),
        ] {
            zoom = zoom.child(
                p.action_button(id)
                    .h(unit(30.))
                    .p_0()
                    .when(id == "zoom-reset", |d| d.ghost().w(unit(44.)))
                    .when(id != "zoom-reset", |d| {
                        d.w(unit(30.))
                            .rounded_full()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border_default)
                    })
                    .label(title)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.topology.zoom_at(next, None);
                        cx.notify();
                    })),
            );
        }
        zoom = zoom.child(
            p.icon_button("zoom-fit")
                .rounded_full()
                .border_1()
                .border_color(p.border_default)
                .size(unit(30.))
                .map(crate::ui::button_tip(tr(zh, "适应画布", "Fit view")))
                .child(icon("material-fit_screen", 16., p.text))
                .on_click(cx.listener(move |ws, _, _, cx| {
                    ws.topology.fit_view(width, height);
                    cx.notify();
                })),
        );
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .border_1()
            .border_color(p.border_default)
            .rounded(unit(6.))
            .bg(p.card)
            .child({
                let grid_scroll = state.scroll.clone();
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, _| {
                        let step = unit(16. * z);
                        let offset = grid_scroll.offset();
                        let dot = unit(z.clamp(0.6, 1.5)).max(px(1.));
                        let start = |v: Pixels| step * ((v / step + 0.5).rem_euclid(1.));
                        let mut y = bounds.top() + start(offset.y);
                        while y < bounds.bottom() {
                            let mut x = bounds.left() + start(offset.x);
                            while x < bounds.right() {
                                w.paint_quad(
                                    fill(
                                        Bounds::new(
                                            point(x - dot, y - dot),
                                            size(dot * 2., dot * 2.),
                                        ),
                                        p.border_default,
                                    )
                                    .corner_radii(dot),
                                );
                                x += step;
                            }
                            y += step;
                        }
                    },
                )
                .absolute()
                .size_full()
            })
            .child(
                div()
                    .id("topology-viewport")
                    .test_support()
                    .focusable()
                    .tab_stop(true)
                    .on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                        let k = &e.keystroke;
                        if k.key == "escape" {
                            ws.topology.cancel_gestures();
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
                    ),
            )
            .child(zoom)
    }
}
