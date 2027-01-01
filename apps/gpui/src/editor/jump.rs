//! Resolve legacy linked jump hosts for display without silently rewriting
//! them. Switch to the ordered list only after an explicit edit.
use super::{
    Choice, Editor,
    fields::{Form, row},
    network::{jumps, proxy_mode},
};
use crate::ui::PanelButton as _;
use crate::{
    tr,
    ui::{text, unit},
};
use gpui_kit::{
    Div,
    component::{Disableable, Sizable, button::ButtonVariants},
    div,
    prelude::*,
};
use serde_json::Value;
use std::collections::HashSet;

const KEYS: [&str; 8] = [
    "jump0", "jump1", "jump2", "jump3", "jump4", "jump5", "jump6", "jump7",
];
pub(super) fn slot(key: &str) -> Option<usize> {
    KEYS.iter().position(|v| *v == key)
}

#[derive(Default)]
struct Path {
    ids: Vec<Value>,
    names: Vec<String>,
    error: Option<&'static str>,
}

fn resolve(form: &Value, id: Option<&str>, profiles: &[Value], zh: bool) -> Path {
    let mut path = Path {
        ids: jumps(form),
        ..Default::default()
    };
    let linked = !form["jumpProfileIds"].is_array();
    if linked {
        let mut seen = HashSet::new();
        while let Some(last) = path.ids.last().and_then(Value::as_str) {
            if path.ids.len() > KEYS.len() || !seen.insert(last.to_string()) {
                break;
            }
            let Some(next) = profiles
                .iter()
                .find(|v| v["id"] == last)
                .and_then(|p| p["jumpProfileId"].as_str())
                .filter(|s| !s.is_empty())
            else {
                break;
            };
            path.ids.push(next.into())
        }
        path.ids.reverse();
    }
    path.error = validate(&mut path, form, id, profiles, zh);
    path
}

pub(super) fn proxy_conflict(form: &Value, hops: &[Value], zh: bool) -> Option<&'static str> {
    (!hops.is_empty() && proxy_mode(form) != "none").then(|| {
        tr(
            zh,
            "目标连接不能同时配置代理和跳板机。",
            "Remove the target's proxy before using a jump host.",
        )
    })
}

fn validate(
    path: &mut Path,
    form: &Value,
    id: Option<&str>,
    profiles: &[Value],
    zh: bool,
) -> Option<&'static str> {
    let mut seen: HashSet<_> = id.into_iter().collect();
    if path.ids.len() > KEYS.len() {
        return Some(tr(
            zh,
            "最多只能设置 8 个跳板机。",
            "Use at most eight jump hosts.",
        ));
    }
    if let Some(error) = proxy_conflict(form, &path.ids, zh) {
        return Some(error);
    }
    for (i, item) in path.ids.iter().enumerate() {
        let Some(id) = item.as_str().filter(|v| !v.trim().is_empty()) else {
            return Some(tr(
                zh,
                "请为每一跳选择 SSH 连接。",
                "Choose an SSH connection for each hop.",
            ));
        };
        if !seen.insert(id) {
            return Some(tr(zh, "跳板机路径存在循环。", "Jump host cycle detected."));
        }
        let Some(profile) = profiles.iter().find(|p| p["id"] == id) else {
            return Some(tr(zh, "跳板机已不存在。", "Jump host is missing."));
        };
        if profile["type"] != "ssh" {
            return Some(tr(
                zh,
                "跳板机必须是 SSH 连接。",
                "Jump hosts must use SSH.",
            ));
        }
        if !profile["sshNetworkInterface"].is_null() || !form["sshNetworkInterface"].is_null() {
            return Some(tr(
                zh,
                "跳板机路径不支持绑定网卡。",
                "Interface binding is unavailable on a jump route.",
            ));
        }
        if i > 0 && proxy_mode(profile) != "none" {
            return Some(tr(
                zh,
                "只有第一跳可以使用代理。",
                "Only the first jump host can use a proxy.",
            ));
        }
        path.names
            .push(profile["name"].as_str().unwrap_or_default().to_owned())
    }
    None
}

