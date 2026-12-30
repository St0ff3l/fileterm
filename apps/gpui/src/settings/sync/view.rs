use super::*;
use crate::ui::PanelButton as _;
use crate::ui::segmented::Segments;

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
        let mut config = if s3 {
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
                    .h(unit(32.))
                    .min_w(unit(82.))
                    .when(!busy, |b| {
                        b.child(if operation == Operation::Save {
                            icon("app-save", 14., p.on_accent)
                        } else {
                            icon("app-flash", 14., p.text)
                        })
                    })
                    .panel_label(label)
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
        config = config.child(controls);
        if let Some(raw) = self.settings.draft["lastSyncedAt"].as_str()
            && let Ok(t) = chrono::DateTime::parse_from_rfc3339(raw)
        {
            config = config.child(hint(
                p,
                format!(
                    "{} {}",
                    tr(zh, "上次同步", "Last sync"),
                    t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S")
                ),
            ));
        }
        let ready = self.sync_ready(cx);
        let mut manual=panel().flex_none().gap(unit(8.)).rounded(unit(10.)).border_1().border_color(p.border).bg(p.card).px(unit(16.)).py(unit(14.))
            .child(line().gap(unit(8.)).font_weight(FontWeight::SEMIBOLD).child(icon("app-refresh",14.,p.text)).child(tr(zh,"手动数据同步","Manual backup")))
            .child(hint(p,tr(zh,"备份包含 SSH 密钥库和已保存口令，由远程备份密码加密。上传和恢复前请先启用并保存配置。","Your SSH keys and saved credentials are encrypted using the backup password. Enable and save settings before uploading or restoring.")))
            .child(p.action_button("sync-security").panel_label(tr(zh,"设置备份密码","Set backup password")).disabled(busy)
                .on_click(cx.listener(move|ws,_,w,cx|if ws.sync_active(generation,s3){ws.open_backup_security(w,cx)})));
        for (download, id, label, options) in [
            (
                false,
                "upload",
                tr(zh, "上传", "Upload"),
                [Operation::ReplaceCloud, Operation::MergeCloud],
            ),
            (
                true,
                "download",
                tr(zh, "下载", "Download"),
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
                            Operation::ReplaceCloud => tr(zh, "覆盖云端", "Overwrite cloud"),
                            Operation::MergeCloud => tr(zh, "合并至云端", "Merge into cloud"),
                            Operation::MergeLocal => tr(zh, "合并至本地", "Merge locally"),
                            _ => tr(zh, "覆盖本地", "Overwrite local"),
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
            manual = manual.child(
                row(p, label, op.warning(zh))
                    .rounded(unit(8.))
                    .px(unit(12.))
                    .py(unit(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.modal)
                    .child(menu.disabled(busy))
                    .child(
                        p.action_button(format!("sync-{id}"))
                            .panel_label(label)
                            .disabled(busy || !ready)
                            .loading(pending == Some(op.key()))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if ws.sync_active(generation, s3) {
                                    ws.sync_confirm(op, w, cx)
                                }
                            })),
                    ),
            );
        }
        layout.child(config).child(manual)
    }
}
