use super::{controls::*, *};
use crate::ui::unit;
use gpui_kit::component::checkbox::Checkbox;

use super::metrics::{Cards, SortList, order};
use std::rc::Rc;
impl Workspace {
    pub(super) fn workspace_settings(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let items = [
            ("stats", "显示连接统计", "Connection statistics"),
            ("recent", "显示最近使用", "Recent connections"),
            ("allConnections", "显示所有连接", "All connections"),
            ("quickActions", "显示快速操作", "Quick actions"),
        ];
        let keys = order(&self.store.preferences["overviewSectionOrder"], &items);
        let mut list = section(p, tr(zh, "概览内容", "Overview content")).child(hint(
            p,
            tr(
                zh,
                "选择概览页显示的内容，并调整模块顺序。",
                "Choose and reorder the sections shown on the overview.",
            ),
        ));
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
            let field = match *key {
                "stats" => "overviewShowStats",
                "recent" => "overviewShowRecent",
                "allConnections" => "overviewShowAllConnections",
                _ => "overviewShowQuickActions",
            };
            list = list.child(sortable.item(
                self.pref_check(field, tr(zh, cn, en), "", cx),
                key,
                tr(zh, cn, en),
                p,
                cx,
            ));
        }
        panel()
            .child(self.mode_picker(cx))
            .when(!self.server_mode(), |d| d.child(list))
    }
    pub(super) fn commit_agent_socket(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.tab != "connections"
            || !self.settings.fields.contains_key("agent-socket")
        {
            return;
        }
        let raw = self.settings.text("agent-socket", cx);
        let value = raw.trim();
        if self.store.preferences["connectionDefaults"]["sshAgentSocketPath"] != value {
            self.set_preference(
                json!({"connectionDefaults":{"sshAgentSocketPath":value}}),
                w,
                cx,
            );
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
        .render(p, zh, cx);
        let interval = crate::ui::select::select(
            "connectionDefaults.resourceMonitoringIntervalSeconds",
            defaults["resourceMonitoringIntervalSeconds"].clone(),
            [1, 5, 15, 30, 60]
                .into_iter()
                .map(|n| (json!(n), format!("{n} {}", tr(zh, "秒", "s"))))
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
        .compact(!enabled);
        let path = defaults["sshAgentSocketPath"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let agent = self.settings_input("agent-socket", "SSH Agent", &path, false, w, cx);
        panel().child(section(p,tr(zh,"连接默认值","Connection defaults"))
            .child(hint(p,tr(zh,"默认值用于新建连接，已有连接可单独设置。","Defaults apply to new connections. Existing profiles have their own settings.")))
            .child(self.pref_check("connectionDefaults.terminalCommandCompletion",tr(zh,"使用 FileTerm 命令候选","Use FileTerm command suggestions"),"",cx))
            .child(self.pref_check("connectionDefaults.useEmptyPassword",tr(zh,"使用空密码认证","Authenticate with an empty password"),tr(zh,"仅适用于明确允许空密码的可信测试服务器。","Use only on trusted test servers that allow empty passwords."),cx))
            .child(self.pref_check("connectionDefaults.enableExecChannel",tr(zh,"启用后台命令通道（Exec）","Enable background command channel (Exec)"),"",cx))
            .child(self.pref_check("connectionDefaults.enableResourceMonitoring",tr(zh,"资源监控","Resource monitoring"),"",cx))
            .child(row(p,tr(zh,"采集间隔","Sample interval"),"").child(div().w(unit(168.)).child(interval)))
            .child(choices)
            .child(self.pref_check("connectionDefaults.legacyAlgorithms",tr(zh,"兼容旧版 SSH 算法","Legacy SSH algorithms"),tr(zh,"仅用于需要兼容的旧设备。","Only for devices that require legacy compatibility."),cx))
            .child(self.pref_check("transferSidebarCollapsedByDefault",tr(zh,"FTP/SFTP 默认收起侧边栏","Collapse FTP/SFTP sidebar by default"),"",cx))
            .child(self.pref_check("sftpConcurrentReads",tr(zh,"SFTP 下载并发预读","SFTP concurrent reads"),"",cx))
            .child(self.pref_select("connectionDefaults.reconnectMode",tr(zh,"断线重连","Reconnect"),"",vec![(json!("none"),tr(zh,"不重连","Never").into()),(json!("enter"),tr(zh,"按回车重连","Press Enter").into()),(json!("auto"),tr(zh,"自动重连","Automatic").into())],cx))
            .child(self.pref_check("maskConnectionAddresses",tr(zh,"隐藏连接地址","Mask connection addresses"),"",cx))
            .child(line().items_end().child(field_label(p,"SSH Agent").child(agent)).child(p.action_button("save-agent-path").label(tr(zh,"保存","Save")).on_click(cx.listener(|ws,_,w,cx|{
                ws.commit_agent_socket(w,cx);
            })))))
    }
    pub(super) fn agent_settings(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mut scope = section(p, tr(zh, "连接范围", "Connection scope")).child(self.pref_select(
            "mcpAgent.connectionScope",
            tr(zh, "允许访问的连接", "Allowed profiles"),
            "",
            vec![
                (
                    json!("selected-connections"),
                    tr(zh, "指定连接", "Selected profiles").into(),
                ),
                (
                    json!("all-saved-connections"),
                    tr(zh, "所有已保存连接", "All saved profiles").into(),
                ),
            ],
            cx,
        ));
        if self.store.preferences["mcpAgent"]["connectionScope"] == "selected-connections" {
            let selected = &self.store.preferences["mcpAgent"]["allowedProfileIds"];
            for (index, profile) in self.store.profiles.iter().enumerate() {
                let Some(id) = profile["id"].as_str().map(str::to_string) else {
                    continue;
                };
                let active = selected
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|v| v == &id));
                let title = profile["name"].as_str().unwrap_or_default().to_string();
                scope = scope.child(
                    Checkbox::new(("agent-profile", index))
                        .label(title)
                        .checked(active)
                        .on_click(cx.listener(move |ws, value: &bool, w, cx| {
                            let mut ids = ws.store.preferences["mcpAgent"]["allowedProfileIds"]
                                .as_array()
                                .cloned()
                                .unwrap_or_default();
                            ids.retain(|v| v != &id);
                            if *value {
                                ids.push(json!(id));
                            }
                            ws.set_preference(json!({"mcpAgent":{"allowedProfileIds":ids}}), w, cx);
                        })),
                );
            }
        }
        panel()
            .child(section(p, "MCP / CLI").child(self.pref_select(
                "mcpAgent.operationPolicy",
                tr(zh, "操作策略", "Operation policy"),
                tr(
                    zh,
                    "完全访问会允许外部客户端执行高风险操作。",
                    "Full access permits high-risk operations from external clients.",
                ),
                vec![
                    (json!("read-only"), tr(zh, "只读", "Read only").into()),
                    (
                        json!("basic-safe-operations"),
                        tr(zh, "基础安全操作", "Basic safe operations").into(),
                    ),
                    (
                        json!("full-access"),
                        tr(zh, "完全访问", "Full access").into(),
                    ),
                ],
                cx,
            )))
            .child(scope)
    }
    pub(super) fn language_settings(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let mut items = section(p, tr(self.zh, "语言", "Language"));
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
                    .h(unit(44.))
                    .px(unit(14.))
                    .border_1()
                    .rounded(unit(6.))
                    .border_color(if active { p.highlight } else { p.border })
                    .when(active, |d| d.bg(p.hover))
                    .hover(|d| d.bg(p.hover))
                    .focus_visible(|d| d.border_color(p.highlight))
                    .child(title)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.set_preference(json!({"locale":key}), w, cx)
                    }))
                    .test_support(),
            );
        }
        panel().child(items)
    }
    pub(super) fn about_settings(&self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        panel()
            .child(
                section(p, tr(zh, "关于 FileTerm", "About FileTerm"))
                    .child(
                        row(p, tr(zh, "应用版本", "Version"), "")
                            .child(format!("v{}", self.store.version())),
                    )
                    .child(row(p, tr(zh, "运行环境", "Platform"), "").child(format!(
                        "{} ({}) · GPUI",
                        std::env::consts::OS,
                        std::env::consts::ARCH
                    ))),
            )
            .child(
                section(p, tr(zh, "界面字体", "Interface font"))
                    .child("HarmonyOS Sans · Copyright 2021 Huawei Device Co., Ltd."),
            )
            .child(
                section(p, tr(zh, "开源致谢", "Open source acknowledgments")).children(
                    [
                        ("GPUI", "https://github.com/zed-industries/zed"),
                        (
                            "GPUI Component",
                            "https://github.com/longbridge/gpui-component",
                        ),
                        ("FileTerm", "https://github.com/St0ff3l/fileterm"),
                    ]
                    .map(|(name, url)| {
                        Button::new(name)
                            .ghost()
                            .label(name)
                            .on_click(move |_, _, cx| cx.open_url(url))
                    }),
                ),
            )
    }
}
