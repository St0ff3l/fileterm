use super::super::tree::natural_order;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Order(pub usize, pub bool);
pub(super) fn cycle(current: Option<Order>, column: usize) -> Option<Order> {
    match current {
        Some(Order(i, true)) if i == column => None,
        Some(Order(i, false)) if i == column => Some(Order(column, true)),
        _ => Some(Order(column, false)),
    }
}

#[derive(Clone)]
pub(super) struct Row<'a> {
    pub id: &'a str,
    pub node: super::super::tree::Node<'a>,
    pub columns: [String; 5],
    pub status: usize,
    pub tab: Option<&'a str>,
}

pub(crate) fn live_tabs<'a>(
    tabs: impl IntoIterator<Item = &'a Value>,
    sessions: &Value,
) -> HashMap<&'a str, (usize, &'a str)> {
    let mut result = HashMap::new();
    for tab in tabs {
        let (Some(key), Some(id)) = (tab["profileId"].as_str(), tab["id"].as_str()) else {
            continue;
        };
        if sessions[id]["profileId"].as_str().is_some_and(|p| p != key) {
            continue;
        }
        let status = if sessions[id]["connected"] == true
            || (sessions[id]["connected"].is_null() && tab["status"] == "connected")
        {
            1
        } else if tab["status"] == "connecting" {
            2
        } else {
            continue;
        };
        let entry = result.entry(key).or_insert((status, id));
        if status < entry.0
            || (status == 1
                && sessions[entry.1]["connected"] != true
                && sessions[id]["connected"] == true)
        {
            *entry = (status, id);
        }
    }
    result
}

