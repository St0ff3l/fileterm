use crate::ui::PanelButton as _;
use crate::ui::unit;
use gpui_kit::{
    Animation, AnimationExt, Context, Div, FontWeight, KeyDownEvent, Role, TestSupportExt, Window,
    base::FocusTrapElement,
    component::{
        Disableable,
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
            "svn" => "SVN",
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
                !matches!(kind, "serial" | "svn"),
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
            .child(super::indicator::Indicator(selected, p.hover));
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
                            let aliases =
                                editor.section != key && protocol(&editor.form) == "ssh-config";
                            editor.section = key;
                            if key != "general" {
                                editor.show_low_resource_help = false;
                                if aliases {
                                    editor.retire_aliases();
                                }
                            } else if aliases {
                                view.watch_endpoints(cx);
                            }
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
        let standalone = self.editor_window.is_some();
        let body = match editor.section {
            "general" => form.general(&self.store.folders, standalone, self.store.runtime.handle()),
            _ => form.options(),
        };
        let save = if editor.editing.is_some() && editor.editing_id().is_none() {
            tr(zh, "另存为新连接", "Save as new connection")
        } else {
            tr(zh, "保存", "Save")
        };
        let feedback = editor.feedback.as_ref().filter(|_| !editor.testing);
        let success = div()
            .id("editor-success")
            .test_support()
            .role(Role::Status)
            .flex_1()
            .min_w_0()
            .text_color(p.success)
            .text_size(crate::ui::text(11.5))
            .line_height(crate::ui::text(18.))
            .when_some(feedback.and_then(|f| f.as_ref().ok()), |d, message| {
                d.child(message.clone())
            });
        let error = feedback
            .and_then(|f| f.as_ref().err())
            .map(|message| super::feedback::error(message, p, zh, window, cx));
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
                .sized_label(crate::ui::button::Size::Panel, title)
        };
        let footer = crate::form_window::connection_footer(p)
            .flex_shrink_0()
            .relative()
            .child(success)
            .children(error)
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
        let header = crate::form_window::form_header(
            p,
            "material-settings_ethernet",
            title.into(),
            standalone,
            p.close_button("editor-close", false)
                .accessibility_label(tr(zh, "关闭", "Close"))
                .disabled(editor.testing)
                .on_click(cx.listener(|view, _, window, cx| view.close_editor(window, cx))),
        )
        .when(standalone, |d| d.h(unit(48.)).pl(unit(18.)));
        // The form shell has 20px side padding and a 6px inset to each
        // fieldset. Snap the same inset on both sides at fractional DPI.
        let scale = window.scale_factor();
        let inset = px((f32::from(unit(6.)) * scale).round() / scale);
        let page = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(p.panel)
            .pt(unit(16.))
            .gap(unit(if standalone && !p.dark { 20. } else { 12. }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mx(unit(20.))
                    .child(crate::scroll::pane(
                        format!("editor-scroll-{}", editor.section),
                        div().min_w_0().px(inset).child(body).with_animation(
                            format!("editor-body-{}", editor.section),
                            Animation::new(std::time::Duration::from_millis(
                                if cx.reduce_motion() {
                                    150
                                } else {
                                    crate::motion::MOVE_MS
                                },
                            )),
                            |content, t| content.opacity(crate::motion::ease_out(t)),
                        ),
                        p,
                    )),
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

impl super::Editor {
    pub(super) fn low_resource(&self) -> bool {
        self.form["type"] == "ssh"
            && self.form["deviceMode"] != "network-device"
            && self.form["sftpEnabled"] == false
            && ["enableExecChannel", "enableResourceMonitoring"]
                .iter()
                .all(|&key| {
                    !self.form[key]
                        .as_bool()
                        .unwrap_or(self.defaults[key] != false)
                })
            && super::draft::number(&self.form["connectTimeoutSeconds"]).unwrap_or(30) >= 60
    }
}

impl Form<'_, '_> {
    fn general(
        &mut self,
        folders: &[Value],
        standalone: bool,
        runtime: &tokio::runtime::Handle,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        // At fractional DPI a 10px gap can fall between device pixels. Carry
        // the remainder into alternate rows instead of losing it on each row.
        let scale = self.window.scale_factor();
        let gap_remainder = px((2. * (f32::from(unit(10.)) * scale).fract()).round() / scale);
        let groups = super::tags::group_names(zh, folders, self.profiles, &self.editor.form)
            .into_iter()
            .map(|name| Choice(name.clone(), name))
            .collect();
        let stacked = self.window.viewport_size().width <= unit(560.);
        let section = |title| group(p, title).when(standalone, |d| d.mt(unit(10.)).pt(unit(20.)));
        let mut identity = section(tr(zh, "常规", "General"))
            .pb(unit(if standalone { 21. } else { 23. }) - gap_remainder)
            .child(self.input("name", tr(zh, "名称", "Name"), ""))
            .child(
                row()
                    .id("editor-taxonomy")
                    .test_support()
                    .when(stacked, |d| d.flex_col().items_stretch().gap(unit(10.)))
                    .child(
                        self.choices("group", tr(zh, "分组", "Group"), groups)
                            .when_else(stacked, |d| d.w_full().flex_none(), |d| d.flex_1()),
                    )
                    .child(
                        self.select(
                            "deviceRole",
                            tr(zh, "设备类型", "Device type"),
                            &[
                                ("server", tr(zh, "服务器", "Server")),
                                ("vm", tr(zh, "虚拟机", "Virtual machine")),
                                ("workstation", tr(zh, "个人电脑", "Workstation")),
                                ("router", tr(zh, "路由器", "Router")),
                                ("switch", tr(zh, "交换机", "Switch")),
                                ("firewall", tr(zh, "防火墙", "Firewall")),
                                ("database", tr(zh, "数据库", "Database")),
                                ("storage", tr(zh, "存储设备", "Storage")),
                            ],
                        )
                        .when_else(
                            stacked,
                            |d| d.w_full().flex_none(),
                            |d| d.flex_1(),
                        ),
                    ),
            )
            .child(self.tags().mt(gap_remainder));
        let kind = protocol(&self.editor.form);
        if kind == "ssh-config" {
            identity = identity.child(self.alias_field());
        } else if !matches!(kind, "serial" | "svn") {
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
        let mut connection = section(tr(zh, "端口与凭据", "Ports and credentials"))
            .child(self.protocol_buttons().mb(unit(4.) + gap_remainder));
        // The protocol section separates grids by 14px, versus 10px within a grid.
        if !matches!(kind, "ssh" | "rdp" | "vnc" | "telnet") {
            connection = connection.child(
                self.select(
                    "protocol",
                    tr(zh, "其他协议", "Other protocols"),
                    &[
                        ("ssh-config", "SSH Config"),
                        ("sftp", "SFTP"),
                        ("ftp", "FTP / FTPS"),
                        ("svn", tr(zh, "SVN 仓库", "SVN repository")),
                        ("serial", tr(zh, "串口", "Serial")),
                    ],
                )
                .mb(unit(4.) + gap_remainder),
            );
        }
        if kind == "svn" {
            connection = connection
                .child(div().flex().flex_col().gap(unit(4.))
                    .child(self.input("remotePath", tr(zh, "仓库地址", "Repository URL"), "https://example.com/svn/project/trunk"))
                    .child(self.hint(tr(zh,
                        "需要本机 SVN 1.10+ 命令行客户端。支持 https://、http://、svn:// 和本机 file:///。",
                        "Requires the SVN 1.10+ CLI. Use https://, http://, svn:// or local file:///."))
                        .ml(unit(78.)).line_height(crate::ui::text(19.2))
                        .child(super::svn_cli::Installer {
                            runtime: runtime.clone(), palette: p, zh, missing: false,
                        })))
                .child(self.input("localPath",tr(zh,"工作副本","Working copy"),tr(zh,"本机工作副本路径，可留空","Local working copy path (optional)")));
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
        } else if !matches!(kind, "ssh-config" | "svn") {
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
                        ("h3c-comware", "H3C/Comware"),
                        ("custom", tr(zh, "自定义", "Custom")),
                    ],
                ));
                let hint = if self.editor.form["deviceMode"] == "network-device" {
                    tr(
                        zh,
                        "适用于交换机、路由器等设备；仅保留终端，不执行服务器探测，也不开启 SFTP、目录跟随或资源监控。",
                        "For switches, routers, and similar devices. Terminal only: skips server probes, SFTP, directory following, and resource monitoring.",
                    )
                } else {
                    tr(
                        zh,
                        "自动识别服务器或网络设备；无法确定时按普通服务器连接，可用厂商族辅助识别。",
                        "Detects servers or network devices automatically. Unrecognized targets use server mode; a vendor-family hint can help detection.",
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
                let low_mode = tr(
                    zh,
                    "开启后仅保留终端，连接超时至少 60 秒",
                    "Terminal only when enabled, with a connection timeout of at least 60 seconds",
                );
                let follow = tr(
                    zh,
                    "开启后远程文件目录跟随终端；关闭后使用下方远程路径。",
                    "Follow the terminal directory, or turn off to use the remote path below.",
                );
                connection = connection
                    .child(
                        row()
                            .gap(unit(8.))
                            .child(self.check(
                                "lowResource",
                                tr(zh, "低占用模式", "Low usage"),
                                self.editor.low_resource(),
                            ))
                            .child(self.hint(low_mode).min_w_0().whitespace_normal())
                            .child(self.low_resource_help()),
                    )
                    .when(self.editor.show_low_resource_help, |d| {
                        d.child(self.hint(tr(
                            zh,
                            "适合低内存或响应慢的主机。开启后关闭资源监控、后台命令通道和 SFTP，连接超时至少为 60 秒。手动开启任一功能或将超时调低后，模式自动熄灭。关闭模式恢复连接默认功能和 30 秒超时；保存并重新连接后生效。",
                            "For hosts with limited memory or slow responses. Disables resource monitoring, background commands and SFTP, with a connection timeout of at least 60 seconds. Enabling any of these features or lowering the timeout turns the mode off. Turning it off restores default features and a 30-second timeout. Save and reconnect to apply.",
                        )).ml(unit(78.)).mt(unit(-6.)).whitespace_normal())
                    })
                    .child(
                        row()
                            .gap(unit(8.))
                            .mt(gap_remainder)
                            .child(self.check(
                                "followShellCwd",
                                tr(zh, "跟随终端", "Follow terminal"),
                                super::draft::default_follow_shell_cwd(&self.editor.form),
                            ))
                            .child(self.hint(follow).min_w_0().whitespace_normal()),
                    );
            }
        }
        if matches!(kind, "ftp" | "sftp")
            || (matches!(kind, "ssh" | "ssh-config")
                && self.editor.form["deviceMode"] != "network-device")
        {
            connection = connection
                .child(self.input("remotePath", tr(zh, "远程路径", "Remote Path"), ""))
                .child(self.input(
                    "localPath",
                    tr(zh, "本地目录", "Local Path"),
                    tr(
                        zh,
                        "此连接默认打开的本地目录，留空使用系统默认目录",
                        "Local directory opened for this connection; leave empty to use the system default",
                    ),
                ));
        }
        connection = self.credentials(connection);
        div()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .pb(unit(if standalone {0.} else {8.}))
            .child(identity)
            .child(connection)
            .child(self.multiline("note", tr(zh, "备注", "Note"), ""))
            .when(self.editor.svn_credentials_changed(self.profiles)
                && self.editor.form["password"].as_str().is_none_or(str::is_empty), |d| {
                    d.child(self.hint(tr(zh,
                    "仓库地址或用户名已更改，已保存的密码不再沿用。如需认证，请重新输入密码。",
                    "The repository URL or username changed. Enter the password again if required."))
                        .ml(unit(82.)).mt(unit(-4.)).line_height(crate::ui::text(19.2)).id("svn-credentials-changed").test_support().role(Role::Status))
                })
    }

    fn low_resource_help(&self) -> Button {
        let p = self.palette;
        let text = tr(self.zh, "说明", "Description");
        p.action_button("editor-low-resource-help")
            .custom(
                ButtonCustomVariant::new(self.cx)
                    .foreground(p.text)
                    .hover(p.hover),
            )
            .h(unit(24.))
            .px(unit(4.))
            .gap(unit(6.))
            .flex_shrink_0()
            .child(icon("app-info", 13., p.text))
            .sized_label(crate::ui::button::Size::Panel, text)
            .accessibility_label(text)
            .aria_expanded(self.editor.show_low_resource_help)
            .on_click(self.cx.listener(move |view, _, _, cx| {
                if let Some(editor) = &mut view.editor {
                    editor.show_low_resource_help = !editor.show_low_resource_help;
                    cx.notify();
                }
            }))
    }
}

#[cfg(test)]
mod tests;
