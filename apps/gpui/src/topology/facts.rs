//! Facts shown for the current selection, independent of the editable board.
use super::*;
use crate::manager::dashboard::{Address, live_tabs};
use crate::ui::{text, unit};

pub(super) fn protocol(profile: &Value) -> String {
    if profile["type"] == "ftp" && profile["secure"] == true {
        "FTPS".into()
    } else {
        profile["type"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_uppercase()
    }
}

pub(super) const ROLES: [&str; 8] = [
    "server",
    "vm",
    "workstation",
    "router",
    "switch",
    "firewall",
    "database",
    "storage",
];

pub(super) fn allowed_role(role: &str, current: &str) -> bool {
    ROLES.contains(&role) || role == current
}

fn fields(profile: &Value, system: &Value, zh: bool) -> Vec<(&'static str, &'static str, String)> {
    let value = |key: &str| match &profile[key] {
        Value::Number(v) => v.to_string(),
        Value::String(v) => v.clone(),
        _ => String::new(),
    };
    let mut fields = vec![("protocol", tr(zh, "类型", "Type"), protocol(profile))];
    if profile["type"] == "serial" {
        fields.push((
            "device",
            tr(zh, "设备路径", "Device path"),
            value("devicePath"),
        ));
        fields.push(("baud", tr(zh, "波特率", "Baud rate"), value("baudRate")));
    } else {
        fields.push(("host", tr(zh, "主机", "Host"), value("host")));
        fields.push(("port", tr(zh, "端口", "Port"), value("port")));
        let user = value("username");
        if !user.is_empty() {
            fields.push(("username", tr(zh, "用户名", "Username"), user));
        }
    }
    if let Some(os) = system.as_str().filter(|v| !v.is_empty()) {
        fields.push(("system", tr(zh, "系统", "System"), os.to_owned()));
    }
    fields
}

impl Workspace {
    pub(super) fn topology_facts(&self, title: String, id: &str, profile: Option<&Value>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let mask = self.store.preferences["maskConnectionAddresses"] == true;
        let mut facts = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .line_height(text(16.))
            .pt(unit(12.))
            .border_t_1()
            .border_color(p.border)
            .text_size(text(12.))
            .child(
                div()
                    .text_size(text(16.))
                    .line_height(text(19.2))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            );
        let status = line().gap(unit(6.)).text_color(p.muted);
        let Some(profile) = profile else {
            let routes = &self.topology.routes;
            if let (Some(address), Some(kind)) =
                (routes.addresses.get(id), routes.protocols.get(id))
            {
                facts = facts.child(
                    status
                        .id("topology-proxy-facts")
                        .test_support()
                        .child(format!("{kind} ·"))
                        .child(Address::new("proxy-endpoint", address.clone(), mask, p)),
                );
            }
            return facts;
        };
        let sessions = &self.sessions.snapshot["sessions"];
        let live = live_tabs(self.sessions.server_tabs(), sessions);
        let (state, tab) = live.get(id).copied().unwrap_or_default();
        let (badge, label) = match state {
            1 => ("connected", tr(zh, "已连接", "Connected")),
            2 => ("connecting", tr(zh, "连接中", "Connecting")),
            _ => ("idle", tr(zh, "未连接", "Not connected")),
        };
        facts = facts.child(
            status
                .id("topology-profile-status")
                .test_support()
                .child(p.status_indicator(badge, 1.))
                .child(label),
        );
        let system = if tab.is_empty() {
            &Value::Null
        } else {
            &sessions[tab]["systemMetrics"]["identity"]["osName"]
        };
        let row = |title: &'static str| {
            div().flex().items_start().gap(unit(6.)).child(
                div()
                    .w(relative(1. / 3.))
                    .min_w(unit(48.))
                    .flex_none()
                    .text_color(p.muted)
                    .child(title),
            )
        };
        for (key, title, value) in fields(profile, system, zh) {
            let field = div().flex_1().min_w_0();
            let field = if key == "host" && mask {
                field.child(Address::new("topology-host", value, true, p))
            } else if value.is_empty() {
                field.child("—")
            } else {
                field.child(value)
            };
            facts = facts.child(
                row(title)
                    .id(format!("topology-fact-{key}"))
                    .test_support()
                    .child(field),
            );
        }
        let mut tags = profile["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .peekable();
        if tags.peek().is_some() {
            facts = facts.child(
                row(tr(zh, "标签", "Tags"))
                    .id("topology-tags")
                    .test_support()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .gap(unit(4.))
                            .children(tags.map(|tag| {
                                div()
                                    .min_h(unit(19.))
                                    .px(unit(6.))
                                    .py(unit(2.))
                                    .border_1()
                                    .border_color(p.border)
                                    .rounded(unit(4.))
                                    .bg(p.chip)
                                    .child(tag.to_owned())
                            })),
                    ),
            );
        }
        if let Some(note) = profile["note"].as_str().filter(|s| !s.trim().is_empty()) {
            facts = facts.child(
                div()
                    .id("topology-note")
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .child(div().text_color(p.muted).child(tr(zh, "备注", "Note")))
                    .child(note.to_owned()),
            );
        }
        facts
    }
}

#[cfg(test)]
mod tests {
    use super::{allowed_role, fields};
    use serde_json::{Value, json};
    #[test]
    fn facts_project_only_the_protocol_fields_and_legacy_role() {
        let mut p = json!({"type":"ftp","secure":true,"host":"example.test","port":990,
            "username":"u","password":"hidden","newField":"hidden","devicePath":"COM8","baudRate":115200});
        let f = fields(&p, &json!("Linux"), false);
        assert_eq!(
            f.iter().map(|(_, _, s)| s.as_str()).collect::<Vec<_>>(),
            ["FTPS", "example.test", "990", "u", "Linux"]
        );
        p["type"] = json!("serial");
        let f = fields(&p, &Value::Null, true);
        assert_eq!(
            f.iter().map(|(_, _, s)| s.as_str()).collect::<Vec<_>>(),
            ["SERIAL", "COM8", "115200"]
        );
        assert!(allowed_role("custom", "custom"));
        assert!(!allowed_role("proxy", "vm"));
        assert!(allowed_role("router", "custom"));
    }
}
