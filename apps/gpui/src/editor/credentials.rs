use super::{
    fields::{Form, group, row},
    options::{rdp_standard_hint, rdp_trust_hint},
    protocol,
};
use crate::tr;
use crate::ui::unit;
use gpui_kit::{Div, FontWeight, TestSupportExt, div, prelude::*};

impl Form<'_, '_> {
    pub(super) fn credential_label(
        &self,
        key: &'static str,
        label: &'static str,
        saved: bool,
    ) -> Div {
        let zh = self.zh;
        let form = &self.editor.form;
        let p = self.palette;
        let annotation = match (key, form["authType"].as_str()) {
            ("username" | "password", _) if form["type"] == "ftp" => "",
            ("username" | "password", _) if form["type"] == "svn" => tr(zh, "(可选)", "(optional)"),
            ("username", Some("sshConfig")) => tr(zh, "(留空用配置)", "(SSH config)"),
            ("username", Some("password" | "kubernetes")) => tr(zh, "(可留空)", "(Optional)"),
            ("password", Some("password" | "kubernetes")) if form["useEmptyPassword"] == true => {
                tr(zh, "(空密码)", "(Empty password)")
            }
            ("password", _) if saved => tr(zh, "(留空保留)", "(Keep if blank)"),
            ("username", _) | ("password", Some("jumpserver-koko-mfa")) => {
                tr(zh, "(必填)", "(Required)")
            }
            ("password", _) => tr(zh, "(可留空)", "(Optional)"),
            ("certificateFingerprint" | "securityMode" | "transferMode", _) => "",
            _ => tr(zh, "(可选)", "(optional)"),
        };
        let title = match (key, form["authType"].as_str()) {
            _ if !matches!(form["type"].as_str(), Some("ssh" | "sftp")) => None,
            ("username", Some("sshConfig")) => Some(tr(
                zh,
                "留空使用 SSH config 中的 User",
                "Leave empty to use User from SSH config",
            )),
            ("username", Some("password" | "kubernetes")) => Some(tr(
                zh,
                "可留空，连接时询问用户名。",
                "Leave blank to enter the username when connecting.",
            )),
            ("username", _) => Some(tr(
                zh,
                "填写远程登录用户名。",
                "Enter the remote login username.",
            )),
            ("password", Some("jumpserver-koko-mfa")) => Some(tr(
                zh,
                "请填写堡垒机登录密码；动态验证码在二次验证中配置或连接时输入。",
                "Enter the bastion login password. Configure the OTP below or enter the code when connecting.",
            )),
            ("password", Some("keyboard-interactive")) => Some(tr(
                zh,
                "仅动态验证码认证可留空；服务器还要求密码时可在此预填。",
                "Leave blank for code-only authentication. Prefill a password if the server also requires one.",
            )),
            ("password", _) if form["useEmptyPassword"] == true => Some(tr(
                zh,
                "仅适用于明确允许空密码的可信测试服务器。启用后不会发送或保留已保存密码。",
                "Only use this with trusted test servers that explicitly allow empty passwords. Enabling it sends and retains no saved password.",
            )),
            ("password", _) => Some(tr(
                zh,
                "未保存密码时可留空，连接时询问；留空不代表空密码登录。",
                "Without a saved password, leave blank to be prompted when connecting. This does not enable empty-password login.",
            )),
            _ => None,
        };
        div()
            .flex()
            .items_center()
            .min_w_0()
            .min_h(unit(22.))
            .text_size(crate::ui::text(13.))
            .line_height(crate::ui::text(15.6))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.muted)
            .child(label)
            .when(!annotation.is_empty(), |d| {
                d.child(
                    div()
                        .id(format!("editor-annotation-{key}"))
                        .test_support()
                        .aria_label(annotation)
                        .when_some(title, |d, title| {
                            d.tooltip(move |w, cx| crate::ui::compact_tip(title.to_owned(), w, cx))
                        })
                        .ml(unit(4.))
                        .mr(unit(2.))
                        .text_size(crate::ui::text(11.))
                        .line_height(crate::ui::text(13.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.faint)
                        .child(annotation),
                )
            })
            .child(":")
    }

