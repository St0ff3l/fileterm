use super::{controls::*, *};
use crate::ui::unit;
use gpui_kit::component::checkbox::Checkbox;

const METRICS: [(&str, &str, &str); 11] = [
    ("load", "负载", "Load"),
    ("cpu", "CPU", "CPU"),
    ("memory", "内存", "Memory"),
    ("swap", "交换", "Swap"),
    ("disk", "磁盘", "Disk"),
    ("gpu", "GPU", "GPU"),
    ("gpuMemory", "显存", "GPU memory"),
    ("gpuTemperature", "GPU 温度", "GPU temperature"),
    ("gpuPower", "GPU 功耗", "GPU power"),
    ("processes", "进程", "Processes"),
    ("network", "网络", "Network"),
];

fn order(v: &Value, items: &[(&'static str, &'static str, &'static str)]) -> Vec<&'static str> {
    let mut out = Vec::new();
    if let Some(arr) = v.as_array() {
        for entry in arr {
            if let Some((key, _, _)) = items.iter().find(|(key, _, _)| entry == key)
                && !out.contains(key)
            {
                out.push(*key);
            }
        }
    }
    for (key, _, _) in items {
        if !out.contains(key) {
            out.push(*key);
        }
    }
    out
}

impl Workspace {
    fn order_buttons(
        &self,
        path: &'static str,
        items: &[&'static str],
        index: usize,
        cx: &Context<Self>,
    ) -> Div {
        let mut buttons = line().gap(unit(2.));
        for (direction, glyph, label) in [
            (-1, "app-arrow-up", tr(self.zh, "上移", "Move up")),
            (1, "app-arrow-down", tr(self.zh, "下移", "Move down")),
        ] {
            let Some(target) = index
                .checked_add_signed(direction)
                .filter(|&i| i < items.len())
            else {
                continue;
            };
            let mut next = items.to_vec();
            next.swap(index, target);
            buttons = buttons.child(
                self.palette
                    .icon_button((glyph, index))
                    .ghost()
                    .size(unit(24.))
                    .p_0()
                    .accessibility_label(label)
                    .child(icon(glyph, 13., self.palette.muted))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.set_preference(patch(&ws.store.preferences, path, json!(next)), w, cx)
                    })),
            );
        }
        buttons
    }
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
        for (i, key) in keys.iter().enumerate() {
            let Some((_, cn, en)) = items.iter().find(|v| v.0 == *key) else {
                continue;
            };
            let field = match *key {
                "stats" => "overviewShowStats",
                "recent" => "overviewShowRecent",
                "allConnections" => "overviewShowAllConnections",
                _ => "overviewShowQuickActions",
            };
            list = list.child(
                self.pref_check(field, tr(zh, cn, en), "", cx)
                    .child(self.order_buttons("overviewSectionOrder", &keys, i, cx)),
            );
        }
        panel()
            .child(self.mode_picker(cx))
            .when(!self.server_mode(), |d| d.child(list))
    }
    pub(super) fn terminal_settings(&mut self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let display = section(p, tr(zh, "终端显示", "Terminal display"))
            .child(self.pref_select(
                "terminalFontWeight",
                tr(zh, "终端字重", "Terminal font weight"),
                "",
                vec![
                    (json!(400), tr(zh, "常规（400）", "Regular (400)").into()),
                    (json!(500), tr(zh, "中等（500）", "Medium (500)").into()),
                    (json!(600), tr(zh, "半粗（600）", "Semi-bold (600)").into()),
                ],
                cx,
            ))
            .child(
                self.pref_select(
                    "terminalLineHeight",
                    tr(zh, "终端行高", "Line height"),
                    tr(
                        zh,
                        "调整终端行间距，可选 1.00× 到 1.50×。",
                        "Adjust line spacing from 1.00× to 1.50×.",
                    ),
                    (100..=150)
                        .step_by(5)
                        .map(|v| {
                            let n = v as f64 / 100.;
                            (json!(n), format!("{n:.2}×"))
                        })
                        .collect(),
                    cx,
                ),
            )
            .child(self.pref_check(
                "terminalZoomLocked",
                tr(zh, "锁定终端缩放", "Lock terminal zoom"),
                "",
                cx,
            ));
        let mut lines = vec![0, 1000, 3000, 6000, 10000, 20000, 50000, 100000];
        let current = self.store.preferences["terminalInteraction"]["scrollbackLines"]
            .as_u64()
            .unwrap_or(6000);
        if !lines.contains(&current) {
            lines.push(current);
            lines.sort_unstable();
        }
        let interaction = section(p, tr(zh, "回看与鼠标操作", "Scrollback and mouse"))
            .child(
                self.pref_select(
                    "terminalInteraction.scrollbackLines",
                    tr(zh, "回看行数", "Scrollback lines"),
                    tr(
                        zh,
                        "新终端保留的历史输出行数。设为 0 可关闭回看。",
                        "Number of lines to retain for new terminals. Set to 0 to disable.",
                    ),
                    lines
                        .into_iter()
                        .map(|v| (json!(v), v.to_string()))
                        .collect(),
                    cx,
                ),
            )
            .child(self.pref_check(
                "terminalInteraction.unlimitedScrollback",
                tr(zh, "不限行数", "Unlimited scrollback"),
                tr(
                    zh,
                    "持续输出会增加内存占用。",
                    "Long-running output increases memory use.",
                ),
                cx,
            ))
            .child(self.pref_check(
                "terminalInteraction.copyOnSelect",
                tr(zh, "选中即复制", "Copy on select"),
                "",
                cx,
            ))
            .child(self.pref_check(
                "terminalInteraction.rightClickPaste",
                tr(zh, "右键粘贴", "Right-click to paste"),
                "",
                cx,
            ));
        let platform = if cfg!(target_os = "windows") {
            "localTerminalShells.win32"
        } else if cfg!(target_os = "macos") {
            "localTerminalShells.darwin"
        } else {
            "localTerminalShells.linux"
        };
        let shells = self.settings.draft["shells"].as_array();
        if shells.is_none() {
            self.settings.draft["shells"] = json!(commands::app_list_local_terminal_shells());
        }
        let options = self.settings.draft["shells"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                (
                    v["shell"].clone(),
                    v["label"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        panel().child(display).child(interaction).child(
            section(p, tr(zh, "本地终端", "Local terminal")).child(self.pref_select(
                platform,
                tr(zh, "默认 Shell", "Default shell"),
                "",
                options,
                cx,
            )),
        )
    }
    pub(super) fn connection_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let defaults = &self.store.preferences["connectionDefaults"];
        let keys = order(&defaults["resourceMonitoringMetricOrder"], &METRICS);
        let current = defaults["resourceMonitoringMetrics"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut choices = div().flex().flex_wrap().gap(unit(10.));
        for (i, &key) in keys.iter().enumerate() {
            let Some((_, cn, en)) = METRICS.iter().find(|m| m.0 == key) else {
                continue;
            };
            let active = current.iter().any(|k| k == key);
            choices=choices.child(line().w(unit(188.)).justify_between().child(Checkbox::new(key).label(tr(zh,cn,en)).checked(active)
                .on_click(cx.listener(move|ws,enabled:&bool,w,cx|{
                    let mut next=ws.store.preferences["connectionDefaults"]["resourceMonitoringMetrics"].as_array().cloned().unwrap_or_default();
                    next.retain(|v|v!=key);
                    if *enabled{next.push(json!(key));}
                    ws.set_preference(json!({"connectionDefaults":{"resourceMonitoringMetrics":next}}),w,cx);
                }))).child(self.order_buttons("connectionDefaults.resourceMonitoringMetricOrder",&keys,i,cx)));
        }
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
            .child(self.pref_select("connectionDefaults.resourceMonitoringIntervalSeconds",tr(zh,"采集间隔","Sample interval"),"",[1,5,15,30,60].into_iter().map(|n|(json!(n),format!("{n} {}",tr(zh,"秒","s")))).collect(),cx))
            .child(row(p,tr(zh,"侧栏监控项","Sidebar metrics"),tr(zh,"调整显示顺序不会改变资源采集开关。","Display order does not affect monitoring.")).child(p.action_button("reset-metrics").small().label(tr(zh,"重置顺序","Reset order")).on_click(cx.listener(|ws,_,w,cx|ws.set_preference(json!({"connectionDefaults":{"resourceMonitoringMetricOrder":METRICS.map(|v|v.0)}}),w,cx)))))
            .child(choices)
            .child(self.pref_check("transferSidebarCollapsedByDefault",tr(zh,"FTP/SFTP 默认收起侧边栏","Collapse FTP/SFTP sidebar by default"),"",cx))
            .child(self.pref_check("sftpConcurrentReads",tr(zh,"SFTP 下载并发预读","SFTP concurrent reads"),"",cx))
            .child(self.pref_select("connectionDefaults.reconnectMode",tr(zh,"断线重连","Reconnect"),"",vec![(json!("none"),tr(zh,"不重连","Never").into()),(json!("enter"),tr(zh,"按回车重连","Press Enter").into()),(json!("auto"),tr(zh,"自动重连","Automatic").into())],cx))
            .child(self.pref_check("maskConnectionAddresses",tr(zh,"隐藏连接地址","Mask connection addresses"),"",cx))
            .child(line().items_end().child(field_label(p,"SSH Agent").child(agent)).child(p.action_button("save-agent-path").label(tr(zh,"保存","Save")).on_click(cx.listener(|ws,_,w,cx|{
                let path=ws.settings.text("agent-socket",cx);
                ws.set_preference(json!({"connectionDefaults":{"sshAgentSocketPath":path}}),w,cx);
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
