use super::{
    fields::{Form, group, row},
    protocol,
};
use crate::tr;
use crate::ui::unit;
use gpui_kit::{Div, FontWeight, div, prelude::*};

impl Form<'_, '_> {
    pub(super) fn credential_label(&self, key: &str, label: &'static str, saved: bool) -> Div {
        let zh = self.zh;
        let form = &self.editor.form;
        let p = self.palette;
        let annotation = match (key, form["authType"].as_str()) {
            ("username" | "password", _) if form["type"] == "ftp" => "",
            ("username" | "password", _) if form["type"] == "svn" => tr(zh, "(可选)", "(optional)"),
            ("username", Some("sshConfig")) => tr(zh, "(留空用配置)", "(SSH config)"),
            ("username", Some("password" | "kubernetes")) => tr(zh, "(可留空)", "(Optional)"),
            ("password", _) if form["useEmptyPassword"] == true => {
                tr(zh, "(空密码)", "(Empty password)")
            }
            ("password", _) if saved => tr(zh, "(留空保留)", "(Keep if blank)"),
            ("username", _) | ("password", Some("jumpserver-koko-mfa")) => {
                tr(zh, "(必填)", "(Required)")
            }
            ("password", _) => tr(zh, "(可留空)", "(Optional)"),
            ("certificateFingerprint", _) => "",
            _ => tr(zh, "(可选)", "(optional)"),
        };
        div()
            .flex()
            .items_center()
            .h(unit(22.))
            .text_size(crate::ui::text(13.))
            .line_height(crate::ui::text(15.6))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.muted)
            .child(label)
            .when(!annotation.is_empty(), |d| {
                d.child(
                    div()
                        .ml(unit(4.))
                        .text_size(crate::ui::text(11.))
                        .line_height(crate::ui::text(13.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.faint)
                        .child(annotation),
                )
            })
            .child(div().flex_1().child(":"))
    }

    fn desktop_credentials(&mut self, mut body: Div, rdp: bool) -> Div {
        let zh = self.zh;
        if rdp && self.editor.form["rdpStandardSecurity"] == true {
            return body.child(self.hint(tr(
                zh,
                "仅供可信网络中的旧服务器使用。传统 RDP 无法验证服务器身份。请在远端登录，已保存的账号和密码不会发送。剪贴板同步、共享文件夹和音频已停用。",
                "Only for legacy servers on trusted networks. Standard RDP cannot verify the server identity. Sign in on the remote desktop. Saved credentials, clipboard sync, shared folders and audio are disabled.",
            )).line_height(crate::ui::text(19.2)));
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
            tr(
                zh,
                "系统无法验证服务器证书时，FileTerm 会在连接时请你确认。",
                "If the system cannot verify the server certificate, FileTerm will ask you to confirm it when connecting.",
            )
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
        .child(self.check(
            "desktopClipboard",
            tr(zh, "启用文本剪贴板", "Enable text clipboard"),
            false,
        ))
        .child(
            self.hint(trust)
                .ml(unit(82.))
                .mt(unit(6.))
                .mb(unit(12.))
                .line_height(crate::ui::text(19.2)),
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
        let mut accounts = row();
        if !matches!(kind, "serial" | "telnet") {
            let hint = if kind == "ssh-config" {
                tr(
                    zh,
                    "留空使用 SSH config 中的 User",
                    "Use User from SSH config if empty",
                )
            } else {
                tr(zh, "输入用户名", "Enter username")
            };
            accounts = accounts.child(self.input("username", login, hint).flex_1());
        }
        if !matches!(kind, "ssh-config" | "serial" | "telnet")
            && !matches!(form["authType"].as_str(), Some("system" | "privateKey"))
        {
            accounts = accounts.child(
                self.input("password", tr(zh, "密码", "Password"), "")
                    .flex_1(),
            );
        }
        if !matches!(kind, "serial" | "telnet") {
            body = body.child(accounts.when(kind == "svn", |d| d.mt(unit(4.))));
        }
        if matches!(kind, "ssh" | "sftp") && form["authType"] == "privateKey" {
            if form["privateKeyId"].as_str().is_none_or(str::is_empty)
                && form["privateKeyPath"]
                    .as_str()
                    .is_some_and(|path| !path.trim().is_empty())
            {
                body = body.child(self.hint(tr(
                    zh,
                    "保留已有私钥文件，选择密钥库条目可替换。",
                    "The existing key file is kept until you select a library key.",
                )));
            }
            body = body.child(self.private_key());
        }
        match kind {
            "ftp" => body
                .child(self.select(
                    "securityMode",
                    tr(zh, "安全模式", "Security"),
                    &[
                        ("none", "FTP"),
                        ("explicit", "Explicit FTPS"),
                        ("implicit", "Implicit FTPS"),
                    ],
                ))
                .child(self.select(
                    "transferMode",
                    tr(zh, "传输模式", "Transfer"),
                    &[
                        ("passive", tr(zh, "被动", "Passive")),
                        ("active", tr(zh, "主动", "Active")),
                    ],
                ))
                .when(form["securityMode"] != "none", |d| {
                    d.child(self.input(
                        "certificateFingerprint",
                        tr(zh, "证书指纹", "Certificate"),
                        tr(
                            zh,
                            "可选，SHA-256 十六进制或 Base64",
                            "Optional SHA-256 in hex or Base64",
                        ),
                    ))
                }),
            "ssh" | "ssh-config" | "sftp" => {
                if form["deviceMode"] != "network-device" {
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
                body.child(
                    group(self.palette, tr(zh,"二次验证（可选）","Second-factor authentication (optional)"))
                        .mt(unit(12.))
                        .child(self.input("otpSecret", tr(zh, "OTP 密钥", "OTP secret"), ""))
                        .child(self.input(
                            "otpPrompt",
                            tr(zh, "验证码提示文本", "Verification prompt text"),
                            tr(zh, "留空自动识别，例如 Verification code", "Auto-detect when blank, e.g. Verification code"),
                        ))
                        .child(self.hint(tr(
                            zh,
                            "可配合密码或私钥登录，在服务器要求二次验证时自动提交动态验证码。填写验证器的 Base32 密钥（不是当前 6 位验证码）；无需二次验证时留空。",
                            "Works with password or private-key login when the server requires a second factor. Enter the authenticator Base32 key, not the current 6-digit code. Leave blank if no second factor is required.",
                        )).mt(unit(2.)).line_height(crate::ui::text(19.2)))
                )
            }
            _ => body,
        }
    }
}
