use super::*;
use crate::ui::PanelButton as _;

impl Workspace {
    fn agent_snippet(
        &self,
        id: String,
        label: &'static str,
        text: String,
        available: bool,
        cx: &Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let display = text.split_whitespace().collect::<Vec<_>>().join(" ");
        row(self.palette, label, display).child(
            self.palette
                .icon_button(id)
                .size(unit(28.))
                .map(crate::ui::button_tip(tr(self.zh, "复制", "Copy")))
                .child(crate::icon("app-copy", 14., self.palette.text))
                .disabled(text.is_empty() || !available)
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.agent_page(generation) && available && !text.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        ws.settings.feedback = Some(tr(ws.zh, "已复制。", "Copied.").into());
                        cx.notify();
                    }
                })),
        )
    }
    fn agent_clients(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let setup = &self.settings.draft["setup"];
        let cli = self.settings.draft["cli"] == true;
        let host = cx.try_global::<AgentHost>();
        let supported = host.is_some_and(|v| v.cli_supported);
        let mut panel = section(
            p,
            if cli {
                tr(zh, "直接调用 CLI", "Direct CLI")
            } else {
                tr(zh, "MCP 运行与客户端", "MCP runtime and clients")
            },
        );
        if !supported {
            panel=panel.child(hint(p,tr(zh,"此构建尚未接入命令行入口。下方生成的配置仅供预览。","CLI entry points are unavailable in this build. Generated configuration is for preview only.")));
        }
        if cli {
            panel = panel.child(self.agent_snippet(
                "agent-skill".into(),
                tr(zh, "CLI 使用说明", "CLI skill"),
                SKILL.into(),
                true,
                cx,
            ));
        }
        let Some(command) = setup["filetermCommand"].as_str() else {
            return panel.child(hint(
                p,
                if self.settings.pending() {
                    tr(zh, "正在检测客户端…", "Detecting clients…")
                } else {
                    tr(zh, "客户端检测失败。", "Client detection failed.")
                },
            ));
        };
        if cli {
            return panel.child(self.agent_snippet("agent-jsonl".into(),tr(zh,"持久进程","Persistent agent"),format!("{command} cli --jsonl"),supported,cx))
                .child(self.agent_snippet("agent-help".into(),tr(zh,"单次命令","Single command"),format!("{command} cli --help"),supported,cx))
                .child(hint(p,tr(zh,"持久进程逐行接收 JSON，单次命令结束后退出。","The persistent process reads one JSON request per line. A single command exits on completion.")));
        }
        panel=panel.child(self.agent_snippet("agent-mcp".into(),tr(zh,"启动命令","Launch command"),format!("{command} mcp"),supported,cx))
            .child(hint(p,tr(zh,"请保持 FileTerm 打开。复制配置不会注册或启动客户端。","Keep FileTerm open. Copying configuration does not register or start a client.")));
        let clients = setup["clients"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if clients.is_empty() {
            return panel.child(hint(
                p,
                tr(zh, "没有可配置的客户端。", "No clients to configure."),
            ));
        }
        for client in clients {
            let Some(id) = client["id"].as_str().map(str::to_owned) else {
                continue;
            };
            let title = client["label"].as_str().unwrap_or(&id).to_owned();
            let label = if client["available"] == true {
                tr(zh, "可用", "Available")
            } else {
                tr(zh, "未检测到", "Not detected")
            };
            let details = format!(
                "{} · {label}",
                client["command"].as_str().unwrap_or_default()
            );
            let key = format!("agent-launch-{id}");
            let copy = format!("agent-copy-{id}");
            let target = config_file(&id).unwrap_or(tr(zh, "注册命令", "Registration command"));
            let config = client["setupText"].as_str().unwrap_or_default().to_string();
            let can_launch =
                host.is_some_and(|h| h.launch.is_some()) && client_launch(setup, &id).is_some();
            panel = panel
                .child(
                    row(p, title, details).child(
                        p.action_button(key)
                            .disabled(!can_launch)
                            .panel_label(tr(zh, "在本地终端启动", "Launch in local terminal"))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if !ws.agent_page(generation)
                                    || ws.settings.draft["cli"] == true
                                    || ws.settings.pending()
                                {
                                    return;
                                }
                                if let Some(launch) =
                                    cx.try_global::<AgentHost>().and_then(|h| h.launch)
                                    && let Some(request) =
                                        client_launch(&ws.settings.draft["setup"], &id)
                                {
                                    launch(ws, request, w, cx)
                                }
                            })),
                    ),
                )
                .child(self.agent_snippet(copy, target, config, supported, cx));
        }
        panel
    }
    pub(in crate::settings) fn agent_settings(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.settings.draft.is_null() {
            self.settings.draft = json!({});
        }
        if self.settings.draft["loaded"] != true && !self.settings.pending() {
            self.load_agent(cx)
        }
        let (zh, p) = (self.zh, self.palette);
        let generation = self.settings.generation;
        let tabs = Segments {
            key: "agent-modes",
            selected: usize::from(self.settings.draft["cli"] == true),
            neutral: false,
            titles: ["MCP", "CLI"],
            font: 13.,
            palette: p,
            disabled: [false; 2],
        }
        .layout_control(
            tr(zh, "接入方式", "Connection method"),
            ["agent-mcp-tab", "agent-cli-tab"],
            (
                Some(224.),
                28.,
                3.,
                2.,
                crate::ui::segmented::SegmentShape::SettingsTabs,
            ),
            None,
            cx,
            move |ws, i, cx| {
                if ws.agent_page(generation) {
                    ws.settings.draft["cli"] = (i == 1).into();
                    cx.notify()
                }
            },
        );
        panel()
            .child(self.agent_policy(w, cx))
            .child(self.agent_profiles(w, cx))
            .child(
                line().child(tabs).child(
                    p.action_button("agent-refresh")
                        .disabled(self.settings.pending())
                        .loading(self.settings.pending())
                        .panel_label(tr(zh, "重新检测", "Detect again"))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if ws.agent_page(generation) && !ws.settings.pending() {
                                ws.settings.draft["setup"] = Value::Null;
                                ws.load_agent(cx);
                                cx.notify();
                            }
                        })),
                ),
            )
            .child(self.agent_clients(cx))
    }
}
