use super::*;
use crate::ui::{text, unit};

impl Topology {
    pub(crate) fn select_link(&mut self, index: usize, w: &mut Window, cx: &mut App) {
        let Some(link) = self.board.links.get(index).cloned() else {
            return;
        };
        if self.link_draft.is_some() && self.selected == link["from"] && self.target == link["to"] {
            return;
        }
        self.select(String::new(), w, cx);
        self.selected = link["from"].as_str().unwrap_or_default().into();
        self.target = link["to"].as_str().unwrap_or_default().into();
        self.link_name.update(cx, |s, cx| {
            s.set_value(link["name"].as_str().unwrap_or_default().to_owned(), w, cx)
        });
        self.link_draft = Some(link);
    }
}

impl Workspace {
    pub(super) fn endpoints_label(&self, link: &Value) -> String {
        let node = |key: &str| {
            let id = link[key].as_str().unwrap_or_default();
            self.topology
                .board
                .nodes
                .iter()
                .find(|n| n["id"] == id)
                .map(|n| self.topology_title(n))
                .unwrap_or_default()
        };
        let arrow = match link["direction"].as_str() {
            Some("forward") => "→",
            Some("reverse") => "←",
            Some("both") => "↔",
            _ => "—",
        };
        format!("{} {arrow} {}", node("from"), node("to"))
    }

    pub(super) fn link_editor(
        &self,
        mut panel: Div,
        draft: &Value,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let state = &self.topology;
        let Some(index) = state.board.link(&state.selected, &state.target) else {
            return panel;
        };
        let link = &state.board.links[index];
        let dirty = state.link_name.read(cx).value().trim()
            != link["name"].as_str().unwrap_or_default()
            || draft["kind"] != link["kind"]
            || draft["direction"] != link["direction"];
        panel = panel
            .gap(unit(8.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
                zh,
                "连线详情",
                "Link details",
            )))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.endpoints_label(link)),
            )
            .child(div().text_size(text(12.)).text_color(p.muted).child(tr(
                zh,
                "连线名称",
                "Link name",
            )))
            .child(crate::ui::form_input(&state.link_name, p, w, cx));
        for (field, label, choices) in [
            (
                "kind",
                tr(zh, "连线含义", "Link meaning"),
                vec![
                    ("relation", "网络关联", "Network relation"),
                    ("dependency", "服务依赖", "Service dependency"),
                    ("traffic", "流量路径", "Traffic path"),
                ],
            ),
            (
                "direction",
                tr(zh, "方向", "Direction"),
                vec![
                    ("none", "不标方向", "None"),
                    ("forward", "起点 → 终点", "Forward"),
                    ("reverse", "终点 → 起点", "Reverse"),
                    ("both", "双向", "Both"),
                ],
            ),
        ] {
            panel = panel
                .child(div().text_size(text(12.)).text_color(p.muted).child(label))
                .child(select(
                    field,
                    draft[field].clone(),
                    choices
                        .into_iter()
                        .map(|(k, cn, en)| (json!(k), tr(zh, cn, en).into()))
                        .collect(),
                    p,
                    cx,
                    move |ws, v, _, cx| {
                        if let Some(draft) = ws.topology.link_draft.as_mut() {
                            draft[field] = v;
                            cx.notify();
                        }
                    },
                ));
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap(unit(8.))
                .child(
                    p.panel_button("topology-save-link", zh, w)
                        .disabled(!dirty)
                        .panel_label(tr(zh, "保存", "Save"))
                        .on_click(cx.listener(|ws, _, w, cx| {
                            let s = &ws.topology;
                            let Some(mut draft) = s.link_draft.clone() else {
                                return;
                            };
                            let Some(index) = s.board.link(&s.selected, &s.target) else {
                                return;
                            };
                            let name = s.link_name.read(cx).value().trim().to_owned();
                            if name.encode_utf16().count() > 64 {
                                return;
                            }
                            if name.is_empty() {
                                if let Some(obj) = draft.as_object_mut() {
                                    obj.remove("name");
                                }
                            } else {
                                draft["name"] = json!(name);
                            }
                            let mut board = s.board.clone();
                            board.links[index] = draft.clone();
                            if ws.save_board(board, cx) {
                                ws.topology.link_draft = Some(draft);
                                ws.topology
                                    .link_name
                                    .update(cx, |s, cx| s.set_value(name, w, cx));
                            }
                        })),
                )
                .child(
                    p.panel_button("topology-delete-link", zh, w)
                        .panel_label(tr(zh, "删除连线", "Remove link"))
                        .on_click(
                            cx.listener(|ws, _, w, cx| ws.confirm_topology_removal(true, w, cx)),
                        ),
                ),
        )
    }
}

