//! Local discovery produces descriptions and copyable configuration.
//! Only the terminal host can start a discovered client. Never run pasted text.
use super::{controls::*, *};
use crate::ui::segmented::Segments;
mod setup;
use gpui_kit::component::Disableable;

#[cfg(test)]
mod tests;

pub(crate) type LaunchAgent = fn(&mut Workspace, AgentLaunch, &mut Window, &mut Context<Workspace>);

/// Provided by the native entry point once it supports the corresponding
/// command-line modes. The terminal host must target its newly opened local PTY.
pub(crate) struct AgentHost {
    pub cli_supported: bool,
    pub launch: Option<LaunchAgent>,
}
impl Global for AgentHost {}
#[allow(dead_code)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct AgentLaunch {
    pub client_id: String,
    pub title: String,
    pub command: String,
}

const SKILL: &str = "https://github.com/St0ff3l/fileterm/blob/main/docs/fileterm-cli.md";
const POLICY: [&str; 3] = ["read-only", "basic-safe-operations", "full-access"];
const SCOPE: [&str; 2] = ["selected-connections", "all-saved-connections"];

fn masked(profile: &Value) -> String {
    if profile["type"] == "serial" {
        return profile["devicePath"].as_str().unwrap_or_default().into();
    }
    let chars: Vec<_> = profile["host"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .collect();
    let n = chars.len();
    let masked = match n {
        0 => return profile["type"].as_str().unwrap_or_default().to_uppercase(),
        1..=4 => format!("•••{}", chars[n - 1]),
        _ => format!("{}{}…{}{}", chars[0], chars[1], chars[n - 2], chars[n - 1]),
    };
    if let Some(port) = profile["port"].as_u64() {
        format!("{masked}:{port}")
    } else {
        masked
    }
}

fn matches_filter(profile: &Value, q: &str) -> bool {
    let haystack = ["name", "host", "type", "port", "devicePath"]
        .map(|key| {
            let v = &profile[key];
            v.as_str()
                .map(str::to_owned)
                .or_else(|| v.as_u64().map(|v| v.to_string()))
                .unwrap_or_default()
        })
        .join(" ")
        .to_lowercase();
    haystack.contains(&q.trim().to_lowercase())
}

fn client_launch(setup: &Value, id: &str) -> Option<AgentLaunch> {
    let client = setup["clients"]
        .as_array()?
        .iter()
        .find(|c| c["id"] == id && c["available"] == true)?;
    let command = client["launchCommand"].as_str()?.trim();
    if command.is_empty() || command.chars().any(char::is_control) {
        return None;
    }
    Some(AgentLaunch {
        client_id: id.to_owned(),
        title: client["label"].as_str()?.to_owned(),
        command: command.to_owned(),
    })
}

fn config_file(id: &str) -> Option<&'static str> {
    match id {
        "codex-cli" => Some("~/.codex/config.toml"),
        "dsh" => Some("cordis.patch.yml"),
        "opencode" => Some("opencode.json"),
        "agy" => Some("~/.gemini/config/mcp_config.json"),
        _ => None,
    }
}

impl Workspace {
    fn agent_page(&self, generation: u64) -> bool {
        self.settings_current(generation) && self.settings.tab == "agent"
    }
    fn load_agent(&mut self, cx: &mut Context<Self>) {
        let Some(ticket) = self.settings.begin("agent-load") else {
            return;
        };
        if cfg!(test) {
            return;
        }
        let job = self
            .store
            .runtime
            .spawn_blocking(commands::app_get_mcp_agent_setup);
        cx.spawn(async move |view, cx| {
            let data = job
                .await
                .ok()
                .and_then(Result::ok)
                .map(|setup| json!(setup));
            let _ = view.update(cx, |ws, cx| ws.agent_loaded(ticket, data, cx));
        })
        .detach();
    }
    fn agent_loaded(&mut self, ticket: Ticket, value: Option<Value>, cx: &mut Context<Self>) {
        if ticket.action != "agent-load" || self.settings.pending.get("agent") != Some(&ticket) {
            return;
        }
        let current = self.settings.release(ticket);
        cx.notify();
        if !current || !self.agent_page(ticket.generation) {
            return;
        }
        self.settings.draft["setup"] = value
            .filter(|v| v["clients"].is_array() && v["filetermCommand"].is_string())
            .unwrap_or(Value::Null);
        self.settings.draft["loaded"] = true.into();
    }

