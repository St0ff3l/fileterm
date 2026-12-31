use super::*;
use crate::ui::{PanelButton as _, mono};
use gpui_kit::base::SelectableText;

pub(super) fn column(gap: f32) -> Div {
    div().flex().flex_col().flex_none().min_w_0().gap(unit(gap))
}

pub(super) fn card(p: Palette, padding: f32, gap: f32) -> Div {
    column(gap)
        .border_1()
        .border_color(p.border)
        .rounded(unit(10.))
        .bg(p.card)
        .p(unit(padding))
}

fn keep_open(p: Palette, body: Div) -> Div {
    card(p, 12., 11.)
        .py(unit(10.))
        .flex_row()
        .items_start()
        .child(icon("app-server", 15., p.faint))
        .child(body)
}

pub(super) fn title(p: Palette, label: impl Into<SharedString>) -> Div {
    div()
        .text_color(p.text)
        .text_size(text(12.))
        .line_height(text(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}

pub(super) fn caption(p: Palette, label: impl Into<SharedString>) -> Div {
    div()
        .text_color(p.faint)
        .text_size(text(10.))
        .line_height(text(14.))
        .child(label.into())
}

fn description(p: Palette, heading: &'static str, body: &'static str) -> Div {
    column(4.).flex_shrink_1().child(title(p, heading)).child(
        div()
            .text_color(p.faint)
            .text_size(text(11.))
            .line_height(text(16.5))
            .child(body),
    )
}

// Match the single-line file preview. Whitespace inside a quoted path is significant.
fn config_preview(source: &str) -> String {
    source
        .split('\n')
        .map(|s| s.trim_matches([' ', '\t', '\r']))
        .collect::<Vec<_>>()
        .join(" ")
}

struct Snippet {
    id: String,
    content: String,
    config: bool,
    copy: &'static str,
    copied: &'static str,
}

impl Workspace {
    fn agent_snippet(&self, snippet: Snippet, enabled: bool, cx: &Context<Self>) -> Div {
        let Snippet {
            id,
            content,
            config,
            copy,
            copied,
        } = snippet;
        let p = self.palette;
        let generation = self.settings.generation;
        let preview = if config {
            config_preview(&content)
        } else {
            content.clone()
        };
        div()
            .flex()
            .items_center()
            .min_w_0()
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .bg(p.terminal_surface)
            .child(
                div()
                    .id(format!("{id}-code"))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .when(config, |d| {
                        d.focusable().tab_stop(true).aria_label(copy).font(mono(cx))
                    })
                    .cursor_text()
                    .py(unit(8.))
                    .pl(unit(9.))
                    .pr(unit(4.))
                    .text_color(p.muted)
                    .text_size(text(10.))
                    .line_height(text(14.))
                    .child(SelectableText::new(format!("{id}-selection"), preview)),
            )
            .child(
                div().m(unit(3.)).flex_none().child(
                    p.flat_button(id, cx)
                        .size(unit(28.))
                        .p_0()
                        .flex_none()
                        .map(crate::ui::button_tip(copy))
                        .child(icon("app-copy", 14., p.faint))
                        .disabled(!enabled || content.is_empty())
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if enabled && !content.is_empty() && ws.agent_page(generation) {
                                cx.write_to_clipboard(ClipboardItem::new_string(content.clone()));
                                ws.settings.feedback = Some(copied.into());
                                cx.notify()
                            }
                        })),
                ),
            )
    }

    fn agent_cli(&self, command: &str, supported: bool, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let mut commands = column(8.);
        for (key, label, content, copy, copied) in [
            (
                "agent-skill",
                tr(
                    zh,
                    "第一步：先读取 FileTerm CLI Skill",
                    "First: read the FileTerm CLI Skill",
                ),
                SKILL.to_owned(),
                tr(zh, "复制 CLI Skill 链接", "Copy CLI Skill URL"),
                tr(zh, "CLI Skill 链接已复制", "CLI Skill URL copied"),
            ),
            (
                "agent-jsonl",
                tr(
                    zh,
                    "AI 默认：常驻 CLI JSONL 命令",
                    "AI default: persistent CLI JSONL command",
                ),
                format!("{command} cli --jsonl"),
                tr(
                    zh,
                    "复制常驻 CLI JSONL 命令",
                    "Copy persistent CLI JSONL command",
                ),
                tr(
                    zh,
                    "常驻 CLI JSONL 命令已复制",
                    "Persistent CLI JSONL command copied",
                ),
            ),
            (
                "agent-help",
                tr(
                    zh,
                    "手动 CLI 参考（fileterm cli --help）",
                    "Manual CLI reference (fileterm cli --help)",
                ),
                format!("{command} cli --help"),
                tr(zh, "复制手动 CLI 参考", "Copy manual CLI reference"),
                tr(zh, "手动 CLI 参考已复制", "Manual CLI reference copied"),
            ),
        ] {
            commands = commands.child(column(5.).child(caption(p, label)).child(
                self.agent_snippet(
                    Snippet {
                        id: key.into(),
                        content,
                        config: false,
                        copy,
                        copied,
                    },
                    key == "agent-skill" || supported,
                    cx,
                ),
            ));
        }
        let modes = description(
            p,
            tr(zh, "CLI 的两种调用模式", "Two FileTerm CLI modes"),
            tr(
                zh,
                "一次性模式 `fileterm cli <command>` 每次调用启动一个新的 CLI 进程，执行一次请求后退出。它会在 GUI 启动前分流，不会打开新的 FileTerm 窗口。JSONL 模式 `fileterm cli --jsonl` 使用同一个可执行文件和同一套权限/bridge，保持一个 stdin/stdout 进程，用 request ID 和 worker pool 处理多次请求，直到 stdin 关闭。AI Agent 只需启动一次 JSONL 模式，不要按每个动作重新启动一次性 CLI。",
                "One-shot commands run once and exit without opening a window. JSONL reuses one process and the same bridge and permissions, serving requests by ID until stdin closes. Start it once per agent session.",
            ),
        );
        let intro = description(
            p,
            "FileTerm CLI",
            tr(
                zh,
                "请先读取下方第一项 FileTerm CLI Skill。AI Agent 默认使用 `fileterm cli --jsonl`。一次性 CLI 使用 `fileterm cli <command>`，仅供用户手动调试和 shell 脚本。",
                "Read the first FileTerm CLI Skill below. AI Agents should use `fileterm cli --jsonl`. One-shot CLI uses `fileterm cli <command>` and is for user-run debugging and shell scripts.",
            ),
        );
        card(p, 12., 10.)
            .child(intro)
            .child(commands.child(keep_open(p, modes)))
    }

    fn agent_client_card(
        &self,
        client: &Value,
        supported: bool,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let (p, zh) = (self.palette, self.zh);
        let generation = self.settings.generation;
        let id = client["id"].as_str()?.to_string();
        let available = client["available"] == true;
        let config = config_file(&id);
        let snippet = Snippet {
            id: format!("agent-copy-{id}"),
            content: client["setupText"].as_str().unwrap_or_default().to_owned(),
            config: config.is_some(),
            copy: if config.is_some() {
                tr(zh, "复制 MCP 配置", "Copy MCP configuration")
            } else {
                tr(zh, "复制注册命令", "Copy registration command")
            },
            copied: if config.is_some() {
                tr(zh, "MCP 配置已复制", "MCP configuration copied")
            } else {
                tr(zh, "注册命令已复制", "Registration command copied")
            },
        };
        let name = client["label"].as_str().unwrap_or(&id).to_owned();
        let status = if available {
            tr(zh, "已检测到", "Detected")
        } else {
            tr(zh, "未检测到", "Not detected")
        };
        let note = match config {
            Some(file) => {
                if zh {
                    format!("合并到 {file}，更新 fileterm-gpui 条目。工具超时为 600 秒。")
                } else {
                    format!(
                        "Merge into {file}, updating the fileterm-gpui entry. Tool timeout is 600 seconds."
                    )
                }
            }
            None => tr(
                zh,
                "仅复制命令，请在本机 shell 中执行。",
                "This only copies a command. Run it in your local shell.",
            )
            .to_owned(),
        };
        let launch = cx.try_global::<AgentHost>().and_then(|h| h.launch);
        let enabled = launch.is_some()
            && !self.settings.pending()
            && client_launch(&self.settings.draft["setup"], &id).is_some();
        let button = p
            .action_button(format!("agent-launch-{id}"))
            .small()
            .flex_none()
            .px(unit(9.))
            .disabled(!enabled)
            .map(crate::ui::button_tip(if available {
                tr(
                    zh,
                    "在新的可见本地终端中启动外部客户端，登录、密码和确认只在该终端中交互。",
                    "Launch the client in a new visible local terminal. Sign in and confirm there.",
                )
            } else {
                status
            }))
            .child(icon("app-terminal-file", 14., p.text))
            .compact_label(tr(zh, "在 FileTerm 中启动", "Launch in FileTerm"))
            .on_click(cx.listener(move |ws, _, w, cx| {
                if ws.agent_page(generation)
                    && ws.settings.draft["cli"] != true
                    && !ws.settings.pending()
                    && let Some(launch) = cx.try_global::<AgentHost>().and_then(|h| h.launch)
                    && let Some(request) = client_launch(&ws.settings.draft["setup"], &id)
                {
                    launch(ws, request, w, cx)
                }
            }));
        Some(
            card(p, 11., 8.)
                .child(
                    line()
                        .items_start()
                        .justify_between()
                        .gap(unit(10.))
                        .child(column(3.).child(title(p, name)).child(caption(p, status)))
                        .child(
                            caption(p, client["command"].as_str().unwrap_or_default().to_owned())
                                .font(mono(cx))
                                .rounded_full()
                                .border_1()
                                .border_color(p.border)
                                .py(unit(3.))
                                .px(unit(6.))
                                .when(available, |d| {
                                    d.text_color(p.success)
                                        .border_color(p.border.blend(p.success.opacity(0.55)))
                                }),
                        ),
                )
                .child(self.agent_snippet(snippet, supported, cx))
                .child(
                    line()
                        .gap(unit(10.))
                        .child(caption(p, note).min_w_0().flex_1())
                        .child(button),
                ),
        )
    }

    fn agent_clients(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let setup = &self.settings.draft["setup"];
        let supported = cx
            .try_global::<AgentHost>()
            .is_some_and(|v| v.cli_supported);
        let mut panel = column(16.);
        if !supported {
            panel=panel.child(hint(p,tr(zh,"此构建尚未接入命令行入口。下方生成的配置仅供预览。","CLI entry points are unavailable in this build. Generated configuration is for preview only.")));
        }
        let Some(command) = setup["filetermCommand"].as_str() else {
            return if self.settings.pending() {
                panel.child(hint(p, tr(zh, "正在检测客户端…", "Detecting clients…")))
            } else {
                panel.child(hint(
                    p,
                    tr(zh, "客户端检测失败。", "Client detection failed."),
                ))
            };
        };
        if self.settings.draft["cli"] == true {
            return panel.child(self.agent_cli(command, supported, cx));
        }
        let launch = Snippet {
            id: "agent-mcp".into(),
            content: format!("{command} mcp"),
            config: false,
            copy: tr(
                zh,
                "复制通用 MCP 启动命令",
                "Copy generic MCP launch command",
            ),
            copied: tr(
                zh,
                "通用 MCP 启动命令已复制",
                "Generic MCP launch command copied",
            ),
        };
        let mut clients = column(8.).child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .text_size(text(11.))
                .line_height(text(16.))
                .child(tr(zh, "本机客户端", "Local clients")),
        );
        let rows = setup["clients"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if rows.is_empty() {
            clients = clients.child(hint(
                p,
                tr(zh, "没有可配置的客户端。", "No clients to configure."),
            ));
        }
        clients = clients.children(
            rows.iter()
                .filter_map(|c| self.agent_client_card(c, supported, cx)),
        );
        let intro = description(
            p,
            tr(zh, "FileTerm MCP 本机桥接", "FileTerm MCP local bridge"),
            tr(
                zh,
                "MCP 或 CLI 通过本机回环连接已运行的 FileTerm，外部客户端应复用桥接进程，连接凭据和 SSH 会话始终留在应用内。",
                "MCP or CLI connects to the running FileTerm app over local loopback. External clients should reuse one bridge process. Credentials and SSH sessions always remain in the app.",
            ),
        );
        let reminder = description(
            p,
            tr(zh, "保持 FileTerm 运行", "Keep FileTerm running"),
            tr(
                zh,
                "MCP/CLI 桥接进程连接已运行的 FileTerm，请让外部客户端复用同一进程，不要为每个动作重新启动。应用退出或重启后，客户端需要重试。",
                "The MCP/CLI bridge connects to the running FileTerm. Reuse a single process across operations and retry when FileTerm exits or restarts.",
            ),
        );
        panel
            .child(
                card(p, 12., 11.)
                    .flex_row()
                    .items_start()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(unit(30.))
                            .rounded(unit(9.))
                            .bg(p.card.blend(p.folder.opacity(0.14)))
                            .child(icon("app-terminal-file", 17., p.folder)),
                    )
                    .child(intro),
            )
            .child(
                card(p, 11., 8.)
                    .child(title(p, "FileTerm MCP"))
                    .child(self.agent_snippet(launch, supported, cx)),
            )
            .child(clients)
            .child(keep_open(p, reminder))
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
        panel()
            .gap(unit(16.))
            .child(
                column(12.)
                    .child(self.agent_policy(w, cx))
                    .child(self.agent_profiles(w, cx)),
            )
            .child(self.agent_connection_tabs(cx))
    }

    pub(super) fn agent_connection_tabs(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.palette);
        let generation = self.settings.generation;
        let mut palette = p;
        palette.section = p.card;
        let tabs = Segments {
            key: "agent-modes",
            selected: usize::from(self.settings.draft["cli"] == true),
            neutral: true,
            titles: ["MCP", "CLI"],
            font: 13.,
            palette,
            disabled: [false; 2],
        }
        .layout_control(
            tr(
                zh,
                "外部客户端接入方式",
                "External client connection method",
            ),
            ["agent-mcp-tab", "agent-cli-tab"],
            (
                Some(128.),
                25.,
                4.,
                4.,
                crate::ui::segmented::SegmentShape::SettingsTabs,
            ),
            None,
            cx,
            move |ws, i, cx| {
                if ws.agent_page(generation) {
                    ws.settings.draft["cli"] = (i == 1).into();
                    ws.settings.feedback = None;
                    cx.notify();
                }
            },
        )
        .bg(p.sidebar);
        column(16.)
            .child(line().child(tabs).when(
                self.settings.draft["loaded"] == true && self.settings.draft["setup"].is_null(),
                |d| {
                    d.child(
                        p.action_button("agent-refresh")
                            .disabled(self.settings.pending())
                            .loading(self.settings.pending())
                            .panel_label(tr(zh, "重新检测", "Detect again"))
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if ws.agent_page(generation) && !ws.settings.pending() {
                                    ws.load_agent(cx);
                                    cx.notify();
                                }
                            })),
                    )
                },
            ))
            .child(self.agent_clients(cx))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn preview_preserves_spaces_in_quoted_paths() {
        assert_eq!(
            super::config_preview("[server]\r\n  command = \"A  B\"\n\targs = []"),
            "[server] command = \"A  B\" args = []"
        );
    }
}
