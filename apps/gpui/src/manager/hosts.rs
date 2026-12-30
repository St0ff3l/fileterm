use super::tree::{Sort, Tree};
use crate::ui::unit;
use crate::{Page, Workspace, icon, scroll, summary, tr};
use gpui_kit::{component::button::ButtonVariants, prelude::*, *};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Hosts {
    pub folder: Option<String>,
    expanded: HashMap<String, bool>,
    recent: HashMap<String, String>,
    scroll: ScrollHandle,
    pub collapsed: bool,
}

fn connected<'a>(tabs: &'a [Value], snapshot: &Value) -> HashMap<&'a str, Vec<&'a str>> {
    let mut groups = HashMap::<_, Vec<_>>::new();
    for tab in tabs {
        let (Some(id), Some(profile)) = (tab["id"].as_str(), tab["profileId"].as_str()) else {
            continue;
        };
        if tab["sessionType"] != "local"
            && tab["status"] == "connected"
            && snapshot["sessions"][id]["connected"] == true
            && snapshot["sessions"][id]["profileId"]
                .as_str()
                .is_none_or(|p| p == profile)
        {
            groups.entry(profile).or_default().push(id);
        }
    }
    groups
}

impl Workspace {
    pub(crate) fn recent_host(&self, id: &str) -> Option<&str> {
        self.hosts.recent.get(id).map(String::as_str)
    }

