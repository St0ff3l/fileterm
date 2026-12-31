//! Local discovery produces descriptions and copyable configuration.
//! Only the terminal host can start a discovered client. Never run pasted text.
use super::{controls::*, *};
use crate::ui::segmented::Segments;
mod setup;
use self::setup::{caption, card, column, title};
use crate::ui::text;
use gpui_kit::component::Disableable;

#[cfg(all(test, any(windows, target_os = "macos")))]
pub(crate) mod previews;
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
const SCOPE: [&str; 2] = ["all-saved-connections", "selected-connections"];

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
            .spawn_blocking(commands::gpui_mcp_agent_setup);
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

    fn agent_options<const N: usize>(
        &self,
        key: &'static str,
        id: &'static str,
        values: [&'static str; N],
        titles: [&'static str; N],
        details: [&'static str; N],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<N> {
        let p = self.palette;
        let generation = self.settings.generation;
        let current = &self.store.preferences["mcpAgent"][key];
        let selected = values.iter().position(|v| current == *v);
        gpui_kit::base::RadioGroup::new(format!("mcpAgent.{key}"))
            .axis(Axis::Horizontal)
            .flex()
            .gap(unit(6.))
            .w_full()
            .flex_wrap()
            .children(titles.into_iter().enumerate().map(|(i, title)| {
                let checked = selected == Some(i);
                let change = cx.listener(move |ws, _: &ClickEvent, w, cx| {
                    if ws.agent_page(generation) {
                        ws.choose_agent(key, json!(values[i]), w, cx)
                    }
                });
                gpui_kit::base::Radio::new((id, i))
                    .set_position(i + 1, titles.len())
                    .accessibility_label(title)
                    .checked(checked)
                    .flex()
                    .flex_1()
                    .min_w(unit(160.))
                    .min_h(unit(58.))
                    .gap(unit(9.))
                    .p(unit(9.))
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .cursor_pointer()
                    .hover(move |d| {
                        d.border_color(p.border.blend(p.highlight.opacity(0.65)))
                            .bg(p.card.blend(p.highlight.opacity(0.06)))
                    })
                    .when(checked, |card| {
                        card.border_color(p.highlight)
                            .bg(p.card.blend(p.highlight.opacity(0.10)))
                    })
                    .child(radio_mark(p, checked))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(unit(3.))
                            .child(
                                div()
                                    .text_size(text(11.))
                                    .line_height(text(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                hint(p, details[i])
                                    .text_size(text(10.))
                                    .line_height(text(13.5)),
                            ),
                    )
                    .on_change(move |value, ev, w, cx| {
                        if value {
                            change(ev, w, cx)
                        }
                    })
            }))
    }

    fn agent_policy(&self, w: &Window, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let policy = self.store.preferences["mcpAgent"]["operationPolicy"].clone();
        let titles = [
            tr(zh, "只读", "Read only"),
            tr(zh, "基础安全操作", "Basic safe operations"),
            tr(zh, "完全访问", "Full access"),
        ];
        let details = [
            tr(
                zh,
                "仅查询状态；不执行命令、提权、变更或传输。",
                "Query state only. No commands, privilege escalation, changes or transfers.",
            ),
            tr(
                zh,
                "普通安全命令和查询自动执行；危险/提权命令、会话或文件变更、传输、隧道及未知操作回主窗口确认。",
                "Safe commands and queries run automatically. Other operations require confirmation in the main window.",
            ),
            tr(
                zh,
                "在已授权的连接上，所有支持的操作均免审批，包括使用 sudo/su 和删除文件。",
                "All supported actions on authorized connections skip approval, including sudo/su and file deletion.",
            ),
        ];
        let cards = self.agent_options(
            "operationPolicy",
            "agent-policy",
            POLICY,
            titles,
            details,
            cx,
        );
        let full = policy == "full-access";
        let notice = if full { p.warning } else { p.highlight };
        let header = section(p, "MCP / CLI")
            .child(tools_hint(w,
                p,
                tr(
                    zh,
                    "配置外部客户端通过 MCP 或 FileTerm CLI 使用当前应用。不会导出连接凭据，也不会自动修改任何客户端配置文件。",
                    "Configure external clients through MCP or FileTerm CLI. Credentials are never exported and client configuration files are never changed automatically.",
                ),
            ))
            ;
        let boundary = if policy == "full-access" {
            tr(
                zh,
                "Agent 只能访问已授权的连接，无法通过 MCP 或 CLI 导出 FileTerm 保存的登录密码和私钥。需要凭据时，FileTerm 会提示你输入。",
                "Agents can only access authorized connections. FileTerm prompts for credentials when needed and never exports saved passwords or private keys.",
            )
        } else {
            tr(
                zh,
                "FileTerm 不会向 MCP 或 CLI 返回已保存的登录密码或私钥。",
                "FileTerm never returns saved passwords or private keys to MCP or CLI.",
            )
        };
        let row = || {
            line()
                .gap_0()
                .min_h(unit(31.))
                .text_color(p.muted)
                .text_size(text(10.))
                .line_height(text(13.))
                .py(unit(6.))
        };
        let cell = || div().flex_1().min_w(unit(68.)).flex().justify_center();
        let mut matrix = div()
            .rounded(unit(7.))
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .child(
                row()
                    .id("agent-matrix-header")
                    .test_support()
                    .min_h(unit(30.))
                    .text_size(text(9.))
                    .bg(p.card)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().w(relative(2. / 3.95)).px(unit(8.)).child(tr(
                        zh,
                        "能力",
                        "Capability",
                    )))
                    .children(titles.map(|title| cell().child(title))),
            );
        for (name, min) in [
            (
                tr(
                    zh,
                    "查询连接、会话和文件状态",
                    "Query connections, sessions and file state",
                ),
                0,
            ),
            (tr(zh, "普通命令执行", "Ordinary command execution"), 1),
            (
                tr(
                    zh,
                    "文件/目录变更与上传/下载",
                    "File and directory changes and transfers",
                ),
                1,
            ),
            (
                tr(zh, "创建和管理 SSH 隧道", "Create and manage SSH tunnels"),
                1,
            ),
            (
                tr(
                    zh,
                    "危险/提权命令（sudo、rm、reboot 等）",
                    "Dangerous or privileged commands (sudo, rm, reboot)",
                ),
                2,
            ),
            (
                tr(
                    zh,
                    "跳过逐次确认（包括 sudo/su）",
                    "Skip per-action approval (including sudo/su)",
                ),
                2,
            ),
        ] {
            matrix = matrix.child(
                row()
                    .border_t_1()
                    .border_color(p.border)
                    .child(div().w(relative(2. / 3.95)).px(unit(8.)).child(name))
                    .children((0..3).map(|n| {
                        let (label, glyph, color) = if n >= min {
                            (tr(zh, "已允许", "Allowed"), "app-check", p.success)
                        } else {
                            (
                                tr(zh, "未允许", "Not allowed"),
                                "material-close",
                                p.muted.opacity(0.7),
                            )
                        };
                        cell()
                            .id((name, n))
                            .aria_label(format!("{name} · {} · {label}", titles[n]))
                            .child(icon(glyph, 13., color))
                    })),
            );
        }
        let summary = column(4.)
            .child(title(p, tr(zh, "MCP / CLI 共用执行权限", "MCP / CLI execution permissions")))
            .child(caption(p,tr(zh,
                "MCP 和 CLI 共用此设置。只能在已授权的连接上执行该协议支持的操作。",
                "Both clients share this policy. Operations require an authorized connection and protocol support."
            )).line_height(text(15.)));
        let warning = line()
            .items_start()
            .gap(unit(7.))
            .px(unit(9.))
            .py(unit(7.))
            .border_1()
            .rounded(unit(7.))
            .border_color(
                p.border
                    .blend(notice.opacity(if full { 0.38 } else { 0.25 })),
            )
            .bg(p.card.blend(notice.opacity(if full { 0.07 } else { 0.05 })))
            .child(div().mt(unit(1.)).child(icon(
                if full {
                    "app-shield"
                } else {
                    "app-shield-check"
                },
                14.,
                notice,
            )))
            .child(
                caption(p, boundary)
                    .when(full, |d| d.text_color(notice))
                    .flex_1()
                    .line_height(text(13.5)),
            );
        let table = card(p, 12., 9.)
            .child(summary)
            .child(cards)
            .child(warning)
            .child(
                column(5.)
                    .child(title(
                        p,
                        tr(zh, "权限能力对照", "Permission capability matrix"),
                    ))
                    .child(matrix),
            );
        header.child(table)
    }
    fn agent_profiles(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let all = self.store.preferences["mcpAgent"]["connectionScope"] == SCOPE[0];
        let options=self.agent_options("connectionScope","agent-scope",SCOPE,
            [tr(zh,"所有连接","All connections"),tr(zh,"指定连接","Selected connections")],
            [tr(zh,"自动包含当前和以后新增的已保存连接。","Automatically include current and future saved connections."),
             tr(zh,"只允许明确勾选的已保存连接；以后新建的连接不会自动开放。","Only explicitly selected connections are available. New connections are excluded.")],cx);
        let heading=column(4.).flex_shrink_1()
            .child(title(p,tr(zh,"允许 MCP / CLI 访问的连接","Connections available to MCP / CLI")))
            .child(caption(p,tr(zh,"选择 MCP 和 CLI 可以使用的已保存连接。即使开启完全访问，未授权的连接也会被拒绝。","Select saved connections for MCP and CLI. Unauthorized connections are denied even with full access.")).line_height(text(15.)));
        let section = |count: String| {
            card(p, 12., 9.)
                .child(
                    line()
                        .items_start()
                        .justify_between()
                        .gap(unit(12.))
                        .child(heading)
                        .child(
                            caption(p, count)
                                .line_height(text(13.))
                                .flex_none()
                                .border_1()
                                .rounded_full()
                                .border_color(p.border)
                                .text_color(p.muted)
                                .px(unit(7.))
                                .py(unit(3.)),
                        ),
                )
                .child(options)
        };
        if all {
            return section(
                tr(zh, "自动包含以后新增的连接", "Includes future connections").to_owned(),
            );
        }
        let label = tr(zh, "允许访问的连接", "Allowed connections");
        let search = self.field_control("mcp-filter", label, "", false, false, w, cx);
        let q = self.settings.text("mcp-filter", cx);
        let ids = self.store.preferences["mcpAgent"]["allowedProfileIds"].as_array();
        let mut list = column(4.)
            .p(unit(4.))
            .border_1()
            .border_color(p.border)
            .bg(p.input)
            .rounded(unit(7.));
        let mut selected = 0;
        let mut shown = 0;
        for (i, profile) in self.store.profiles.iter().enumerate() {
            let Some(id) = profile["id"]
                .as_str()
                .filter(|id| !id.is_empty())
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
            let protocol = profile["type"].as_str().unwrap_or_default().to_uppercase();
            let name = profile["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(&protocol)
                .to_owned();
            let status = if profile["hasSavedPassword"] == true {
                tr(zh, "凭据已保存", "Credentials saved")
            } else {
                tr(zh, "需要在 FileTerm 中输入", "Enter in FileTerm")
            };
            let target = format!("{protocol} · {} · {status}", masked(profile));
            let change = cx.listener(move |ws, v: &bool, w, cx| {
                if ws.agent_page(generation) {
                    ws.toggle_agent_profile(&id, *v, w, cx)
                }
            });
            list = list.child(
                crate::ui::selection::SelectionControl::new(("agent-profile", i))
                    .checked(checked)
                    .label(name.clone())
                    .into_checkbox(w, cx, change)
                    .w_full()
                    .items_center()
                    .gap(unit(9.))
                    .min_h(unit(38.))
                    .px(unit(7.))
                    .py(unit(5.))
                    .rounded(unit(5.))
                    .hover(move |d| d.bg(p.highlight.opacity(0.08)))
                    .child(
                        column(2.)
                            .flex_1()
                            .child(
                                div()
                                    .text_size(text(11.))
                                    .line_height(text(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(name),
                            )
                            .child(caption(p, target).truncate()),
                    ),
            );
        }
        let total = self.store.profiles.len();
        let count = if zh {
            format!("{selected}/{total} 条连接已选择")
        } else {
            format!("{selected}/{total} connections selected")
        };
        section(count).child(
            card(p, 11., 8.)
                .rounded(unit(9.))
                .child(
                    div()
                        .text_color(p.muted)
                        .text_size(text(11.))
                        .line_height(text(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(search)
                .child(list.when(shown == 0, |d| {
                    d.child(
                        caption(
                            p,
                            tr(
                                zh,
                                "没有匹配的已保存连接。",
                                "No saved connections match the search.",
                            ),
                        )
                        .line_height(text(14.5)),
                    )
                }))
                .when(selected == 0, |d| {
                    d.child(
                        caption(
                            p,
                            tr(
                                zh,
                                "当前没有选择连接；外部客户端请求将被拒绝。",
                                "No connections selected. External client requests will be denied.",
                            ),
                        )
                        .line_height(text(14.5)),
                    )
                }),
        )
    }
}
