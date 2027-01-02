//! Only the host knows how to enumerate adapters. The connection editor
//! consumes a public snapshot and never opens a socket to check a route.
use super::{
    Choice,
    fields::{Form, group, row},
    network::{jumps, proxy_mode},
};
use crate::ui::PanelButton as _;
use crate::{Workspace, store::normalize_host, tr};
use fileterm_lib::storage;
use gpui_kit::{
    Context, Div, Global,
    component::{Disableable, Sizable},
    prelude::*,
};
use serde_json::{Value, json};
use std::net::IpAddr;

pub(crate) struct NetworkInterfaces(pub fn() -> Result<Vec<Value>, String>);
impl Global for NetworkInterfaces {}

#[derive(Default)]
pub(super) struct Interfaces {
    pub(super) items: Vec<Value>,
    scan: Option<String>,
    error: Option<String>,
    pub(super) version: String,
}

fn family(form: &Value) -> Option<&'static str> {
    let ip = normalize_host(form["host"].as_str()?)
        .ok()?
        .parse::<IpAddr>()
        .ok()?;
    if ip.is_loopback() || ip.is_multicast() || ip.is_unspecified() {
        return None;
    }
    match ip {
        IpAddr::V4(ip) if !ip.is_broadcast() => Some("ipv4"),
        IpAddr::V6(ip) if !ip.is_unicast_link_local() && ip.to_ipv4_mapped().is_none() => {
            Some("ipv6")
        }
        _ => None,
    }
}

impl Interfaces {
    pub(super) fn cancel(&mut self) {
        self.scan = None;
    }
    fn finish(&mut self, id: &str, result: Result<Vec<Value>, String>) -> bool {
        if self.scan.as_deref() != Some(id) {
            return false;
        }
        self.scan = None;
        self.version = storage::new_id("adapters");
        match result {
            Ok(items) => {
                self.error = None;
                self.items = items;
            }
            Err(error) => {
                self.items.clear();
                self.error = Some(error);
            }
        }
        true
    }

    fn available(&self, form: &Value, id: &str) -> Option<&Value> {
        let family = family(form)?;
        if self.scan.is_some() || self.error.is_some() || id.is_empty() {
            return None;
        }
        self.items
            .iter()
            .find(|item| item["id"] == id && item["online"] == true && item[family] == true)
    }

    pub(super) fn select(&self, form: &mut Value, id: &str) {
        if id.is_empty() {
            form["sshNetworkInterface"] = Value::Null;
        } else if form["type"] == "ssh"
            && form["authType"] != "sshConfig"
            && jumps(form).is_empty()
            && proxy_mode(form) == "none"
            && let Some(adapter) = self.available(form, id)
        {
            form["sshNetworkInterface"] = json!({"adapterId":id,"displayName":adapter["name"]});
        }
    }

    pub(super) fn candidate(&self, form: &Value, id: &str) -> Option<Value> {
        self.available(form, id)
            .map(|_| json!({"type":"interface","adapterId":id}))
    }

    pub(super) fn choices(
        &self,
        form: &Value,
        paths: &[Value],
        current: Option<&Value>,
    ) -> Vec<Choice> {
        self.items
            .iter()
            .filter_map(|item| {
                let id = item["id"].as_str()?;
                self.available(form, id)?;
                if paths
                    .iter()
                    .any(|p| p["adapterId"] == id && Some(p) != current)
                {
                    return None;
                }
                let name = item["name"].as_str()?;
                let label = if self
                    .items
                    .iter()
                    .any(|other| other["id"] != id && other["name"] == name)
                {
                    format!("{name} ({})", id.chars().take(8).collect::<String>())
                } else {
                    name.to_owned()
                };
                Some(Choice(format!("interface:{id}"), label))
            })
            .collect()
    }
}

