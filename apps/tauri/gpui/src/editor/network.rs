use super::{
    Choice, Editor,
    fields::{Form, group, row},
};
use crate::ui::unit;
use crate::{Workspace, icon, store::normalize_host, tr};
use fileterm_lib::{services, storage};
use gpui_kit::{
    Context, Div, FontWeight,
    component::{
        Disableable, Sizable,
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

fn candidates(rule: &Value) -> Vec<Value> {
    match rule["mode"].as_str() {
        Some("auto") => rule["routes"].as_array().cloned().unwrap_or_default(),
        Some("preferred") => std::iter::once(rule["primary"].clone())
            .chain(rule["fallback"].as_array().into_iter().flatten().cloned())
            .collect(),
        Some("fixed") => vec![rule["route"].clone()],
        _ => vec![],
    }
}

fn route_rule(mode: &str, paths: &[Value]) -> Value {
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

const ROUTE_SLOTS: [&str; 4] = ["route0", "route1", "route2", "route3"];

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
            "proxyMode" => {
                let source = value.as_str().unwrap_or("none");
                let id = source.strip_prefix("saved:");
                self.form["proxyProfileId"] = id.into();
                self.form["proxy"] = if source == "custom" {
                    json!({"type":"socks5", "host":"", "port":1080, "username":""})
                } else {
                    json!({"type":"none"})
                };
                self.form["proxyPassword"] = Value::Null;
            }
            "appendJump" if value.as_str().is_some_and(|id| !id.is_empty()) => {
                let mut selected = jumps(&self.form);
                if let Some(slot) = selected.iter_mut().find(|item| item.as_str() == Some("")) {
                    *slot = value.clone();
                } else if selected.len() < 8 {
                    selected.push(value.clone());
                }
                self.replace_hops(selected);
            }
            "routeMode" if self.editing_id().is_none() => {
                let mut paths = candidates(&self.form["sshRouteRule"]);
                if paths.is_empty() {
                    paths.push(json!({"type":"direct"}));
                }
                self.form["sshRouteRule"] = route_rule(value.as_str().unwrap_or_default(), &paths);
            }
            _ if ROUTE_SLOTS.contains(&key) => {
                let rule = &self.form["sshRouteRule"];
                let mut paths = candidates(rule);
                let index = ROUTE_SLOTS.iter().position(|slot| *slot == key).unwrap();
                let next = match value.as_str() {
                    Some("direct") => json!({"type":"direct"}),
                    Some(id) if id.starts_with("interface:") => {
                        let Some(adapter) = self.interfaces.candidate(&self.form, &id[10..]) else {
                            return true;
                        };
                        adapter
                    }
                    Some(id) if id.starts_with("proxy:") => {
                        json!({"type":"proxy","proxyId":&id[6..]})
                    }
                    _ => return true,
                };
                if index < paths.len() {
                    paths[index] = next;
                } else if index == paths.len() {
                    paths.push(next);
                }
                self.form["sshRouteRule"] =
                    route_rule(rule["mode"].as_str().unwrap_or_default(), &paths);
            }
            _ => return false,
        }
        self.revision = fileterm_lib::storage::new_id("draft");
        true
    }

    fn replace_hops(&mut self, hops: Vec<Value>) {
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
    fn network_group(&self, title: &'static str) -> Div {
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

    fn network_action(&self, key: &'static str, title: &'static str, refresh: bool) -> Button {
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
                14.,
                p.text,
            ))
            .child(
                div()
                    .truncate()
                    .text_size(crate::ui::text(if refresh { 12.5 } else { 13. }))
                    .font_weight(if refresh {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .child(title),
            )
            .accessibility_label(title)
            .disabled(self.editor.testing)
    }

    fn saved_setting(&mut self, tunnel: bool, options: Vec<Choice>) -> Div {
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

    fn routing_modes(&self, jump: bool, blocked: bool) -> Div {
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
            disabled: [self.editor.testing, self.editor.testing || blocked],
        };
        let title = tr(zh, "路由", "Route");
        self.setting(title).child(control.control(
            title,
            options.map(|(_, id, _)| id),
            if zh { 178. } else { 218. },
            self.cx,
            move |view, i, cx| {
                if let Some(editor) = &mut view.editor {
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

    fn route_policy(&mut self) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let form = &self.editor.form;
        let manual = proxy_mode(form) != "none" || !form["sshNetworkInterface"].is_null();
        let rule = &form["sshRouteRule"];
        let mode = rule["mode"].as_str().unwrap_or("inherit");
        let mut options = vec![
            Choice(
                "inherit".into(),
                if manual {
                    tr(
                        zh,
                        "不单独设置（使用连接代理或网卡）",
                        "No custom rule (use connection proxy or adapter)",
                    )
                } else {
                    tr(
                        zh,
                        "不单独设置（系统直连）",
                        "No custom rule (system direct)",
                    )
                }
                .into(),
            ),
            Choice("auto".into(), tr(zh, "自动择优", "Automatic").into()),
            Choice(
                "preferred".into(),
                tr(zh, "首选线路", "Preferred route").into(),
            ),
            Choice("fixed".into(), tr(zh, "固定线路", "Fixed route").into()),
        ];
        options.sort_by_key(|item| item.0 != mode);
        let heading = row()
            .gap(unit(12.))
            .child(
                self.hint(tr(
                    zh,
                    "线路随连接一起保存，可在「SSH 选路与故障切换」中统一管理。",
                    "This route saves with the connection and appears in SSH Routing and Failover.",
                ))
                .text_color(p.faint)
                .line_height(crate::ui::text(17.4))
                .flex_1(),
            )
            .when(cfg!(windows), |d| {
                d.child(
                    self.network_action(
                        "editor-route-refresh",
                        tr(zh, "刷新列表", "Refresh list"),
                        true,
                    )
                    .on_click(self.cx.listener(|view, _, _, cx| {
                        view.refresh_editor_routes(None, cx);
                        view.refresh_interfaces(cx);
                    })),
                )
            });
        let mut body = self
            .network_group(tr(zh, "SSH 连接出口", "SSH connection route"))
            .child(heading)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(15.6))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child(tr(zh, "线路策略", "Route policy")),
                    )
                    .child(self.choices("routeMode", "", options)),
            );
        let paths = candidates(rule);
        if paths.is_empty() {
            return body;
        }
        for (i, key) in ROUTE_SLOTS.iter().enumerate() {
            if i > paths.len() || (mode == "fixed" && i > 0) {
                break;
            }
            let current = paths.get(i);
            let mut items = vec![];
            if current.is_none() {
                items.push(Choice(
                    String::new(),
                    tr(zh, "添加候选线路", "Add candidate").into(),
                ));
            }
            if !paths
                .iter()
                .any(|path| path["type"] == "direct" && Some(path) != current)
            {
                items.push(Choice(
                    "direct".into(),
                    tr(zh, "系统直连", "System direct").into(),
                ));
            }
            for proxy in &self.editor.proxies {
                let Some(id) = proxy["id"].as_str() else {
                    continue;
                };
                if paths
                    .iter()
                    .any(|path| path["proxyId"] == id && Some(path) != current)
                {
                    continue;
                }
                items.push(Choice(
                    format!("proxy:{id}"),
                    proxy["name"].as_str().unwrap_or_default().into(),
                ));
            }
            items.extend(self.editor.interfaces.choices(form, &paths, current));
            if let Some(current) = current {
                let selected = current["proxyId"]
                    .as_str()
                    .map(|id| format!("proxy:{id}"))
                    .or_else(|| {
                        current["adapterId"]
                            .as_str()
                            .map(|id| format!("interface:{id}"))
                    })
                    .unwrap_or_else(|| "direct".into());
                if !items.iter().any(|item| item.0 == selected) {
                    items.push(Choice(
                        selected.clone(),
                        tr(zh, "线路已不存在", "Missing route").into(),
                    ));
                }
                items.sort_by_key(|item| item.0 != selected);
            } else if items.len() == 1 {
                break;
            }
            body = body.child(
                row()
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .text_color(p.muted)
                            .child((i + 1).to_string()),
                    )
                    .child(self.choices(key, "", items).flex_1())
                    .when(current.is_some() && paths.len() > 1, |d| {
                        d.child(
                            Button::new(format!("editor-route-remove-{i}"))
                                .small()
                                .ghost()
                                .label(tr(zh, "移除", "Remove"))
                                .disabled(self.editor.testing)
                                .on_click(self.cx.listener(move |view, _, _, cx| {
                                    if let Some(editor) = &mut view.editor {
                                        let rule = &editor.form["sshRouteRule"];
                                        let mut paths = candidates(rule);
                                        if i < paths.len() {
                                            paths.remove(i);
                                            editor.form["sshRouteRule"] = route_rule(
                                                rule["mode"].as_str().unwrap_or_default(),
                                                &paths,
                                            );
                                            editor.revision = storage::new_id("draft");
                                            cx.notify();
                                        }
                                    }
                                })),
                        )
                    }),
            );
        }
        body
    }

    fn proxy(&mut self, route: bool) -> Div {
        let zh = self.zh;
        let mut options = vec![Choice(
            "none".into(),
            if route {
                tr(zh, "不指定代理", "No explicit proxy")
            } else {
                tr(zh, "不使用代理", "No proxy")
            }
            .into(),
        )];
        options.extend(self.editor.proxies.iter().filter_map(|p| {
            Some(Choice(
                format!("saved:{}", p["id"].as_str()?),
                p["name"].as_str()?.into(),
            ))
        }));
        options.push(Choice(
            "custom".into(),
            tr(zh, "自定义代理", "Custom proxy").into(),
        ));
        let body = self
            .network_group(tr(zh, "代理服务器", "Proxy Server"))
            .child(self.saved_setting(false, options));
        if proxy_mode(&self.editor.form) != "custom" {
            return body;
        }
        body.child(self.select(
            "proxyType",
            tr(zh, "代理类型", "Protocol"),
            &[("socks5", "SOCKS5"), ("http", "HTTP")],
        ))
        .child(self.input("proxyHost", tr(zh, "代理主机", "Proxy host"), ""))
        .child(self.input("proxyPort", tr(zh, "代理端口", "Proxy port"), ""))
        .child(self.input("proxyUsername", tr(zh, "用户名", "Username"), ""))
        .child(self.input(
            "proxyPassword",
            tr(zh, "代理密码", "Password"),
            tr(zh, "留空保留", "Keep if blank"),
        ))
    }

    pub(super) fn network(&mut self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mut body = div().flex().flex_col().gap(unit(14.))
            .child(row().w_auto().ml(unit(-2.)).mr(unit(2.)).gap(unit(10.))
                .px(unit(13.)).py(unit(9.)).rounded(unit(6.))
                .bg(p.panel.blend(p.cyan.opacity(0.07)))
                .border_1().border_color(p.border.blend(p.cyan.opacity(0.22)))
                .child(icon("app-info", 14., p.cyan))
                .child(self.hint(tr(zh,
                    "代理和隧道请前往首页左侧边栏的「代理与隧道」中配置；此处仅选择已保存的配置。",
                    "Configure proxies and tunnels from “Proxies & Tunnels” in the home sidebar. Select saved profiles here."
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
        if desktop && proxy_mode(form) == "none" {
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
        let custom_route = !form["sshRouteRule"].is_null();
        let route = ssh
            && selected.is_empty()
            && form["authType"] != "sshConfig"
            && self.editor.editing_id().is_none();
        if ssh {
            body = body.child(self.jump_hosts(&hosts, &selected));
            body = body.children(self.outbound_interface());
        }
        if route {
            body = body.child(self.route_policy());
        }
        if selected.is_empty() && !through_ssh && !custom_route {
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
                    .children(self.forward_rules()),
            );
        }
        body
    }

    fn jump_hosts(&mut self, hosts: &[&Value], selected: &[Value]) -> Div {
        let zh = self.zh;
        let form = &self.editor.form;
        let blocked = selected.is_empty()
            && (proxy_mode(form) != "none"
                || !form["sshNetworkInterface"].is_null()
                || !form["sshRouteRule"].is_null());
        let mut body = self
            .network_group(tr(zh, "网络路由", "Network routing"))
            .child(self.routing_modes(!selected.is_empty(), blocked));
        if blocked {
            return body.child(self.hint(tr(
                zh,
                "选择跳板机前请先取消当前代理、网络接口绑定或线路策略。",
                "Remove the proxy, interface binding or route policy before selecting a jump host.",
            )));
        }
        if selected.is_empty() {
            return body;
        }
        for (i, id) in selected.iter().enumerate() {
            if id == "" {
                continue;
            }
            let name = hosts
                .iter()
                .find(|host| host["id"] == *id)
                .and_then(|host| host["name"].as_str())
                .unwrap_or_else(|| tr(zh, "连接已不存在", "Missing host"));
            let mut line = row().child(div().flex_1().child(format!("{} · {name}", i + 1)));
            for (action, label, disabled) in [
                ("up", tr(zh, "上移", "Up"), i == 0),
                ("down", tr(zh, "下移", "Down"), i + 1 == selected.len()),
                ("remove", tr(zh, "移除", "Remove"), false),
            ] {
                line = line.child(
                    Button::new(format!("jump-{action}-{i}"))
                        .small()
                        .ghost()
                        .label(label)
                        .disabled(disabled || self.editor.testing)
                        .on_click(self.cx.listener(move |view, _, _, cx| {
                            let Some(editor) = view.editor.as_mut() else {
                                return;
                            };
                            let mut ids = jumps(&editor.form);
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
                            editor.replace_hops(ids);
                            cx.notify();
                        })),
                );
            }
            body = body.child(line);
        }
        if selected.len() < 8 && (form["jumpProfileId"].is_null() || selected.is_empty()) {
            let mut options = vec![Choice(
                String::new(),
                tr(zh, "选择要添加的跳板机", "Add a jump host").into(),
            )];
            options.extend(
                hosts
                    .iter()
                    .filter(|host| {
                        !selected.contains(&host["id"])
                            && jumps(host).is_empty()
                            && host["sshNetworkInterface"].is_null()
                            && (selected.first().is_none_or(|id| id == "")
                                || proxy_mode(host) == "none")
                    })
                    .filter_map(|host| {
                        Some(Choice(
                            host["id"].as_str()?.into(),
                            host["name"].as_str()?.into(),
                        ))
                    }),
            );
            if options.len() > 1 {
                body =
                    body.child(self.choices("appendJump", tr(zh, "跳板机", "Jump host"), options));
            } else if selected.first().is_some_and(|id| id == "") {
                body = body.child(self.hint(tr(zh, "没有可用的跳板机。请先创建另一个连接，然后再来这里设置。", "No jump host is available. Create another connection, then configure it here.")).text_color(self.palette.warning));
            }
        }
        body.child(
            div()
                .text_size(crate::ui::text(12.))
                .text_color(self.palette.muted)
                .child(tr(
                    zh,
                    "按访问顺序选择已保存的 SSH 连接，最多 8 跳。",
                    "Choose saved SSH connections in route order, up to 8 hops.",
                )),
        )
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
            view.update(cx, |ws, cx| ws.edit_profile(None, false, w, cx));
            w.render_frame(cx);
            w.click("editor-section-network", cx);
            w.click("editor-route-jump", cx);
            assert!(w.try_find("editor-new-proxy").is_none());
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
