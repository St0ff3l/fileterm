use crate::ui::unit;
use gpui_kit::{
    Context, Div, FontWeight, KeyDownEvent, Role, Window, WindowControlArea,
    base::FocusTrapElement,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    px,
};
use serde_json::Value;

use super::{
    Choice,
    fields::{Form, group, row},
    protocol,
};
use crate::{Workspace, icon, tr};

impl Workspace {
    pub(crate) fn editor(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_center()
            .occlude()
            .bg(self.palette.overlay)
            .child(
                div()
                    .size_full()
                    .max_w(unit(860.))
                    .max_h(unit(680.))
                    .rounded(unit(6.))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(self.editor_panel(window, cx)),
            )
    }

    pub(crate) fn editor_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let editor = self.editor.as_ref().unwrap();
        let p = self.palette;
        let zh = self.zh;
        let kind = editor.form["type"].as_str().unwrap_or_default();
        let title = if editor.editing_id().is_some() {
            tr(zh, "编辑连接", "Edit Connection")
        } else {
            tr(zh, "新建连接", "New Connection")
        };
        let heading = match kind {
            "ftp" => tr(zh, "FTP连接", "FTP Connection"),
            "telnet" => tr(zh, "Telnet连接", "Telnet Connection"),
            "sftp" => "SFTP",
            "vnc" => "VNC",
            "rdp" => "RDP",
            "serial" => tr(zh, "串口连接", "Serial Connection"),
            _ => tr(zh, "SSH连接", "SSH Connection"),
        };
        let files = matches!(kind, "ftp" | "sftp")
            || (kind == "ssh" && editor.form["deviceMode"] != "network-device");
        let terminal = matches!(kind, "ssh" | "telnet" | "serial");
        let mut nav = div()
            .flex()
            .flex_col()
            .w(unit(190.))
            .flex_shrink_0()
            .h_full()
            .py(unit(12.))
            .px(unit(8.))
            .gap(unit(4.))
            .bg(if p.dark { p.sidebar } else { p.section })
            .border_r_1()
            .border_color(p.border);
        let sections = [
            ("general", heading, true),
            (
                "advanced",
                tr(zh, "高级设置", "Advanced"),
                matches!(kind, "ssh" | "sftp" | "ftp" | "rdp"),
            ),
            ("files", tr(zh, "文件区域", "File panel"), files),
            (
                "network",
                tr(zh, "网络与代理", "Network & Proxy"),
                kind != "serial",
            ),
            ("terminal", tr(zh, "终端", "Terminal"), terminal),
            (
                "reliability",
                tr(zh, "断线与保活", "Reconnect & Keepalive"),
                matches!(kind, "ssh" | "sftp" | "ftp" | "telnet"),
            ),
            (
                "logs",
                tr(zh, "终端内容日志", "Terminal content logs"),
                terminal,
            ),
        ];
        let visible = sections.into_iter().filter(|(_, _, show)| *show);
        let selected = visible
            .clone()
            .position(|(key, _, _)| key == editor.section)
            .unwrap_or(0);
        nav = nav
            .relative()
            .child(super::indicator::Indicator::Navigation(selected, p.hover));
        for (key, title, _) in visible {
            let active = key == editor.section;
            nav = nav.child(
                Button::new(format!("editor-section-{key}"))
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(p.text)
                            .hover(if active {
                                gpui_kit::transparent_black()
                            } else {
                                p.hover
                            }),
                    )
                    .w_full()
                    .h(unit(32.))
                    .px(unit(12.))
                    .rounded(unit(6.))
                    .child(
                        div()
                            .w_full()
                            .text_size(crate::ui::text(13.))
                            .line_height(crate::ui::text(13.))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(title),
                    )
                    .accessibility_label(title)
                    .aria_selected(active)
                    .disabled(editor.testing)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(editor) = &mut view.editor {
                            editor.section = key;
                            if key == "network" {
                                view.refresh_interfaces(cx);
                                view.run_route(super::routing::Action::Read, cx);
                            }
                            cx.notify();
                        }
                    })),
            );
        }
        let mut form = Form {
            editor,
            rule_index: None,
            palette: p,
            zh,
            mask_addresses: self.store.preferences["maskConnectionAddresses"] == true,
            profiles: &self.store.profiles,
            collapse_transfers: self.store.preferences["transferSidebarCollapsedByDefault"] == true,
            sidebar_defaults: &self.store.preferences,
            window,
            cx,
        };
        let body = match editor.section {
            "general" => form.general(&self.store.folders),
            _ => form.options(),
        };
        let save = if editor.editing.is_some() && editor.editing_id().is_none() {
            tr(zh, "另存为新连接", "Save as new connection")
        } else {
            tr(zh, "保存", "Save")
        };
        let feedback = div()
            .flex_1()
            .min_w_0()
            .max_h(unit(72.))
            .text_size(crate::ui::text(12.))
            .when_some(editor.feedback.as_ref(), |d, feedback| match feedback {
                Err(error) => d.text_color(p.danger).child(error.clone()),
                Ok(message) => d.text_color(p.success).child(message.clone()),
            })
            .overflow_y_scrollbar();
        let font_size = if zh && !cfg!(target_os = "macos") {
            match window.scale_factor() {
                1.0 => 13.,
                1.25 | 1.5 => 12.5,
                _ => 12.,
            }
        } else {
            12.
        };
        let action = |id: &'static str, title: &'static str, primary: bool| {
            let hover = if primary { p.accent_hover } else { p.hover };
            p.action_button(id)
                .custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(if primary { p.on_accent } else { p.text })
                        .hover(hover)
                        .active(hover),
                )
                .h(unit(32.))
                .min_w(unit(68.))
                .px(unit(14.))
                .bg(if primary {
                    p.accent
                } else {
                    p.panel.opacity(0.)
                })
                .border_1()
                .border_color(if primary {
                    p.panel.opacity(0.)
                } else {
                    p.border
                })
                .accessibility_label(title)
                .child(
                    div()
                        .text_size(crate::ui::text(font_size))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
        };
        let footer = div()
            .flex()
            .items_center()
            .gap(unit(10.))
            .flex_shrink_0()
            .px(unit(20.))
            .pt(unit(10.))
            .pb(unit(if p.dark { 10. } else { 16. }))
            .bg(p.panel)
            .border_t_1()
            .border_color(p.border)
            .child(feedback)
            .child(
                action("editor-cancel", tr(zh, "取消", "Cancel"), false)
                    .disabled(editor.testing)
                    .on_click(cx.listener(|view, _, window, cx| view.close_editor(window, cx))),
            )
            .child(
                action("editor-test", tr(zh, "测试", "Test"), false)
                    .disabled(
                        editor.testing
                            || editor.routing.busy()
                            || editor.cooldown
                            || editor.key_import.is_some(),
                    )
                    .loading(editor.testing)
                    .on_click(cx.listener(|view, _, _, cx| view.submit_editor(true, cx))),
            )
            .child(
                action("editor-save", save, true)
                    .disabled(
                        editor.testing || editor.routing.busy() || editor.key_import.is_some(),
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.submit_editor(false, cx))),
            );
        let header = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .h(unit(48.))
            .pl(unit(18.))
            .pr(unit(16.))
            .bg(p.sidebar)
            .flex_shrink_0()
            .border_b_1()
            .border_color(p.border)
            .child(icon("material-settings_ethernet", 16., p.faint))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .when(self.editor_window.is_some(), |d| {
                        d.window_control_area(WindowControlArea::Drag)
                    })
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(crate::ui::text(13.))
                    .child(title),
            )
            .child(
                Button::new("editor-close")
                    .small()
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(p.faint)
                            .hover(p.hover),
                    )
                    .w(unit(28.))
                    .h(unit(28.))
                    .rounded(unit(6.))
                    .p_0()
                    .accessibility_label(tr(zh, "关闭", "Close"))
                    .child(icon("material-close", 18., p.faint))
                    .disabled(editor.testing)
                    .on_click(cx.listener(|view, _, window, cx| view.close_editor(window, cx))),
            );
        let page = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(p.panel)
            .pt(unit(16.))
            .gap(unit(12.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mx(unit(20.))
                    .pl(unit(7.))
                    .pr(unit(6.))
                    .child(body)
                    .overflow_y_scrollbar()
                    .id(format!("editor-scroll-{}", editor.section)),
            )
            .child(footer);
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(p.panel)
            .text_color(p.text)
            .overflow_hidden()
            .track_focus(&editor.focus)
            .focus_trap("editor-overlay", &editor.focus)
            .role(Role::Dialog)
            .aria_label(title)
            .a11y_synthetic_children(|builder| builder.parent_node().set_modal())
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    view.close_editor(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(nav.overflow_y_scrollbar())
                    .child(page),
            )
    }
}

