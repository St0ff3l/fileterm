use super::super::{
    fields::{Form, row},
    network::candidates,
};
use super::{Action, rules, view::origin};
use crate::ui::PanelButton as _;
use crate::{
    scroll, tr,
    ui::{text, unit},
};
use chrono::{Local, TimeZone};
use gpui_kit::{
    Div, TestSupportExt,
    component::{Disableable, Sizable},
    div,
    prelude::*,
};
use serde_json::Value;

fn time(entry: &Value) -> String {
    entry["observedAt"]
        .as_i64()
        .and_then(|stamp| Local.timestamp_millis_opt(stamp).single())
        .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "—".into())
}

fn result(entry: &Value, zh: bool) -> String {
    let mut status = if entry["stage"] == "authenticated" {
        tr(zh, "已认证", "Authenticated").into()
    } else if let Some(error) = entry["failure"].as_str() {
        error.to_owned()
    } else if let Some(ms) = entry["elapsedMs"].as_u64() {
        format!("{} · {ms} ms", tr(zh, "就绪", "Ready"))
    } else {
        tr(zh, "未知", "Unknown").to_owned()
    };
    if entry["stage"] == "probe" {
        status += tr(zh, " · 仅探测", " · Probe only")
    }
    if entry["fallback"] == true {
        status += tr(zh, " · 已回退", " · Fallback")
    }
    status
}

impl Form<'_, '_> {
    fn route_name(&self, route: &Value) -> Option<&str> {
        match route["type"].as_str()? {
            "direct" => Some(tr(self.zh, "系统直连", "System direct")),
            "proxy" => self
                .editor
                .proxies
                .iter()
                .find(|v| v["id"] == route["proxyId"])?["name"]
                .as_str(),
            "interface" => self
                .editor
                .interfaces
                .items
                .iter()
                .find(|v| v["id"] == route["adapterId"])?["name"]
                .as_str(),
            _ => None,
        }
    }

    pub(super) fn route_status(&self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let e = self.editor;
        let id = e.editing_id().unwrap_or_default();
        let saved = self
            .profiles
            .iter()
            .find(|v| v["id"] == id)
            .unwrap_or(&e.form);
        let (source, rule) = rules::resolve(saved, &e.routing.policy, Some(id));
        let entries: Vec<_> = e
            .routing
            .activity
            .iter()
            .filter(|v| v["profileId"] == id)
            .collect();
        let missing = tr(zh, "线路不可用", "Route unavailable");
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .text_size(text(11.))
            .child(
                row()
                    .gap(unit(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(p.muted)
                            .child(format!(
                                "{} · {}",
                                tr(zh, "已保存策略", "Saved policy"),
                                origin(source, zh)
                            )),
                    )
                    .child(
                        p.action_button("editor-route-probe")
                            .small()
                            .compact_label(tr(zh, "探测已保存线路", "Probe saved routes"))
                            .disabled(rule.is_null() || e.route_request(Action::Probe).is_none())
                            .on_click(
                                self.cx
                                    .listener(|ws, _, _, cx| ws.run_route(Action::Probe, cx)),
                            ),
                    ),
            );
        if let Some(entry) = entries.iter().find(|v| v["stage"] == "authenticated") {
            panel = panel.child(div().text_color(p.success).truncate().child(format!(
                "{} · {}",
                tr(zh, "已通过认证", "Authenticated"),
                self.route_name(&entry["route"]).unwrap_or(missing)
            )));
        }
        for route in candidates(rule) {
            let obs = entries.iter().find(|v| {
                v["stage"] != "authenticated" && rules::key(&v["route"]) == rules::key(&route)
            });
            let (name, metric, color) = match (self.route_name(&route), obs) {
                (None, _) => (missing, "—".into(), p.danger),
                (Some(label), None) => (label, tr(zh, "未知", "Unknown").into(), p.muted),
                (Some(label), Some(v)) => (
                    label,
                    result(v, zh),
                    if v["failure"].is_null() {
                        p.success
                    } else {
                        p.danger
                    },
                ),
            };
            panel = panel.child(
                row()
                    .gap(unit(6.))
                    .child(div().flex_1().truncate().child(name.to_owned()))
                    .child(div().text_color(color).child(metric)),
            );
        }
        if entries.is_empty() {
            return panel.child(self.hint(tr(zh, "暂无线路活动", "No route activity yet")));
        }
        let count = entries.len().min(24);
        let mut list = div().flex().flex_col().gap(unit(4.));
        for (i, entry) in entries.into_iter().take(count).enumerate() {
            let name = self
                .route_name(&entry["route"])
                .unwrap_or(missing)
                .to_owned();
            let label = result(entry, zh);
            list = list.child(
                div()
                    .id(("editor-route-event", i))
                    .aria_label(label.clone())
                    .h(unit(44.))
                    .flex_shrink_0()
                    .px(unit(8.))
                    .py(unit(4.))
                    .rounded(unit(5.))
                    .bg(p.panel)
                    .child(
                        row()
                            .child(div().flex_1().truncate().child(name))
                            .child(div().text_color(p.faint).child(time(entry))),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(if entry["failure"].is_null() {
                                p.muted
                            } else {
                                p.danger
                            })
                            .child(label),
                    )
                    .test_support(),
            );
        }
        panel.child(
            div()
                .h(unit((count as f32 * 48.).min(248.)))
                .child(scroll::pane("editor-route-activity".into(), list, p)),
        )
    }
}
