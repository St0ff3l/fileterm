//! Shared SSH route policy. Server-specific overrides stay in the connection editor.
use super::field;
use crate::{
    Workspace,
    editor::{
        interfaces::NetworkInterfaces,
        network::{candidates, route_rule},
        routing::{Request, RouteService},
    },
    tr,
    ui::{PanelButton as _, select::select, unit},
};
use gpui_kit::{
    component::{Disableable, button::ButtonVariants},
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Policy {
    pub(super) snapshot: Value,
    adapters: Vec<Value>,
    pending: Option<String>,
    tag: String,
    priority: i32,
    mode: String,
    paths: Vec<Value>,
    error: Option<String>,
}

impl Policy {
    fn edit(&mut self, tag: String) {
        self.tag = tag;
        let policy = &self.snapshot["policy"];
        let entry = &policy["tags"][&self.tag];
        let rule = if self.tag.is_empty() {
            &policy["default"]
        } else {
            &entry["rule"]
        };
        self.priority = entry["priority"].as_i64().unwrap_or_default() as i32;
        self.paths = candidates(rule);
        self.mode = rule["mode"].as_str().unwrap_or("inherit").into();
    }

    fn draft(&self) -> Option<Value> {
        let mut policy = self.snapshot.get("policy")?.clone();
        let rule = route_rule(&self.mode, &self.paths);
        if self.mode != "inherit" && rule.is_null() {
            return None;
        }
        if self.tag.is_empty() {
            policy["default"] = rule
        } else if rule.is_null() {
            policy["tags"].as_object_mut()?.remove(&self.tag);
        } else {
            policy["tags"][&self.tag] = json!({"priority":self.priority,"rule":rule});
        }
        Some(policy)
    }
}

impl Workspace {
    pub(super) fn load_policy(&mut self, save: Option<Value>, cx: &mut Context<Self>) {
        let Some(service) = cx.try_global::<RouteService>().map(|v| v.0) else {
            return;
        };
        let state = &mut self.library.policy;
        if state.pending.is_some() || self.store.locked {
            return;
        }
        let request = match save {
            Some(policy) => Request::Save {
                expected: state.snapshot["policy"].clone(),
                policy,
            },
            None => Request::Read,
        };
        let token = fileterm_lib::storage::new_id("library-policy");
        state.pending = Some(token.clone());
        state.error = None;
        let interfaces = cx.try_global::<NetworkInterfaces>().map(|v| v.0);
        let app = self.store.app.clone();
        let task = self.store.runtime.spawn(async move {
            let snapshot = service(app, request).await?;
            Ok::<_, String>((snapshot, interfaces.map(|list| list()).transpose()))
        });
        cx.spawn(async move |owner, cx| {
            let result = task.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = owner.update(cx, |ws, cx| {
                let state = &mut ws.library.policy;
                if state.pending.as_ref() != Some(&token) {
                    return;
                }
                state.pending = None;
                if ws.store.locked {
                    *state = Default::default();
                    return;
                }
                match result {
                    Ok((snapshot, adapters)) => {
                        state.snapshot = snapshot;
                        match adapters {
                            Ok(items) => state.adapters = items.unwrap_or_default(),
                            Err(e) => {
                                state.adapters.clear();
                                state.error = Some(e);
                            }
                        }
                        state.edit(state.tag.clone());
                    }
                    Err(e) => state.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn policy_editor(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let state = &self.library.policy;
        let busy = state.pending.is_some();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .mb(unit(16.))
            .text_size(crate::ui::text(12.));
        let refresh = p
            .action_button("policy-refresh")
            .ghost()
            .compact_label(tr(zh, "重新加载", "Reload"))
            .disabled(busy)
            .on_click(cx.listener(|ws, _, _, cx| ws.load_policy(None, cx)));
        if let Some(e) = &state.error {
            body = body.child(div().text_color(p.danger).child(e.clone()));
        }
        let Some(policy) = state.snapshot.get("policy") else {
            return body.child(refresh);
        };
        let mut tags = BTreeMap::<String, usize>::new();
        for tag in policy["tags"]
            .as_object()
            .into_iter()
            .flat_map(|v| v.keys())
        {
            tags.insert(tag.clone(), 0);
        }
        for server in self.store.profiles.iter().filter(|v| v["type"] == "ssh") {
            for tag in server["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                *tags.entry(tag.into()).or_default() += 1;
            }
        }
        let mut scopes = vec![(
            json!(""),
            tr(zh, "全局默认线路", "Global default").to_string(),
        )];
        scopes.extend(
            tags.into_iter()
                .map(|(tag, count)| (json!(tag), format!("{tag} · {count}"))),
        );
        let scope = select(
            "policy-scope",
            json!(state.tag),
            scopes,
            p,
            cx,
            |ws, v, _, cx| {
                if let Some(tag) = v.as_str() {
                    ws.library.policy.edit(tag.into());
                    cx.notify();
                }
            },
        )
        .disabled(busy);
        let modes = [
            ("inherit", "继承", "Inherit"),
            ("fixed", "固定线路", "Fixed"),
            ("preferred", "首选与回退", "Preferred and fallback"),
            ("auto", "自动择优", "Automatic"),
        ];
        let mode = select(
            "policy-mode",
            json!(state.mode),
            modes
                .into_iter()
                .map(|(key, cn, en)| (json!(key), tr(zh, cn, en).to_string()))
                .collect(),
            p,
            cx,
            |ws, v, _, cx| {
                let s = &mut ws.library.policy;
                s.mode = v.as_str().unwrap_or("inherit").into();
                if s.mode != "inherit" && s.paths.is_empty() {
                    s.paths.push(json!({"type":"direct"}));
                }
                cx.notify();
            },
        )
        .disabled(busy);
        let mut header = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(unit(8.))
            .child(div().w(unit(200.)).child(scope))
            .child(div().w(unit(170.)).child(mode));
        if !state.tag.is_empty() {
            header = header.child(format!(
                "{} {}",
                tr(zh, "优先级", "Priority"),
                state.priority
            ));
            for (id, label, delta) in [("priority-minus", "−", -1), ("priority-plus", "+", 1)] {
                header = header.child(
                    p.action_button(id)
                        .ghost()
                        .compact_label(label)
                        .disabled(busy)
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            let value = &mut ws.library.policy.priority;
                            *value = value.saturating_add(delta);
                            cx.notify();
                        })),
                );
            }
        }
        let draft = state.draft();
        body = body.child(
            header.child(refresh).child(
                p.action_button("policy-save")
                    .compact_label(tr(zh, "保存线路", "Save routes"))
                    .disabled(busy || draft.as_ref().is_none_or(|d| d == policy))
                    .on_click(cx.listener(|ws, _, _, cx| {
                        if let Some(policy) = ws.library.policy.draft() {
                            ws.load_policy(Some(policy), cx)
                        }
                    })),
            ),
        );
        let mut options = vec![(
            json!({"type":"direct"}),
            tr(zh, "系统直连", "System direct").to_owned(),
        )];
        for proxy in self.library.items.iter().filter(|v| v["host"].is_string()) {
            options.push((
                json!({"type":"proxy","proxyId":proxy["id"]}),
                field(proxy, "name").to_owned(),
            ));
        }
        for adapter in state.adapters.iter().filter(|v| v["online"] == true) {
            options.push((
                json!({"type":"interface","adapterId":adapter["id"]}),
                field(adapter, "name").to_owned(),
            ));
        }
        let slots = match state.mode.as_str() {
            "inherit" => 0,
            "fixed" => 1,
            _ => (state.paths.len() + 1).min(4),
        };
        for (i, id) in [
            "global-route-0",
            "global-route-1",
            "global-route-2",
            "global-route-3",
        ]
        .into_iter()
        .take(slots)
        .enumerate()
        {
            let current = state.paths.get(i).cloned().unwrap_or_default();
            let mut choices = options
                .iter()
                .filter(|(v, _)| v == &current || !state.paths.contains(v))
                .cloned()
                .collect::<Vec<_>>();
            if !current.is_null() && !choices.iter().any(|(v, _)| *v == current) {
                choices.push((
                    current.clone(),
                    tr(zh, "线路不可用", "Unavailable route").into(),
                ));
            }
            if i > 0 {
                choices.insert(0, (Value::Null, tr(zh, "不使用", "None").into()));
            }
            if choices.is_empty() {
                continue;
            }
            let picker = select(id, current, choices, p, cx, move |ws, v, _, cx| {
                let paths = &mut ws.library.policy.paths;
                if v.is_null() {
                    if i < paths.len() {
                        paths.remove(i);
                    }
                } else if !paths.contains(&v) {
                    if i < paths.len() {
                        paths[i] = v;
                    } else if i == paths.len() {
                        paths.push(v);
                    }
                }
                cx.notify();
            })
            .disabled(busy);
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .child(format!("{} {}", tr(zh, "线路", "Route"), i + 1))
                    .child(div().flex_1().child(picker)),
            );
        }
        body
    }
}
#[cfg(test)]
mod tests {
    use super::{Policy, json};
    #[test]
    fn tag_edits_keep_default_and_servers() {
        let mut state = Policy {
            snapshot: json!({"policy":{"default":{"mode":"fixed","route":{"type":"direct"}},"servers":{"one":{"mode":"fixed","route":{"type":"direct"}}},"tags":{}}}),
            ..Default::default()
        };
        state.edit("lab".into());
        state.mode = "preferred".into();
        assert!(state.draft().is_none());
        state.paths = vec![
            json!({"type":"direct"}),
            json!({"type":"proxy","proxyId":"p"}),
        ];
        state.priority = 12;
        let saved = state.draft().unwrap();
        assert_eq!(saved["tags"]["lab"]["rule"]["fallback"][0]["proxyId"], "p");
        assert_eq!(saved["servers"], state.snapshot["policy"]["servers"]);
        state.snapshot["policy"] = saved;
        state.edit("lab".into());
        assert_eq!(state.priority, 12);
        state.mode = "inherit".into();
        assert_eq!(state.draft().unwrap()["tags"], json!({}));
    }
}
