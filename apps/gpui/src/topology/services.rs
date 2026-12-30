use super::{
    codec::{self, BOARD_LIMIT, SERVICE_LIMIT},
    line, metrics,
    samples::probe_id,
};
use crate::ui::PanelButton as _;
use crate::{
    Page, Workspace, tr,
    ui::{text, unit},
};
use chrono::{Local, TimeZone, Utc};
use fileterm_lib::{commands::app_set_ui_state_item, storage};
use gpui_kit::{
    App, Context, Div, Entity, KeyDownEvent, Window,
    component::{
        Disableable,
        button::ButtonVariants,
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

pub(super) const SERVICES: &str = "fileterm:server-topology:service-settings-expanded";
pub(super) const DISPLAY: &str = "fileterm:server-topology:display-settings-expanded";

pub(super) fn supports_metrics(profile: &Value) -> bool {
    profile["type"] == "ssh" && profile["deviceMode"] != "network-device"
}

pub(super) struct ServiceEditor {
    pub(super) expanded: bool,
    pub(super) fields: [Entity<InputState>; 3],
    pub(super) error: Option<String>,
    original_host: String,
}

impl ServiceEditor {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let fields = std::array::from_fn(|_| {
            let field = cx.new(|cx| InputState::new(w, cx));
            cx.subscribe(&field, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            field
        });
        Self {
            expanded: false,
            fields,
            error: None,
            original_host: String::new(),
        }
    }
    fn reset(&mut self, host: &str, masked: bool, w: &mut Window, cx: &mut App) {
        self.error = None;
        self.original_host = host.to_owned();
        for (i, field) in self.fields.iter().enumerate() {
            field.update(cx, |state, cx| {
                if i == 1 {
                    state.set_masked(masked, w, cx);
                }
                state.set_value(
                    if i == 1 {
                        host.to_owned()
                    } else {
                        String::new()
                    },
                    w,
                    cx,
                );
            });
        }
    }

    fn ready(&self, cx: &App) -> bool {
        self.fields
            .iter()
            .all(|f| !f.read(cx).value().trim().is_empty())
    }

    fn draft(&self, cx: &App) -> Option<Value> {
        let [name, host, port] = self
            .fields
            .each_ref()
            .map(|f| f.read(cx).value().trim().to_owned());
        let port = port.parse::<u16>().ok()?;
        let entry = json!({"id":storage::new_id("service"),"name":name,"host":host,"port":port});
        codec::valid_service(&entry).then_some(entry)
    }
}

fn services(node: &Value) -> &[Value] {
    node["services"].as_array().map_or(&[], Vec::as_slice)
}

impl Workspace {
    pub(super) fn sync_service_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let t = &mut self.topology;
        if !t.loaded || t.selected.is_empty() || t.link_draft.is_some() {
            return;
        }
        let host = self
            .store
            .profiles
            .iter()
            .find(|p| p["id"] == t.selected && p["type"] != "serial")
            .and_then(|p| p["host"].as_str())
            .unwrap_or_default();
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        if t.services.original_host != host {
            t.services.reset(host, masked, w, cx);
        } else if t.services.fields[1].read(cx).presentation().is_masked() != masked {
            t.services.fields[1].update(cx, |s, cx| s.set_masked(masked, w, cx));
        }
    }

    pub(crate) fn select_topology_node(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self
            .store
            .profiles
            .iter()
            .find(|p| p["id"] == id && p["type"] != "serial")
            .and_then(|p| p["host"].as_str())
            .unwrap_or_default();
        let t = &mut self.topology;
        if t.selected != id || t.link_draft.is_some() || t.services.original_host != host {
            t.services.reset(
                host,
                self.store.preferences["maskConnectionAddresses"] == true,
                w,
                cx,
            );
        }
        t.select(id, w, cx);
    }

    pub(super) fn add_service(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self.page != Page::Topology
            || self.topology.selected != id
            || self.topology.link_draft.is_some()
        {
            return;
        }
        let Some(profile) = self
            .store
            .profiles
            .iter()
            .find(|p| p["id"] == id && p["type"] != "serial")
        else {
            return;
        };
        let zh = self.zh;
        if profile["host"].as_str().unwrap_or_default() != self.topology.services.original_host {
            self.select_topology_node(id.into(), w, cx);
            self.topology.services.error = Some(
                tr(
                    zh,
                    "主机已改变，请重新确认。",
                    "Host changed. Check the new address.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let mut board = self.topology.board.clone();
        let total = board.nodes.iter().map(|n| services(n).len()).sum::<usize>();
        let Some(node) = board.node_mut(id) else {
            return;
        };
        let draft = self.topology.services.draft(cx);
        let error = if draft.is_none() {
            tr(
                zh,
                "请填写服务名称、无空格的主机和 1–65535 的端口。",
                "Enter a name, host without spaces and port from 1 to 65535.",
            )
        } else if services(node).len() >= SERVICE_LIMIT {
            tr(
                zh,
                "每个节点最多 16 项服务。",
                "Up to 16 services per node.",
            )
        } else if total >= BOARD_LIMIT {
            tr(zh, "画板最多 64 项服务。", "Up to 64 services per board.")
        } else {
            let Some(list) = node["services"].as_array_mut() else {
                return;
            };
            list.extend(draft);
            metrics::fit(node);
            if self.save_board(board, cx) {
                let editor = &mut self.topology.services;
                editor.error = None;
                for i in [0, 2] {
                    editor.fields[i].update(cx, |s, cx| s.set_value("", w, cx));
                }
            }
            return;
        };
        self.topology.services.error = Some(error.into());
        cx.notify();
    }

    fn remove_service(&mut self, id: &str, entry: &Value, cx: &mut Context<Self>) {
        if self.store.locked
            || self.page != Page::Topology
            || self.topology.selected != id
            || self.topology.link_draft.is_some()
        {
            return;
        }
        let mut board = self.topology.board.clone();
        if let Some(node) = board.node_mut(id)
            && let Some(entries) = node["services"].as_array_mut()
            && let Some(index) = entries.iter().position(|s| s == entry)
        {
            entries.remove(index);
            if self.save_board(board, cx) {
                self.topology.services.error = None;
            }
        }
    }

    pub(super) fn topology_disclosure(
        &self,
        key: &'static str,
        title: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let expanded = if key == DISPLAY {
            self.topology.display_expanded
        } else {
            self.topology.services.expanded
        };
        let icon = if expanded {
            "app-chevron-down"
        } else {
            "app-chevron-right"
        };
        self.palette
            .action_button(key)
            .ghost()
            .rounded(unit(0.))
            .px_0()
            .h(unit(48.))
            .border_b_1()
            .border_color(self.palette.border)
            .text_size(crate::ui::text(13.))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .w_full()
            .accessibility_label(title)
            .aria_expanded(expanded)
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(crate::icon(icon, 14., self.palette.text))
                    .child(title),
            )
            .on_click(cx.listener(move |ws, _, _, cx| {
                if ws.store.locked || ws.page != Page::Topology {
                    return;
                }
                let expanded = if key == DISPLAY {
                    &mut ws.topology.display_expanded
                } else {
                    &mut ws.topology.services.expanded
                };
                *expanded = !*expanded;
                // Expansion remains usable even if the preferences store is unavailable.
                let _ =
                    app_set_ui_state_item(ws.store.app.clone(), key.into(), expanded.to_string());
                cx.notify();
            }))
    }

    fn service_state(&self, node: &Value, item: &Value, z: f32, details: bool) -> Div {
        let p = self.palette;
        let (status, latency, at) = self
            .topology
            .samples
            .reading(&probe_id(node, item), Utc::now().timestamp_millis());
        let (color, label) = match status {
            "connected" => (p.success, tr(self.zh, "可达", "Reachable")),
            "disconnected" => (p.danger, tr(self.zh, "不可达", "Unreachable")),
            _ => (p.muted, tr(self.zh, "未知", "Unknown")),
        };
        let text_label =
            latency.map_or_else(|| label.to_owned(), |ms| format!("{label} · {ms} ms"));
        let mut row = line()
            .gap(unit(4. * z))
            .text_size(text(11. * z))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(item["name"].as_str().unwrap_or_default().to_owned()),
            )
            .child(p.status_indicator(status, z))
            .child(div().text_color(color).child(text_label));
        if details && let Some(time) = at.and_then(|v| Local.timestamp_millis_opt(v).single()) {
            row = row.child(
                div()
                    .text_color(p.faint)
                    .child(time.format("%H:%M:%S").to_string()),
            );
        }
        row
    }

    pub(super) fn topology_service_rows(&self, node: &Value, z: f32) -> Vec<Div> {
        let limit = match node["size"].as_str() {
            Some("expanded") => 4,
            Some("standard") => 2,
            _ => 1,
        };
        let entries = services(node);
        let mut rows = entries
            .iter()
            .take(limit)
            .map(|item| self.service_state(node, item, z, false))
            .collect::<Vec<_>>();
        if entries.len() > limit {
            rows.push(
                div()
                    .text_color(self.palette.muted)
                    .text_size(text(10. * z))
                    .child(format!("+{}", entries.len() - limit)),
            );
        }
        rows
    }

    pub(super) fn service_settings(&self, node: &Value, w: &Window, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let editor = &self.topology.services;
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .child(self.topology_disclosure(SERVICES, tr(zh, "服务状态", "Service status"), cx));
        if !editor.expanded {
            return body;
        }
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        for (i, item) in services(node).iter().enumerate() {
            let key = self.topology.selected.clone();
            let entry = item.clone();
            let address = if masked {
                "••••••".to_string()
            } else {
                format!(
                    "{}:{}",
                    item["host"].as_str().unwrap_or_default(),
                    item["port"]
                )
            };
            body =
                body.child(self.service_state(node, item, 1., true)).child(
                    line()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(p.muted)
                                .child(address),
                        )
                        .child(
                            p.action_button(("topology-service-delete", i))
                                .ghost()
                                .panel_label(tr(zh, "删除", "Delete"))
                                .on_click(cx.listener(move |ws, _, _, cx| {
                                    ws.remove_service(&key, &entry, cx)
                                })),
                        ),
                );
        }
        let id = self.topology.selected.clone();
        let submit = id.clone();
        let mut entry = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "enter"
                    && e.keystroke.modifiers == gpui_kit::Modifiers::default()
                    && ws.topology.services.ready(cx)
                    && !e.prefer_character_input
                    && ws
                        .topology
                        .services
                        .fields
                        .iter()
                        .all(|f| !f.read(cx).is_composing())
                {
                    w.prevent_default();
                    cx.stop_propagation();
                    ws.add_service(&submit, w, cx);
                }
            }));
        for (i, label) in [
            tr(zh, "服务名称", "Service name"),
            tr(zh, "主机", "Host"),
            tr(zh, "端口", "Port"),
        ]
        .into_iter()
        .enumerate()
        {
            entry = entry.child(label).child(
                Input::new(&editor.fields[i])
                    .id(("topology-service-field", i))
                    .aria_label(label)
                    .h(unit(32.)),
            );
        }
        body.child(entry)
            .when_some(editor.error.clone(), |d, err| {
                d.child(div().text_color(p.danger).child(err))
            })
            .child(
                p.panel_button("topology-service-add", zh, w)
                    .panel_label(tr(zh, "添加服务", "Add service"))
                    .disabled(!editor.ready(cx))
                    .on_click(cx.listener(move |ws, _, w, cx| ws.add_service(&id, w, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn service_edits_validate_fit_and_cannot_write_to_another_node(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
                ws.store.profiles = vec![
                    json!({"id":"a","type":"ssh","host":"one.test"}),
                    json!({"id":"b","type":"ftp","host":"two.test"}),
                ];
                ws.navigate(Page::Topology, cx);
                let mut board = ws.topology.board.clone();
                board.add("a", 1.);
                board.add("b", 1.);
                assert!(ws.save_board(board, cx));
                ws.select_topology_node("a".into(), w, cx);
                ws.add_service("a", w, cx);
                assert!(ws.topology.services.error.is_some());
            });
            w.render_frame(cx);
            w.click(SERVICES, cx);
            w.render_frame(cx);
            assert!(w.try_find(("topology-service-field", 0usize)).is_some());
            view.update(cx, |ws, cx| {
                assert!(ws.topology.services.expanded);
                let editor = &ws.topology.services;
                assert!(!editor.ready(cx));
                editor.fields[0].update(cx, |s, cx| s.set_value("Web", w, cx));
                editor.fields[2].update(cx, |s, cx| s.set_value("65536", w, cx));
                assert!(editor.ready(cx));
                ws.store.preferences["maskConnectionAddresses"] = json!(true);
                ws.sync_service_editor(w, cx);
                assert!(
                    ws.topology.services.fields[1]
                        .read(cx)
                        .presentation()
                        .is_masked()
                );
                assert_eq!(
                    ws.topology.services.fields[0].read(cx).value().as_str(),
                    "Web"
                );
                ws.add_service("a", w, cx);
                assert!(ws.topology.services.error.is_some());
                ws.topology.services.fields[2].update(cx, |s, cx| s.set_value("443", w, cx));
                ws.add_service("a", w, cx);
                assert!(ws.topology.services.error.is_none());
                let node = &ws.topology.board.nodes[0];
                assert_eq!(node["size"], "standard");
                let entry = node["services"][0].clone();
                assert_eq!(entry["host"], "one.test");
                assert_eq!(entry["port"], 443);
                assert_eq!(ws.topology_service_rows(node, 1.).len(), 1);
                ws.select_topology_node("b".into(), w, cx);
                assert_eq!(
                    ws.topology.services.fields[1].read(cx).value().as_str(),
                    "two.test"
                );
                ws.remove_service("a", &entry, cx);
                assert_eq!(services(&ws.topology.board.nodes[0]).len(), 1);
                ws.topology.services.fields[0].update(cx, |s, cx| s.set_value("Test", w, cx));
                ws.store.profiles[1]["host"] = json!("updated.test");
                ws.sync_service_editor(w, cx);
                assert_eq!(
                    ws.topology.services.fields[1].read(cx).value().as_str(),
                    "updated.test"
                );
                assert!(ws.topology.services.fields[0].read(cx).value().is_empty());
                ws.select_topology_node("a".into(), w, cx);
                ws.remove_service("a", &entry, cx);
                assert!(services(&ws.topology.board.nodes[0]).is_empty());
                ws.topology.loaded = false;
                ws.topology.services.expanded = false;
                ws.load_topology(cx);
                assert!(ws.topology.services.expanded);
                assert!(services(&ws.topology.board.nodes[0]).is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
