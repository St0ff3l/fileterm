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
        Disableable, Sizable,
        button::ButtonVariants,
        input::InputState,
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
    section: usize,
    probe: Option<String>,
    probe_target: Text,
    ssh_only: bool,
    zh: bool,
    id: Option<String>,
    expected_updated_at: Option<u64>,
    tunnel: bool,
    name: Text,
    kind: Picker,
    host: Text,
    port: Text,
    username: Text,
    secret: Text,
    saved: bool,
    saved_proxy_identity: Option<(String, String, u16, String)>,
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
        cx.new(|cx| SelectState::new(MenuItems::from(items), Some(MenuItems::index(pos)), w, cx));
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
            name: cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(field(source, "name").to_owned())
                    .placeholder(tr(zh, "规则名称", "Rule name"))
            }),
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
        let saved_proxy_identity = (!tunnel && source["hasPassword"] == true)
            .then(|| {
                Some((
                    field(source, "type").to_owned(),
                    field(source, "host").to_owned(),
                    u16::try_from(source["port"].as_u64()?).ok()?,
                    field(source, "username").to_owned(),
                ))
            })
            .flatten();
        let name = text(source, "name", "", w, cx);
        let username = text(source, "username", "", w, cx);
        let optional = tr(
            zh,
            "可选，留空表示无认证",
            "Optional, leave empty for no authentication",
        );
        name.update(cx, |s, cx| {
            s.set_placeholder(
                if tunnel {
                    tr(
                        zh,
                        "例如：生产环境 SSH 转发",
                        "e.g. Production SSH forwarding",
                    )
                } else {
                    tr(zh, "如：本地 Clash、开发跳板代理", "e.g. Development proxy")
                },
                w,
                cx,
            )
        });
        username.update(cx, |s, cx| s.set_placeholder(optional, w, cx));
        let hint = if saved {
            tr(zh, "留空保持不变", "Leave blank to keep existing")
        } else if !tunnel {
            optional
        } else {
            ""
        };
        let connection = picker(hosts, current, w, cx);
        cx.subscribe(
            &connection,
            |form, _, event: &SelectEvent<MenuItems>, cx| {
                if let SelectEvent::Confirm(value) = event
                    && value.as_ref().is_none_or(|id| id.is_empty())
                {
                    form.auto = false;
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            section: 0,
            probe: None,
            probe_target: cx.new(|cx| {
                InputState::new(w, cx).placeholder(tr(
                    zh,
                    "目标主机与端口（例如 example.com:443）",
                    "Target host and port (e.g. example.com:443)",
                ))
            }),
            ssh_only,
            zh,
            tunnel,
            id: source["id"].as_str().map(str::to_owned),
            expected_updated_at: source["updatedAt"].as_u64(),
            name,
            kind: picker(kinds, field(source, "type"), w, cx),
            host: text(source, "host", "127.0.0.1", w, cx),
            port: text(source, "port", "1080", w, cx),
            username,
            secret: cx.new(|cx| InputState::new(w, cx).masked(true).placeholder(hint)),
            saved,
            saved_proxy_identity,
            clear_secret: false,
            script_url: text(source, "scriptUrl", "", w, cx),
            timeout: text(source, "timeoutSeconds", "30", w, cx),
            connection,
            auto: !current.is_empty() && source["standalone"]["autoStart"] == true,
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

    fn probe_input(
        &self,
        cx: &App,
    ) -> Result<fileterm_lib::services::proxies::TestProxyInput, &'static str> {
        let host = value(&self.host, cx);
        if host.is_empty() {
            return Err(tr(self.zh, "请输入代理地址。", "Enter a proxy address."));
        }
        let username = value(&self.username, cx);
        let password = self.secret.read(cx).value().to_string();
        let target = value(&self.probe_target, cx);
        let kind = selected(&self.kind, cx);
        let port = port(&value(&self.port, cx), self.zh)?;
        let use_saved = self.id.is_some()
            && !self.clear_secret
            && password.is_empty()
            && self.saved_proxy_identity.as_ref().is_some_and(|identity| {
                identity.0 == kind
                    && identity.1 == host
                    && identity.2 == port
                    && identity.3 == username
            });
        Ok(fileterm_lib::services::proxies::TestProxyInput {
            id: use_saved.then(|| self.id.clone()).flatten(),
            proxy_type: Some(kind.into()),
            host: Some(host),
            port: Some(port),
            username: (use_saved || !username.is_empty()).then_some(username),
            password: (!password.is_empty()).then_some(password),
            target: (!target.is_empty()).then_some(target),
        })
    }

    fn draft(&self, cx: &App) -> Result<Draft, &'static str> {
        let zh = self.zh;
        let name = value(&self.name, cx);
        if name.is_empty() {
            return Err(tr(zh, "请输入名称。", "Enter a name."));
        }
        let kind = selected(&self.kind, cx);
        let id = self.id.clone();
        if id.is_some() && self.expected_updated_at.is_none() {
            return Err(tr(
                zh,
                "配置版本缺失，请重新打开后再保存。",
                "Configuration version is missing. Reopen it before saving.",
            ));
        }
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
                expected_updated_at: self.expected_updated_at,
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
            expected_updated_at: self.expected_updated_at,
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

mod view;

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

    pub(crate) fn open_route(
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
            (true, false) if source["type"] != "ssh" => Localized("新建隧道", "New tunnel"),
            (true, false) => Localized("新建 SSH 隧道", "New SSH tunnel"),
            (false, true) => Localized("编辑代理", "Edit proxy"),
            (false, false) => Localized("新建代理配置", "New proxy profile"),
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
                    footer: (!tunnel).then(|| view::test_button(form.clone(), owner.clone())),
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

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders the proxy test target with Metal"]
    fn proxy_target_region_preview() {
        use crate::visual::region_previews::{capture, render_regions};
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.update_window(main, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    ws.edit_route(false, &json!({"type":"socks5"}), w, cx)
                });
            })
            .unwrap();
            app.run_until_parked();
            let child = app.update(|cx| {
                view.read(cx)
                    .forms
                    .iter()
                    .find(|form| form.kind == "proxy-form")
                    .unwrap()
                    .handle
                    .unwrap()
            });
            app.simulate_window_scale_factor_change(child, 1.25);
            app.update_window(child, |_, w, cx| {
                w.render_frame(cx);
                w.click(("route-page", 2usize), cx);
                w.render_frame(cx);
                assert!(w.find("proxy-test-target").bounds().size.width > gpui_kit::px(300.));
                w.click("proxy-test-target", cx);
                w.input("example.test:443", cx);
                capture(dir, "proxy-test-target", w, cx);
            })
            .unwrap();
        }));
    }

    #[gpui_kit::test]
    fn proxy_probe_passes_target_and_current_credentials(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let proxy = json!({"name":"Demo","type":"socks5","host":"proxy.test","port":1080,"username":"user"});
            let form = workspace.update(cx, |ws, cx| cx.new(|cx| Route::new(ws, false, &proxy, w, cx)));
            form.update(cx, |route, cx| {
                route.probe_target.update(cx, |input, cx| input.set_value(" [::1]:443 ", w, cx));
                route.secret.update(cx, |input, cx| input.set_value(" pass ", w, cx));
            });
            let input = form.read(cx).probe_input(cx).unwrap();
            assert_eq!(input.target.as_deref(), Some("[::1]:443"));
            assert_eq!(input.username.as_deref(), Some("user"));
            assert_eq!(input.password.as_deref(), Some(" pass "));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn saved_proxy_probe_reuses_secret_only_for_the_original_endpoint(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let proxy = json!({"id":"p","name":"Demo","type":"socks5","host":"proxy.test","port":1080,"username":"user","hasPassword":true});
            let form = workspace.update(cx, |ws, cx| cx.new(|cx| Route::new(ws, false, &proxy, w, cx)));
            let input = form.read(cx).probe_input(cx).unwrap();
            assert_eq!(input.id.as_deref(), Some("p"));
            form.update(cx, |route, cx| route.host.update(cx, |input, cx| input.set_value("other.test", w, cx)));
            assert!(form.read(cx).probe_input(cx).unwrap().id.is_none());
            form.update(cx, |route, cx| {
                route.host.update(cx, |input, cx| input.set_value("proxy.test", w, cx));
                route.secret.update(cx, |input, cx| input.set_value("replacement", w, cx));
            });
            assert!(form.read(cx).probe_input(cx).unwrap().id.is_none());
            form.update(cx, |route, cx| {
                route.secret.update(cx, |input, cx| input.set_value("", w, cx));
                route.clear_secret = true;
            });
            assert!(form.read(cx).probe_input(cx).unwrap().id.is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn edits_keep_secrets_and_existing_forward_ids(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let proxy = json!({
                "id":"p","updatedAt":42,"name":"Demo","type":"socks5",
                "host":"localhost","port":1080,"hasPassword":true
            });
            let form = workspace.update(cx, |ws, cx| {
                cx.new(|cx| Route::new(ws, false, &proxy, w, cx))
            });
            let Draft::Proxy(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("proxy expected");
            };
            assert_eq!(saved.expected_updated_at, Some(42));
            assert_eq!(saved.password, None);
            assert_eq!(saved.port, 1080);
            let http = json!({
                "id":"h","updatedAt":42,"name":"Demo","type":"http",
                "scriptUrl":"https://example.test","hasToken":true
            });
            let form =
                workspace.update(cx, |ws, cx| cx.new(|cx| Route::new(ws, true, &http, w, cx)));
            let Draft::Tunnel(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("tunnel expected");
            };
            assert_eq!(saved.expected_updated_at, Some(42));
            assert!(saved.token.is_none());
            form.update(cx, |form, _| form.clear_secret = true);
            let Draft::Tunnel(saved) = form.read(cx).draft(cx).unwrap() else {
                panic!("tunnel expected");
            };
            assert_eq!(saved.token, Some(None));
            let ssh = json!({"id":"s","updatedAt":42,"name":"SSH","type":"ssh",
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
