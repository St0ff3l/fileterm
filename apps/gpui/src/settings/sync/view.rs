use super::*;
use crate::ui::segmented::Segments;
use crate::ui::{PanelButton as _, text};

fn sync_form(p: Palette, zh: bool, title: &'static str) -> Div {
    let description = tr(
        zh,
        "手动上传和下载完整连接配置；新备份会将 FileTerm 密钥库中的 SSH 私钥和已保存口令一起加密。远程备份统一使用“会话安全”中保存的密码。下载会新增或更新备份中的密钥，并保留本机独有的密钥。此前创建的备份仍可导入，但不含 SSH 私钥；重新上传后才会同步密钥。",
        "Upload and download the complete connection configuration. New backups also encrypt SSH private keys and saved passphrases from the FileTerm key vault with the saved Session Security password. Downloads add or update keys present in the backup while keeping keys that exist only on this device. Existing backups remain importable but do not contain SSH private keys. Upload again to sync them.",
    );
    section(p, title)
        .gap(unit(12.))
        .child(hint(p, description).max_w(unit(440.)).mb(unit(16.)))
}

impl Workspace {
    fn s3_fields(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let id = self.settings.draft["provider"].clone();
        let custom = id == "custom";
        let bitiful = id == "bitiful-s4";
        let has = self.settings.draft["hasSavedSecret"] == true;
        let picker = select(
            "sync-provider",
            id,
            vec![
                (json!("custom"), tr(zh, "自定义 S3", "Custom S3").into()),
                (json!("cloudflare-r2"), "Cloudflare R2".into()),
                (
                    json!("bitiful-s4"),
                    tr(zh, "缤纷云 S4", "Bitiful S4").into(),
                ),
            ],
            p,
            cx,
            move |ws, v, _, cx| {
                if ws.sync_active(generation, true)
                    && let Some(provider) = v.as_str()
                {
                    ws.choose_s3_provider(provider, cx)
                }
            },
        );
        let mut config = sync_form(p, zh, tr(zh, "S3 配置备份", "S3 configuration backup")).child(
            field_label(p, tr(zh, "服务商", "Provider"))
                .flex_none()
                .child(picker.disabled(busy)),
        );
        let mut locations = div()
            .flex()
            .flex_wrap()
            .gap_x(unit(16.))
            .gap_y(unit(12.))
            .min_w_0();
        for (key, title, readonly) in [
            ("endpoint", "Endpoint", bitiful),
            ("region", "Region", !custom),
            ("bucket", "Bucket", false),
            ("object-path", tr(zh, "对象路径", "Object path"), false),
        ] {
            let initial = self.settings.draft[if key == "object-path" {
                "remotePath"
            } else {
                key
            }]
            .as_str()
            .unwrap_or_default()
            .to_owned();
            locations = locations.child(
                field_label(p, title)
                    .min_w(unit(175.))
                    .flex_basis(gpui_kit::relative(0.46))
                    .child(self.field_control(
                        key,
                        title,
                        &initial,
                        false,
                        busy || readonly,
                        w,
                        cx,
                    )),
            );
        }
        let secret = if has {
            tr(
                zh,
                "Secret Access Key（留空保留原密钥）",
                "Secret Access Key (blank keeps saved key)",
            )
        } else {
            "Secret Access Key"
        };
        config = config
            .child(locations)
            .child(
                line()
                    .gap(unit(16.))
                    .flex_wrap()
                    .child(
                        self.draft_field("accessKeyId", "Access Key ID", false, w, cx)
                            .flex_1()
                            .min_w(unit(175.)),
                    )
                    .child(
                        self.draft_field("secretAccessKey", secret, true, w, cx)
                            .flex_1()
                            .min_w(unit(175.)),
                    ),
            )
            .child(self.draft_checkbox(
                "enabled",
                tr(zh, "启用 S3 配置备份", "Enable S3 backup"),
                cx,
            ))
            .child(self.draft_checkbox_disabled(
                "pathStyleAccessEnabled",
                tr(zh, "路径式访问", "Path style access"),
                !custom,
                cx,
            ));
        if custom {
            config = config
                .child(self.draft_checkbox(
                    "allowInvalidCertificates",
                    tr(zh, "允许无效证书", "Allow invalid certificates"),
                    cx,
                ))
                .when(
                    self.settings.draft["allowInvalidCertificates"] == true,
                    |d| {
                        d.child(hint(
                            p,
                            tr(
                                zh,
                                "这会跳过证书验证，可能泄露凭据和备份。",
                                "Skipping certificate checks can expose credentials and backups.",
                            ),
                        ))
                    },
                );
        }
        config
    }
    fn dav_fields(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let mut config = sync_form(
            p,
            zh,
            tr(zh, "WebDAV 配置同步", "WebDAV configuration sync"),
        );
        for pair in [
            [
                ("url", tr(zh, "WebDAV 地址", "WebDAV URL")),
                ("remotePath", tr(zh, "远端文件", "Remote file")),
            ],
            [
                ("username", tr(zh, "用户名", "Username")),
                (
                    "password",
                    tr(zh, "WebDAV 登录密码", "WebDAV login password"),
                ),
            ],
        ] {
            let mut fields = line().flex_wrap().gap_x(unit(16.));
            for (key, label) in pair {
                fields = fields.child(
                    self.draft_field(key, label, key == "password", w, cx)
                        .flex_1()
                        .min_w(unit(175.))
                        .id(format!("dav-{key}"))
                        .test_support(),
                );
            }
            config = config.child(fields);
        }
        config
            .child(self.draft_checkbox(
                "enabled",
                tr(zh, "启用 WebDAV 配置同步", "Enable WebDAV config sync"),
                cx,
            ))
            .child(self.draft_checkbox(
                "allowInsecureTls",
                tr(
                    zh,
                    "允许不安全的 HTTP（高风险）",
                    "Allow insecure HTTP (high risk)",
                ),
                cx,
            ))
            .when(self.settings.draft["allowInsecureTls"] == true, |d| {
                d.child(hint(
                    p,
                    tr(
                        zh,
                        "HTTP 将明文传输登录凭据。",
                        "HTTP sends login credentials in cleartext.",
                    ),
                ))
            })
    }
    pub(in crate::settings) fn sync_settings(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let s3 = self.settings.sync.s3;
        let mut palette = p;
        palette.bg = p.section;
        palette.section = p.card;
        let buttons = Segments {
            key: "sync-tabs",
            selected: usize::from(s3),
            neutral: true,
            titles: ["WebDAV", "S3"],
            font: 13.,
            palette,
            disabled: [busy; 2],
        }
        .layout_control(
            tr(zh, "配置同步", "Sync"),
            ["WebDAV", "S3"],
            (
                Some(192.),
                26.,
                4.,
                4.,
                crate::ui::segmented::SegmentShape::SettingsTabs,
            ),
            Some(["app-cloud", "app-database"]),
            cx,
            move |ws, i, cx| {
                if ws.sync_active(generation, s3) && s3 != (i == 1) {
                    let settings = &mut ws.settings;
                    settings.sync.switch(&mut settings.draft, i == 1);
                    settings.feedback = None;
                    cx.notify();
                }
            },
        );
        let layout = panel().child(buttons.mb(unit(16.)));
        if self.settings.draft.is_null() && !self.read_sync_config() {
            return layout
                .child(hint(
                    p,
                    tr(zh, "无法读取配置。", "Could not load settings."),
                ))
                .child(
                    p.action_button("reload-sync")
                        .panel_label(tr(zh, "重试", "Retry"))
                        .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                );
        }
        let config = if s3 {
            self.s3_fields(w, cx)
        } else {
            self.dav_fields(w, cx)
        };
        let pending = self.settings.pending.get("sync").map(|t| t.action);
        let mut controls = line()
            .flex_wrap()
            .gap(unit(10.))
            .border_t_1()
            .border_color(p.border)
            .pt(unit(14.))
            .mt(unit(4.));
        for (operation, label) in [
            (Operation::Save, tr(zh, "保存", "Save")),
            (Operation::Test, tr(zh, "测试连接", "Test connection")),
        ] {
            controls = controls.child(
                p.action_button(operation.key())
                    .when(operation == Operation::Save, |b| b.primary())
                    .disabled(busy)
                    .loading(pending == Some(operation.key()))
                    .when(operation == Operation::Test, |b| {
                        b.ghost().border_1().border_color(p.border)
                    })
                    .when(pending != Some(operation.key()), |b| {
                        b.child(if operation == Operation::Save {
                            icon("app-save", 14., p.on_accent)
                        } else {
                            icon("app-flash", 14., p.text)
                        })
                    })
                    .panel_label(label)
                    .min_w(unit(82.))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if ws.sync_active(generation, s3) {
                            ws.start_sync(operation, w, cx)
                        }
                    })),
            );
        }
        controls = controls.when(self.sync_changed(cx), |d| {
            d.child(
                p.action_button("cancel-sync")
                    .panel_label(tr(zh, "取消更改", "Cancel changes"))
                    .disabled(busy)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.sync_active(generation, s3) {
                            ws.forget_sync_inputs();
                            ws.settings.draft = ws.settings.sync.saved.clone();
                            ws.settings.feedback = None;
                            cx.notify();
                        }
                    })),
            )
        });
        if let Some(raw) = self.settings.draft["lastSyncedAt"].as_str()
            && let Ok(t) = chrono::DateTime::parse_from_rfc3339(raw)
        {
            controls = controls.child(
                line()
                    .ml_auto()
                    .gap(unit(6.))
                    .rounded(unit(6.))
                    .px(unit(10.))
                    .py(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.input)
                    .text_color(p.faint)
                    .text_size(text(11.5))
                    .line_height(text(15.))
                    .child(icon("app-history", 13., p.faint))
                    .child(format!(
                        "{}{}",
                        tr(zh, "上次同步：", "Last sync: "),
                        t.with_timezone(&chrono::Local)
                            .format("%Y/%-m/%-d %H:%M:%S")
                    )),
            );
        }
        layout
            .gap(unit(18.))
            .child(config.child(controls))
            .child(self.manual_sync(w, cx))
    }

    fn manual_sync(&self, w: &Window, cx: &Context<Self>) -> Div {
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let s3 = self.settings.sync.s3;
        let pending = self.settings.pending.get("sync").map(|t| t.action);
        let ready = self.sync_ready(cx);
        let heading = line()
            .gap(unit(7.))
            .text_size(text(13.))
            .line_height(text(18.2))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon("app-refresh", 15., p.text))
            .child(tr(zh, "手动数据同步", "Manual Backup & Sync"));
        let security = p
            .action_button("sync-security")
            .ghost()
            .child(icon("app-shield-check", 12., p.highlight))
            .compact_label(tr(zh, "打开安全设置", "Open Security Settings"))
            .h(unit(24.))
            .rounded(unit(6.))
            .px(unit(7.))
            .gap(unit(4.))
            .flex_none()
            .border_1()
            .border_color(p.border.blend(p.highlight.opacity(0.28)))
            .bg(p.highlight.opacity(0.06))
            .text_color(p.highlight)
            .disabled(busy)
            .on_click(cx.listener(move |ws, _, w, cx| {
                if ws.sync_active(generation, s3) {
                    ws.open_backup_security(w, cx)
                }
            }));
        let description = tr(
            zh,
            "按需将当前连接与配置备份至远端存储，或从远端拉取恢复数据；远程备份密码统一在“会话安全”中管理。",
            "Back up local configuration to remote storage or restore data on demand. The remote backup password is managed in Session Security.",
        );
        let subtitle = line()
            .flex_wrap()
            .gap_x(unit(10.))
            .gap_y(unit(6.))
            .child(
                hint(p, description)
                    .text_size(text(11.5))
                    .line_height(text(16.675))
                    .max_w_full()
                    .whitespace_normal(),
            )
            .child(security);
        let stacked = w.viewport_size().width <= unit(720.);
        let mut grid = div()
            .flex()
            .min_w_0()
            .gap(unit(12.))
            .when(stacked, |d| d.flex_col());
        for (download, id, label, title, help, strategy, options) in [
            (
                false,
                "upload",
                tr(zh, "上传", "Upload"),
                tr(zh, "上传备份至云端", "Upload Backup to Cloud"),
                tr(
                    zh,
                    "将本地所有配置打包上传并备份至远端存储，使用“会话安全”中保存的远程备份密码。",
                    "Package and upload all local configurations using the saved Session Security backup password.",
                ),
                tr(zh, "上传策略", "Upload strategy"),
                [Operation::ReplaceCloud, Operation::MergeCloud],
            ),
            (
                true,
                "download",
                tr(zh, "下载", "Download"),
                tr(zh, "从云端恢复备份", "Restore Backup from Cloud"),
                tr(
                    zh,
                    "使用“会话安全”中的备份密码解密。覆盖会替换本地连接及文件夹，合并会保留本地独有的内容。",
                    "Decrypt with the password in Session Security. Overwrite replaces local connections and folders. Merge keeps local-only items.",
                ),
                tr(zh, "下载策略", "Download strategy"),
                [Operation::MergeLocal, Operation::ReplaceLocal],
            ),
        ] {
            let op = self.settings.sync.mode(download);
            let menu = select(
                id,
                json!(op.key()),
                options
                    .into_iter()
                    .map(|option| {
                        let title = match option {
                            Operation::ReplaceCloud => {
                                tr(zh, "本地覆盖云端", "Overwrite remote with local")
                            }
                            Operation::MergeCloud => {
                                tr(zh, "合并到云端", "Merge local into remote")
                            }
                            Operation::MergeLocal => {
                                tr(zh, "合并到本地", "Merge remote into local")
                            }
                            _ => tr(zh, "云端覆盖本地", "Overwrite local with remote"),
                        };
                        (json!(option.key()), title.into())
                    })
                    .collect(),
                p,
                cx,
                move |ws, v, _, cx| {
                    if !ws.sync_active(generation, s3) || !options.iter().any(|o| v == o.key()) {
                        return;
                    }
                    if download {
                        ws.settings.sync.download_overwrite = v == Operation::ReplaceLocal.key()
                    } else {
                        ws.settings.sync.upload_merge = v == Operation::MergeCloud.key()
                    }
                    cx.notify();
                },
            );
            let (glyph, color) = if download {
                ("app-download", p.success)
            } else {
                ("app-upload", p.highlight)
            };
            let badge = div()
                .flex_none()
                .size(unit(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(unit(6.))
                .bg(p.hover.blend(color.opacity(0.14)))
                .child(icon(glyph, 14., color));
            let header = line().items_start().gap(unit(10.)).child(badge).child(
                panel()
                    .flex_1()
                    .gap(unit(2.))
                    .child(
                        div()
                            .text_size(text(12.5))
                            .line_height(text(17.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        hint(p, help)
                            .text_size(text(11.))
                            .line_height(text(15.4))
                            .whitespace_normal(),
                    ),
            );
            let loading = pending == Some(op.key());
            let button = p
                .action_button(format!("sync-{id}"))
                .flex_none()
                .ml_auto()
                .bg(p.input)
                .border_1()
                .border_color(p.border)
                .when(!loading, |b| b.child(icon(glyph, 13., p.text)))
                .panel_label(label)
                .disabled(busy || !ready)
                .loading(loading)
                .on_click(cx.listener(move |ws, _, w, cx| {
                    if ws.sync_active(generation, s3) {
                        ws.sync_confirm(op, w, cx)
                    }
                }));
            let controls = line()
                .flex_wrap()
                .items_end()
                .gap(unit(8.))
                .child(
                    panel()
                        .flex_basis(text(12.).to_pixels(w.rem_size()) * 17.)
                        .flex_grow(1.)
                        .gap(unit(5.))
                        .child(
                            div()
                                .text_size(text(11.))
                                .line_height(text(15.4))
                                .text_color(p.faint)
                                .font_weight(FontWeight::MEDIUM)
                                .child(strategy),
                        )
                        .child(menu.panel(busy)),
                )
                .child(button);
            grid = grid.child(
                panel()
                    .when(!stacked, |d| d.flex_1())
                    .gap(unit(14.))
                    .justify_between()
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card.blend(p.bg.opacity(0.6)))
                    .p(unit(14.))
                    .child(header)
                    .child(controls),
            );
        }
        panel()
            .flex_none()
            .gap(unit(14.))
            .rounded(unit(10.))
            .border_1()
            .border_color(p.border)
            .bg(p.card)
            .p(unit(16.))
            .child(panel().gap(unit(3.)).child(heading).child(subtitle))
            .child(grid)
    }
}