struct Edge {
    ends: [(f32, f32); 2],
    back: bool,
    forward: bool,
    color: Hsla,
    width: f32,
    dash: Option<[f32; 2]>,
    index: Option<usize>,
}

fn hit([(x, y), (u, v)]: [(f32, f32); 2], (a, b): (f32, f32)) -> bool {
    let (dx, dy) = (u - x, v - y);
    let len = dx * dx + dy * dy;
    if len <= f32::EPSILON {
        return false;
    }
    let t = ((a - x) * dx + (b - y) * dy) / len;
    (0. ..=1.).contains(&t) && (a - x - t * dx).hypot(b - y - t * dy) <= 10.
}

impl Edge {
    fn paint(&self, bounds: Bounds<Pixels>, z: f32, highlight: Hsla, w: &mut Window) {
        let [(x, y), (u, v)] = self.ends;
        let at = |x, y| bounds.origin + point(unit(x * z), unit(y * z));
        let offset = w.mouse_position() - bounds.origin;
        let hover = self.index.is_some()
            && hit(
                self.ends,
                (
                    crate::ui::design(offset.x) / z,
                    crate::ui::design(offset.y) / z,
                ),
            );
        let color = if hover { highlight } else { self.color };
        let mut path = PathBuilder::stroke(unit(if hover { 3. } else { self.width } * z));
        if let Some(dash) = self.dash {
            path = path.dash_array(&dash.map(|d| unit(d * z)));
        }
        path.move_to(at(x, y));
        path.line_to(at(u, v));
        if let Ok(path) = path.build() {
            w.paint_path(path, color);
        }
        for (show, x, y, angle) in [
            (self.back, x, y, (y - v).atan2(x - u)),
            (self.forward, u, v, (v - y).atan2(u - x)),
        ] {
            if !show {
                continue;
            }
            let mut arrow = PathBuilder::fill();
            arrow.move_to(at(x, y));
            for sign in [-1., 1.] {
                arrow.line_to(at(
                    x - 8. * angle.cos() - sign * 4. * angle.sin(),
                    y - 8. * angle.sin() + sign * 4. * angle.cos(),
                ));
            }
            arrow.close();
            if let Ok(path) = arrow.build() {
                w.paint_path(path, highlight);
            }
        }
    }
}

