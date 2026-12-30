use crate::ui::selection::SelectionControl;
use crate::ui::unit;
use fileterm_lib::{
    commands,
    services::{
        proxies::SaveProxyInput,
        tunnels::{SaveTunnelInput, StandaloneTunnelConfig},
    },
    storage,
};
use gpui_kit::{
    App, Context, Div, Entity, Window,
    component::{
        ActiveTheme, Disableable, IndexPath, Sizable,
        button::{Button, ButtonVariants},
        input::InputState,
        scroll::ScrollableElement,
        select::{SelectEvent, SelectState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use super::field;
use crate::{
    Workspace, icon, tr,
    ui::select::{Choice, MenuItems},
};

type Text = Entity<InputState>;
type Picker = Entity<SelectState<MenuItems>>;

struct Rule {
    id: String,
    name: Text,
    kind: Picker,
    bind_host: Text,
    bind_port: Text,
    target_host: Text,
    target_port: Text,
    auto: bool,
}

mod locale;
mod saved;
pub(super) use saved::Saved;
struct Route {
    ssh_only: bool,
    zh: bool,
    id: Option<String>,
    tunnel: bool,
    name: Text,
    kind: Picker,
    host: Text,
    port: Text,
    username: Text,
    secret: Text,
    saved: bool,
    clear_secret: bool,
    script_url: Text,
    timeout: Text,
    connection: Picker,
    auto: bool,
    rules: Vec<Rule>,
    bound: Vec<String>,
    error: Option<String>,
    saving: bool,
}

enum Draft {
    Proxy(SaveProxyInput),
    Tunnel(SaveTunnelInput),
}

fn text(source: &Value, key: &str, default: &str, w: &mut Window, cx: &mut Context<Route>) -> Text {
    let value = match &source[key] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => default.to_string(),
    };
    cx.new(|cx| InputState::new(w, cx).default_value(value))
}

fn choices(items: &[(&str, &str)]) -> Vec<Choice> {
    items
        .iter()
        .map(|(id, label)| Choice((*id).into(), (*label).into()))
        .collect()
}

fn picker(items: Vec<Choice>, value: &str, w: &mut Window, cx: &mut Context<Route>) -> Picker {
    let pos = items
        .iter()
        .position(|item| item.0 == value)
        .unwrap_or_default();
    let control =
        cx.new(|cx| SelectState::new(MenuItems::from(items), Some(IndexPath::new(pos)), w, cx));
    cx.subscribe(&control, |_, _, _: &SelectEvent<MenuItems>, cx| cx.notify())
        .detach();
    control
}

fn value(input: &Text, cx: &App) -> String {
    input.read(cx).value().trim().to_string()
}

fn selected<'a>(control: &'a Picker, cx: &'a App) -> &'a str {
    control
        .read(cx)
        .selected_value()
        .map(String::as_str)
        .unwrap_or_default()
}

fn port(text: &str, zh: bool) -> Result<u16, &'static str> {
    text.parse::<u16>().ok().filter(|p| *p > 0).ok_or(tr(
        zh,
        "端口须为 1 到 65535 的整数。",
        "Enter a port from 1 to 65535.",
    ))
}

fn lined() -> Div {
    div()
        .w_full()
        .flex()
        .gap(unit(10.))
        .items_center()
        .flex_shrink_0()
}

fn control(label: &'static str, input: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .flex_col()
        .gap(unit(4.))
        .child(label)
        .child(input)
}

impl Rule {
    fn new(source: &Value, zh: bool, w: &mut Window, cx: &mut Context<Route>) -> Self {
        Self {
            id: source["id"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| storage::new_id("forward")),
            name: text(source, "name", "", w, cx),
            kind: picker(locale::rules(zh), field(source, "kind"), w, cx),
            bind_host: text(source, "bindHost", "127.0.0.1", w, cx),
            bind_port: text(source, "bindPort", "8080", w, cx),
            target_host: text(source, "targetHost", "127.0.0.1", w, cx),
            target_port: text(source, "targetPort", "22", w, cx),
            auto: source["autoStart"].as_bool().unwrap_or(true),
        }
    }

    fn save(&self, zh: bool, cx: &App) -> Result<Value, &'static str> {
        let kind = selected(&self.kind, cx);
        let bind = value(&self.bind_host, cx);
        let target = value(&self.target_host, cx);
        if bind.is_empty() || (kind != "dynamic" && target.is_empty()) {
            return Err(tr(zh, "请填写转发地址。", "Enter a forwarding address."));
        }
        let mut rule = json!({
            "id":self.id,"kind":kind,"name":value(&self.name,cx),
            "bindHost":bind,"bindPort":port(&value(&self.bind_port,cx),zh)?,"autoStart":self.auto
        });
        if kind != "dynamic" {
            rule["targetHost"] = target.into();
            rule["targetPort"] = port(&value(&self.target_port, cx), zh)?.into();
        }
        Ok(rule)
    }
}

