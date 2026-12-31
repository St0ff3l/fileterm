use super::{actions::Action, field, rows::Row};
use crate::{
    Page, Workspace,
    chrome::HoverButton,
    icon,
    manager::{Sort, natural_order},
    tr,
    ui::{text, typography::TrackedLabel, unit},
};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

fn state(tab: &Value, session: &Value) -> usize {
    match field(tab, "status") {
        "connected" if session["connected"] == true => 0,
        "connecting" => 1,
        "error" => 2,
        _ => 3,
    }
}

fn source(tab: &Value) -> &'static str {
    match field(tab, "source") {
        "cli" => "CLI",
        "mcp" => "MCP",
        _ => "—",
    }
}

fn compare(a: &Row, b: &Row, sort: Sort, sessions: &Value) -> Ordering {
    let rank = |r: &Row| state(r.data, &sessions[&r.id]);
    let order = if sort.column == "status" {
        rank(a).cmp(&rank(b))
    } else {
        fn key<'a>(r: &'a Row, column: &str) -> &'a str {
            match column {
                "source" => field(r.data, "source"),
                "type" => &r.cells[2],
                "host" => &r.cells[1],
                _ => &r.cells[0],
            }
        }
        let (a, b) = (key(a, sort.column), key(b, sort.column));
        let missing = |v: &str| v.is_empty() || (sort.column == "host" && v == "—");
        if missing(a) || missing(b) {
            return missing(a).cmp(&missing(b));
        }
        natural_order(&a.to_lowercase(), &b.to_lowercase())
    };
    if sort.descending {
        order.reverse()
    } else {
        order
    }
}

// A split root may itself be the first leaf. Hide only the other leaves,
// including older snapshots that do not carry paneRootTabId on each tab.
fn roots(snapshot: &Value) -> impl Iterator<Item = &Value> {
    let tabs = snapshot["tabs"].as_array().into_iter().flatten();
    let mut hidden = HashSet::new();
    for tab in tabs.clone() {
        if tab["paneRoot"].is_object()
            && let Ok(pane) =
                serde_json::from_value::<fileterm_lib::services::PaneNode>(tab["paneRoot"].clone())
        {
            hidden.extend(pane.leaf_tab_ids());
            hidden.remove(field(tab, "id"));
        }
    }
    let mut seen = HashSet::new();
    tabs.filter(move |tab| {
        let id = field(tab, "id");
        tab["isBackground"] == true
            && !id.is_empty()
            && field(tab, "paneRootTabId").is_empty()
            && !hidden.contains(id)
            && seen.insert(id)
    })
}

fn address(profile: Option<&Value>, session: &Value, masked: bool) -> String {
    if masked {
        return "••••".into();
    }
    let access = field(session, "accessHost").trim();
    if !access.is_empty() {
        return access.into();
    }
    let Some(profile) = profile else {
        return "—".into();
    };
    if profile["type"] == "serial" {
        return field(profile, "devicePath").to_owned();
    }
    let host = field(profile, "host");
    if host.is_empty() {
        return "—".into();
    }
    if let Some(port) = profile["port"].as_u64().filter(|&n| n != 0) {
        return format!("{host}:{port}");
    }
    host.into()
}

fn columns(short: bool) -> Div {
    div()
        .flex()
        .w_full()
        .flex_none()
        .items_center()
        .px(unit(if short { 12. } else { 16. }))
        .gap(unit(if short { 8. } else { 10. }))
        .border_b_1()
}

fn col(index: usize, short: bool) -> Div {
    let d = div().min_w_0().flex().items_center();
    let grow = |min, rate| {
        div()
            .flex()
            .items_center()
            .min_w(unit(min))
            .flex_basis(unit(0.))
            .flex_grow(rate)
    };
    match index {
        0 if short => grow(130., 1.1),
        1 if short => grow(130., 1.),
        5 if short => grow(125., 1.),
        0 => grow(140., 1.15),
        1 => grow(150., 1.1),
        5 => grow(170., 1.45),
        _ => d.flex_none().w(unit(match index {
            2 | 3 => 64.,
            4 if short => 92.,
            4 => 100.,
            _ => 78.,
        })),
    }
}

fn clipped(i: usize, label: String) -> impl IntoElement {
    div()
        .id(("background-label", i))
        .min_w_0()
        .truncate()
        .child(label.clone())
        .tooltip(move |w, cx| crate::ui::compact_tip(label.clone(), w, cx))
}

impl Workspace {
    pub(super) fn background_can_execute(&self, action: Action, id: &str) -> bool {
        self.page == Page::Background
            && !self.store.locked
            && roots(&self.sessions.snapshot).any(|tab| {
                field(tab, "id") == id
                    && (action != Action::Reconnect
                        || (!id.starts_with("temporary-ssh-")
                            && state(tab, &self.sessions.snapshot["sessions"][id]) >= 2))
            })
    }