impl Workspace {
    pub(super) fn link_plane(
        &self,
        rects: &std::collections::HashMap<&str, Rect>,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let s = &self.topology;
        let z = s.zoom;
        let p = self.palette;
        let mut labels = vec![];
        let mut edges = vec![];
        let configured = s
            .routes
            .links
            .iter()
            .filter(|_| s.show_routes)
            .map(|link| (None, link));
        let manual = s
            .board
            .links
            .iter()
            .enumerate()
            .map(|(i, link)| (Some(i), link));
        for (index, link) in configured.chain(manual) {
            let (Some(a), Some(b)) = (
                link["from"].as_str().and_then(|id| rects.get(id)),
                link["to"].as_str().and_then(|id| rects.get(id)),
            ) else {
                continue;
            };
            let direction = link["direction"].as_str().unwrap_or("none");
            let ends = a.endpoints(*b, direction != "none");
            let selected =
                s.link_draft.is_some() && link["from"] == s.selected && link["to"] == s.target;
            let active = selected
                || (s.link_draft.is_none()
                    && (link["from"] == s.selected || link["to"] == s.selected));
            let (color, stroke, dash) = match (index, link["kind"].as_str()) {
                (None, _) => (p.highlight, 2., Some([5., 4.])),
                (_, Some("traffic")) => (p.highlight, 2.5, Some([2., 4.])),
                (_, Some("dependency")) => (p.muted, 2., Some([3., 3.])),
                _ => (p.muted, 2., None),
            };
            edges.push(Edge {
                ends,
                back: matches!(direction, "reverse" | "both"),
                forward: matches!(direction, "forward" | "both"),
                color: if active { p.highlight } else { color },
                width: if active { 3. } else { stroke },
                dash,
                index,
            });
            if let Some(i) = index {
                let [(x, y), (u, v)] = ends;
                let name = link["name"].as_str().unwrap_or_default().to_owned();
                let endpoints = self.endpoints_label(link);
                let aria = if name.is_empty() {
                    endpoints
                } else {
                    format!("{name} · {endpoints}")
                };
                let span = (name.chars().count() as f32 * 12.).max(20.);
                labels.push(
                    div()
                        .id(("topology-edge", i))
                        .test_support()
                        .role(Role::Button)
                        .aria_label(aria)
                        .aria_selected(selected)
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .absolute()
                        .left(unit((x + u - span) * 0.5 * z))
                        .top(unit(((y + v) * 0.5 - 10.) * z))
                        .w(unit(span * z))
                        .h(unit(20. * z))
                        .flex()
                        .justify_center()
                        .items_center()
                        .focus_visible(move |d| d.border_1().border_color(p.focus_ring))
                        .when(!name.is_empty(), |d| {
                            d.child(
                                div()
                                    .bg(p.card)
                                    .text_size(text(11. * z))
                                    .text_color(p.text)
                                    .whitespace_nowrap()
                                    .child(name),
                            )
                        })
                        .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                            if matches!(e.keystroke.key.as_str(), "enter" | "space")
                                && e.keystroke.modifiers == Modifiers::default()
                            {
                                w.prevent_default();
                                cx.stop_propagation();
                                ws.topology.select_link(i, w, cx);
                                cx.notify();
                            }
                        }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            ws.topology.select_link(i, w, cx);
                            cx.notify();
                        })),
                );
            }
        }
        let edges = std::rc::Rc::new(edges);
        let paint = edges.clone();
        div()
            .id("topology-plane")
            .relative()
            .w(unit(width * z))
            .h(unit(height * z))
            .flex_none()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, _| {
                        for edge in paint.iter() {
                            edge.paint(bounds, z, p.highlight, w);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(labels)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |ws, e: &MouseDownEvent, w, cx| {
                    if ws.topology.space {
                        return;
                    }
                    let scroll = &ws.topology.scroll;
                    let pos = e.position - scroll.bounds().origin - scroll.offset();
                    let at = (crate::ui::design(pos.x) / z, crate::ui::design(pos.y) / z);
                    if let Some(index) = edges
                        .iter()
                        .rev()
                        .find_map(|edge| edge.index.filter(|_| hit(edge.ends, at)))
                    {
                        ws.topology.select_link(index, w, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::hit;
    #[test]
    fn hit_area_follows_the_twenty_pixel_line_stroke() {
        let ends = [(2., 4.), (102., 4.)];
        assert!(hit(ends, (25., 14.)));
        assert!(!hit(ends, (25., 14.01)));
        assert!(!hit(ends, (0., 4.)));
        assert!(!hit([(0., 0.); 2], (0., 0.)));
        assert!(hit([(40., 60.), (0., 20.)], (22., 42.)));
    }
}
