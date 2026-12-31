use super::fields::{Form, group};
use crate::ui::PanelButton as _;
use crate::ui::unit;
use crate::{Palette, tr};
use gpui_kit::{
    Div,
    component::{Disableable, button::ButtonVariants},
    div,
    prelude::*,
};
use serde_json::Value;

pub(super) fn rdp_mode(form: &Value) -> &'static str {
    match (
        form["rdpStandardSecurity"].as_bool(),
        form["rdpTlsOnly"].as_bool(),
        form["rdpPromptForLogin"].as_bool(),
    ) {
        (Some(true), _, _) => "standard",
        (_, Some(true), Some(true)) => "tls-prompt",
        (_, Some(true), _) => "tls",
        (_, Some(false), _) => "nla",
        _ => "auto",
    }
}

impl Form<'_, '_> {
    fn pin(&self) -> Option<&str> {
        let form = &self.editor.form;
        let key = if form["type"] == "rdp" {
            "rdpFingerprint"
        } else {
            "trustedHostFingerprint"
        };
        if let Some(pin) = form.get(key) {
            return pin.as_str().filter(|text| !text.is_empty());
        }
        let id = self.editor.editing_id()?;
        let port = form["port"]
            .as_u64()
            .or_else(|| form["port"].as_str()?.trim().parse().ok())?;
        self.profiles
            .iter()
            .find(|profile| {
                profile["id"] == id
                    && profile["host"] == form["host"]
                    && profile["port"] == port
                    && profile["jumpProfileIds"] == form["jumpProfileIds"]
                    && profile["jumpProfileId"] == form["jumpProfileId"]
            })?
            .get(key)?
            .as_str()
            .filter(|text| !text.is_empty())
    }

    fn security(&mut self, mut body: Div) -> Div {
        let zh = self.zh;
        let desktop = self.editor.form["type"] == "rdp";
        if desktop {
            let mut modes = vec![
                ("auto", tr(zh, "自动协商", "Auto")),
                ("nla", "NLA (CredSSP)"),
                ("tls", "TLS"),
                (
                    "tls-prompt",
                    tr(zh, "TLS，远程登录", "TLS with sign-in prompt"),
                ),
            ];
            if self.pin().is_none() {
                modes.push(("standard", tr(zh, "标准 RDP 安全", "Standard RDP security")));
            }
            body = body.child(self.select("rdpMode", tr(zh, "安全模式", "Security"), &modes));
        } else if self.editor.form["type"] != "ssh"
            && matches!(
                self.editor.form["authType"].as_str(),
                Some("password" | "kubernetes")
            )
        {
            body = body.child(self.check(
                "useEmptyPassword",
                tr(zh, "使用空密码", "Use empty password"),
                false,
            ));
        }
        if let Some(pin) = self.pin() {
            let field = if desktop {
                "rdpFingerprint"
            } else {
                "trustedHostFingerprint"
            };
            body = body
                .child(self.hint(tr(zh, "已信任的指纹", "Trusted fingerprint")))
                .child(div().text_size(crate::ui::text(12.)).child(pin.to_owned()))
                .child(
                    self.palette
                        .action_button("forget-fingerprint")
                        .ghost()
                        .panel_label(tr(zh, "保存时清除指纹", "Clear fingerprint on save"))
                        .disabled(self.editor.testing)
                        .on_click(self.cx.listener(move |view, _, _, cx| {
                            if let Some(editor) = &mut view.editor {
                                editor.change(field, Value::Null);
                                editor.revision = fileterm_lib::storage::new_id("draft");
                                cx.notify();
                            }
                        })),
                );
        }
        body
    }

    pub(super) fn options(&mut self) -> Div {
        let kind = self.editor.form["type"].as_str().unwrap_or_default();
        match self.editor.section {
            "files" => self.files(),
            "terminal" => self.terminal(kind),
            "network" => self.network(),
            "logs" => self.logs(),
            "reliability" => self.reliability(),
            _ => self.advanced(kind),
        }
    }

    fn advanced_hint(&self, text: &'static str) -> Div {
        // shortcut: approximate 0.01em tracking for full-width glyphs until GPUI supports letter spacing.
        self.hint(text)
            .text_size(crate::ui::text(if self.zh { 12.12 } else { 12. }))
            .line_height(crate::ui::text(19.2))
            .min_w_0()
    }