impl Route {
    fn new(
        ws: &Workspace,
        tunnel: bool,
        source: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zh = ws.zh;
        let current = field(&source["standalone"], "connectionId");
        let ssh_only = tunnel && source["type"] == "ssh" && source["id"].is_null();
        let kinds = locale::kinds(tunnel, ssh_only, zh);
        let hosts = locale::hosts(ws, current);
        let mut rules = vec![];
        if tunnel {
            rules.extend(
                source["forwards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|f| Rule::new(f, zh, w, cx)),
            );
            if rules.is_empty() {
                rules.push(Rule::new(&Value::Null, zh, w, cx));
            }
        }
        let saved = source["hasPassword"] == true || source["hasToken"] == true;
        let hint = if saved {
            tr(zh, "留空保持不变", "Leave blank to keep existing")
        } else {
            ""
        };
        Self {
            ssh_only,
            zh,
            tunnel,
            id: source["id"].as_str().map(str::to_owned),
            name: text(source, "name", "", w, cx),
            kind: picker(kinds, field(source, "type"), w, cx),
            host: text(source, "host", "127.0.0.1", w, cx),
            port: text(source, "port", "1080", w, cx),
            username: text(source, "username", "", w, cx),
            secret: cx.new(|cx| InputState::new(w, cx).masked(true).placeholder(hint)),
            saved,
            clear_secret: false,
            script_url: text(source, "scriptUrl", "", w, cx),
            timeout: text(source, "timeoutSeconds", "30", w, cx),
            connection: picker(hosts, current, w, cx),
            auto: source["standalone"]["autoStart"] == true,
            rules,
            bound: source["boundConnectionNames"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
            error: None,
            saving: false,
        }
    }

    fn draft(&self, cx: &App) -> Result<Draft, &'static str> {
        let zh = self.zh;
        let name = value(&self.name, cx);
        if name.is_empty() {
            return Err(tr(zh, "请输入名称。", "Enter a name."));
        }
        let kind = selected(&self.kind, cx);
        let id = self.id.clone();
        let secret = value(&self.secret, cx);
        if !self.tunnel {
            let host = value(&self.host, cx);
            if host.is_empty() {
                return Err(tr(zh, "请输入代理地址。", "Enter a proxy address."));
            }
            let username = value(&self.username, cx);
            let password = if self.clear_secret {
                Some(String::new())
            } else {
                (!secret.is_empty()).then_some(secret)
            };
            return Ok(Draft::Proxy(SaveProxyInput {
                id,
                name,
                proxy_type: kind.into(),
                host,
                port: port(&value(&self.port, cx), zh)?,
                username: (!username.is_empty()).then_some(username),
                password,
            }));
        }
        let mut input = SaveTunnelInput {
            id,
            name,
            tunnel_type: kind.into(),
            forwards: None,
            standalone: None,
            script_url: None,
            timeout_seconds: None,
            token: None,
        };
        if kind == "ssh" {
            if self.rules.is_empty() {
                return Err(tr(
                    zh,
                    "请至少添加一条转发规则。",
                    "Add at least one forwarding rule.",
                ));
            }
            let connection = selected(&self.connection, cx);
            input.standalone = Some((!connection.is_empty()).then(|| StandaloneTunnelConfig {
                connection_id: connection.into(),
                auto_start: self.auto,
            }));
            input.forwards = Some(
                self.rules
                    .iter()
                    .map(|r| r.save(zh, cx))
                    .collect::<Result<_, _>>()?,
            );
        } else {
            let timeout = value(&self.timeout, cx)
                .parse::<u64>()
                .ok()
                .filter(|s| (1..=300).contains(s))
                .ok_or(tr(
                    zh,
                    "超时须在 1 到 300 秒之间。",
                    "Use a timeout from 1 to 300 seconds.",
                ))?;
            input.timeout_seconds = Some(timeout);
            input.script_url = Some(value(&self.script_url, cx));
            input.token = if self.clear_secret {
                Some(None)
            } else {
                (!secret.is_empty()).then_some(Some(secret))
            };
        }
        Ok(Draft::Tunnel(input))
    }
}

impl Render for Route {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let palette = *cx.global::<crate::Palette>();
        let p = cx.theme();
        let busy = self.saving;
        let input = |label: &'static str, state: &Text| {
            control(
                label,
                crate::ui::form_input(state, palette, w, cx)
                    .aria_label(label)
                    .disabled(busy),
            )
        };
        let select = |label: &'static str, state: &Picker, disabled: bool| {
            control(
                label,
                crate::ui::select::form_field(state, palette, label, "", busy || disabled),
            )
        };
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .py(unit(6.))
            .pr(unit(6.))
            .child(
                lined()
                    .child(input(tr(zh, "名称", "Name"), &self.name))
                    .child(select(
                        tr(zh, "类型", "Type"),
                        &self.kind,
                        self.tunnel && self.id.is_some(),
                    )),
            );
        if self.tunnel && selected(&self.kind, cx) == "ssh" {
            body = body.child(
                lined()
                    .child(select(
                        tr(zh, "独立隧道连接", "Standalone connection"),
                        &self.connection,
                        false,
                    ))
                    .when(!selected(&self.connection, cx).is_empty(), |d| {
                        d.child(
                            SelectionControl::new("route-standalone-auto")
                                .label(tr(zh, "随应用启动", "Start with app"))
                                .checked(self.auto)
                                .disabled(busy)
                                .on_change(cx.listener(|form, checked: &bool, _, cx| {
                                    form.auto = *checked;
                                    cx.notify();
                                })),
                        )
                    }),
            );
            for (i, r) in self.rules.iter().enumerate() {
                let item = div()
                    .flex()
                    .flex_col()
                    .gap(unit(8.))
                    .p(unit(10.))
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.sidebar)
                    .flex_shrink_0()
                    .child(
                        lined()
                            .child(input(tr(zh, "规则名称", "Rule name"), &r.name))
                            .child(select(tr(zh, "转发类型", "Forwarding"), &r.kind, false)),
                    )
                    .child(
                        lined()
                            .child(input(tr(zh, "监听地址", "Bind address"), &r.bind_host))
                            .child(input(tr(zh, "监听端口", "Bind port"), &r.bind_port)),
                    )
                    .when(selected(&r.kind, cx) != "dynamic", |d| {
                        d.child(
                            lined()
                                .child(input(tr(zh, "目标地址", "Destination"), &r.target_host))
                                .child(input(tr(zh, "目标端口", "Target port"), &r.target_port)),
                        )
                    })
                    .child(
                        lined()
                            .justify_between()
                            .child(
                                SelectionControl::new(format!("auto-{}", r.id))
                                    .label(tr(zh, "连接时自动启动", "Start on connect"))
                                    .checked(r.auto)
                                    .disabled(busy)
                                    .on_change(cx.listener(move |form, checked: &bool, _, cx| {
                                        form.rules[i].auto = *checked;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(format!("remove-{}", r.id))
                                    .ghost()
                                    .small()
                                    .accessibility_label(tr(zh, "移除规则", "Remove rule"))
                                    .child(icon("app-trash", 14., p.danger))
                                    .disabled(busy)
                                    .on_click(cx.listener(move |form, _, _, cx| {
                                        form.rules.remove(i);
                                        cx.notify();
                                    })),
                            ),
                    );
                body = body.child(item);
            }
            body = body.child(
                Button::new("forward-rule")
                    .label(tr(zh, "添加规则", "Add rule"))
                    .disabled(busy)
                    .on_click(cx.listener(|route, _, w, cx| {
                        route.rules.push(Rule::new(&Value::Null, route.zh, w, cx));
                        cx.notify();
                    })),
            );
        } else {
            let secret_label = if self.tunnel {
                "Token"
            } else {
                tr(zh, "密码", "Password")
            };
            if self.tunnel {
                body = body
                    .child(lined().child(input(tr(zh, "脚本 URL", "Script URL"), &self.script_url)))
                    .child(lined().child(input(
                        tr(zh, "超时（秒）", "Timeout (seconds)"),
                        &self.timeout,
                    )));
            } else {
                body = body
                    .child(
                        lined()
                            .child(input(tr(zh, "代理地址", "Proxy host"), &self.host))
                            .child(input(tr(zh, "端口", "Port"), &self.port)),
                    )
                    .child(lined().child(input(tr(zh, "用户名", "Username"), &self.username)));
            }
            body = body.child(
                lined().child(control(
                    secret_label,
                    crate::ui::form_input(&self.secret, palette, w, cx)
                        .aria_label(secret_label)
                        .disabled(busy || self.clear_secret),
                )),
            );
            if self.saved {
                body = body.child(
                    SelectionControl::new("route-clear-secret")
                        .checked(self.clear_secret)
                        .label(tr(zh, "清除已保存的凭据", "Clear saved credential"))
                        .disabled(busy)
                        .on_change(cx.listener(|route, checked: &bool, _, cx| {
                            route.clear_secret = *checked;
                            cx.notify();
                        })),
                );
            }
        }
        if !self.bound.is_empty() {
            body = body.child(div().text_color(p.muted_foreground).child(format!(
                "{}   {}",
                tr(zh, "绑定连接", "Connections"),
                self.bound.join(", ")
            )));
        }
        div()
            .flex()
            .flex_col()
            .text_size(crate::ui::text(13.))
            .gap(unit(8.))
            .child(body.max_h(unit(410.)).overflow_y_scrollbar())
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_color(p.danger).child(e))
            })
            .when(busy, |d| d.child(tr(zh, "保存中…", "Saving…")))
    }
}

