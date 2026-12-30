//! The library owns the route window. Bind its existing entry point to the
//! editor draft that opened it, and only show public metadata in the card.
use super::{
    Choice, Editor,
    fields::{Form, row},
    network::proxy_mode,
};
use crate::ui::PanelButton as _;
use crate::{
    Workspace, tr,
    ui::{text, unit},
};
use gpui_kit::{
    Context, Div, Global, TestSupportExt, Window,
    component::{Disableable, Sizable, button::ButtonVariants},
    div,
    prelude::*,
};
use serde_json::{Value, json};

type OpenRoute =
    fn(&mut Workspace, bool, &Value, Option<String>, &mut Window, &mut Context<Workspace>);
pub(crate) struct EditSavedRoute(pub OpenRoute);
impl Global for EditSavedRoute {}

impl Editor {
    fn linked_route(&self, tunnel: bool) -> Option<&Value> {
        let (items, key) = if tunnel {
            (&self.tunnels, "tunnelProfileId")
        } else {
            (&self.proxies, "proxyProfileId")
        };
        let id = self.form[key].as_str().filter(|s| !s.is_empty())?;
        items.iter().find(|v| v["id"] == id)
    }

    pub(super) fn choose_proxy(&mut self, source: &str) {
        let id = source.strip_prefix("saved:");
        if id.is_some_and(|id| id.is_empty() || !self.proxies.iter().any(|p| p["id"] == id)) {
            return;
        }
        let proxy = if source == "custom" {
            let v = self.linked_route(false).unwrap_or(&self.form["proxy"]);
            if matches!(v["type"].as_str(), Some("socks5" | "http")) {
                json!({"type":v["type"],"host":v["host"],"port":v["port"],"username":v["username"]})
            } else {
                json!({"type":"socks5","host":"","port":1080,"username":""})
            }
        } else {
            json!({"type":"none"})
        };
        self.form["proxyProfileId"] = id.into();
        self.form["proxy"] = proxy;
        self.form["proxyPassword"] = Value::Null;
    }
}

impl Workspace {
    fn edit_linked_route(
        &mut self,
        tunnel: bool,
        revision: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || self
                .editor_window
                .is_some_and(|window| window != w.window_handle())
        {
            return;
        }
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        if editor.network_revision() != Some(revision) {
            return;
        }
        let Some(source) = editor.linked_route(tunnel).cloned() else {
            return;
        };
        let Some(EditSavedRoute(open)) = cx.try_global::<EditSavedRoute>() else {
            return;
        };
        open(self, tunnel, &source, Some(revision.into()), w, cx);
    }
}

fn details(item: &Value, tunnel: bool, mask: bool, zh: bool) -> String {
    if tunnel {
        let n = item["forwards"].as_array().map_or(0, Vec::len);
        return format!("SSH · {n} {}", tr(zh, "条转发规则", "forwarding rules"));
    }
    let kind = match item["type"].as_str() {
        Some("socks5") => "SOCKS5",
        Some("http") => "HTTP",
        _ => tr(zh, "代理", "Proxy"),
    };
    if mask {
        return format!("{kind} · ••••");
    }
    let host = item["host"].as_str().unwrap_or_default();
    let port = item["port"].as_u64().unwrap_or_default();
    if host.contains(':') && !host.starts_with('[') {
        format!("{kind} · [{host}]:{port}")
    } else {
        format!("{kind} · {host}:{port}")
    }
}

impl Form<'_, '_> {
    pub(super) fn route_summary(&self, tunnel: bool) -> Option<Div> {
        let p = self.palette;
        let zh = self.zh;
        let route = self.editor.linked_route(tunnel)?;
        let name = route["name"].as_str().unwrap_or_default().to_owned();
        let value = details(route, tunnel, self.mask_addresses, zh);
        let revision = self.editor.revision.clone();
        let handle = self.cx.try_global::<EditSavedRoute>().is_some();
        Some(
            row()
                .gap(unit(8.))
                .px(unit(10.))
                .py(unit(8.))
                .bg(p.panel)
                .border_1()
                .border_color(p.border)
                .rounded(unit(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(3.))
                        .child(
                            div()
                                .truncate()
                                .text_color(p.text)
                                .text_size(text(12.))
                                .child(name),
                        )
                        .child(
                            div()
                                .id(if tunnel {
                                    "linked-tunnel"
                                } else {
                                    "linked-proxy"
                                })
                                .aria_label(value.clone())
                                .text_size(text(11.))
                                .text_color(p.muted)
                                .truncate()
                                .child(value)
                                .test_support(),
                        ),
                )
                .when(handle, |d| {
                    d.child(
                        p.action_button(if tunnel {
                            "edit-linked-tunnel"
                        } else {
                            "edit-linked-proxy"
                        })
                        .small()
                        .ghost()
                        .compact_label(tr(zh, "编辑", "Edit"))
                        .disabled(self.editor.testing)
                        .on_click(self.cx.listener(
                            move |ws, _, w, cx| ws.edit_linked_route(tunnel, &revision, w, cx),
                        )),
                    )
                }),
        )
    }