    fn save_agent(
        &mut self,
        previous: &Value,
        key: &'static str,
        next: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.agent_page(self.settings.generation)
            || previous != &self.store.preferences["mcpAgent"]
            || previous[key] == next
        {
            return;
        }
        if self.persist_preference(json!({"mcpAgent":{(key):next}}), w, cx) {
            self.settings.feedback =
                Some(tr(self.zh, "已保存访问设置。", "Access settings saved.").into());
            cx.notify();
        }
    }

    fn choose_agent(
        &mut self,
        key: &'static str,
        value: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.store.preferences["mcpAgent"].clone();
        let allowed = match key {
            "operationPolicy" => POLICY.as_slice(),
            "connectionScope" => SCOPE.as_slice(),
            _ => return,
        };
        if !allowed.iter().any(|v| value == *v)
            || previous[key] == value
            || !self.agent_page(self.settings.generation)
        {
            return;
        }
        let warning = if value == "full-access" {
            Some(tr(
                self.zh,
                "完全访问允许高风险操作并可能跳过审批。仅对可信客户端启用。",
                "Full access allows high-risk operations and may bypass approval. Enable only for trusted clients.",
            ))
        } else if value == "all-saved-connections" {
            Some(tr(
                self.zh,
                "当前及将来保存的连接都将对外部客户端可见。",
                "External clients will see current and future saved connections.",
            ))
        } else {
            None
        };
        if let Some(warning) = warning {
            self.confirm_settings(
                tr(self.zh, "扩大访问权限", "Expand access"),
                warning,
                w,
                cx,
                move |ws, w, cx| ws.save_agent(&previous, key, value.clone(), w, cx),
            );
        } else {
            self.save_agent(&previous, key, value, w, cx)
        }
    }