    fn desktop_credentials(&mut self, mut body: Div, rdp: bool) -> Div {
        let zh = self.zh;
        if rdp && self.editor.form["rdpStandardSecurity"] == true {
            return body.child(
                self.hint(rdp_standard_hint(zh))
                    .line_height(crate::ui::text(19.2))
                    // This hint sits in the protocol body, outside .ssh-grid's 2px padding.
                    .ml(unit(80.))
                    .mt(unit(10.))
                    .mb(unit(12.))
                    .id("editor-standard-hint")
                    .test_support(),
            );
        }
        if rdp {
            body = body.child(
                row()
                    .mt(unit(4.))
                    .child(
                        self.input("username", tr(zh, "用户名", "Username"), "")
                            .flex_1(),
                    )
                    .child(
                        self.input("rdpDomain", tr(zh, "域（可选）", "Domain (optional)"), "")
                            .flex_1(),
                    ),
            );
        }
        let trust = if rdp {
            rdp_trust_hint(zh)
        } else {
            tr(
                zh,
                "经典 VNC 不加密画面和输入，仅通过可信网络或加密隧道使用。",
                "Classic VNC does not encrypt the screen or input. Use a trusted network or encrypted tunnel.",
            )
        };
        body.child(
            self.input("password", tr(zh, "密码", "Password"), "")
                .when(!rdp, |d| d.mt(unit(4.))),
        )
        .child(self.desktop_clipboard())
        .child(
            self.hint(trust)
                .id("editor-desktop-trust")
                .test_support()
                .ml(unit(82.))
                .mt(unit(6.))
                .mb(unit(12.))
                .line_height(crate::ui::text(19.2)),
        )
    }