impl Workspace {
    pub(super) fn refresh_interfaces(&mut self, cx: &mut Context<Self>) {
        let Some(list) = cx.try_global::<NetworkInterfaces>().map(|source| source.0) else {
            return;
        };
        let Some(e) = &mut self.editor else {
            return;
        };
        if self.store.locked
            || e.network_revision().is_none()
            || e.form["type"] != "ssh"
            || e.interfaces.scan.is_some()
        {
            return;
        }
        let id = storage::new_id("adapters");
        e.interfaces.scan = Some(id.clone());
        cx.notify();
        cx.spawn(async move |ws, cx| {
            let result = cx.background_executor().spawn(async move { list() }).await;
            let _ = ws.update(cx, |ws, cx| {
                if let Some(e) = &mut ws.editor
                    && !ws.store.locked
                    && e.interfaces.finish(&id, result)
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Form<'_, '_> {
    pub(super) fn outbound_interface(&mut self) -> Option<Div> {
        let form = &self.editor.form;
        let preference = &form["sshNetworkInterface"];
        let linked = preference["adapterId"].as_str().unwrap_or_default();
        let enabled = self.cx.try_global::<NetworkInterfaces>().is_some();
        if !enabled && preference.is_null() {
            return None;
        }
        let used_as_jump = self.editor.editing_id().is_some_and(|id| {
            self.profiles
                .iter()
                .any(|p| jumps(p).iter().any(|hop| hop == id))
        });
        let zh = self.zh;
        let state = &self.editor.interfaces;
        let mut options = vec![Choice(
            "".into(),
            tr(zh, "系统默认", "System default").into(),
        )];
        let conflict = form["authType"] == "sshConfig"
            || used_as_jump
            || !jumps(form).is_empty()
            || proxy_mode(form) != "none"
            || !form["sshRouteRule"].is_null();
        if !conflict {
            options.extend(
                state
                    .choices(form, &[], None)
                    .into_iter()
                    .map(|c| Choice(c.0["interface:".len()..].to_string(), c.1)),
            );
        }
        let missing = !linked.is_empty() && !options.iter().any(|c| c.0 == linked);
        if missing {
            options.push(Choice(
                linked.into(),
                preference["displayName"]
                    .as_str()
                    .unwrap_or(linked)
                    .to_owned(),
            ));
        }
        let hint = if !enabled {
            Some(tr(
                zh,
                "当前平台无法使用此 Windows 网卡。可切回系统默认。",
                "This Windows interface is unavailable on this platform. You can select System default.",
            ))
        } else if conflict {
            Some(tr(
                zh,
                "网卡绑定与 SSH 别名、跳板、代理或独立选路冲突。",
                "Adapter binding conflicts with aliases, jumps, proxies or route policies.",
            ))
        } else if family(form).is_none() {
            Some(tr(
                zh,
                "请填写可路由的 IPv4 或 IPv6 地址。",
                "Enter a routable IPv4 or IPv6 address.",
            ))
        } else if missing && state.scan.is_none() {
            Some(tr(
                zh,
                "无法验证已绑定的网卡，保留原选择或切回系统默认。",
                "The saved adapter could not be verified. Keep it or return to system default.",
            ))
        } else {
            None
        };
        let title = tr(zh, "SSH 出站网卡", "SSH outbound interface");
        let mut line = row().child(
            self.choices_with_disabled("adapterId", "", options, missing.then_some(linked))
                .flex_1(),
        );
        if enabled {
            line = line.child(
                self.palette
                    .action_button("editor-adapter-refresh")
                    .small()
                    .compact_label(tr(zh, "刷新", "Refresh"))
                    .loading(state.scan.is_some())
                    .disabled(self.editor.testing || state.scan.is_some())
                    .on_click(self.cx.listener(|ws, _, _, cx| ws.refresh_interfaces(cx))),
            );
        }
        Some(
            group(self.palette, title)
                .child(line)
                .children(hint.map(|s| self.hint(s)))
                .when_some(state.error.clone(), |d, error| {
                    d.child(
                        gpui_kit::div()
                            .text_color(self.palette.warning)
                            .child(error),
                    )
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Interfaces, NetworkInterfaces, family};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[test]
    fn bindings_filter_address_family_conflicts_offline_and_obsolete_scans() {
        for host in [
            "host.test",
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "[::1]",
            "fe80::1",
            "ff02::1",
            "::ffff:192.0.2.1",
        ] {
            assert!(family(&json!({"host":host})).is_none(), "{host}");
        }
        let mut form = json!({"type":"ssh","host":"[2001:db8::5]"});
        let mut state = Interfaces {
            scan: Some("new".into()),
            ..Default::default()
        };
        assert!(!state.finish("expired", Err("stale".into())));
        assert!(state.finish(
            "new",
            Ok(vec![
                json!({"name":"demo","id":"online","ipv6":true,"online":true}),
                json!({"name":"demo","id":"offline","ipv6":true,"online":false}),
                json!({"name":"v4","id":"v4","ipv4":true,"online":true})
            ])
        ));
        let choices = state.choices(&form, &[], None);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].0, "interface:online");
        form["jumpProfileId"] = "fixture".into();
        state.select(&mut form, "online");
        assert!(form["sshNetworkInterface"].is_null());
        form["jumpProfileId"] = serde_json::Value::Null;
        state.select(&mut form, "online");
        assert_eq!(form["sshNetworkInterface"]["displayName"], "demo");
        state.select(&mut form, "");
        assert!(form["sshNetworkInterface"].is_null());
    }

    #[cfg(not(windows))]
    #[gpui_kit::test]
    fn imported_windows_binding_can_be_cleared_without_an_adapter_provider(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::services::register(cx);
            assert!(cx.try_global::<NetworkInterfaces>().is_none());
            view.update(cx, |ws, cx| {
                ws.edit_profile(None, false, w, cx);
                ws.editor.as_mut().unwrap().form["sshNetworkInterface"] =
                    json!({"adapterId":"v4","displayName":"Ethernet"});
            });
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("editor-route-refresh").is_none());
            assert!(w.try_find("editor-adapter-refresh").is_none());
            w.click("editor-select-adapterId", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click(("dropdown-option", 0usize), cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(view.read(cx).editor.as_ref().unwrap().form["sshNetworkInterface"].is_null());
            assert!(w.try_find("editor-select-adapterId").is_none());
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn adapter_provider_is_injected_and_route_payload_clears_manual_proxy(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_global(NetworkInterfaces(|| {
                Ok(vec![
                    json!({"name":"demo","id":"v4","online":true,"ipv4":true}),
                ])
            }));
            view.update(cx, |ws, cx| {
                ws.edit_profile(None, false, w, cx);
                ws.editor.as_mut().unwrap().form["sshNetworkInterface"] =
                    json!({"adapterId":"v4","displayName":"demo"});
                ws.editor
                    .as_mut()
                    .unwrap()
                    .change("host", "192.0.2.5".into());
            });
            w.render_frame(cx);
            w.click("editor-section-network", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("editor-adapter-refresh").is_some());
            view.update(cx, |ws, _| {
                let e = ws.editor.as_mut().unwrap();
                assert_eq!(e.interfaces.items.len(), 1);
                e.change("proxyMode", "saved:manual".into());
                e.change("routeMode", "fixed".into());
                e.change("route0", "interface:v4".into());
                let form = e.payload(false).unwrap();
                assert_eq!(form["sshRouteRule"]["route"]["adapterId"], "v4");
                assert!(form["proxyProfileId"].is_null());
                assert!(form["sshNetworkInterface"].is_null());
            });
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
