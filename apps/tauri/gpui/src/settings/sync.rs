use super::{controls::*, *};
use gpui_kit::component::Disableable;

impl Workspace {
    fn sync_input(&self, cx: &App) -> Value {
        let mut input = self.settings.draft.clone();
        for (key, field) in &self.settings.fields {
            let value = field.read(cx).value();
            // Omitting a password preserves the existing value. An empty
            // WebDAV password explicitly erases it in the backend contract.
            if matches!(*key, "password" | "secretAccessKey") && value.is_empty() {
                continue;
            }
            input[*key] = value.to_string().into();
        }
        input
    }
    fn save_sync(&mut self, cx: &mut Context<Self>) {
        let app = self.store.app.clone();
        let input = self.sync_input(cx);
        let result = if self.settings.s3 {
            commands::app_set_s3_backup_config(app, input)
        } else {
            commands::app_set_webdav_sync_config(app, input)
        };
        match result {
            Ok(data) => {
                self.settings.clear_secrets();
                self.settings.draft = data;
                self.settings.feedback =
                    Some(tr(self.zh, "配置已保存", "Configuration saved").into());
                cx.notify();
            }
            Err(e) => self.show_error(e.to_string(), cx),
        }
    }
    fn run_sync(&mut self, mode: Option<String>, cx: &mut Context<Self>) {
        if self.settings.busy || self.store.locked {
            return;
        }
        let generation = self.settings.generation;
        let s3 = self.settings.s3;
        let app = self.store.app.clone();
        let input = if mode.is_none() {
            self.sync_input(cx)
        } else {
            Value::Null
        };
        let download = mode.as_deref().is_some_and(|k| k.ends_with("-local"));
        let job = self.store.runtime.spawn(async move {
            match (s3, mode.is_some(), download) {
                (true, false, _) => commands::app_test_s3_backup(app, input).await,
                (false, false, _) => commands::app_test_webdav_sync(app, input).await,
                (true, true, false) => commands::app_upload_s3_backup(app, mode).await,
                (false, true, false) => commands::app_upload_webdav_sync(app, mode).await,
                (true, true, true) => commands::app_download_s3_backup(app, mode).await,
                (false, true, true) => commands::app_download_webdav_sync(app, mode).await,
            }
        });
        self.settings.busy = true;
        self.settings.feedback = Some(tr(self.zh, "请求处理中…", "Working…").into());
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                ws.settings.busy = false;
                if ws.store.locked {
                    return;
                }
                if result.is_ok()
                    && download
                    && let Err(e) = ws.store.reload()
                {
                    ws.show_error(e, cx);
                }
                if ws.settings.generation == generation {
                    ws.settings.feedback = Some(match result {
                        Ok(v) => v["message"]
                            .as_str()
                            .unwrap_or(tr(ws.zh, "操作完成", "Done"))
                            .to_string(),
                        Err(e) => e,
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn sync_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let s3 = self.settings.s3;
        let mut buttons = line();
        for (flag, title) in [(false, "WebDAV"), (true, "S3")] {
            buttons = buttons.child(
                Button::new(title)
                    .label(title)
                    .when(flag == s3, |d| d.primary())
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.settings.s3 != flag {
                            ws.settings.clear_secrets();
                            ws.settings.s3 = flag;
                            cx.notify();
                        }
                    })),
            );
        }
        if self.settings.draft.is_null() {
            let app = self.store.app.clone();
            match if s3 {
                commands::app_get_s3_backup_config(app)
            } else {
                commands::app_get_webdav_sync_config(app)
            } {
                Ok(v) => self.settings.draft = v,
                Err(e) => return panel().child(buttons).child(hint(p, e.to_string())),
            }
        }
        let mut config=section(p,if s3{tr(zh,"S3 配置同步","S3 sync")}else{tr(zh,"WebDAV 配置同步","WebDAV sync")})
            .child(hint(p,tr(zh,"远程备份使用「会话安全」中的密码加密。备份包含 SSH 密钥库和已保存口令。","The backup password from Session Security protects your SSH keys and saved passwords.")));
        if s3 {
            config = config
                .child(self.draft_field("endpoint", "Endpoint", false, w, cx))
                .child(self.draft_field("region", "Region", false, w, cx))
                .child(self.draft_field("bucket", "Bucket", false, w, cx))
                .child(self.draft_field("accessKeyId", "Access Key ID", false, w, cx))
                .child(self.draft_field("secretAccessKey", "Secret Access Key", true, w, cx))
                .child(self.draft_checkbox(
                    "pathStyleAccessEnabled",
                    tr(zh, "路径式访问", "Path style access"),
                    cx,
                ));
        } else {
            config = config
                .child(self.draft_field("url", tr(zh, "WebDAV 地址", "WebDAV URL"), false, w, cx))
                .child(self.draft_field("username", tr(zh, "用户名", "Username"), false, w, cx))
                .child(self.draft_field(
                    "password",
                    tr(
                        zh,
                        "登录密码（留空保留原密码）",
                        "Password (blank keeps saved password)",
                    ),
                    true,
                    w,
                    cx,
                ));
        }
        config = config
            .child(self.draft_field(
                "remotePath",
                tr(zh, "远端文件", "Remote file"),
                false,
                w,
                cx,
            ))
            .child(self.draft_checkbox("enabled", tr(zh, "启用配置同步", "Enable sync"), cx))
            .child(
                line()
                    .child(
                        p.action_button("save-sync")
                            .primary()
                            .disabled(self.settings.busy)
                            .label(tr(zh, "保存", "Save"))
                            .on_click(cx.listener(|ws, _, _, cx| ws.save_sync(cx))),
                    )
                    .child(
                        p.action_button("test-sync")
                            .disabled(self.settings.busy)
                            .label(tr(zh, "测试连接", "Test connection"))
                            .on_click(cx.listener(|ws, _, _, cx| ws.run_sync(None, cx))),
                    ),
            );
        let mut transfer = section(p, tr(zh, "手动数据同步", "Manual backup")).child(hint(
            p,
            tr(
                zh,
                "上传和恢复使用已保存的配置。修改后请先保存。",
                "Uploads and restores use saved settings. Save any changes first.",
            ),
        ));
        for (id, label, merge, replace) in [
            (
                "upload",
                tr(zh, "上传", "Upload"),
                "merge-cloud",
                "overwrite-cloud",
            ),
            (
                "download",
                tr(zh, "下载", "Download"),
                "merge-local",
                "overwrite-local",
            ),
        ] {
            let current = self.settings.draft[id].as_str().unwrap_or(merge).to_owned();
            transfer=transfer.child(line()
                .child(select(id,json!(current),vec![(json!(merge),tr(zh,"合并","Merge").into()),(json!(replace),tr(zh,"覆盖","Overwrite").into())],p,cx,
                    move|ws,v,_,cx|{ws.settings.draft[id]=v;cx.notify();}))
                .child(p.action_button(format!("sync-{id}")).label(label).disabled(self.settings.busy).on_click(cx.listener(move|ws,_,w,cx|{
                    let mode=current.clone();
                    let warning=match mode.as_str(){
                        "merge-local"=>tr(zh,"将远端备份合并到本地配置，匹配的记录可能更新。","Merge the remote backup into the local workspace? Matching records may be updated."),
                        "overwrite-local"=>tr(zh,"覆盖会替换本地连接及文件夹，确认继续？","Replace local connections and folders with the remote backup?"),
                        "merge-cloud"=>tr(zh,"将本地加密配置合并至已保存的远端位置。","Merge the encrypted workspace into the saved remote backup?"),
                        _=>tr(zh,"使用当前加密配置覆盖远端备份，确认继续？","Overwrite the remote backup with the current encrypted workspace?"),
                    };
                    ws.confirm_settings(label,warning,w,cx,move|ws,cx|ws.run_sync(Some(mode.clone()),cx));
                }))));
        }
        panel().child(buttons).child(config).child(transfer)
    }
}
