//! Config drafts are separate from the saved targets used by backup commands.
//! Only a fresh confirmation for the displayed provider and mode starts a transfer.
use super::{controls::*, *};
use gpui_kit::component::Disableable;
pub(super) use model::SyncState;
use model::{Operation, failure, feedback, input, provider, public, validate};

mod model;
#[cfg(test)]
mod tests;
mod view;

impl Settings {
    fn switch_sync(&mut self, s3: bool) {
        self.sync.switch(&mut self.draft, &mut self.feedback, s3);
    }

    fn sync_pending_action(&self) -> Option<&'static str> {
        self.pending
            .get("sync")
            .filter(|t| t.generation == self.generation && self.sync.pending_s3 == self.sync.s3)
            .map(|t| t.action)
    }
}

impl Workspace {
    pub(crate) fn dismiss_sync_error(&mut self, ticket: u64) -> bool {
        if self.settings.tab != "sync" || self.settings.sync.error_ticket != Some(ticket) {
            return false;
        }
        self.settings.sync.error_ticket = None;
        self.settings.feedback = None;
        true
    }

    fn sync_input(&self, cx: &App) -> Value {
        input(self.settings.sync.s3, &self.settings.draft, |key| {
            self.settings
                .fields
                .get(key)
                .map(|f| f.read(cx).value().to_string())
        })
    }

    fn sync_active(&self, generation: u64, s3: bool) -> bool {
        self.settings_current(generation)
            && self.settings.tab == "sync"
            && self.settings.sync.s3 == s3
            && !self.settings.pending()
    }

    fn sync_changed(&self, cx: &App) -> bool {
        let sync = &self.settings.sync;
        self.sync_input(cx) != input(sync.s3, &sync.saved, |_| None)
    }

    fn sync_ready(&self, cx: &App) -> bool {
        let sync = &self.settings.sync;
        self.settings.draft["enabled"] == true
            && sync.saved["enabled"] == true
            && !self.sync_changed(cx)
    }

    fn saved_sync_config(&self) -> Option<Value> {
        let app = self.store.app.clone();
        let result = if self.settings.sync.s3 {
            commands::app_get_s3_backup_config(app)
        } else {
            commands::app_get_webdav_sync_config(app)
        };
        result.ok().and_then(public)
    }

    fn read_sync_config(&mut self) -> bool {
        let Some(v) = self.saved_sync_config() else {
            return false;
        };
        self.settings.sync.saved = v.clone();
        self.settings.draft = v;
        true
    }

    fn open_backup_security(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .search
            .update(cx, |f, cx| f.set_value("", w, cx));
        self.settings.select("security");
        self.settings.focus_backup = true;
        self.settings.feedback = Some(
            tr(
                self.zh,
                "请先在会话安全页设置远程备份密码。",
                "Set the remote backup password on the Session Security page first.",
            )
            .into(),
        );
        cx.notify();
    }

    fn sync_confirm(&self, op: Operation, w: &mut Window, cx: &mut Context<Self>) {
        if !op.transfer() || !self.sync_ready(cx) || self.settings.pending() {
            return;
        }
        let s3 = self.settings.sync.s3;
        let saved = self.settings.sync.saved.clone();
        let title = if op.download() {
            tr(self.zh, "下载", "Download")
        } else {
            tr(self.zh, "上传", "Upload")
        };
        if let Some(buttons) = &self.settings.sync.transfer_focus {
            buttons[usize::from(op.download())].focus(w, cx);
        }
        self.confirm_settings(title, op.warning(self.zh), w, cx, move |ws, w, cx| {
            if ws.settings.sync.s3 != s3
                || ws.settings.sync.saved != saved
                || !ws.sync_ready(cx)
                || ws.settings.pending()
                || ws.settings.sync.mode(op.download()) != op
            {
                return;
            }
            // Transfer commands read the persisted target, which another window can change.
            if ws.saved_sync_config().as_ref() != Some(&saved) {
                ws.settings.sync.error_ticket = None;
                ws.settings.feedback = Some(
                    tr(
                        ws.zh,
                        "无法确认当前备份目标，请重新打开同步设置后再试。",
                        "Could not verify the backup target. Reopen sync settings and try again.",
                    )
                    .into(),
                );
                cx.notify();
                return;
            }
            ws.start_sync(op, w, cx);
        });
    }