pub(super) fn matches(profile: &Value, tag: &str, query: &str) -> bool {
    let repository = if profile["type"] == "svn" {
        profile["remotePath"].as_str()
    } else {
        None
    };
    let tags = profile["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    (tag.is_empty() || tags.clone().any(|v| v == tag))
        && (query.is_empty()
            || ["name", "host", "note", "username"]
                .into_iter()
                .filter_map(|key| profile[key].as_str())
                .chain(repository)
                .chain(tags)
                .any(|v| v.to_lowercase().contains(query)))
}

pub(super) fn sort(rows: &mut [Row], order: Option<Order>) {
    if let Some(Order(column, desc)) = order {
        rows.sort_by(|a, b| {
            let cmp = if column == 3 {
                a.status.cmp(&b.status)
            } else {
                natural_order(
                    &a.columns[column].to_lowercase(),
                    &b.columns[column].to_lowercase(),
                )
            };
            if desc { cmp.reverse() } else { cmp }
        });
    }
}

pub(crate) fn role_info(role: &str, zh: bool) -> (&'static str, &'static str) {
    match role {
        "vm" => ("app-vm", crate::tr(zh, "虚拟机", "Virtual machine")),
        "workstation" => ("app-workstation", crate::tr(zh, "个人电脑", "Workstation")),
        "router" => ("app-connections", crate::tr(zh, "路由器", "Router")),
        "switch" => ("app-connections", crate::tr(zh, "交换机", "Switch")),
        "firewall" => ("app-shield", crate::tr(zh, "防火墙", "Firewall")),
        "database" => ("app-database", crate::tr(zh, "数据库", "Database")),
        "storage" => ("app-disk", crate::tr(zh, "存储设备", "Storage")),
        "proxy" => ("app-cloud", crate::tr(zh, "代理", "Proxy")),
        "custom" => ("app-grid", crate::tr(zh, "其他设备", "Custom")),
        _ => ("app-server", crate::tr(zh, "服务器", "Server")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn live_tab_ignores_reused_ids_and_prefers_a_real_session() {
        let tabs = [
            json!({"id":"a","profileId":"server","status":"connected"}),
            json!({"id":"b","profileId":"server","status":"connected"}),
            json!({"id":"c","profileId":"server","status":"connected"}),
        ];
        let sessions = json!({"a":{"connected":true,"profileId":"other"},
            "c":{"connected":true,"profileId":"server"}});
        assert_eq!(live_tabs(&tabs, &sessions)["server"], (1, "c"));
        assert!(!live_tabs(&tabs[..1], &sessions).contains_key("server"));
    }

    #[test]
    fn filter_and_sort_follow_dashboard_rules() {
        let p = json!({"username":"Admin","tags":["Prod","asia"]});
        assert!(matches(&p, "Prod", "admin"));
        assert!(matches(&p, "", "asia"));
        assert!(!matches(&p, "prod", "admin"));
        let mut repository = json!({"type":"svn","remotePath":"https://example.org/Manual"});
        assert!(matches(&repository, "", "org/manual"));
        repository["type"] = json!("ssh");
        assert!(!matches(&repository, "", "org/manual"));
        let first = cycle(None, 1);
        assert_eq!(cycle(first, 1), Some(Order(1, true)));
        assert_eq!(cycle(cycle(first, 1), 1), None);
        assert_eq!(cycle(first, 2), Some(Order(2, false)));
        let tabs = [
            json!({"id":"pending","profileId":"a","status":"connecting"}),
            json!({"id":"up","profileId":"a"}),
        ];
        assert_eq!(
            live_tabs(&tabs, &json!({"up":{"connected":true}}))["a"],
            (1, "up")
        );
    }
}

#[gpui_kit::test]
fn dashboard_switches_views_and_filters_folders(cx: &mut gpui_kit::TestAppContext) {
    use crate::{Page, visual::open_workspace};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            ws.store.profiles = vec![
                json!({"id":"a","name":"Server 10","parentId":"f","type":"ssh"}),
                json!({"id":"b","name":"Server 2","type":"ftp"}),
            ];
            ws.store.folders = vec![json!({"id":"f","name":"F","type":"folder"})];
            ws.navigate(Page::Overview, cx);
        });
        w.render_frame(cx);
        assert!(w.try_find("app-plus").is_none());
        if w.try_find("dashboard-online").is_some() {
            w.click("dashboard-online", cx);
            w.render_frame(cx);
            assert!(w.try_find("dashboard-a").is_none());
            w.click("dashboard-all", cx);
            w.render_frame(cx);
        }
        w.click("dashboard-list", cx);
        w.render_frame(cx);
        let first = view.read(cx).dashboard.source.1.first().unwrap().clone();
        let selected = gpui_kit::SharedString::from(format!("dashboard-{first}"));
        assert_eq!(w.find(selected.clone()).selected(), Some(true));
        w.click(("dashboard-sort", 0usize), cx);
        w.render_frame(cx);
        assert!(w.find("dashboard-b").bounds().origin.y < w.find("dashboard-a").bounds().origin.y);
        assert_eq!(w.find(selected.clone()).selected(), Some(true));
        w.click(("dashboard-sort", 0usize), cx);
        w.render_frame(cx);
        assert!(w.find("dashboard-b").bounds().origin.y > w.find("dashboard-a").bounds().origin.y);
        assert_eq!(w.find(selected).selected(), Some(true));
        view.update(cx, |ws, cx| {
            ws.hosts.folder = Some("f".into());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("dashboard-b").is_none());
        assert_eq!(w.find("dashboard-a").selected(), Some(true));
        assert!(w.try_find("inspector-config").is_some());
        for protocol in ["rdp", "vnc", "svn"] {
            view.update(cx, |ws, cx| {
                ws.store.profiles[0]["type"] = json!(protocol);
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("inspector-config").is_none());
            assert!(w.try_find("inspector-history").is_some());
            assert!(w.try_find("dashboard-connect").is_none());
            assert!(w.try_find("dashboard-activate").is_some());
        }
        w.click("host-toggle", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).host_width(), 44.);
    });
    std::fs::remove_dir_all(root).unwrap();
}
