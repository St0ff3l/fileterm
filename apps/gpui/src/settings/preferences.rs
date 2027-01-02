use super::{controls::*, *};
use crate::ui::unit;

use super::metrics::{Cards, SortList, order};
use std::rc::Rc;
impl Workspace {
    pub(super) fn workspace_settings(&self, w: &Window, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let items = [
            ("stats", "显示连接统计", "Show connection statistics"),
            ("recent", "显示最近使用", "Show recently used"),
            ("allConnections", "显示所有连接", "Show all connections"),
            ("quickActions", "显示快速操作", "Show quick actions"),
        ];
        let keys = order(&self.store.preferences["overviewSectionOrder"], &items);
        let overview = section(p, tr(zh, "概览内容", "Overview Content")).child(hint(
            p,
            tr(
                zh,
                "选择概览页显示的内容，并拖动卡片调整模块顺序。",
                "Choose what appears on the overview page and drag cards to reorder the sections.",
            ),
        ).mt(unit(-4.)));
        let mut list = div().flex().flex_col().gap(unit(10.));
        let generation = self.settings.generation;
        let sortable = SortList {
            zh,
            field: "overviewSectionOrder",
            owner: format!("overview:{generation}"),
            keys: keys.clone(),
            enabled: true,
            update: Rc::new(move |ws, k, v, w, cx| {
                if ws.settings_current(generation)
                    && ws.settings.tab == "workspace"
                    && !ws.server_mode()
                {
                    ws.set_preference(json!({(k):v}), w, cx);
                }
            }),
        };
        for key in &keys {
            let Some((_, cn, en)) = items.iter().find(|v| v.0 == *key) else {
                continue;
            };
            let (field, detail) = match *key {
                "stats" => (
                    "overviewShowStats",
                    tr(
                        zh,
                        "显示总连接数、SSH、Secure FTP 和 FTP 统计卡片。",
                        "Show the total, SSH, Secure FTP, and FTP statistic cards.",
                    ),
                ),
                "recent" => (
                    "overviewShowRecent",
                    tr(
                        zh,
                        "在概览页显示最近连接过的主机，最多显示 6 个。",
                        "Show up to 6 hosts recently connected to on the overview page.",
                    ),
                ),
                "allConnections" => (
                    "overviewShowAllConnections",
                    tr(
                        zh,
                        "在概览页显示全部连接，并可通过拖动调整顺序。",
                        "Show every connection on the overview page and drag to reorder them.",
                    ),
                ),
                _ => (
                    "overviewShowQuickActions",
                    tr(
                        zh,
                        "在概览页显示本地终端、管理器和文档等快捷入口。",
                        "Show shortcuts for the local terminal, managers, and documentation.",
                    ),
                ),
            };
            list = list.child(sortable.item(
                self.pref_check(field, tr(zh, cn, en), detail, cx),
                key,
                tr(zh, cn, en),
                p,
                cx,
            ));
        }
        panel()
            .child(self.mode_picker(crate::ui::design(w.viewport_size().width) <= 640., cx))
            .when(!self.server_mode(), |d| d.child(overview.child(list)))
    }
    pub(super) fn commit_agent_socket(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.tab != "connections"
            || !self.settings.fields.contains_key("agent-socket")
        {
            return;
        }
        if self
            .settings
            .defer_conflicted_field("agent-socket", self.zh)
        {
            cx.notify();
            return;
        }
        let raw = self.settings.text("agent-socket", cx);
        let value = raw.trim();
        if self.store.preferences["connectionDefaults"]["sshAgentSocketPath"] != value
            && !self.persist_preference(
                json!({"connectionDefaults":{"sshAgentSocketPath":value}}),
                w,
                cx,
            )
        {
            return;
        }
        let value = self.store.preferences["connectionDefaults"]["sshAgentSocketPath"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if value != raw {
            self.settings.fields["agent-socket"].update(cx, |s, cx| s.set_value(value, w, cx));
        }
    }
    pub(super) fn connection_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let defaults = &self.store.preferences["connectionDefaults"];
        let enabled = defaults["enableResourceMonitoring"] == true;
        let generation = self.settings.generation;
        let choices = Cards {
            owner: format!("defaults:{generation}"),
            values: defaults,
            fallback: &self.store.preferences,
            enabled,
            update: Rc::new(move |ws, key, v, w, cx| {
                if ws.settings_current(generation)
                    && ws.settings.tab == "connections"
                    && ws.store.preferences["connectionDefaults"]["enableResourceMonitoring"]
                        == true
                {
                    ws.set_preference(json!({"connectionDefaults":{(key):v}}), w, cx);
                }
            }),
        }
        .render(p, zh, w, cx);
        let interval = crate::ui::select::select(
            "connectionDefaults.resourceMonitoringIntervalSeconds",
            defaults["resourceMonitoringIntervalSeconds"].clone(),
            [1, 5, 15, 30, 60]
                .into_iter()
                .map(|n| {
                    (
                        json!(n),
                        match n {
                            1 => tr(zh, "1 秒（实时）", "1 second (real-time)").into(),
                            15 => tr(zh, "15 秒（低频）", "15 seconds (low frequency)").into(),
                            _ => format!("{n} {}", tr(zh, "秒", "seconds")),
                        },
                    )
                })
                .collect(),
            p,
            cx,
            move |ws, v, w, cx| {
                if ws.settings_current(generation)
                    && ws.store.preferences["connectionDefaults"]["enableResourceMonitoring"]
                        == true
                {
                    ws.set_preference(
                        json!({"connectionDefaults":{"resourceMonitoringIntervalSeconds":v}}),
                        w,
                        cx,
                    );
                }
            },
        )
        .disabled(!enabled);
        let path = defaults["sshAgentSocketPath"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let current = defaults["reconnectMode"].clone();
        let modes = [
            (
                "none",
                tr(zh, "不自动重连", "No auto-reconnect"),
                tr(
                    zh,
                    "断线后不做任何操作，需手动点击重连按钮。",
                    "After a disconnect, use the reconnect button to reconnect manually.",
                ),
            ),
            (
                "enter",
                tr(zh, "回车重连", "Press Enter to reconnect"),
                tr(
                    zh,
                    "断线后在终端按回车手动触发重新连接。",
                    "After a disconnect, press Enter in the terminal to reconnect.",
                ),
            ),
            (
                "auto",
                tr(zh, "断线后自动重连", "Auto-reconnect on disconnect"),
                tr(
                    zh,
                    "会话意外断线时后台自动重新连接。主动关闭标签不会触发重连。",
                    "Reconnect in the background if a session drops unexpectedly. Closing the tab intentionally will not trigger a reconnect.",
                ),
            ),
        ];
        let selected = modes.iter().find(|m| current == m.0).map(|m| m.0);
        let reconnect = radio_options(
            p,
            "global-reconnect-mode",
            modes,
            selected,
            false,
            cx.listener(move |ws, mode: &&str, w, cx| {
                if ws.settings_current(generation)
                    && ws.settings.tab == "connections"
                    && ws.store.preferences["connectionDefaults"]["reconnectMode"] == current
                {
                    ws.set_preference(json!({"connectionDefaults":{"reconnectMode":mode}}), w, cx)
                }
            }),
        );
        let socket = tr(zh, "Agent socket 路径", "Agent socket path");
        let agent = self.settings_input("agent-socket", socket, &path, false, w, cx);
        panel().child(section(p,tr(zh,"连接默认值","Connection defaults")).gap(unit(12.))
            .child(hint(p,tr(zh,"SSH 默认值用于新建连接。文件区域显示模式和 SFTP 并发预读适用于所有连接。","SSH defaults apply to new connections. File area display and SFTP read-ahead apply to all connections.")))
            .child(div().flex().flex_col().gap(unit(8.)).child(div().font_weight(FontWeight::SEMIBOLD).child(tr(zh,"高级设置","Advanced settings")))
            .child(div().flex().flex_col().border_1().border_color(p.border).rounded(unit(8.)).overflow_hidden()
            .child(self.pref_check("connectionDefaults.terminalCommandCompletion",tr(zh,"使用 FileTerm 命令候选","Use FileTerm command suggestions"),tr(zh,"默认开启，在 SSH 终端显示 FileTerm 的命令、历史和路径候选。Tab 填入，Esc 关闭；不会执行命令。关闭后使用远端终端自身的补全。默认值用于新建连接，各连接可单独设置。","Show command, history and path suggestions in SSH terminals. Tab inserts and Esc dismisses. Turn off to use remote shell completion."),cx))
            .child(self.pref_check("connectionDefaults.useEmptyPassword",tr(zh,"使用空密码认证","Authenticate with an empty password"),tr(zh,"仅适用于明确允许空密码的可信测试服务器。启用后不会发送或保留已保存密码。","Use only on trusted test servers that allow empty passwords."),cx).border_t_1().border_color(p.border))
            .child(self.pref_check("connectionDefaults.enableExecChannel",tr(zh,"启用后台命令通道（Exec）","Enable background command channel (Exec)"),tr(zh,"用于读取系统信息、root 文件视图、终端目录跟随和用户状态同步。它会额外建立一条 SSH 命令连接；仅在连接后立即断开时才建议关闭。","Open an extra SSH command connection for system info, root file access, terminal directory tracking and user state sync."),cx).border_t_1().border_color(p.border))
            .child(self.pref_check("connectionDefaults.enableResourceMonitoring",tr(zh,"资源监控","Resource monitoring"),tr(zh,"关闭后不采集此连接的资源数据，连接工作区仅保留窄侧栏。开启后按所选频率低开销采集。","Collect system metrics at the selected interval. Turning monitoring off preserves the selected cards and their order."),cx).border_t_1().border_color(p.border))
            .child(line().pl(unit(34.)).gap(unit(8.)).text_color(p.muted).text_size(crate::ui::text(12.)).pb(unit(14.)).child(tr(zh,"采集间隔","Sample interval")).child(div().w(unit(180.)).child(interval)))
            .child(choices.pl(unit(34.)).pr(unit(12.)).pb(unit(12.)))))
            .child(self.pref_check("transferSidebarCollapsedByDefault",tr(zh,"FTP/SFTP 默认收起侧边栏","Collapse FTP/SFTP sidebar by default"),tr(zh,"FTP/SFTP 会话默认收起左侧侧边栏。手动调整过的会话保持当前状态。","FTP/SFTP sessions start with the left sidebar collapsed. Sessions you adjust manually keep their current state."),cx))
            .child(self.pref_check("sftpConcurrentReads",tr(zh,"SFTP 下载并发预读","SFTP concurrent reads"),tr(zh,"并发读取、按序写入，适合 VPN 等高延迟网络。开始或继续下载时生效。若不兼容，请关闭后重试。","Read blocks in parallel and write them in order on high-latency links. Applies to new and resumed downloads. Turn off if your server has trouble."),cx))
            .child(self.pref_check("connectionDefaults.legacyAlgorithms",tr(zh,"兼容旧版 SSH 算法","Legacy SSH algorithms"),tr(zh,"这会降低连接安全性。仅用于可信且需要兼容的旧设备。","This reduces connection security. Use only for trusted legacy devices that require compatibility."),cx)))
            .child(section(p,tr(zh,"SSH Agent 设置","SSH Agent settings"))
                .child(field_label(p,socket).child(agent))
                .child(hint(p,tr(zh,"用于 Agent 认证的 Unix socket，Windows 使用命名管道。留空时使用 SSH_AUTH_SOCK。SSH 配置中的 IdentityAgent 优先生效。","Unix socket for agent authentication, or a named pipe on Windows. Leave empty to use SSH_AUTH_SOCK. IdentityAgent in SSH config takes precedence."))))
            .child(section(p,tr(zh,"可靠性","Reliability"))
                .child(field_label(p,tr(zh,"断线行为","Disconnect behavior")).child(reconnect)))
    }
    pub(super) fn language_settings(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let generation = self.settings.generation;
        let mut items = line().flex_wrap().gap(unit(8.));
        for (key, title) in [("zhCN", "简体中文"), ("enUS", "English")] {
            let active = self.store.preferences["locale"] == key;
            items = items.child(
                div()
                    .id(key)
                    .role(Role::Button)
                    .aria_label(title)
                    .aria_selected(active)
                    .tab_index(0)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .h(unit(32.))
                    .px(unit(14.))
                    .border_1()
                    .rounded(unit(6.))
                    .border_color(if active { p.highlight } else { p.border })
                    .when(active, |d| d.bg(p.hover))
                    .hover(|d| d.bg(p.hover))
                    .focus_visible(|d| d.border_color(p.highlight))
                    .child(title)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if ws.settings_current(generation) && ws.settings.tab == "language" {
                            ws.set_preference(json!({"locale":key}), w, cx)
                        }
                    }))
                    .test_support(),
            );
        }
        panel().child(section(p, tr(self.zh, "语言", "Language")).child(items))
    }
}
