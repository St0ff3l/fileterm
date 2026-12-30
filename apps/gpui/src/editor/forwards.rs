//! Connection-specific SSH forwards. A shared tunnel is a read-only snapshot
//! until the user explicitly detaches it as a custom rule list.
use super::{
    Choice, Editor,
    draft::number,
    fields::{Form, row},
};
use crate::ui::PanelButton as _;
use crate::{tr, ui::unit};
use fileterm_lib::storage;
use gpui_kit::{
    Div,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

const CUSTOM: &str = "custom:";

pub(super) fn source(form: &Value) -> &str {
    if let Some(id) = form["tunnelProfileId"].as_str().filter(|id| !id.is_empty()) {
        id
    } else if form["forwards"]
        .as_array()
        .is_some_and(|rules| !rules.is_empty())
    {
        CUSTOM
    } else {
        ""
    }
}

fn default_rule() -> Value {
    json!({"id":storage::new_id("forward"),"kind":"local","bindHost":"127.0.0.1","bindPort":8080,"targetHost":"127.0.0.1","targetPort":22,"autoStart":true})
}

pub(super) fn normalize(form: &mut Value, zh: bool) -> Result<(), String> {
    if form["forwards"].is_null() {
        return Ok(());
    }
    let invalid = tr(zh, "隧道规则格式无效", "Invalid tunnel rule");
    let rules = form["forwards"].as_array_mut().ok_or(invalid)?;
    for (i, rule) in rules.iter_mut().enumerate() {
        if !matches!(rule["kind"].as_str(), Some("local" | "remote" | "dynamic")) {
            return Err(format!("{} · {invalid}", i + 1));
        }
        for (host, port, min) in [("bindHost", "bindPort", 0), ("targetHost", "targetPort", 1)] {
            if host == "targetHost" && rule["kind"] == "dynamic" {
                continue;
            }
            let name = rule[host].as_str().unwrap_or_default().trim();
            let Some(n) = number(&rule[port]).filter(|n| (min..=65535).contains(n)) else {
                return Err(format!("{} · {port} · {min}–65535", i + 1));
            };
            if name.is_empty() || name.chars().count() > 255 || name.chars().any(char::is_control) {
                return Err(format!("{} · {host} · {invalid}", i + 1));
            }
            rule[host] = name.into();
            rule[port] = n.into();
        }
    }
    Ok(())
}

impl Editor {
    pub(super) fn refresh_forwards(&mut self) {
        if let Some(tunnel) = self
            .tunnels
            .iter()
            .find(|t| t["id"] == self.form["tunnelProfileId"] && t["id"].is_string())
        {
            self.form["forwards"] = tunnel["forwards"].clone();
        }
    }

    pub(super) fn set_tunnel(&mut self, value: &Value) {
        if self.form["type"] != "ssh" || self.testing {
            return;
        }
        match value.as_str().unwrap_or_default() {
            "" => {
                self.form["tunnelProfileId"] = Value::Null;
                self.form["forwards"] = json!([]);
            }
            CUSTOM => {
                self.form["tunnelProfileId"] = Value::Null;
                if self.form["forwards"].as_array().is_none_or(Vec::is_empty) {
                    self.form["forwards"] = json!([default_rule()]);
                }
            }
            id if self.tunnels.iter().any(|t| t["id"] == id) => {
                self.form["tunnelProfileId"] = value.clone();
                self.refresh_forwards();
            }
            _ => return,
        }
        self.revision = storage::new_id("draft");
    }

    pub(super) fn change_field(&mut self, index: Option<usize>, key: &'static str, value: Value) {
        let Some(index) = index else {
            return self.change(key, value);
        };
        if self.testing || source(&self.form) != CUSTOM {
            return;
        }
        let Some(rule) = self.form["forwards"]
            .get_mut(index)
            .filter(|r| r.is_object())
        else {
            return;
        };
        if key == "kind" {
            if value == "dynamic"
                && let Some(map) = rule.as_object_mut()
            {
                map.remove("targetHost");
                map.remove("targetPort");
            }
            self.revision = storage::new_id("draft");
        }
        rule[key] = value;
        self.feedback = None;
    }

    fn resize_forwards(&mut self, remove: Option<usize>) {
        if self.testing || source(&self.form) != CUSTOM {
            return;
        }
        let Some(rules) = self.form["forwards"].as_array_mut() else {
            return;
        };
        if let Some(i) = remove {
            if i >= rules.len() {
                return;
            }
            rules.remove(i);
        } else {
            rules.push(default_rule());
        }
        self.feedback = None;
        self.revision = storage::new_id("draft");
    }
}

impl Form<'_, '_> {
    pub(super) fn tunnel_choices(&self) -> Vec<Choice> {
        let zh = self.zh;
        let mut choices = vec![Choice(
            String::new(),
            tr(zh, "不使用共享隧道", "No shared tunnel").into(),
        )];
        for saved in &self.editor.tunnels {
            if let (Some(id), Some(name)) = (saved["id"].as_str(), saved["name"].as_str()) {
                let n = saved["forwards"].as_array().map_or(0, Vec::len);
                choices.push(Choice(id.into(), format!("{name} ({n})")));
            }
        }
        let id = source(&self.editor.form);
        if !id.is_empty() && id != CUSTOM && !choices.iter().any(|c| c.0 == id) {
            choices.push(Choice(
                id.into(),
                tr(zh, "已关联的隧道不可用", "Linked tunnel unavailable").into(),
            ));
        }
        choices.push(Choice(
            CUSTOM.into(),
            tr(zh, "自定义转发", "Custom forwards").into(),
        ));
        choices
    }

    fn rule_button(&self, index: Option<usize>) -> impl IntoElement {
        let revision = self.editor.revision.clone();
        let (key, title) = match index {
            Some(i) => (
                format!("editor-remove-forward-{i}"),
                tr(self.zh, "删除", "Delete"),
            ),
            None => (
                "editor-add-forward".to_owned(),
                tr(self.zh, "添加规则", "Add rule"),
            ),
        };
        Button::new(key)
            .small()
            .ghost()
            .compact_label(title)
            .disabled(self.editor.testing)
            .on_click(self.cx.listener(move |ws, _, _, cx| {
                if let Some(e) = &mut ws.editor
                    && e.revision == revision
                    && !ws.store.locked
                {
                    e.resize_forwards(index);
                    cx.notify();
                }
            }))
    }

    pub(super) fn forward_rules(&mut self) -> Option<Div> {
        let zh = self.zh;
        let current = source(&self.editor.form);
        if current.is_empty() {
            return None;
        }
        if current != CUSTOM {
            let available = self.editor.tunnels.iter().any(|t| t["id"] == current);
            return Some(self.hint(if available {
                tr(
                    zh,
                    "规则随共享隧道更新。选择自定义可单独编辑副本。",
                    "Shared rules follow the saved tunnel. Choose Custom to edit a copy.",
                )
            } else {
                tr(
                    zh,
                    "找不到已绑定的隧道。原有规则已保留。",
                    "Linked tunnel is missing. Existing rules were kept.",
                )
            }));
        }
        let mut list = div().flex().flex_col().gap(unit(10.));
        for i in 0..self.editor.form["forwards"].as_array()?.len() {
            self.rule_index = Some(i);
            let mut card = div()
                .flex()
                .flex_col()
                .gap(unit(8.))
                .px(unit(12.))
                .py(unit(10.))
                .bg(self.palette.section)
                .border_1()
                .border_color(self.palette.border)
                .rounded(unit(6.))
                .child(
                    row()
                        .child(format!("{:02}", i + 1))
                        .child(
                            self.select(
                                "kind",
                                tr(zh, "转发", "Forward"),
                                &[
                                    ("local", tr(zh, "本地", "Local")),
                                    ("remote", tr(zh, "远程", "Remote")),
                                    ("dynamic", "SOCKS5"),
                                ],
                            )
                            .flex_1(),
                        )
                        .child(self.rule_button(Some(i))),
                )
                .child(
                    row()
                        .child(
                            self.input("bindHost", tr(zh, "监听地址", "Bind host"), "")
                                .flex_1(),
                        )
                        .child(
                            self.input("bindPort", tr(zh, "监听端口", "Bind port"), "")
                                .flex_1(),
                        ),
                );
            if self.editor.form["forwards"][i]["kind"] == "dynamic" {
                card = card.child(self.hint(tr(
                    zh,
                    "目标由 SOCKS5 客户端指定。",
                    "The SOCKS5 client chooses the destination.",
                )));
            } else {
                card = card.child(
                    row()
                        .child(
                            self.input("targetHost", tr(zh, "目标地址", "Target host"), "")
                                .flex_1(),
                        )
                        .child(
                            self.input("targetPort", tr(zh, "目标端口", "Target port"), "")
                                .flex_1(),
                        ),
                );
            }
            list = list.child(card.child(self.check(
                "autoStart",
                tr(zh, "连接后自动启动", "Start after connecting"),
                false,
            )));
        }
        self.rule_index = None;
        Some(list.child(self.rule_button(None)))
    }
}

#[cfg(test)]
mod tests {
    use super::{CUSTOM, source};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;

    #[gpui_kit::test]
    fn shared_and_custom_forwards_are_independent_and_normalized(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
            view.update(cx,|ws,cx|{
                ws.edit_profile(None,false,w,cx);
                let e=ws.editor.as_mut().unwrap();
                e.section="network";
                e.tunnels=vec![json!({"id":"saved","name":"Mock","forwards":[{
                    "id":"row1","kind":"remote","bindHost":"127.0.0.1","bindPort":0,"targetHost":"fixture.test",
                    "targetPort":21,"autoStart":true,"future":42
                }]})];
                e.change("tunnelProfileId","saved".into());
                assert_eq!(e.form["forwards"][0]["targetPort"],21);
                e.change_field(Some(0),"targetPort","9".into());
                assert_eq!(e.form["forwards"][0]["targetPort"],21);
                e.change("tunnelProfileId",CUSTOM.into());
                e.change_field(Some(0),"targetPort","0".into());
                assert!(e.payload(false).is_err());
                e.change_field(Some(0),"targetPort","22".into());
                assert_eq!(e.payload(false).unwrap()["forwards"][0]["targetPort"],22);
                assert_eq!(e.tunnels[0]["forwards"][0]["targetPort"],21);
                e.change_field(Some(0),"kind","dynamic".into());
                let payload=e.payload(false).unwrap();
                assert!(payload["forwards"][0].get("targetHost").is_none());
                assert_eq!(payload["forwards"][0]["future"],42);
                e.resize_forwards(Some(0));
                assert_eq!(source(&e.form),"");
                e.change("tunnelProfileId",CUSTOM.into());
                assert_eq!(e.form["forwards"][0]["bindPort"],8080);
            });
            w.render_frame(cx);
            assert!(w.try_find("editor-input-forward-0-bindHost").is_some());
            use gpui_kit::{ScrollDelta,point,px};
            w.scroll("editor-route-direct",ScrollDelta::Pixels(point(px(0.),px(-980.))),cx);
            w.click("editor-add-forward",cx);
            w.render_frame(cx);
            assert!(w.try_find("editor-input-forward-1-targetPort").is_some());
            w.click("editor-remove-forward-0",cx);
            let e=view.read(cx).editor.as_ref().unwrap();
            assert_eq!(e.form["forwards"].as_array().unwrap().len(),1);
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