    pub(super) fn background_rows(&self, query: &str) -> Vec<Row<'_>> {
        let snapshot = &self.sessions.snapshot;
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let profiles = self
            .store
            .profiles
            .iter()
            .map(|p| (field(p, "id"), p))
            .collect::<HashMap<_, _>>();
        let mut rows = roots(snapshot)
            .filter_map(|data| {
                let p = self.palette;
                let zh = self.zh;
                let id = field(data, "id");
                let profile = profiles.get(field(data, "profileId")).copied();
                let session = &snapshot["sessions"][id];
                let address = address(profile, session, masked);
                // Keep the existing privacy preference effective for search, too.
                if !query.is_empty()
                    && ![
                        field(data, "title"),
                        id,
                        field(data, "source"),
                        field(data, "sessionType"),
                        &address,
                        profile
                            .filter(|_| !masked)
                            .map_or("", |p| field(p, "username")),
                    ]
                    .iter()
                    .any(|s| s.to_lowercase().contains(query))
                {
                    return None;
                }
                let state = state(data, session);
                let (label, color) = [
                    (tr(zh, "已连接", "Connected"), p.success),
                    (tr(zh, "连接中", "Connecting"), p.highlight),
                    (tr(zh, "连接错误", "Connection error"), p.danger),
                    (tr(zh, "未连接", "Not connected"), p.faint),
                ][state];
                let protocol = profile
                    .and_then(|p| p["type"].as_str())
                    .unwrap_or_else(|| field(data, "sessionType"))
                    .to_uppercase();
                Some(Row {
                    data,
                    id: id.into(),
                    cells: [field(data, "title").into(), address, protocol, label.into()],
                    symbol: "app-server",
                    color,
                    actions: vec![
                        if state >= 2 {
                            Action::Reconnect
                        } else {
                            Action::Attach
                        },
                        Action::Close,
                    ],
                })
            })
            .collect::<Vec<_>>();
        let sort = self.library.sort;
        if !sort.manual() {
            rows.sort_by(|a, b| compare(a, b, sort, &snapshot["sessions"]));
        }
        rows
    }

    pub(super) fn background_header(&self, short: bool, cx: &Context<Self>) -> Div {
        let col = |index| col(index, short);
        let zh = self.zh;
        let p = self.palette;
        let sort = self.library.sort;
        let labels = [
            ("name", tr(zh, "名称", "Name")),
            ("host", tr(zh, "主机", "Host")),
            ("type", tr(zh, "类型", "Type")),
            ("source", tr(zh, "来源", "Source")),
            ("status", tr(zh, "状态", "Status")),
        ];
        columns(short)
            // session.css loads after home.css and sets the table header height.
            .h(unit(crate::ui::layout(34., 16.)))
            .bg(p.sidebar)
            .border_color(p.border)
            .text_color(p.faint)
            .text_size(text(11.))
            .font_weight(FontWeight::NORMAL)
            .child(col(0).child(self.sort_menu(self.page, sort, labels, cx)))
            .children(
                (1..5).map(|i| {
                    col(i).child(TrackedLabel(sort.heading(labels[i]).into(), 0.02, None))
                }),
            )
            .child(col(5).child(TrackedLabel(
                tr(zh, "会话 ID", "Session ID").into(),
                0.02,
                None,
            )))
            .child(col(6).justify_end().child(TrackedLabel(
                tr(zh, "操作", "Actions").into(),
                0.02,
                None,
            )))
    }

    // The row opens the session even in an error state. Its nested buttons
    // have their own targets and must never dispatch the row action as well.
    fn background_control(
        &self,
        button: Stateful<Div>,
        tab: &str,
        action: Option<Action>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = Element::id(&button).expect("background session control");
        let state = w.with_element_namespace(key, |w| {
            w.use_keyed_state("background-focus", cx, |_, cx| {
                (
                    cx.focus_handle().tab_stop(true),
                    std::cell::Cell::new(false),
                )
            })
        });
        let (focus, previous) = state.read(cx);
        let focus = focus.clone();
        let focused = focus.is_focused(w);
        let reveal = previous.replace(focused) != focused && focused && w.last_input_was_keyboard();
        let scroll = self.library.scroll.clone();
        let id = tab.to_owned();
        let mouse_id = id.clone();
        let command = action.unwrap_or(Action::Attach);
        button
            .role(Role::Button)
            .track_focus(&focus)
            .cursor_pointer()
            .when(reveal, |b| {
                b.child(
                    canvas(
                        move |bounds, w, _| {
                            let view = scroll.bounds();
                            let delta = if bounds.top() < view.top() {
                                view.top() - bounds.top()
                            } else if bounds.bottom() > view.bottom() {
                                view.bottom() - bounds.bottom()
                            } else {
                                return;
                            };
                            let mut offset = scroll.offset();
                            offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, unit(0.));
                            scroll.set_offset(offset);
                            w.request_animation_frame();
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                // The role=button row activates on key-down for both keys.
                // A real button handles Space on key-up via GPUI's click.
                if focus.is_focused(w)
                    && (e.keystroke.key == "enter"
                        || (action.is_none() && e.keystroke.key == "space"))
                {
                    w.prevent_default();
                    cx.stop_propagation();
                    ws.library_action(command, &id, w, cx);
                }
            }))
            .on_click(cx.listener(move |ws, _, w, cx| {
                cx.stop_propagation();
                ws.library_action(command, &mouse_id, w, cx);
            }))
    }

    pub(super) fn background_row(
        &self,
        row: Row,
        short: bool,
        last: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let col = |i| col(i, short);
        let p = self.palette;
        let id = &row.id;
        let src = source(row.data);
        let tint = match src {
            "CLI" => p.highlight,
            "MCP" => p.success,
            _ => p.faint,
        };
        let border = if src == "—" {
            p.border
        } else {
            p.hover_color(p.border, tint, 0.42)
        };
        let mut actions = col(6).justify_end().gap(unit(4.));
        for action in row.actions {
            let danger = action == Action::Close;
            let (label, symbol) = action.info(self.zh);
            let key = match action {
                Action::Close => "close",
                Action::Reconnect => "reconnect",
                _ => "attach",
            };
            let ring = if danger { p.danger } else { p.focus_ring };
            let button = div()
                .id(format!("background-{key}-{id}"))
                .aria_label(format!("{label}: {}", row.cells[0]))
                .relative()
                .size(unit(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(unit(6.))
                .border_1()
                .opacity(0.)
                .group_hover("background-row", |s| s.opacity(0.62))
                .hover(|s| s.opacity(1.))
                .focus_visible(|s| {
                    s.opacity(1.).shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), ring).spread_radius(unit(2.)),
                    ])
                })
                .tooltip(move |w, cx| crate::ui::compact_tip(label, w, cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            let button = self.background_control(button, id, Some(action), w, cx);
            actions = actions.child(HoverButton::new(button, move |b, t| {
                let bg = if danger { p.danger_surface } else { p.hover };
                let fg = if danger { p.danger } else { p.text };
                b.bg(bg.opacity(t))
                    .border_color(p.hover_color(p.border, p.text, t))
                    .child(icon(symbol, 14., p.hover_color(p.faint, fg, t)))
            }));
        }
        let [name, addr, protocol, status] = row.cells;
        let open = Action::Attach.info(self.zh).0;
        let row = columns(short)
            .id(format!("background-{id}"))
            .group("background-row")
            .relative()
            .aria_label(name.clone())
            .h(unit(44.))
            .when(last, |r| r.border_b_0())
            .border_color(p.border)
            .text_size(text(13.))
            .font_weight(FontWeight::NORMAL)
            .text_color(p.text)
            .focus_visible(|s| s.bg(p.selected))
            .tooltip(move |w, cx| crate::ui::compact_tip(open, w, cx))
            .child(
                col(0)
                    .gap(unit(8.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(row.symbol, 14., p.highlight).flex_none())
                    .child(clipped(0, name)),
            )
            .child(col(1).text_color(p.faint).child(clipped(1, addr)))
            .child(
                col(2)
                    .text_color(p.faint)
                    .text_size(text(9.))
                    .line_height(text(10.8))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().truncate().child(protocol)),
            )
            .child(
                col(3).child(
                    div()
                        .id("background-source")
                        .test_support()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(unit(36.))
                        .h(unit(20.))
                        .rounded_full()
                        .px(unit(6.))
                        .font(crate::ui::mono(cx))
                        .text_size(text(10.))
                        .line_height(text(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .border_1()
                        .border_color(border)
                        .text_color(tint)
                        .child(TrackedLabel(src.into(), 0.04, None))
                        .tooltip(move |w, cx| crate::ui::compact_tip(src, w, cx)),
                ),
            )
            .child(
                col(4)
                    .gap(unit(4.))
                    .text_color(row.color)
                    .text_size(text(12.))
                    .child(
                        div()
                            .flex_none()
                            .size(unit(6.))
                            .rounded_full()
                            .bg(row.color)
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .left(-unit(2.))
                                    .top(-unit(2.))
                                    .size(unit(10.))
                                    .rounded_full()
                                    .bg(row.color.opacity(0.14)),
                            ),
                    )
                    .child(div().truncate().child(status)),
            )
            .child(
                col(5)
                    .font(crate::ui::mono(cx))
                    .text_size(text(11.))
                    .text_color(p.faint)
                    .child(clipped(5, id.clone())),
            )
            .child(actions);
        let row = self.background_control(row, id, None, w, cx);
        HoverButton::new(row, move |r, t| {
            r.bg(p.hover.opacity(t)).when(t > 0., |r| {
                r.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(unit(6.6))
                        .bottom(unit(6.6))
                        .w(unit(3.))
                        .rounded_r(unit(2.))
                        .bg(p.text.opacity(t)),
                )
            })
        })
        .into_any_element()
    }
}

#[cfg(test)]
mod tests;