    fn toggle_agent_profile(
        &mut self,
        id: &str,
        checked: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.store.preferences["mcpAgent"].clone();
        if previous["connectionScope"] != "selected-connections"
            || !self.store.profiles.iter().any(|v| v["id"] == id)
        {
            return;
        }
        let mut ids = previous["allowedProfileIds"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if ids.iter().any(|v| v == id) == checked {
            return;
        }
        if checked {
            ids.push(id.into())
        } else {
            ids.retain(|v| v != id)
        }
        self.save_agent(&previous, "allowedProfileIds", ids.into(), w, cx);
    }

    fn agent_policy(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let policy = self.store.preferences["mcpAgent"]["operationPolicy"].clone();
        let titles = [
            tr(zh, "只读", "Read only"),
            tr(zh, "基础安全操作", "Basic safe operations"),
            tr(zh, "完全访问", "Full access"),
        ];
        let details = [
            tr(
                zh,
                "只允许查询，不允许更改远端。",
                "Query access only. Remote changes are blocked.",
            ),
            tr(
                zh,
                "允许基础命令、文件修改和隧道，受审批和风险限制。",
                "Basic commands, file changes and tunnels are subject to review and risk checks.",
            ),
            tr(
                zh,
                "可执行高风险操作并跳过审批，仅限可信客户端。",
                "High-risk actions may skip approval. Use only for trusted clients.",
            ),
        ];
        let selected = POLICY.iter().position(|key| policy == *key);
        let cards = gpui_kit::component::radio::RadioGroup::horizontal("mcpAgent.operationPolicy")
            .gap(unit(10.))
            .w_full()
            .flex_wrap()
            .selected_index(selected)
            .children(titles.into_iter().enumerate().map(|(i, title)| {
                gpui_kit::component::radio::Radio::new(("agent-policy", i))
                    .min_w(unit(160.))
                    .flex_1()
                    .p(unit(12.))
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .when(selected == Some(i), |card| {
                        card.border_color(p.highlight).bg(p.accent_muted)
                    })
                    .label(title)
                    .child(hint(p, details[i]))
            }))
            .on_change(cx.listener(move |ws, i: &usize, w, cx| {
                if ws.agent_page(generation)
                    && let Some(key) = POLICY.get(*i)
                {
                    ws.choose_agent("operationPolicy", json!(key), w, cx)
                }
            }));
        let header = section(p, "MCP / CLI")
            .child(hint(
                p,
                tr(
                    zh,
                    "设置外部客户端可访问的连接和操作权限。此处不会自动修改任何客户端配置文件。",
                    "Choose the connections and operations available to external clients. Client configuration files are not modified automatically.",
                ),
            ))
            ;
        let mut table = div().flex().flex_col().gap(unit(10.)).rounded(unit(8.)).border_1().border_color(p.border).p(unit(12.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(zh,"MCP / CLI 共用执行权限","MCP / CLI execution permissions")))
            .child(hint(p,tr(zh,"MCP 和 CLI 共用此设置。只能在已授权的连接上执行该协议支持的操作。","Both clients share this policy. Operations require an authorized connection and protocol support.")))
            .child(cards);
        let cell = |label: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .text_size(crate::ui::text(12.))
                .child(label)
        };
        table = table.child(
            line()
                .child(cell(tr(zh, "权限", "Capability")))
                .children(titles.map(cell)),
        );
        for (name, min) in [
            (tr(zh, "查询", "Query"), 0),
            (tr(zh, "远程命令", "Commands"), 1),
            (tr(zh, "远端修改", "Changes"), 1),
            (tr(zh, "隧道", "Tunnels"), 1),
            (tr(zh, "高风险命令", "High risk"), 2),
            (tr(zh, "跳过审批", "Skip approval"), 2),
        ] {
            table = table.child(line().child(cell(name)).children((0..3).map(|n| {
                if n >= min {
                    cell(tr(zh, "允许", "Yes"))
                } else {
                    cell(tr(zh, "拒绝", "No")).text_color(p.muted)
                }
            })));
        }
        header.child(table)
    }
    fn agent_profiles(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let scope = self.store.preferences["mcpAgent"]["connectionScope"].clone();
        let mut result = section(p, tr(zh, "连接范围", "Connection scope")).child(
            row(p, tr(zh, "允许访问的连接", "Allowed profiles"), "").child(select(
                "mcpAgent.connectionScope",
                scope.clone(),
                vec![
                    (
                        json!(SCOPE[0]),
                        tr(zh, "指定连接", "Selected profiles").into(),
                    ),
                    (
                        json!(SCOPE[1]),
                        tr(zh, "所有已保存连接", "All saved profiles").into(),
                    ),
                ],
                p,
                cx,
                move |ws, v, w, cx| {
                    if ws.agent_page(generation) {
                        ws.choose_agent("connectionScope", v, w, cx)
                    }
                },
            )),
        );
        if scope == SCOPE[1] {
            return result.child(hint(
                p,
                tr(
                    zh,
                    "所有已保存连接均可见。",
                    "All saved profiles are visible.",
                ),
            ));
        }
        let filter = tr(
            zh,
            "按名称、主机、类型或端口搜索",
            "Filter by name, host, type or port",
        );
        result = result.child(field_label(p, filter).flex_none().child(self.field_control(
            "mcp-filter",
            filter,
            "",
            false,
            false,
            w,
            cx,
        )));
        let q = self.settings.text("mcp-filter", cx);
        let ids = self.store.preferences["mcpAgent"]["allowedProfileIds"].as_array();
        let mut selected = 0;
        let mut shown = 0;
        for (i, profile) in self.store.profiles.iter().enumerate() {
            let Some(id) = profile["id"]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
            else {
                continue;
            };
            let checked = ids.is_some_and(|ids| ids.iter().any(|v| v == &id));
            selected += usize::from(checked);
            if !matches_filter(profile, &q) {
                continue;
            }
            shown += 1;
            let name = profile["name"].as_str().unwrap_or_default().to_string();
            let status = if profile["hasSavedPassword"] == true {
                tr(zh, "已保存凭据", "Saved credentials")
            } else {
                tr(zh, "按需询问", "Prompt as needed")
            };
            let target = format!("{} · {status}", masked(profile));
            result = result.child(
                div().w_full().child(
                    crate::ui::selection::SelectionControl::new(("agent-profile", i))
                        .checked(checked)
                        .label(name)
                        .card(target)
                        .on_change(cx.listener(move |ws, v: &bool, w, cx| {
                            if ws.agent_page(generation) {
                                ws.toggle_agent_profile(&id, *v, w, cx)
                            }
                        })),
                ),
            );
        }
        let count = format!(
            "{} {selected} / {}",
            tr(zh, "已选", "Selected"),
            self.store.profiles.len()
        );
        result
            .child(hint(p, count))
            .when(shown == 0, |d| {
                d.child(hint(
                    p,
                    tr(zh, "没有匹配的连接。", "No matching connections."),
                ))
            })
            .when(selected == 0, |d| {
                d.child(hint(
                    p,
                    tr(
                        zh,
                        "未授权任何连接。",
                        "No connection has been granted access.",
                    ),
                ))
            })
    }
}
