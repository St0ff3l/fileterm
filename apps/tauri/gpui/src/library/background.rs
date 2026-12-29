use super::{
    actions::Action,
    field,
    rows::{Row, endpoint},
};
use crate::{
    Workspace, icon,
    manager::{Sort, natural_order},
    tr,
    ui::{text, unit},
};
use gpui_kit::{
    component::{button::ButtonVariants, tooltip::Tooltip},
    prelude::*,
    *,
};
use serde_json::Value;
use std::cmp::Ordering;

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

pub(super) fn compare(a: &Row, b: &Row, sort: Sort, sessions: &Value) -> Ordering {
    let rank = |r: &Row| state(r.data, &sessions[&r.id]);
    let order = if sort.column == "status" {
        rank(a).cmp(&rank(b))
    } else {
        fn key<'a>(r: &'a Row, column: &str) -> &'a str {
            match column {
                "source" => source(r.data),
                "type" => &r.cells[2],
                "host" => &r.cells[1],
                _ => &r.cells[0],
            }
        }
        let (a, b) = (key(a, sort.column), key(b, sort.column));
        let missing = |v: &str| v.is_empty() || v == "—";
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

fn columns() -> Div {
    div()
        .flex()
        .w_full()
        .flex_none()
        .items_center()
        .px(unit(16.))
        .gap(unit(10.))
        .border_b_1()
}

fn col(index: usize) -> Div {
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
        0 => grow(140., 1.15),
        1 => grow(150., 1.1),
        5 => grow(170., 1.45),
        _ => d.flex_none().w(unit(match index {
            2 | 3 => 64.,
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
        .tooltip(move |w, cx| Tooltip::new(label.clone()).build(w, cx))
}

impl Workspace {
    fn background_profile(&self, tab: &Value) -> Option<&Value> {
        self.store
            .profiles
            .iter()
            .find(|p| p["id"] == tab["profileId"])
    }
    pub(super) fn background_matches(&self, row: &Row, query: &str) -> bool {
        row.id.to_lowercase().contains(query)
            || source(row.data).to_lowercase().contains(query)
            || field(row.data, "sessionType")
                .to_lowercase()
                .contains(query)
            || (self.store.preferences["maskConnectionAddresses"] != true
                && self
                    .background_profile(row.data)
                    .is_some_and(|p| field(p, "username").to_lowercase().contains(query)))
    }
    pub(super) fn background_entry<'a>(&self, data: &'a Value, masked: bool) -> Option<Row<'a>> {
        if data["isBackground"] != true || !data["paneRootTabId"].is_null() {
            return None;
        }
        let p = self.palette;
        let zh = self.zh;
        let id = field(data, "id").to_owned();
        let session = &self.sessions.snapshot["sessions"][&id];
        let profile = self.background_profile(data);
        let state = state(data, session);
        let (label, color) = [
            (tr(zh, "已连接", "Connected"), p.success),
            (tr(zh, "连接中", "Connecting"), p.highlight),
            (tr(zh, "连接错误", "Connection error"), p.danger),
            (tr(zh, "未连接", "Not connected"), p.faint),
        ][state];
        let access = field(session, "accessHost").trim();
        let address = if masked {
            "••••".into()
        } else if !access.is_empty() {
            access.into()
        } else if let Some(profile) = profile {
            if profile["type"] == "serial" {
                field(profile, "devicePath").to_owned()
            } else {
                endpoint(profile, false)
            }
        } else {
            String::new()
        };
        let protocol = profile
            .and_then(|p| p["type"].as_str())
            .unwrap_or_else(|| field(data, "sessionType"))
            .to_uppercase();
        Some(Row {
            data,
            id,
            cells: [
                field(data, "title").into(),
                if address.is_empty() {
                    "—".into()
                } else {
                    address
                },
                protocol,
                label.into(),
            ],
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
    }

    pub(super) fn background_header(&self, cx: &Context<Self>) -> Div {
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
        columns()
            .h(unit(36.))
            .bg(p.sidebar)
            .border_color(p.border)
            .text_color(p.faint)
            .text_size(text(11.))
            .child(col(0).child(self.sort_menu(self.page, sort, labels, cx)))
            .children((1..5).map(|i| col(i).child(sort.heading(labels[i]))))
            .child(col(5).child(tr(zh, "会话 ID", "Session ID")))
            .child(col(6).justify_end().child(tr(zh, "操作", "Actions")))
    }

    pub(super) fn background_row(&self, row: Row, cx: &Context<Self>) -> AnyElement {
        let p = self.palette;
        let id = row.id.clone();
        let src = source(row.data);
        let tint = match src {
            "CLI" => p.highlight,
            "MCP" => p.success,
            _ => p.muted,
        };
        let mut actions = col(6).justify_end().gap(unit(4.));
        for action in row.actions {
            let tab = id.clone();
            let (label, symbol) = action.info(self.zh);
            actions = actions.child(
                p.icon_button(format!("session-{action:?}"))
                    .ghost()
                    .size(unit(26.))
                    .p_0()
                    .tooltip(label)
                    .accessibility_label(format!("{label}: {}", row.cells[0]))
                    .child(icon(symbol, 14., p.muted))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        cx.stop_propagation();
                        ws.library_action(action, &tab, w, cx)
                    })),
            );
        }
        let [name, addr, protocol, status] = row.cells;
        columns()
            .id(format!("background-{id}"))
            .test_support()
            .role(Role::Button)
            .aria_label(name.clone())
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .h(unit(44.))
            .border_color(p.border)
            .text_size(text(13.))
            .text_color(p.text)
            .hover(|s| s.bg(p.hover))
            .focus_visible(|s| s.bg(p.selected))
            .on_click(
                cx.listener(move |ws, _, w, cx| ws.library_action(Action::Attach, &id, w, cx)),
            )
            .child(
                col(0)
                    .gap(unit(8.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(row.symbol, 14., p.highlight))
                    .child(clipped(0, name)),
            )
            .child(col(1).text_color(p.faint).child(clipped(1, addr)))
            .child(
                col(2).child(
                    div()
                        .rounded(unit(4.))
                        .px(unit(6.))
                        .bg(p.chip)
                        .text_size(text(11.))
                        .child(protocol),
                ),
            )
            .child(
                col(3).child(
                    div()
                        .flex()
                        .items_center()
                        .h(unit(20.))
                        .rounded(unit(4.))
                        .px(unit(6.))
                        .text_size(text(11.))
                        .border_1()
                        .border_color(tint.opacity(0.42))
                        .text_color(tint)
                        .child(src),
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
                            .shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), row.color.opacity(0.14))
                                    .spread_radius(unit(2.)),
                            ]),
                    )
                    .child(div().truncate().child(status)),
            )
            .child(
                col(5)
                    .font_family(component::Theme::global(cx).mono_font_family.clone())
                    .text_size(text(11.))
                    .text_color(p.faint)
                    .child(clipped(5, row.id)),
            )
            .child(actions)
            .into_any_element()
    }
}
