use super::*;
use crate::ui::segmented::Segments;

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
        let mut config = section(p, tr(zh, "S3 配置备份", "S3 configuration backup")).child(
            row(p, tr(zh, "服务商", "Provider"), "").child(if busy {
                picker.compact(true)
            } else {
                picker
            }),
        );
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
            config = config.child(field_label(p, title).flex_none().child(self.field_control(
                key,
                title,
                &initial,
                false,
                busy || readonly,
                w,
                cx,
            )));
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
            .child(
                line()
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
            .child(
                self.draft_checkbox(
                    "pathStyleAccessEnabled",
                    tr(zh, "路径式访问", "Path style access"),
                    cx,
                )
                .disabled(busy || !custom),
            );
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
        section(p, tr(zh, "WebDAV 配置同步", "WebDAV configuration sync"))
            .child(self.draft_field("url", tr(zh, "WebDAV 地址", "WebDAV URL"), false, w, cx))
            .child(self.draft_field(
                "remotePath",
                tr(zh, "远端文件", "Remote file"),
                false,
                w,
                cx,
            ))
            .child(
                line()
                    .flex_wrap()
                    .child(
                        self.draft_field("username", tr(zh, "用户名", "Username"), false, w, cx)
                            .flex_1()
                            .min_w(unit(175.)),
                    )
                    .child(
                        self.draft_field(
                            "password",
                            tr(
                                zh,
                                "密码（留空保留原密码）",
                                "Password (blank keeps saved password)",
                            ),
                            true,
                            w,
                            cx,
                        )
                        .flex_1()
                        .min_w(unit(175.)),
                    ),
            )
            .child(self.draft_checkbox(
                "allowInsecureTls",
                tr(zh, "允许不安全的 HTTP 连接", "Allow insecure HTTP"),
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
        let buttons = Segments {
            key: "sync-tabs",
            selected: usize::from(s3),
            neutral: false,
            titles: ["WebDAV", "S3"],
            font: 13.,
            palette: p,
            disabled: [busy; 2],
        }
        .control(
            tr(zh, "配置同步", "Sync"),
            ["WebDAV", "S3"],
            232.,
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
        let layout = panel().child(buttons);
        if self.settings.draft.is_null() && !self.read_sync_config() {
            return layout
                .child(hint(
                    p,
                    tr(zh, "无法读取配置。", "Could not load settings."),
                ))
                .child(
                    p.action_button("reload-sync")
                        .label(tr(zh, "重试", "Retry"))
                        .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                );
        }
        let mut config = if s3 {
            self.s3_fields(w, cx)
        } else {
            self.dav_fields(w, cx)
        };
        config =
            config.child(self.draft_checkbox("enabled", tr(zh, "启用配置同步", "Enable sync"), cx));
        let pending = self.settings.pending.get("sync").map(|t| t.action);
        let mut controls = line().flex_wrap();
        for (operation, label) in [
            (Operation::Save, tr(zh, "保存", "Save")),
            (Operation::Test, tr(zh, "测试连接", "Test connection")),
        ] {
            controls = controls.child(
                p.action_button(operation.key())
                    .when(operation == Operation::Save, |b| b.primary())
                    .disabled(busy)
                    .loading(pending == Some(operation.key()))
                    .label(label)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if ws.sync_active(generation, s3) {
                            ws.start_sync(operation, w, cx)
                        }
                    })),
            );
        }
        controls = controls.child(
            p.action_button("cancel-sync")
                .label(tr(zh, "取消更改", "Cancel changes"))
                .disabled(busy)
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.sync_active(generation, s3) {
                        ws.forget_sync_inputs();
                        ws.settings.draft = ws.settings.sync.saved.clone();
                        ws.settings.feedback = None;
                        cx.notify();
                    }
                })),
        );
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
        let mut manual=section(p,tr(zh,"手动数据同步","Manual backup"))
            .child(hint(p,tr(zh,"备份包含 SSH 密钥库和已保存口令，由远程备份密码加密。上传和恢复前请先启用并保存配置。","Your SSH keys and saved credentials are encrypted using the backup password. Enable and save settings before uploading or restoring.")))
            .child(p.action_button("sync-security").label(tr(zh,"设置备份密码","Set backup password")).disabled(busy)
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
                    .child(if busy { menu.compact(true) } else { menu })
                    .child(
                        p.action_button(format!("sync-{id}"))
                            .label(label)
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