impl Form<'_, '_> {
    fn general(&mut self, folders: &[Value]) -> Div {
        let zh = self.zh;
        let p = self.palette;
        // At fractional DPI a 10px gap can fall between device pixels. Carry
        // the remainder into alternate rows instead of losing it on each row.
        let scale = self.window.scale_factor();
        let gap_remainder = px((2. * (f32::from(unit(10.)) * scale).fract()).round() / scale);
        let mut groups = vec![Choice("默认".into(), tr(zh, "默认", "Default").into())];
        for name in folders.iter().filter_map(|folder| folder["name"].as_str()) {
            if !groups.iter().any(|option| option.0 == name) {
                groups.push(Choice(name.into(), name.into()));
            }
        }
        let mut identity = group(p, tr(zh, "常规", "General"))
            .pb(unit(23.) - gap_remainder)
            .child(self.input("name", tr(zh, "名称", "Name"), ""))
            .child(
                row()
                    .child(
                        self.choices("group", tr(zh, "分组", "Group"), groups)
                            .flex_1(),
                    )
                    .child(
                        self.select(
                            "deviceRole",
                            tr(zh, "设备类型", "Device type"),
                            &[
                                ("server", tr(zh, "服务器", "Server")),
                                ("vm", tr(zh, "虚拟机", "Virtual machine")),
                                ("workstation", tr(zh, "工作站", "Workstation")),
                                ("router", tr(zh, "路由器", "Router")),
                                ("switch", tr(zh, "交换机", "Switch")),
                                ("firewall", tr(zh, "防火墙", "Firewall")),
                                ("database", tr(zh, "数据库", "Database")),
                                ("storage", tr(zh, "存储", "Storage")),
                            ],
                        )
                        .flex_1(),
                    ),
            )
            .child(self.tags().mt(gap_remainder));
        let kind = protocol(&self.editor.form);
        if kind == "ssh-config" {
            identity = identity.child(self.endpoint_picker());
            identity = identity.child(self.input(
                "host",
                tr(zh, "SSH 别名", "SSH Alias"),
                "~/.ssh/config · Host",
            ));
        } else if kind != "serial" {
            identity = identity
                .child(self.input(
                    "host",
                    tr(zh, "主机", "Host"),
                    "example.com / 192.168.1.10 / 2001:db8::10",
                ))
                .child(self.hint(tr(
                    zh,
                    "支持域名、IPv4、IPv6。不要填写协议、端口或路径；填写 `[2001:db8::10]` 时会自动保存为 `2001:db8::10`。",
                    "Supports hostnames, IPv4 and IPv6. Omit the protocol, port and path. `[2001:db8::10]` is saved as `2001:db8::10`.",
                )).ml(unit(82.)).mt(unit(6.)).line_height(crate::ui::text(19.2)));
        }
        let mut connection = group(p, tr(zh, "端口与凭据", "Ports and credentials"))
            .child(self.protocol_buttons().mb(unit(4.) + gap_remainder));
        if !matches!(kind, "ssh" | "rdp" | "vnc" | "telnet") {
            connection = connection.child(self.select(
                "protocol",
                tr(zh, "其他协议", "Protocol"),
                &[
                    ("ssh-config", "SSH Config"),
                    ("sftp", "SFTP"),
                    ("ftp", "FTP / FTPS"),
                    ("serial", tr(zh, "串口", "Serial")),
                ],
            ));
        }
        if kind == "serial" {
            let none = tr(zh, "无", "None");
            connection = connection
                .child(self.input(
                    "devicePath",
                    tr(zh, "设备路径", "Device path"),
                    if cfg!(windows) {
                        "COM3 / COM4"
                    } else if cfg!(target_os = "macos") {
                        "/dev/cu.usbserial / /dev/tty.usbserial"
                    } else if cfg!(target_os = "linux") {
                        "/dev/ttyUSB0 / /dev/ttyACM0"
                    } else {
                        "COM3 / /dev/ttyUSB0 / /dev/cu.usbserial"
                    },
                ))
                .child(self.endpoint_picker())
                .child(
                    row()
                        .child(self.input("baudRate", tr(zh, "波特率", "Baud rate"), "115200"))
                        .child(self.select(
                            "dataBits",
                            tr(zh, "数据位", "Data bits"),
                            &[("8", "8"), ("7", "7"), ("6", "6"), ("5", "5")],
                        )),
                )
                .child(
                    row()
                        .child(self.select(
                            "stopBits",
                            tr(zh, "停止位", "Stop bits"),
                            &[("1", "1"), ("2", "2")],
                        ))
                        .child(self.select(
                            "parity",
                            tr(zh, "校验", "Parity"),
                            &[
                                ("none", none),
                                ("even", "Even"),
                                ("odd", "Odd"),
                                ("mark", "Mark"),
                                ("space", "Space"),
                            ],
                        )),
                )
                .child(self.select(
                    "flowControl",
                    tr(zh, "流控", "Flow control"),
                    &[
                        ("none", none),
                        ("hardware", "RTS/CTS"),
                        ("software", "XON/XOFF"),
                    ],
                ))
                .child(self.rs485());
        } else if kind != "ssh-config" {
            connection = connection.child(div().pr(unit(176.)).child(self.input(
                "port",
                tr(zh, "端口", "Port"),
                "",
            )));
        }
        if matches!(kind, "ssh" | "ssh-config") {
            let mut device = div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(unit(6.))
                .child(self.target_buttons());
            if matches!(
                self.editor.form["deviceMode"].as_str(),
                Some("network-device" | "auto")
            ) {
                device = device.child(self.select(
                    "networkDeviceVendor",
                    tr(zh, "厂商族", "Vendor family"),
                    &[
                        ("auto", tr(zh, "自动", "Auto")),
                        ("generic", tr(zh, "通用", "Generic")),
                        ("cisco", "Cisco"),
                        ("huawei", "Huawei"),
                        ("h3c-comware", "H3C / Comware"),
                        ("custom", tr(zh, "自定义", "Custom")),
                    ],
                ));
                let hint = if self.editor.form["deviceMode"] == "network-device" {
                    tr(
                        zh,
                        "适用于交换机、路由器等设备。仅保留终端，不执行服务器探测，也不开启 SFTP、目录跟随或资源监控。",
                        "For switches and routers. Terminal only, with no server probes, SFTP, directory following or resource monitoring.",
                    )
                } else {
                    tr(
                        zh,
                        "自动识别服务器或网络设备。无法确定时按普通服务器连接，可用厂商族辅助识别。",
                        "Detect servers or network devices automatically. Unknown targets use server mode. The vendor family can help detection.",
                    )
                };
                device = device.child(
                    self.hint(hint)
                        .ml(unit(82.))
                        .line_height(crate::ui::text(19.2)),
                );
            }
            connection = connection.child(device);
            if self.editor.form["deviceMode"] != "network-device" {
                let low = self.editor.form["sftpEnabled"] == false
                    && self.editor.form["enableExecChannel"] == false
                    && self.editor.form["enableResourceMonitoring"] == false
                    && super::draft::number(&self.editor.form["connectTimeoutSeconds"])
                        .unwrap_or_default()
                        >= 60;
                let low_mode = tr(
                    zh,
                    "开启后仅保留终端，连接超时至少 60 秒",
                    "Terminal only when enabled, with a connection timeout of at least 60 seconds",
                );
                let follow = tr(
                    zh,
                    "开启后远程文件目录跟随终端，关闭后使用下方远程路径。",
                    "Follow the terminal directory, or turn off to use the remote path below.",
                );
                connection = connection
                    .child(
                        row()
                            .gap(unit(8.))
                            .child(self.check(
                                "lowResource",
                                tr(zh, "低占用模式", "Low usage"),
                                low,
                            ))
                            .child(self.hint(low_mode))
                            .child(self.low_resource_help()),
                    )
                    .when(self.editor.show_low_resource_help, |d| {
                        d.child(self.hint(tr(
                            zh,
                            "适合低内存或响应慢的主机。开启后关闭资源监控、后台命令通道和 SFTP，连接超时至少为 60 秒。手动开启任一功能或将超时调低后，模式自动熄灭。关闭模式恢复连接默认功能和 30 秒超时；保存并重新连接后生效。",
                            "For hosts with limited memory or slow responses. Disables resource monitoring, background commands and SFTP, with a connection timeout of at least 60 seconds. Enabling any of these features or lowering the timeout turns the mode off. Turning it off restores default features and a 30-second timeout. Save and reconnect to apply.",
                        )).ml(unit(78.)))
                    })
                    .child(
                        row()
                            .gap(unit(8.))
                            .mt(gap_remainder)
                            .child(self.check(
                                "followShellCwd",
                                tr(zh, "跟随终端", "Follow terminal"),
                                true,
                            ))
                            .child(self.hint(follow)),
                    );
            }
        }
        if matches!(kind, "ftp" | "sftp")
            || (matches!(kind, "ssh" | "ssh-config")
                && self.editor.form["deviceMode"] != "network-device")
        {
            connection = connection
                .child(self.input("remotePath", tr(zh, "远程路径", "Remote path"), ""))
                .child(self.input(
                    "localPath",
                    tr(zh, "本地目录", "Local path"),
                    tr(
                        zh,
                        "此连接默认打开的本地目录，留空使用系统默认目录",
                        "Leave empty to use the system default directory",
                    ),
                ));
        }
        connection = self.credentials(connection);
        div()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .pb(unit(8.))
            .child(identity)
            .child(connection)
            .child(self.multiline("note", tr(zh, "备注", "Note"), ""))
    }

    fn low_resource_help(&self) -> Button {
        let p = self.palette;
        let text = tr(self.zh, "说明", "Description");
        Button::new("editor-low-resource-help")
            .custom(
                ButtonCustomVariant::new(self.cx)
                    .foreground(p.text)
                    .hover(p.hover),
            )
            .h(unit(24.))
            .px(unit(5.))
            .gap(unit(6.))
            .flex_shrink_0()
            .child(icon("app-info", 14., p.text))
            .child(
                div()
                    .text_size(crate::ui::text(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(text),
            )
            .accessibility_label(text)
            .toggled(self.editor.show_low_resource_help)
            .on_click(self.cx.listener(move |view, _, _, cx| {
                if let Some(editor) = &mut view.editor {
                    editor.show_low_resource_help = !editor.show_low_resource_help;
                    cx.notify();
                }
            }))
    }
}