    fn start_sync(&mut self, op: Operation, w: &mut Window, cx: &mut Context<Self>) {
        let s3 = self.settings.sync.s3;
        if !self.sync_active(self.settings.generation, s3) || self.settings.draft.is_null() {
            return;
        }
        let input = if op.transfer() {
            if !self.sync_ready(cx) || self.settings.sync.mode(op.download()) != op {
                return;
            }
            Value::Null
        } else {
            let draft = self.sync_input(cx);
            if let Err(e) = validate(s3, &draft, self.zh) {
                self.settings.sync.error_ticket = None;
                self.settings.feedback = Some(e.into());
                cx.notify();
                return;
            }
            let mut draft = draft;
            if op == Operation::Save && self.settings.sync.saved["revision"].is_string() {
                draft["revision"] = self.settings.sync.saved["revision"].clone();
            }
            draft
        };
        let Some(ticket) = self.settings.begin(op.key()) else {
            return;
        };
        self.settings.sync.error_ticket = None;
        self.settings.sync.pending_s3 = s3;
        self.settings.feedback = Some(tr(self.zh, "请求处理中…", "Working…").into());
        cx.notify();
        if cfg!(test) {
            return;
        }
        let started = std::time::Instant::now();
        let app = self.store.app.clone();
        let job = if op == Operation::Save {
            self.store.runtime.spawn_blocking(move || {
                if s3 {
                    commands::app_set_s3_backup_config(app, input)
                } else {
                    commands::app_set_webdav_sync_config(app, input)
                }
            })
        } else {
            let mode = op.transfer().then(|| op.key().to_owned());
            self.store.runtime.spawn(async move {
                match (s3, op) {
                    (true, Operation::Test) => commands::app_test_s3_backup(app, input).await,
                    (false, Operation::Test) => commands::app_test_webdav_sync(app, input).await,
                    (true, Operation::MergeLocal | Operation::ReplaceLocal) => {
                        commands::app_download_s3_backup(app, mode).await
                    }
                    (false, Operation::MergeLocal | Operation::ReplaceLocal) => {
                        commands::app_download_webdav_sync(app, mode).await
                    }
                    (true, Operation::MergeCloud | Operation::ReplaceCloud) => {
                        commands::app_upload_s3_backup(app, mode).await
                    }
                    (false, Operation::MergeCloud | Operation::ReplaceCloud) => {
                        commands::app_upload_webdav_sync(app, mode).await
                    }
                    (_, Operation::Save) => unreachable!(),
                }
            })
        };
        cx.spawn_in(w, async move |view, cx| {
            let reply = job
                .await
                .map_err(|_| String::new())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, w, cx| {
                ws.present_sync_reply(ticket, s3, op, reply, w, cx)
            });
            if let Some(wait) = std::time::Duration::from_millis(360).checked_sub(started.elapsed())
            {
                cx.background_executor().timer(wait).await;
            }
            let _ = view.update(cx, |ws, cx| {
                ws.settings.release(ticket);
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(test)]
    fn sync_reply(
        &mut self,
        ticket: Ticket,
        s3: bool,
        op: Operation,
        result: Result<Value, String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.present_sync_reply(ticket, s3, op, result, w, cx);
        if ticket.action == op.key() {
            self.settings.release(ticket);
        }
    }

    fn present_sync_reply(
        &mut self,
        ticket: Ticket,
        s3: bool,
        op: Operation,
        result: Result<Value, String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.pending.get("sync") != Some(&ticket) || ticket.action != op.key() {
            return;
        }
        let current = self.settings.tab == ticket.tab;
        cx.notify();
        if self.store.locked {
            return;
        }
        let reload_failed = op.download() && result.is_ok() && self.store.reload().is_err();
        if !current || !self.settings_current(ticket.generation) {
            if self.settings.tab == "sync" && result.is_ok() && op != Operation::Test {
                let visible = self.settings.sync.s3;
                self.settings.switch_sync(s3);
                self.settings.draft = Value::Null;
                self.forget_sync_inputs();
                self.settings.switch_sync(visible);
            }
            return;
        }
        if result
            .as_ref()
            .is_err_and(|e| e.contains("SECURITY_BACKUP_PASSWORD_REQUIRED"))
        {
            self.open_backup_security(w, cx);
            return;
        }
        // A provider switch keeps the operation alive and its response on its own tab.
        let visible = self.settings.sync.s3;
        self.settings.switch_sync(s3);
        self.settings.sync.error_ticket = result.is_err().then_some(ticket.sequence);
        self.apply_sync_result(op, result, reload_failed);
        self.settings.switch_sync(visible);
    }

    fn apply_sync_result(
        &mut self,
        op: Operation,
        result: Result<Value, String>,
        reload_failed: bool,
    ) {
        match result {
            Err(e) => self.settings.feedback = Some(failure(&e, self.zh).into()),
            Ok(data) => {
                let mut text = feedback(op, &data, self.zh);
                if op == Operation::Save {
                    let Some(saved) = public(data) else {
                        self.settings.feedback = Some(
                            tr(
                                self.zh,
                                "返回的配置无效，请重新加载。",
                                "Invalid configuration response. Reload this page.",
                            )
                            .into(),
                        );
                        return;
                    };
                    self.settings.sync.saved = saved.clone();
                    self.settings.draft = saved;
                    self.forget_sync_inputs();
                } else if op.transfer() && !self.read_sync_config() {
                    text.push_str(tr(
                        self.zh,
                        " 未能读回同步状态。",
                        " Could not refresh sync status.",
                    ));
                }
                if reload_failed {
                    text.push_str(tr(
                        self.zh,
                        " 备份已恢复，但工作区刷新失败，请重新载入。",
                        " Backup restored but workspace refresh failed. Reload the workspace.",
                    ));
                }
                self.settings.feedback = Some(text);
            }
        }
    }

    fn forget_sync_inputs(&mut self) {
        let fields: &[&str] = if self.settings.sync.s3 {
            &[
                "endpoint",
                "region",
                "bucket",
                "accessKeyId",
                "object-path",
                "secretAccessKey",
            ]
        } else {
            &["url", "username", "remotePath", "password"]
        };
        for key in fields {
            self.settings.fields.remove(key);
        }
    }

    fn choose_s3_provider(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.settings.sync.s3 || self.settings.pending() {
            return;
        }
        let mut draft = self.sync_input(cx);
        draft.as_object_mut().unwrap().remove("secretAccessKey");
        if !provider(&mut draft, id) {
            return;
        }
        for key in [
            "endpoint",
            "region",
            "provider",
            "pathStyleAccessEnabled",
            "allowInvalidCertificates",
        ] {
            self.settings.draft[key] = draft[key].take();
        }
        self.settings.fields.remove("endpoint");
        self.settings.fields.remove("region");
        self.settings.feedback = None;
        cx.notify();
    }
}