fn route_target(form: &Value, masked: bool, zh: bool) -> &str {
    form["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| form["host"].as_str().filter(|s| !masked && !s.is_empty()))
        .unwrap_or(tr(zh, "目标服务器", "Target server"))
}

fn allowed(host: &Value, ids: &[Value], i: usize, own: Option<&str>) -> bool {
    let Some(id) = host["id"].as_str().filter(|s| !s.is_empty()) else {
        return false;
    };
    Some(id) != own
        && host["type"] == "ssh"
        && host["sshNetworkInterface"].is_null()
        && jumps(host).is_empty()
        && (i == 0 || proxy_mode(host) == "none")
        && !ids
            .iter()
            .enumerate()
            .any(|(slot, used)| slot != i && used == id)
}

impl Editor {
    pub(super) fn jump_error(&self, profiles: &[Value], zh: bool) -> Option<String> {
        if self.form["type"] != "ssh" {
            return None;
        }
        resolve(&self.form, self.editing_id(), profiles, zh)
            .error
            .map(str::to_string)
    }

    pub(super) fn hop_value(&self, i: usize, profiles: &[Value]) -> String {
        resolve(&self.form, self.editing_id(), profiles, false)
            .ids
            .get(i)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into()
    }

    pub(super) fn change_hop(&mut self, profiles: &[Value], i: usize, id: &str) {
        let own = self.editing_id();
        let mut ids = resolve(&self.form, own, profiles, false).ids;
        if self.network_revision().is_none()
            || self.routing.busy()
            || i >= ids.len()
            || !profiles
                .iter()
                .any(|p| p["id"] == id && allowed(p, &ids, i, own))
        {
            return;
        }
        ids[i] = id.into();
        self.replace_hops(ids);
    }
}

impl Form<'_, '_> {
    pub(super) fn jump_hosts(&mut self) -> Div {
        let zh = self.zh;
        let own = self.editor.editing_id();
        let mut route = resolve(&self.editor.form, own, self.profiles, zh);
        let selected = &route.ids;
        let form = &self.editor.form;
        let blocked = selected.is_empty()
            && (!form["sshNetworkInterface"].is_null()
                || self.editor.route_mode() != "inherit"
                || !self.editor.base_rule().is_null());
        let mut body = self
            .network_group(tr(zh, "网络路由", "Network routing"))
            .child(self.routing_modes(!selected.is_empty(), blocked));
        if blocked {
            return body.child(self.hint(tr(
                zh,
                "选择跳板机前请先取消网络接口绑定或线路策略。",
                "Remove the interface binding or route policy before selecting a jump host.",
            )));
        }
        if selected.is_empty() {
            return body;
        }

        let p = self.palette;
        let mut none = false;
        let busy = self.editor.testing || self.editor.routing.busy();
        for (i, key) in KEYS.iter().enumerate().take(selected.len()) {
            let current = selected[i].as_str().unwrap_or_default();
            let mut options = Vec::new();
            for profile in self.profiles {
                let Some(id) = profile["id"].as_str().filter(|s| !s.is_empty()) else {
                    continue;
                };
                if current != id && !allowed(profile, selected, i, own) {
                    continue;
                }
                let mut name = profile["name"].as_str().unwrap_or_default().to_string();
                if !self.mask_addresses
                    && let Some(host) = profile["host"].as_str()
                {
                    name += &format!(" ({host}:{})", profile["port"].as_u64().unwrap_or(22));
                }
                options.push(Choice(id.to_string(), name));
            }
            none |= current.is_empty() && options.is_empty();
            options.insert(
                0,
                Choice(
                    String::new(),
                    tr(zh, "选择一个连接…", "Select a connection…").into(),
                ),
            );
            if !options.iter().any(|item| item.0 == current) {
                options.push(Choice(
                    current.into(),
                    tr(zh, "连接已不存在", "Missing host").into(),
                ));
            }
            let mut line = row()
                .gap(unit(6.))
                .child(
                    div()
                        .text_size(text(12.))
                        .text_color(p.muted)
                        .child(format!("{} {}", tr(zh, "跳板机", "Jump host"), i + 1)),
                )
                .child(self.choices(key, "", options).flex_1());
            for (action, label, disabled) in [
                ("up", tr(zh, "上移", "Move up"), i == 0),
                ("down", tr(zh, "下移", "Move down"), i + 1 == selected.len()),
                ("remove", tr(zh, "移除", "Remove"), false),
            ] {
                let revision = self.editor.revision.clone();
                line = line.child(
                    p.icon_button(format!("jump-{action}-{i}"))
                        .small()
                        .ghost()
                        .size(unit(28.))
                        .p_0()
                        .map(crate::ui::button_tip(label))
                        .child(crate::icon(
                            match action {
                                "up" => "app-arrow-up",
                                "down" => "app-arrow-down",
                                _ => "app-trash",
                            },
                            14.,
                            if action == "remove" {
                                p.danger
                            } else {
                                p.muted
                            },
                        ))
                        .accessibility_label(format!(
                            "{} {} {label}",
                            tr(zh, "跳板机", "Jump host"),
                            i + 1
                        ))
                        .disabled(busy || disabled)
                        .on_click(self.cx.listener(move |view, _, _, cx| {
                            if !view.store.locked
                                && let Some(e) = &mut view.editor
                                && e.network_revision() == Some(&revision)
                                && !e.routing.busy()
                            {
                                let mut ids =
                                    resolve(&e.form, e.editing_id(), &view.store.profiles, false)
                                        .ids;
                                if i >= ids.len() {
                                    return;
                                }
                                match action {
                                    "up" if i > 0 => ids.swap(i, i - 1),
                                    "down" if i + 1 < ids.len() => ids.swap(i, i + 1),
                                    "remove" => {
                                        ids.remove(i);
                                    }
                                    _ => return,
                                }
                                e.replace_hops(ids);
                                cx.notify()
                            }
                        })),
                );
            }
            body = body.child(line);
        }
        if selected.len() < KEYS.len() {
            let revision = self.editor.revision.clone();
            body = body.child(
                p.action_button("editor-add-jump")
                    .small()
                    .ghost()
                    .compact_label(tr(zh, "添加跳板机", "Add jump host"))
                    .disabled(busy)
                    .on_click(self.cx.listener(move |view, _, _, cx| {
                        if !view.store.locked
                            && let Some(e) = &mut view.editor
                            && e.network_revision() == Some(&revision)
                            && !e.routing.busy()
                        {
                            let mut ids =
                                resolve(&e.form, e.editing_id(), &view.store.profiles, false).ids;
                            if ids.len() < KEYS.len() {
                                ids.push("".into());
                                e.replace_hops(ids);
                                cx.notify()
                            }
                        }
                    })),
            );
        }
        body = body.child(self.hint(tr(
            zh,
            "按访问顺序选择已保存的 SSH 连接，最多 8 跳。",
            "Choose saved SSH connections in route order, up to 8 hops.",
        )));
        if none {
            body = body.child(
                self.hint(tr(
                    zh,
                    "没有可用的跳板机，请先创建另一个 SSH 连接。",
                    "No jump host is available. Create another SSH connection first.",
                ))
                .text_color(p.warning),
            );
        }
        if let Some(error) = route.error {
            return body.child(self.hint(error).text_color(p.danger));
        }
        route.names.insert(0, "FileTerm".into());
        route
            .names
            .push(route_target(form, self.mask_addresses, zh).into());
        body.child(
            div()
                .text_size(text(12.))
                .text_color(p.muted)
                .child(route.names.join(" → ")),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[test]
    fn unnamed_target_respects_address_mask() {
        let mut target = json!({"name":"   ","host":"target.example"});
        assert_eq!(route_target(&target, false, false), "target.example");
        assert_eq!(route_target(&target, true, false), "Target server");
        target["name"] = "  Production ".into();
        assert_eq!(route_target(&target, true, false), "Production");
    }

    fn profiles() -> Vec<Value> {
        (0..9).map(|i|json!({"type":"ssh","name":format!("H{i}"),"id":format!("hop{i}"),"port":22,"host":"example.invalid"})).collect()
    }

    #[test]
    fn hop_limits_cycles_and_proxy_eligibility_are_checked_in_route_order() {
        let mut hosts = profiles();
        let mut target = json!({"type":"ssh","jumpProfileIds":hosts[..8].iter().map(|p|p["id"].clone()).collect::<Vec<_>>()});
        assert!(resolve(&target, None, &hosts, false).error.is_none());
        target["jumpProfileIds"]
            .as_array_mut()
            .unwrap()
            .push(json!("hop8"));
        assert!(
            resolve(&target, None, &hosts, false)
                .error
                .unwrap()
                .contains("eight")
        );
        for route in [
            json!(["hop1", "hop1"]),
            json!(["deleted"]),
            json!(["hop3", ""]),
            json!(["hop0"]),
        ] {
            target["jumpProfileIds"] = route;
            assert!(
                resolve(&target, Some("hop0"), &hosts, false)
                    .error
                    .is_some()
            );
        }
        hosts[0]["proxyProfileId"] = "saved".into();
        target["jumpProfileIds"] = json!(["hop0", "hop1"]);
        assert!(resolve(&target, None, &hosts, false).error.is_none());
        target["jumpProfileIds"] = json!(["hop1", "hop0"]);
        assert!(
            resolve(&target, None, &hosts, false)
                .error
                .unwrap()
                .contains("first")
        );
        assert!(!allowed(&hosts[0], &[], 1, None));
        hosts[0]["proxyProfileId"] = Value::Null;
        hosts[1]["sshNetworkInterface"] = json!({"adapterId":"sample"});
        assert!(
            resolve(&target, None, &hosts, false)
                .error
                .unwrap()
                .contains("Interface")
        );
        hosts[2]["jumpProfileId"] = "hop3".into();
        hosts[3]["jumpProfileId"] = "hop2".into();
        assert!(
            resolve(&json!({"jumpProfileId":"hop2"}), None, &hosts, false)
                .error
                .unwrap()
                .contains("cycle")
        );
    }

    #[gpui_kit::test]
    fn refreshed_hosts_replace_open_draft_choices(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.profiles = profiles()[..1].to_vec();
                ws.edit_profile(None, false, w, cx);
            });
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            w.render_frame(cx);
            w.click("editor-route-jump", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.profiles = profiles()[1..3].to_vec();
                cx.notify();
            });
            w.render_frame(cx);
            w.click("editor-select-jump0", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click(("dropdown-option", 2usize), cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).editor.as_ref().unwrap().form["jumpProfileIds"],
                json!(["hop2"])
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn linked_chain_is_read_only_until_a_slot_is_edited(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut profiles = profiles();
                profiles[1]["jumpProfileId"] = "hop0".into();
                profiles[2]["jumpProfileId"] = "hop1".into();
                ws.store.profiles = profiles;
                ws.edit_profile(Some("hop2".into()), false, w, cx);
            });
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            assert!(w.try_find("jump-remove-1").is_some());
            let e = view.read(cx).editor.as_ref().unwrap();
            assert_eq!(e.form["jumpProfileId"], "hop1");
            assert!(e.form["jumpProfileIds"].is_null());
            assert_eq!(e.hop_value(0, &view.read(cx).store.profiles), "hop0");
            w.click("jump-up-1", cx);
            let e = view.read(cx).editor.as_ref().unwrap();
            assert_eq!(e.form["jumpProfileIds"], json!(["hop1", "hop0"]));
            assert!(e.form["jumpProfileId"].is_null());
            w.click("editor-add-jump", cx);
            view.update(cx, |ws, cx| {
                let e = ws.editor.as_mut().unwrap();
                assert!(e.jump_error(&ws.store.profiles, false).is_some());
                e.change_hop(&ws.store.profiles, 2, "hop0");
                assert_eq!(e.form["jumpProfileIds"][2], "");
                e.change_hop(&ws.store.profiles, 2, "hop5");
                assert!(e.jump_error(&ws.store.profiles, false).is_none());
                cx.notify();
            });
            w.render_frame(cx);
            w.click("jump-remove-0", cx);
            assert_eq!(
                view.read(cx).editor.as_ref().unwrap().form["jumpProfileIds"],
                json!(["hop0", "hop5"])
            );
            w.click("editor-route-direct", cx);
            assert!(
                view.read(cx).editor.as_ref().unwrap().form["jumpProfileIds"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        });
        cx.run_until_parked();
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }
}