    fn desktop_clipboard(&mut self) -> Div {
        let label = tr(self.zh, "启用文本剪贴板", "Enable text clipboard");
        let revision = self.editor.revision.clone();
        let change = self
            .cx
            .listener(move |ws: &mut crate::Workspace, checked: &bool, _, cx| {
                if let Some(editor) = &mut ws.editor
                    && !editor.busy()
                    && !ws.store.locked
                    && editor.revision == revision
                    && matches!(editor.form["type"].as_str(), Some("rdp" | "vnc"))
                    && !(editor.form["type"] == "rdp" && editor.form["rdpStandardSecurity"] == true)
                {
                    editor.change("desktopClipboard", (*checked).into());
                    cx.notify();
                }
            });
        let checkbox = crate::ui::selection::SelectionControl::new("desktopClipboard")
            .label(label)
            .checked(self.editor.form["desktopClipboard"] == true)
            .disabled(self.editor.busy())
            .into_checkbox(self.window, self.cx, change)
            .items_center()
            .w_full()
            .gap(unit(64.))
            .child(
                div()
                    .id("editor-label-desktopClipboard")
                    .test_support()
                    .font_weight(FontWeight::NORMAL)
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(20.8))
                    .child(label),
            );
        div().child(checkbox)
    }

    fn auth_hint(&self, message: &'static str) -> Div {
        let p = self.palette;
        crate::ui::inline_notice(row())
            .items_start()
            .gap(unit(10.))
            .px(unit(14.))
            .py(unit(10.))
            .border_color(p.border.blend(p.info.opacity(0.22)))
            .bg(p.panel.blend(p.info.opacity(0.07)))
            .child(
                div()
                    .flex_none()
                    .mt(unit(2.))
                    .child(crate::icon("app-info", 15., p.info)),
            )
            .child(
                self.hint(message)
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .line_height(crate::ui::text(18.6)),
            )
    }

    pub(super) fn credentials(&mut self, mut body: Div) -> Div {
        let zh = self.zh;
        let form = &self.editor.form;
        let kind = protocol(form);
        if matches!(kind, "rdp" | "vnc") {
            return self.desktop_credentials(body, kind == "rdp");
        }
        let login = tr(zh, "用户名", "Username");
        if matches!(kind, "ssh" | "sftp") {
            body = body.child(
                self.select(
                    "authType",
                    tr(zh, "方法", "Method"),
                    &[
                        ("password", tr(zh, "密码", "Password")),
                        ("privateKey", tr(zh, "私钥", "Private key")),
                        ("keyboard-interactive", "Keyboard Interactive"),
                        ("jumpserver-koko-mfa", "JumpServer KoKo MFA"),
                        ("kubernetes", "Kubernetes"),
                        (
                            "system",
                            tr(
                                zh,
                                "系统 SSH（agent/默认私钥）",
                                "System SSH (agent/default key)",
                            ),
                        ),
                    ],
                )
                .mt(unit(4.)),
            );
        }
        let mut accounts = row().items_stretch();
        if !matches!(kind, "serial" | "telnet") {
            let hint = if kind == "ssh-config" {
                tr(
                    zh,
                    "留空使用 SSH config 中的 User",
                    "Leave empty to use User from SSH config",
                )
            } else {
                tr(zh, "输入用户名", "Enter username")
            };
            accounts = accounts.child(self.input("username", login, hint).flex_1());
        }
        let password = matches!(kind, "ftp" | "svn")
            || matches!(
                form["authType"].as_str(),
                Some("password" | "kubernetes" | "keyboard-interactive" | "jumpserver-koko-mfa")
            );
        if password {
            accounts = accounts.child(
                self.input("password", tr(zh, "密码", "Password"), "")
                    .flex_1(),
            );
        }
        body = body.child(accounts.when(!matches!(kind, "ssh" | "sftp"), |d| d.mt(unit(4.))));
        if kind == "ssh-config" {
            body = body.child(self.auth_hint(tr(zh,
                "HostName、Port、User、IdentityFile、IdentitiesOnly、IdentityAgent 与 ProxyJump 都在连接时从 ~/.ssh/config 读取。IdentityFile 可以只指向 .pub 公钥，私钥留在 SSH agent（如 Bitwarden）里完成签名，无需提供私钥内容。",
                "HostName, Port, User, IdentityFile, IdentitiesOnly, IdentityAgent and ProxyJump are read from ~/.ssh/config when connecting. IdentityFile may point to a .pub public key; the private key stays in the SSH agent (for example Bitwarden), which signs the login, so no private key content is needed.",
            )));
        }
        if matches!(kind, "ssh" | "sftp") {
            body = match form["authType"].as_str() {
                Some("privateKey") => body.child(self.private_key()),
                Some("keyboard-interactive" | "jumpserver-koko-mfa") => body.child(self.auth_hint(tr(
                    zh,
                    "JumpServer：主机填堡垒机/跳板机地址，用户名填堡垒机账号@目标机账号@目标机IP（亦支持末尾追加 @堡垒机Host）。\n示例　主机 = jump.example.com；用户名 = alice@root@192.168.1.100",
                    "JumpServer: Enter the bastion address in Host and bastion-user@target-account@target-ip in Username. A trailing @bastion-host is also supported.\nExample: Host = jump.example.com; Username = alice@root@192.168.1.100",
                ))),
                Some("kubernetes") => body.child(self.auth_hint(tr(
                    zh,
                    "Kubernetes 模式：按 ssh -l <容器ID> <主机> -p <端口> 填写主机、端口和用户名；进入容器后的 shell 用户可能显示为 root。\n文件面板使用 SFTP，Exec 仅用于后台命令和资源监控。",
                    "Kubernetes mode: enter Host, Port, and Username as in ssh -l <container-id> <host> -p <port>. The shell user inside the container may appear as root.\nThe file panel uses SFTP; Exec is reserved for background commands and resource monitoring.",
                ))),
                _ => body,
            };
        }
        match kind {
            "ftp" => body
                .child(row().child(self.select(
                    "securityMode",
                    tr(zh, "传输安全", "Transport security"),
                    &[
                        ("none", tr(zh,"FTP（不加密）","FTP (unencrypted)")),
                        ("explicit", tr(zh,"FTPS（显式 TLS，推荐）","FTPS (explicit TLS, recommended)")),
                        ("implicit", tr(zh,"FTPS（隐式 TLS，兼容旧服务器）","FTPS (implicit TLS, legacy)")),
                    ],
                )).child(self.select(
                    "transferMode",
                    tr(zh, "数据通道模式", "Data channel mode"),
                    &[
                        ("passive", tr(zh, "被动模式（推荐）", "Passive (recommended)")),
                        ("active", tr(zh, "主动模式", "Active")),
                    ],
                )))
                .child(self.hint(tr(zh,
                    "被动模式更适合 NAT、防火墙和云服务器；主动模式要求服务器能反向连接本机。",
                    "Passive mode works better with NAT, firewalls, and cloud servers; active mode requires the server to connect back to this computer.",
                )).line_height(crate::ui::text(19.2)).mt(unit(2.)))
                .when(form["securityMode"] != "none", |d| {
                    d.child(self.input(
                        "certificateFingerprint",
                        tr(zh, "FTPS 证书指纹（可选）", "FTPS certificate fingerprint (optional)"),
                        "sha256:...",
                    )).child(self.hint(tr(zh,
                        "填写 SHA-256 指纹后，除系统证书校验外还会强制匹配该证书。支持 sha256: 前缀、冒号分隔十六进制或 Base64。",
                        "When set, the SHA-256 certificate pin must match in addition to normal system certificate validation. Accepts sha256:, colon-separated hex, or Base64.",
                    )).line_height(crate::ui::text(19.2)).mt(unit(-2.)))
                })
                .child(self.auth_hint(tr(zh,
                    "FTP/FTPS 与 SSH/SFTP 是不同协议。若服务器只开了 SSH 或 SFTP，请选择 SSH / SFTP，不要选 FTP / FTPS。",
                    "FTP/FTPS is a separate protocol from SSH/SFTP. If the server only exposes SSH or SFTP, choose SSH / SFTP instead of FTP / FTPS.",
                ))),
            "ssh" | "ssh-config" | "sftp" => {
                if form["type"] != "ssh" || form["deviceMode"] != "network-device" {
                    body = body.child(
                        row()
                            .child(
                                self.input(
                                    "sudoPassword",
                                    tr(zh, "sudo 密码", "sudo password"),
                                    "",
                                )
                                .flex_1(),
                            )
                            .child(
                                self.input("suPassword", tr(zh, "su 密码", "su password"), "")
                                    .flex_1(),
                            ),
                    );
                }
                body = self.trust_card(body);
                // As in Form::general, restore the partial grid gaps lost on
                // fractional pixel boundaries without changing 1x/2x layout.
                let scale = self.window.scale_factor();
                let carry = gpui_kit::px((2. * (f32::from(unit(10.)) * scale).fract()).round() / scale);
                body.child(
                    group(self.palette, tr(zh,"二次验证（可选）","Second-factor authentication (optional)"))
                        .mt(unit(14.) + carry)
                        .pt(unit(20.))
                        .pb(unit(21.) + carry)
                        .mr(unit(-4.))
                        .child(self.input("otpSecret", tr(zh, "OTP 密钥", "OTP secret"), ""))
                        .child(self.input(
                            "otpPrompt",
                            tr(zh, "验证码提示文本", "Verification prompt text"),
                            tr(zh, "留空自动识别，例如 Verification code", "Auto-detect when blank, e.g. Verification code"),
                        ).mt(carry))
                        .child(self.hint(tr(
                            zh,
                            "可配合密码或私钥登录，在服务器要求二次验证时自动提交动态验证码。填写验证器的 Base32 密钥（不是当前 6 位验证码）；无需二次验证时留空。",
                            "Works with password or private-key login when the server requires a second factor. Enter the authenticator Base32 key, not the current 6-digit code. Leave blank if no second factor is required.",
                        )).mt(unit(2.) + carry).line_height(crate::ui::text(19.2)))
                )
            }
            _ => body,
        }
    }
}