    pub(crate) fn remember_host(&mut self, id: &str) {
        if let Some(profile) = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| t["profileId"].as_str())
        {
            self.hosts.recent.insert(profile.into(), id.into());
            self.dashboard.focus_profile(profile);
        }
    }

    pub(crate) fn host_width(&self) -> f32 {
        if self.sessions.active.is_some() {
            self.fitted_host_width()
        } else {
            self.preferred_host_width()
        }
    }

    pub(crate) fn preferred_host_width(&self) -> f32 {
        if !self.server_mode() {
            0.
        } else if self.hosts.collapsed || self.focus_mode {
            44.
        } else {
            self.sidebar_width
        }
    }

    pub(crate) fn host_header(&self, collapsed: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let label = if collapsed {
            tr(self.zh, "展开主机侧栏", "Show host sidebar")
        } else {
            tr(self.zh, "收起主机侧栏", "Hide host sidebar")
        };
        div()
            .flex()
            .items_center()
            .h(unit(34.))
            .pt(unit(6.))
            .flex_none()
            .when(collapsed, |d| d.justify_center())
            .when(!collapsed, |d| {
                d.justify_between()
                    .px(unit(4.))
                    .text_color(p.muted)
                    .text_size(crate::ui::text(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(self.zh, "主机", "Hosts"))
            })
            .child(
                p.icon_button("host-toggle")
                    .size(unit(20.))
                    .p_0()
                    .accessibility_label(label)
                    .tooltip(label)
                    .child(icon("sidebar-toggle", 10.5, p.text))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.hosts.collapsed = !collapsed;
                        if collapsed {
                            ws.focus_mode = false;
                        }
                        cx.notify();
                    })),
            )
    }

    pub(crate) fn host_tree(&self, collapsed: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let groups = connected(&self.sessions.tabs, &self.sessions.snapshot);
        let tree = Tree::from_profiles(
            self.store
                .profiles
                .iter()
                .filter(|profile| groups.contains_key(profile["id"].as_str().unwrap_or_default())),
            &self.store.folders,
        );
        let folders = tree.folders();
        let counts: HashMap<_, _> = folders.iter().map(|(n, _, count)| (n.id, *count)).collect();
        let expanded: HashSet<_> = folders
            .iter()
            .filter(|(node, _, _)| {
                self.hosts
                    .expanded
                    .get(node.id)
                    .copied()
                    .unwrap_or(node.data["isExpanded"] != false)
            })
            .map(|(n, _, _)| n.id.to_owned())
            .collect();
        let mut list = div()
            .id("connected-hosts")
            .flex()
            .flex_col()
            .gap(unit(2.))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.hosts.scroll);
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let mut empty = true;
        for (node, depth) in tree.visible("", &expanded, "", Sort::default(), masked) {
            let folder = node.folder();
            if folder && counts.get(node.id).copied().unwrap_or(0) == 0 {
                continue;
            }
            empty = false;
            let tabs = groups.get(node.id);
            let active = if folder {
                self.sessions.active.is_none() && self.hosts.folder.as_deref() == Some(node.id)
            } else {
                tabs.is_some_and(|ids| {
                    self.sessions
                        .active
                        .as_deref()
                        .is_some_and(|id| ids.contains(&id))
                })
            };
            let name = node.text("name").to_owned();
            let key = node.id.to_owned();
            let open = expanded.contains(node.id);
            let mut row = div()
                .flex()
                .flex_none()
                .items_center()
                .pl(unit(if collapsed {
                    0.
                } else {
                    depth.min(8) as f32 * 12.
                }));
            if folder {
                let id = key.clone();
                row = row.child(
                    p.icon_button(SharedString::from(format!("toggle-host-{key}")))
                        .ghost()
                        .p_0()
                        .size(unit(18.))
                        .accessibility_label(name.clone())
                        .child(icon(
                            if open {
                                "manager-app-chevron-down"
                            } else {
                                "manager-app-chevron-right"
                            },
                            12.,
                            p.muted,
                        ))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.hosts.expanded.insert(id.clone(), !open);
                            cx.notify();
                        })),
                );
            }
            let detail = if folder {
                String::new()
            } else {
                summary(node.data, masked)
            };
            let count = tabs.map_or_else(|| counts[node.id], Vec::len);
            let label = if folder {
                name.clone()
            } else {
                format!(
                    "{name} · {detail} · {count} {}",
                    tr(self.zh, "个标签", "tabs")
                )
            };
            let target = tabs.map(|ids| {
                self.hosts
                    .recent
                    .get(node.id)
                    .filter(|id| ids.contains(&id.as_str()))
                    .cloned()
                    .unwrap_or_else(|| ids[0].into())
            });
            let button = div()
                .id(SharedString::from(format!("host-{key}")))
                .role(Role::Button)
                .aria_selected(active)
                .aria_label(label.clone())
                .focusable()
                .tab_stop(true)
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(unit(6.))
                .h(unit(if folder { 30. } else { 42. }))
                .rounded(unit(6.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.selected))
                .when(!active, |d| d.hover(move |s| s.bg(p.hover)))
                .focus_visible(move |d| d.border_1().border_color(p.focus_ring))
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(w, cx)
                })
                .when(collapsed, |d| d.justify_center())
                .when(!collapsed, |d| d.px(unit(5.)))
                .child(icon(
                    if folder {
                        "manager-app-folder"
                    } else if node.data["type"] == "serial" {
                        "material-usb"
                    } else {
                        "material-dns"
                    },
                    16.,
                    if folder { p.folder } else { p.muted },
                ))
                .when(!collapsed, |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(div().truncate().text_size(crate::ui::text(12.)).child(name))
                            .when(!folder, |d| {
                                d.child(
                                    div()
                                        .truncate()
                                        .text_size(crate::ui::text(11.))
                                        .text_color(p.muted)
                                        .child(detail),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(11.))
                            .text_color(p.muted)
                            .child(count.to_string()),
                    )
                    .when(!folder, |d| d.child(p.status_indicator("connected", 1.)))
                })
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if !ws.can_navigate() {
                        return;
                    }
                    if let Some(id) = &target {
                        if connected(&ws.sessions.tabs, &ws.sessions.snapshot)
                            .get(key.as_str())
                            .is_some_and(|tabs| tabs.contains(&id.as_str()))
                        {
                            ws.activate_session(id.clone(), w, cx)
                        }
                    } else if ws.store.folders.iter().any(|f| f["id"] == key) {
                        ws.hosts.folder = Some(key.clone());
                        ws.navigate(Page::Overview, cx)
                    }
                }))
                .test_support();
            list = list.child(row.child(button));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(p.border)
            .mt(unit(12.))
            .pt(unit(8.))
            .gap(unit(7.))
            .text_color(p.muted)
            .text_size(crate::ui::text(11.))
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .pl(unit(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr(self.zh, "服务器连接", "SERVER CONNECTIONS")),
                )
            })
            .when(empty && !collapsed, |d| {
                d.child(div().px(unit(4.)).text_size(crate::ui::text(12.)).child(tr(
                    self.zh,
                    "还没有已连接的服务器。",
                    "No connected servers yet.",
                )))
            })
            .when(!empty, |d| {
                d.child(scroll::vertical(list, &self.hosts.scroll, p))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::connected;
    #[test]
    fn host_groups_require_live_remote_sessions() {
        use serde_json::json;
        let mut tabs = vec![];
        let mut state = json!({"sessions":{}});
        for id in ["a", "b", "closed", "local", "pending"] {
            tabs.push(json!({"id":id,"profileId":"p","sessionType":if id=="local"{"local"}else{"ssh"},"status":if id=="pending"{"connecting"}else{"connected"}}));
            state["sessions"][id] = json!({"connected":id!="closed"});
        }
        assert_eq!(connected(&tabs, &state)["p"], ["a", "b"]);
        state["sessions"]["a"]["profileId"] = json!("other");
        assert_eq!(connected(&tabs, &state)["p"], ["b"]);
    }
}