    pub(super) fn advanced_row(
        &self,
        key: &'static str,
        label: &'static str,
        default: bool,
        hint: &'static str,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(unit(4.))
            .px(unit(12.))
            .py(unit(10.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(self.palette.border_default)
            .child(self.checkbox(key, label, default, true))
            .child(self.advanced_hint(hint).ml(unit(22.)))
    }

    fn monitoring_controls(&mut self) -> Div {
        let zh = self.zh;
        let revision = self.editor.revision.clone();
        let cards = crate::settings::metrics::Cards {
            owner: revision.clone(),
            values: &self.editor.form,
            fallback: self.sidebar_defaults,
            enabled: !self.editor.testing && self.editor.form["enableResourceMonitoring"] != false,
            update: std::rc::Rc::new(move |ws, key, value, _, cx| {
                if ws.store.locked {
                    return;
                }
                if let Some(editor) = &mut ws.editor
                    && editor.change_metric(&revision, key, value)
                {
                    cx.notify();
                }
            }),
        }
        .render(self.palette, zh, self.window, self.cx);
        let interval = div()
            .flex()
            .items_center()
            .ml(unit(22.))
            .gap(unit(8.))
            .text_color(self.palette.muted)
            .text_size(crate::ui::text(12.))
            .child(tr(zh, "采集间隔", "Collection interval"))
            .child(div().w(unit(180.)).child(self.select(
                "resourceMonitoringIntervalSeconds",
                "",
                &[
                    ("1", tr(zh, "1 秒（实时）", "1 second (real-time)")),
                    ("5", tr(zh, "5 秒", "5 seconds")),
                    ("15", tr(zh, "15 秒（低频）", "15 seconds (low frequency)")),
                    ("30", tr(zh, "30 秒", "30 seconds")),
                    ("60", tr(zh, "60 秒", "60 seconds")),
                ],
            )));
        div()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .child(interval)
            .child(cards.ml(unit(22.)))
    }

    fn advanced(&mut self, kind: &str) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mut body = group(p, tr(zh, "高级设置", "Advanced"));
        if matches!(kind, "ssh" | "sftp" | "rdp") {
            body = self.security(body);
        }
        if kind == "rdp" {
            return body;
        }
        let mut list = toggle_group(p);
        let network_device = self.editor.form["deviceMode"] == "network-device";
        if kind == "ssh" {
            list = list.child(self.advanced_row("terminalCommandCompletion", tr(zh, "使用 FileTerm 命令候选", "Use FileTerm command suggestions"), true, tr(zh, "默认开启，在 SSH 终端显示 FileTerm 的命令、历史和路径候选。Tab 填入，Esc 关闭；不会执行命令。关闭后使用远端终端自身的补全。默认值用于新建连接，各连接可单独设置。", "Enabled by default. Show FileTerm command, history and path suggestions in SSH terminals. Tab inserts; Esc dismisses without executing. Turn off to use remote shell completion. Defaults apply to new connections; each connection can be configured separately.")));
            if matches!(
                self.editor.form["authType"].as_str(),
                Some("password" | "kubernetes")
            ) {
                list = list.child(self.advanced_row("useEmptyPassword", tr(zh, "使用空密码认证", "Use empty password authentication"), false, tr(zh, "仅适用于明确允许空密码的可信测试服务器。启用后不会发送或保留已保存密码。", "Only use this with trusted test servers that explicitly allow empty passwords. Enabling it sends and retains no saved password.")));
            }
            if network_device {
                list = list.child(self.advanced_hint(tr(zh, "网络设备模式仅保留 SSH 终端和隧道，不执行服务器探测、后台命令、目录跟随或文件操作。", "Network-device mode keeps only the SSH terminal and tunnels. It skips server probes, background commands, directory following, and file operations."))
                    .pl(unit(34.)).pr(unit(12.)).py(unit(10.))
                    .border_b_1().border_color(p.border_default));
            } else {
                list = list.child(self.advanced_row("enableExecChannel", tr(zh, "启用后台命令通道（Exec）", "Enable background command channel (Exec)"), true, tr(zh, "用于读取系统信息、root 文件视图、终端目录跟随和用户状态同步。它会额外建立一条 SSH 命令连接；仅在连接后立即断开时才建议关闭。", "Used for system info, root file access, terminal directory following, and user-state sync. It opens one additional SSH command connection; turn it off only if the login disconnects immediately.")))
                    .child(self.advanced_row("enableResourceMonitoring", tr(zh, "资源监控", "Resource monitoring"), true, tr(zh, "关闭后不采集此连接的资源数据，连接工作区仅保留窄侧栏。开启后按所选频率低开销采集。", "When disabled, resource data is not collected for this connection and only the narrow sidebar remains. When enabled, data is collected at the selected low-overhead interval."))
                        .child(self.monitoring_controls()))
                    .child(self.advanced_row("sftpEnabled", tr(zh, "启用 SFTP 文件通道", "Enable SFTP file channel"), true, tr(zh, "关闭后仍可使用 SSH 终端和隧道，但不会打开远程文件窗口。", "When disabled, SSH terminal and tunnels remain available but the remote file pane is not opened.")));
            }
        }
        if kind != "ssh" || (!network_device && self.editor.form["sftpEnabled"] != false) {
            if kind != "ftp" {
                list = list.child(self.advanced_row("disableChecksumTimeoutCap", tr(zh, "关闭 SHA-256 校验超时上限", "Remove the SHA-256 verification timeout cap"), false, tr(zh, "校验超时仍按文件大小估算；关闭默认 24 小时上限后，远端无响应时任务可能等待很久。", "The timeout is still estimated from file size. Without the default 24-hour cap, a stalled remote checksum may wait for a long time.")));
            }
            list = list.child(self.advanced_row("transferSidebarCollapsedByDefault", tr(zh, "此连接默认收起左侧侧边栏", "Collapse the left sidebar by default for this connection"), kind != "ssh" && self.collapse_transfers, tr(zh, "未单独修改时跟随全局 FTP/SFTP 默认；会话手动调整后的状态仍优先。", "If unchanged, follows the global FTP/SFTP default. A manual per-session choice still takes precedence.")));
            if kind != "ftp" {
                list = list.child(self.advanced_row("sftpNoDelete", tr(zh, "此账号没有删除权限", "This account has no delete permission"), false, tr(zh, "适用于没有删除权限的账号。新文件上传时若没有旧的断点文件，FileTerm 会跳过删除；下载只需要读取权限，因此这两种操作通常不受影响。开启后，遇到已存在的目标文件会停止上传，保留原文件和断点。保存后重新连接生效。", "For accounts without delete permission. When uploading a new file, FileTerm skips deletion if no old checkpoint exists; downloads only need read access, so these operations are usually unaffected. When enabled, an upload stops if the target already exists, leaving the original file and checkpoint intact. Reconnect after saving.")));
            }
        }
        if kind == "ssh" {
            list = list.child(self.advanced_row("legacyAlgorithms", tr(zh, "兼容旧服务器算法（SHA-1 / 1024 位 DH）", "Legacy server algorithms (SHA-1 / 1024-bit DH)"), false, tr(zh, "开启后追加 SHA-1 算法，并允许旧 SSH/SFTP 服务器在 GEX 中使用较弱的 1024 位 DH 组（包括 SHA-256 GEX）。现代算法仍优先，GEX 请求为 1024/8192/8192；Comware 的 SHA-1 GEX 保留 1024/1024/8192。会降低连接安全性，仅在信任的旧服务器因算法或 DH 组不兼容而连接失败时启用。", "Adds SHA-1 algorithms and permits weaker 1024-bit DH groups from legacy SSH/SFTP servers, including SHA-256 GEX. Modern algorithms stay preferred; GEX requests 1024/8192/8192, while Comware SHA-1 GEX keeps 1024/1024/8192. This reduces connection security. Enable only for trusted legacy servers that fail due to incompatible algorithms or DH groups.")).border_b_0());
        }
        body.pb(unit(33.)).child(list)
    }
}

pub(super) fn toggle_group(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .mx(unit(-2.))
        .rounded(unit(8.))
        .border_1()
        .border_color(p.border_default)
}