    pub(super) fn proxy(&mut self, route: bool) -> Div {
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
        let source = proxy_mode(&self.editor.form);
        let missing = source.starts_with("saved:") && !options.iter().any(|item| item.0 == source);
        if missing {
            options.push(Choice(
                source.clone(),
                tr(zh, "已关联的代理不可用", "Linked proxy unavailable").into(),
            ));
        }
        options.push(Choice(
            "custom".into(),
            tr(zh, "自定义代理", "Custom proxy").into(),
        ));
        let body = self
            .network_group(tr(zh, "代理服务器", "Proxy Server"))
            .child(self.saved_setting(false, options));
        if source != "custom" {
            return body.children(self.route_summary(false)).when(missing, |d| {
                d.child(
                    self.hint(tr(
                        zh,
                        "找不到已关联的代理。请刷新列表或重新选择。",
                        "The linked proxy is missing. Refresh the list or select another proxy.",
                    ))
                    .text_color(self.palette.warning),
                )
            });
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn shared_profile_card_hides_addresses_and_custom_copy_never_inherits_secrets(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let proxy = json!({"id":"sample","type":"http","name":"Example","host":"2001:db8::8",
                "port":3128,"username":"demo","password":"fixture-only","secretReference":"omit"});
            let tunnel =
                json!({"id":"ssh-only","type":"ssh","name":"Tunnel","forwards":[{"id":"test"}]});
            assert_eq!(
                details(&proxy, false, false, false),
                "HTTP · [2001:db8::8]:3128"
            );
            assert_eq!(
                details(&tunnel, true, true, false),
                "SSH · 1 forwarding rules"
            );
            view.update(cx, |ws, cx| {
                ws.store.preferences["maskConnectionAddresses"] = true.into();
                ws.edit_profile(None, false, w, cx);
                let e = ws.editor.as_mut().unwrap();
                e.section = "network";
                e.proxies = vec![proxy.clone()];
                e.tunnels = vec![tunnel];
                e.change("proxyMode", "saved:sample".into());
                e.change("tunnelProfileId", "ssh-only".into());
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find("linked-proxy").label(), Some("HTTP · ••••"));
            assert!(w.try_find("linked-tunnel").is_some());
            assert!(w.try_find("edit-linked-proxy").is_none());
            cx.set_global(EditSavedRoute(|ws, tunnel, source, revision, _, cx| {
                let editor = ws.editor.as_mut().unwrap();
                assert_eq!(revision.as_deref(), Some(editor.revision.as_str()));
                assert_eq!(source["id"], if tunnel { "ssh-only" } else { "sample" });
                editor.feedback = Some(Ok("opened".into()));
                cx.notify();
            }));
            view.update(cx, |_, cx| cx.notify());
            w.render_frame(cx);
            assert!(w.try_find("edit-linked-proxy").is_some());
            view.update(cx, |ws, cx| {
                ws.edit_linked_route(true, "obsolete", w, cx);
                assert!(ws.editor.as_ref().unwrap().feedback.is_none());
                let key = ws.editor.as_ref().unwrap().revision.clone();
                ws.edit_linked_route(false, &key, w, cx);
                assert_eq!(
                    ws.editor.as_ref().unwrap().feedback,
                    Some(Ok("opened".into()))
                );
                let e = ws.editor.as_mut().unwrap();
                e.change("proxyMode", "custom".into());
                assert_eq!(
                    e.form["proxy"],
                    json!({"type":"http","host":"2001:db8::8","port":3128,"username":"demo"})
                );
                assert!(e.form["proxyPassword"].is_null() && e.form["proxyProfileId"].is_null());
                e.change("proxyHost", "example.invalid".into());
                assert_eq!(e.proxies[0], proxy);
                e.change("proxyMode", "saved:gone".into());
                assert_eq!(e.form["proxy"]["host"], "example.invalid");
                e.change("proxyMode", "saved:sample".into());
                e.proxies.clear();
                e.tunnels.clear();
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("linked-proxy").is_none() && w.try_find("linked-tunnel").is_none());
            let form = &view.read(cx).editor.as_ref().unwrap().form;
            assert_eq!(form["proxyProfileId"], "sample");
            assert_eq!(form["tunnelProfileId"], "ssh-only");
        });
        cx.run_until_parked();
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }
}
