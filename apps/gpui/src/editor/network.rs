use super::{
    Choice, Editor,
    fields::{Form, group, row},
};
use crate::ui::PanelButton as _;
use crate::ui::unit;
use crate::{Workspace, icon, store::normalize_host, tr};
use fileterm_lib::{services, storage};
use gpui_kit::{
    Context, Div, FontWeight,
    component::{
        Disableable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

pub(super) fn proxy_field(key: &str) -> Option<&'static str> {
    match key {
        "proxyType" => Some("type"),
        "proxyHost" => Some("host"),
        "proxyPort" => Some("port"),
        "proxyUsername" => Some("username"),
        _ => None,
    }
}

pub(super) fn proxy_mode(form: &Value) -> String {
    if let Some(id) = form["proxyProfileId"].as_str().filter(|s| !s.is_empty()) {
        format!("saved:{id}")
    } else if matches!(form["proxy"]["type"].as_str(), Some("socks5" | "http")) {
        "custom".into()
    } else {
        "none".into()
    }
}

pub(super) fn normalize_proxy(form: &mut Value, zh: bool) -> Result<(), String> {
    if proxy_mode(form) != "custom" {
        return Ok(());
    }
    form["proxy"]["host"] =
        normalize_host(form["proxy"]["host"].as_str().unwrap_or_default())?.into();
    let port = form["proxy"]["port"]
        .as_u64()
        .or_else(|| form["proxy"]["port"].as_str()?.trim().parse().ok())
        .filter(|port| (1..=65535).contains(port))
        .ok_or_else(|| tr(zh, "请输入有效的代理端口", "Invalid proxy port").to_owned())?;
    form["proxy"]["port"] = port.into();
    Ok(())
}

pub(super) fn jumps(form: &Value) -> Vec<Value> {
    form["jumpProfileIds"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| {
            form["jumpProfileId"]
                .as_str()
                .map(Value::from)
                .into_iter()
                .collect()
        })
}

pub(crate) fn candidates(rule: &Value) -> Vec<Value> {
    match rule["mode"].as_str() {
        Some("auto") => rule["routes"].as_array().cloned().unwrap_or_default(),
        Some("preferred") => std::iter::once(rule["primary"].clone())
            .chain(rule["fallback"].as_array().into_iter().flatten().cloned())
            .collect(),
        Some("fixed") => vec![rule["route"].clone()],
        _ => vec![],
    }
}

pub(crate) fn route_rule(mode: &str, paths: &[Value]) -> Value {
    let Some((first, other)) = paths.split_first() else {
        return Value::Null;
    };
    match mode {
        "fixed" => json!({"mode":"fixed", "route":first}),
        "preferred" => json!({"mode":"preferred", "primary":first, "fallback":other}),
        "auto" => json!({"mode":"auto", "routes":paths}),
        _ => Value::Null,
    }
}

pub(super) const ROUTE_SLOTS: [&str; 4] = ["route0", "route1", "route2", "route3"];

impl Editor {
    pub(crate) fn network_revision(&self) -> Option<&str> {
        (self.section == "network" && !self.testing).then_some(&self.revision)
    }

    pub(super) fn change_network(&mut self, key: &'static str, value: &Value) -> bool {
        if let Some(field) = proxy_field(key) {
            self.form["proxy"][field] = value.clone();
            return true;
        }
        match key {
            "adapterId" => self
                .interfaces
                .select(&mut self.form, value.as_str().unwrap_or_default()),
            "desktopSshProfileId" => {
                if value.as_str().is_some_and(|id| !id.is_empty()) {
                    self.choose_proxy("none");
                    self.form[key] = value.clone();
                } else {
                    self.form[key] = Value::Null;
                }
            }
            "proxyMode" => self.choose_proxy(value.as_str().unwrap_or("none")),
            "routeMode" => {
                self.set_mode(value.as_str().unwrap_or("inherit"));
                return true;
            }
            _ if ROUTE_SLOTS.contains(&key) => {
                let index = ROUTE_SLOTS.iter().position(|slot| *slot == key).unwrap();
                self.set_candidate(index, value.as_str().unwrap_or_default());
                return true;
            }
            _ => return false,
        }
        self.revision = fileterm_lib::storage::new_id("draft");
        true
    }

    pub(super) fn replace_hops(&mut self, hops: Vec<Value>) {
        if self.testing || self.routing.busy() {
            return;
        }
        self.change("jumpProfileId", Value::Null);
        self.change("jumpProfileIds", Value::Array(hops));
        self.revision = fileterm_lib::storage::new_id("draft");
    }
}

impl Workspace {
    pub(crate) fn refresh_editor_routes(
        &mut self,
        saved: Option<(bool, &Value)>,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if self.store.locked || editor.network_revision().is_none() {
            return;
        }
        let app = &self.store.app;
        match (services::proxies::list(app), services::tunnels::list(app)) {
            (Ok(proxies), Ok(tunnels)) => {
                editor.proxies = proxies;
                editor.has_http_tunnels = tunnels.iter().any(|t| t["type"] == "http");
                editor.tunnels = tunnels.into_iter().filter(|t| t["type"] == "ssh").collect();
                editor.revision = storage::new_id("draft");
                editor.refresh_forwards();
                if let Some((tunnel, saved)) = saved
                    && let Some(id) = saved["id"].as_str()
                {
                    if tunnel && editor.tunnels.iter().any(|item| item["id"] == id) {
                        editor.change("tunnelProfileId", id.into());
                    } else if !tunnel && editor.proxies.iter().any(|item| item["id"] == id) {
                        editor.change("proxyMode", format!("saved:{id}").into());
                    }
                }
            }
            (Err(error), _) | (_, Err(error)) => editor.feedback = Some(Err(error.to_string())),
        }
        cx.notify();
    }
}

impl Form<'_, '_> {
    pub(super) fn network_group(&self, title: &'static str) -> Div {
        group(self.palette, title)
            .pt(unit(22.))
            .pb(unit(23.))
            .gap(unit(12.))
    }

    fn setting(&self, label: &'static str) -> Div {
        row().gap(unit(14.)).child(
            div()
                .w(unit(88.))
                .flex_shrink_0()
                .text_color(self.palette.muted)
                .text_size(crate::ui::text(12.))
                .line_height(crate::ui::text(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
    }

    pub(super) fn network_action(
        &self,
        key: &'static str,
        title: &'static str,
        refresh: bool,
    ) -> Button {
        let p = self.palette;
        p.action_button(key)
            .custom(
                ButtonCustomVariant::new(self.cx)
                    .foreground(p.text)
                    .hover(p.hover)
                    .active(p.active),
            )
            .h(unit(if refresh { 32. } else { 36. }))
            .when(refresh, |d| d.min_w(unit(96.)))
            .when(!refresh, |d| d.w(unit(180.)))
            .flex_shrink_0()
            .border_1()
            .border_color(p.border)
            .px(unit(if refresh { 12. } else { 8. }))
            .gap(unit(if refresh { 6. } else { 8. }))
            .child(icon(
                if refresh { "app-refresh" } else { "app-plus" },
                if refresh { 14. } else { 16. },
                p.text,
            ))
            .sized_label(
                if refresh {
                    crate::ui::button::Size::Panel
                } else {
                    crate::ui::button::Size::Regular
                },
                title,
            )
            .disabled(self.editor.testing)
    }

    pub(super) fn saved_setting(&mut self, tunnel: bool, options: Vec<Choice>) -> Div {
        let zh = self.zh;
        let (field, label, action, title) = if tunnel {
            (
                "tunnelProfileId",
                tr(zh, "隧道设置", "Tunnel Setting"),
                "editor-new-tunnel",
                tr(zh, "新建 SSH 隧道", "New SSH Tunnel"),
            )
        } else {
            (
                "proxyMode",
                tr(zh, "代理设置", "Proxy Setting"),
                "editor-new-proxy",
                tr(zh, "新建代理配置", "New Proxy Profile"),
            )
        };
        let create = self.network_action(action, title, false).on_click(
            self.cx
                .listener(move |view, _, window, cx| view.create_editor_route(tunnel, window, cx)),
        );
        self.setting(label).child(
            div()
                .flex()
                .min_w_0()
                .flex_1()
                .gap(unit(8.))
                .child(self.choices(field, "", options).flex_1())
                .child(create),
        )
    }

    pub(super) fn routing_modes(&self, jump: bool, blocked: bool) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let options = [
            (
                false,
                "editor-route-direct",
                tr(zh, "不经跳板机", "No jump host"),
            ),
            (
                true,
                "editor-route-jump",
                tr(zh, "经跳板机", "Via jump host"),
            ),
        ];
        let control = crate::ui::segmented::Segments {
            neutral: false,
            key: "route-indicator",
            selected: usize::from(jump),
            titles: options.map(|(_, _, title)| title),
            font: self.choice_size(),
            palette: p,
            disabled: [
                self.editor.testing || self.editor.routing.busy(),
                self.editor.testing || blocked || self.editor.routing.busy(),
            ],
        };
        let title = tr(zh, "路由", "Route");
        self.setting(title).child(control.control(
            title,
            options.map(|(_, id, _)| id),
            if zh { 178. } else { 218. },
            self.cx,
            move |view, i, cx| {
                if !view.store.locked
                    && let Some(editor) = &mut view.editor
                    && jump != options[i].0
                {
                    editor.replace_hops(if options[i].0 {
                        vec!["".into()]
                    } else {
                        vec![]
                    });
                    cx.notify();
                }
            },
        ))
    }

    pub(super) fn network(&mut self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let scale = self.window.scale_factor();
        let gap = gpui_kit::px((f32::from(unit(14.)) * scale).round() / scale);
        let mut body = div().flex().flex_col().gap(gap)
            .child(crate::ui::inline_notice(row()).w_auto().ml(unit(-2.)).mr(unit(2.)).gap(unit(10.))
                .px(unit(13.)).py(unit(9.)).min_h(unit(38.))
                .bg(p.panel.blend(p.cyan.opacity(0.07)))
                .border_color(p.border.blend(p.cyan.opacity(0.22)))
                .child(icon("app-info", 14., p.cyan))
                .child(self.hint(tr(zh,
                    "代理和隧道请前往首页左侧边栏的「代理与隧道」中配置；此处仅选择已保存的配置。",
                    "Configure proxies and tunnels from “Proxies & Tunnels” in the home sidebar; this page only selects saved profiles."
                )).flex_1()));
        let form = &self.editor.form;
        let hosts: Vec<_> = self
            .profiles
            .iter()
            .filter(|p| p["type"] == "ssh" && p["id"].as_str() != self.editor.editing_id())
            .collect();
        let selected = jumps(form);
        let desktop = matches!(form["type"].as_str(), Some("rdp" | "vnc"));
        let through_ssh = desktop
            && form["desktopSshProfileId"]
                .as_str()
                .is_some_and(|id| !id.is_empty());
        if desktop {
            let mut paths = vec![Choice(
                String::new(),
                tr(zh, "直连或代理", "Direct or proxy").into(),
            )];
            paths.extend(hosts.iter().filter_map(|p| {
                Some(Choice(p["id"].as_str()?.into(), p["name"].as_str()?.into()))
            }));
            body = body.child(
                group(p, tr(zh, "通过 SSH 转发", "Forward through SSH")).child(self.choices(
                    "desktopSshProfileId",
                    "",
                    paths,
                )),
            );
        }
        let ssh = form["type"] == "ssh";
        let route = ssh
            && selected.is_empty()
            && form["authType"] != "sshConfig"
            && self.supports_editor_routes();
        let custom_route =
            route && (self.editor.route_mode() != "inherit" || !self.editor.base_rule().is_null());
        if ssh {
            body = body.child(self.jump_hosts());
            if route {
                body = body.child(self.route_policy());
            }
            if !custom_route && (!route || !form["sshNetworkInterface"].is_null()) {
                body = body.children(self.outbound_interface());
            }
        }
        if !through_ssh && !custom_route {
            body = body.child(self.proxy(route));
        }
        if ssh {
            let settings = self.saved_setting(true, self.tunnel_choices());
            let hint = self.hint(tr(
                zh,
                "隧道在 SSH 连接成功后启动；断线或关闭标签时会自动回收。",
                "The tunnel starts after the SSH connection succeeds and is cleaned up on disconnect or tab close.",
            )).ml(unit(102.)).text_size(crate::ui::text(11.)).text_color(p.faint).line_height(crate::ui::text(16.5));
            body = body.child(
                self.network_group(tr(zh, "隧道", "Tunnel"))
                    .child(settings)
                    .child(hint)
                    .when(self.editor.has_http_tunnels, |d| {
                        d.child(self.hint(tr(
                            zh,
                            "HTTP 隧道不可用于 SSH 连接。",
                            "HTTP tunnels are unavailable for SSH connections.",
                        )))
                    })
                    .children(self.route_summary(true))
                    .children(self.forward_rules()),
            );
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[test]
    fn route_choices_keep_order_and_limit_fixed_to_one() {
        let paths = vec![
            json!({"type":"proxy","proxyId":"demo"}),
            json!({"type":"direct"}),
        ];
        for mode in ["auto", "preferred"] {
            assert_eq!(candidates(&route_rule(mode, &paths)), paths);
        }
        assert_eq!(candidates(&route_rule("fixed", &paths)), paths[..1]);
        assert!(route_rule("inherit", &paths).is_null());
    }

    #[gpui_kit::test]
    fn network_dialog_and_routing_switch(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_global(crate::editor::interfaces::NetworkInterfaces(|| Ok(vec![])));
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            w.render_frame(cx);
            let route = w.find("editor-select-routeMode").bounds();
            let refresh = w.find("editor-route-refresh").bounds();
            assert!(route.top() - refresh.bottom() >= unit(32.));
            assert!((route.right() - refresh.right()).abs() <= unit(1.));
            assert!(route.size.width > unit(550.));
            w.click("editor-route-jump", cx);
            w.render_frame(cx);
            w.find("editor-new-proxy");
            view.update(cx, |ws, _| {
                let e = ws.editor.as_mut().unwrap();
                e.change("jumpProfileIds", json!(["relay"]));
                e.change("proxyMode", "custom".into());
                e.change("proxyHost", "proxy.example".into());
                assert!(e.payload(false).unwrap_err().contains("proxy"));
                e.change("proxyMode", "none".into());
                assert_eq!(
                    e.payload(false).unwrap()["jumpProfileIds"],
                    json!(["relay"])
                );
            });
            w.click("editor-route-direct", cx);
            w.click("editor-new-proxy", cx);
            w.render_frame(cx);
            assert_eq!(view.read(cx).forms[0].kind, "proxy-form");
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let child = view.read(cx).forms[0].handle.unwrap();
            w.click("editor-new-proxy", cx);
            assert_eq!(view.read(cx).forms.len(), 1);
            assert_eq!(view.read(cx).forms[0].handle, Some(child));
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("form-close", cx);
                })
                .unwrap();
            assert!(view.read(cx).forms.is_empty());
            assert!(view.read(cx).editor.is_some());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