impl Workspace {
    pub(super) fn edit_route(
        &mut self,
        tunnel: bool,
        source: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_route(tunnel, source, None, w, cx);
    }

    pub(crate) fn create_editor_route(
        &mut self,
        tunnel: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(revision) = self
            .editor
            .as_ref()
            .and_then(|editor| editor.network_revision())
        else {
            return;
        };
        if self
            .editor_window
            .is_some_and(|child| child != w.window_handle())
        {
            return;
        }
        let source = if tunnel {
            json!({"type":"ssh"})
        } else {
            Value::Null
        };
        self.open_route(tunnel, &source, Some(revision.to_owned()), w, cx);
    }

    fn open_route(
        &mut self,
        tunnel: bool,
        source: &Value,
        editor_revision: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked {
            return;
        }
        use crate::form_window::FormTitle::Localized;
        let title = match (tunnel, source["id"].is_string()) {
            (true, true) => Localized("编辑隧道", "Edit tunnel"),
            (true, false) => Localized("新建隧道", "New tunnel"),
            (false, true) => Localized("编辑代理", "Edit proxy"),
            (false, false) => Localized("新建代理", "New proxy"),
        };
        let kind = if tunnel { "tunnel-form" } else { "proxy-form" };
        let target = source["id"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| editor_revision.clone());
        let source = source.clone();
        let owner = cx.weak_entity();
        self.open_form(
            kind,
            target,
            title,
            w,
            cx,
            Box::new(move |ws, w, cx| {
                let form = cx.new(|cx| {
                    if let Some(owner) = owner.upgrade() {
                        cx.observe_in(&owner, w, |route: &mut Route, owner, w, cx| {
                            let (zh, hosts) = {
                                let ws = owner.read(cx);
                                if ws.zh == route.zh || ws.store.locked {
                                    return;
                                }
                                (ws.zh, locale::hosts(ws, selected(&route.connection, cx)))
                            };
                            route.refresh_locale(zh, hosts, w, cx);
                        })
                        .detach();
                    }
                    Route::new(ws, tunnel, &source, w, cx)
                });
                let busy = form.clone();
                crate::form_window::Content::Form {
                    footer: None,
                    body: form.clone().into(),
                    busy: Box::new(move |cx| busy.read(cx).saving),
                    save: std::rc::Rc::new(move |ws, w, cx| {
                        if ws.store.locked || form.read(cx).saving {
                            return;
                        }
                        let draft = match form.read(cx).draft(cx) {
                            Ok(d) => d,
                            Err(msg) => {
                                form.update(cx, |form, cx| {
                                    form.error = Some(msg.into());
                                    cx.notify();
                                });
                                return;
                            }
                        };
                        form.update(cx, |form, cx| {
                            form.saving = true;
                            form.error = None;
                            cx.notify();
                        });
                        let form = form.downgrade();

                        let app = ws.store.app.clone();
                        let job = ws.store.runtime.spawn(async move {
                            match draft {
                                Draft::Proxy(data) => {
                                    commands::app_save_proxy_profile(app, data).await
                                }
                                Draft::Tunnel(data) => {
                                    commands::app_save_tunnel_profile(app, data).await
                                }
                            }
                        });
                        let editor_revision = editor_revision.clone();
                        cx.spawn_in(w, async move |view, cx| {
                            let result = job
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r.map_err(|e| e.to_string()));
                            let _ = view.update_in(cx, |ws, w, cx| {
                                let _ = form.update(cx, |form, cx| {
                                    form.saving = false;
                                    cx.notify();
                                });
                                match result {
                                    Ok(saved) => ws.finish_route_save(
                                        Saved {
                                            tunnel,
                                            id: field(&saved, "id").to_owned(),
                                            editor_revision,
                                        },
                                        w,
                                        cx,
                                    ),
                                    Err(e) => {
                                        let _ = form.update(cx, |form, cx| {
                                            form.error = Some(e);
                                            cx.notify();
                                        });
                                    }
                                }
                            });
                        })
                        .detach();
                    }),
                }
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Page;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn edits_keep_secrets_and_existing_forward_ids(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let proxy = json!({
                "id":"p","name":"Demo","type":"socks5",
                "host":"localhost","port":1080,"hasPassword":true
            });
            let form = workspace.update(cx, |ws, cx| {
                cx.new(|cx| Route::new(ws, false, &proxy, w, cx))
            });
            let Draft::Proxy(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("proxy expected");
            };
            assert_eq!(saved.password, None);
            assert_eq!(saved.port, 1080);
            let http = json!({
                "id":"h","name":"Demo","type":"http",
                "scriptUrl":"https://example.test","hasToken":true
            });
            let form =
                workspace.update(cx, |ws, cx| cx.new(|cx| Route::new(ws, true, &http, w, cx)));
            let Draft::Tunnel(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("tunnel expected");
            };
            assert!(saved.token.is_none());
            form.update(cx, |form, _| form.clear_secret = true);
            let Draft::Tunnel(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("tunnel expected");
            };
            assert_eq!(saved.token, Some(None));
            let ssh = json!({"id":"s","name":"SSH","type":"ssh",
            "standalone":{"connectionId":"missing","autoStart":false},
            "forwards":[
                {
                    "id":"a","kind":"local","bindHost":"127.0.0.1","bindPort":8012,
                    "targetHost":"localhost","targetPort":80,"autoStart":false
                },
                {
                    "id":"b","kind":"dynamic","bindHost":"127.0.0.1",
                    "bindPort":8000,"autoStart":true
                }
            ]});
            let form =
                workspace.update(cx, |ws, cx| cx.new(|cx| Route::new(ws, true, &ssh, w, cx)));
            let Draft::Tunnel(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("tunnel expected");
            };
            let rules = saved.forwards.unwrap();
            let mut hosts = locale::hosts(workspace.read(cx), "missing");
            hosts[0].1 = "On connection".into();
            form.update(cx, |route, cx| {
                route
                    .name
                    .update(cx, |input, cx| input.set_value("未保存", w, cx));
                route.refresh_locale(false, hosts, w, cx);
                assert_eq!(selected(&route.kind, cx), "ssh");
                assert_eq!(selected(&route.connection, cx), "missing");
                assert_eq!(selected(&route.rules[1].kind, cx), "dynamic");
                assert_eq!(value(&route.name, cx), "未保存");
                let Draft::Tunnel(after) = route.draft(cx).unwrap() else {
                    panic!("expected tunnel")
                };
                assert_eq!(after.forwards.unwrap(), rules);
            });
            assert_eq!(saved.standalone.flatten().unwrap().connection_id, "missing");
            assert_eq!(rules.len(), 2);
            assert_eq!(rules[0]["id"], "a");
            assert_eq!(rules[0]["autoStart"], false);
            assert_eq!(rules[1]["id"], "b");
            assert!(rules[1].get("targetHost").is_none());
            workspace.update(cx, |ws, cx| {
                ws.page = Page::Proxies;
                cx.notify();
            });
            w.render_frame(cx);
            w.click("manager-actions", cx);
            w.click("新建隧道", cx);
            w.render_frame(cx);
            assert_eq!(workspace.read(cx).forms[0].kind, "tunnel-form");
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let child = workspace.read(cx).forms[0].handle.unwrap();
            child.update(cx, |_, w, cx| w.render_frame(cx)).unwrap();
            workspace.update(cx, |ws, cx| {
                ws.zh = false;
                cx.notify();
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let child = workspace.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.click("form-cancel", cx);
                })
                .unwrap();
            assert!(workspace.read(cx).forms.is_empty());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_wrapped_and_invalid_ports() {
        for bad in ["-1", "65536", "0", "1.5", ""] {
            assert!(port(bad, false).is_err());
        }
        assert_eq!(port("65535", true), Ok(65535));
    }
}
