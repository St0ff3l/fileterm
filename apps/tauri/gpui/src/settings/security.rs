//! Settings can display presence flags, never a stored password. Saving one
//! section clears only the fields submitted for that section.
use super::{controls::*, *};
use fileterm_lib::services::security::{SecuritySettings, SecuritySettingsInput};
use gpui_kit::component::{Disableable, WindowExt, button::ButtonVariant};

#[cfg(test)]
mod tests;

const IDLE: [u32; 13] = [1, 2, 3, 5, 10, 20, 30, 60, 90, 120, 150, 180, 0];
const MASTER: [&str; 3] = ["currentLockPassword", "lockPassword", "lockRepeat"];
const BACKUP: [&str; 3] = ["currentBackupPassword", "backupPassword", "backupRepeat"];

#[derive(PartialEq, Clone, Copy)]
enum Change {
    Master,
    Backup,
    Remove,
    Reset,
}
impl Change {
    fn name(self) -> &'static str {
        match self {
            Self::Master => "save-security",
            Self::Backup => "save-backup-password",
            Self::Remove => "remove-lock-password",
            Self::Reset => "reset-backup-password",
        }
    }
    fn backup(self) -> bool {
        matches!(self, Self::Backup | Self::Reset)
    }
}

enum Mutation {
    Save(SecuritySettingsInput),
    ResetBackup,
}

fn duration(n: u32, zh: bool) -> String {
    if n == 0 {
        return tr(zh, "永不", "Never").into();
    }
    let (h, m) = (n / 60, n % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!(
            "{h} {}",
            tr(zh, "小时", if h == 1 { "hour" } else { "hours" })
        ))
    }
    if m > 0 {
        parts.push(format!(
            "{m} {}",
            tr(zh, "分钟", if m == 1 { "minute" } else { "minutes" })
        ))
    }
    parts.join(" ")
}

fn mutation(
    change: Change,
    draft: &Value,
    [current, new, repeat]: [String; 3],
    zh: bool,
) -> Result<Mutation, &'static str> {
    let backup = change.backup();
    let has = draft[if backup {
        "hasBackupPassword"
    } else {
        "hasLockPassword"
    }] == true;
    let required = tr(zh, "请输入当前密码。", "Enter the current password.");
    let unavailable = tr(
        zh,
        "设置已变化，请重新加载。",
        "Settings changed. Reload this page.",
    );
    let mut payload = json!({});
    match change {
        Change::Reset if has => return Ok(Mutation::ResetBackup),
        Change::Reset | Change::Remove if !has => return Err(unavailable),
        Change::Remove => {
            if current.is_empty() {
                return Err(required);
            }
            payload = json!({"currentLockPassword":current,"clearLockPassword":true,"lockEnabled":false,"idleLockMinutes":0});
        }
        Change::Reset => return Err(unavailable),
        Change::Backup | Change::Master => {
            if !backup {
                if !IDLE.iter().any(|v| draft["idleLockMinutes"] == *v)
                    || !draft["lockEnabled"].is_boolean()
                {
                    return Err(tr(
                        zh,
                        "请选择有效的空闲时间。",
                        "Choose a valid idle timeout.",
                    ));
                }
                payload["lockEnabled"] = draft["lockEnabled"].clone();
                payload["idleLockMinutes"] = draft["idleLockMinutes"].clone();
            }
            if new.is_empty() {
                if backup
                    || !current.is_empty()
                    || !repeat.is_empty()
                    || !has && (draft["lockEnabled"] == true || draft["idleLockMinutes"] != 0)
                {
                    return Err(tr(zh, "请输入新密码。", "Enter a new password."));
                }
            } else {
                if repeat.is_empty() {
                    return Err(tr(zh, "请再次输入新密码。", "Confirm the new password."));
                }
                if has && current.is_empty() {
                    return Err(required);
                }
                if new != repeat {
                    return Err(tr(zh, "两次输入的密码不一致。", "Passwords do not match."));
                }
                if new.len() > 8192 || new.contains(['\r', '\n', '\0', '\x1b']) {
                    return Err(tr(zh, "密码格式无效。", "Invalid password format."));
                }
                if backup
                    && (new.chars().count() < 8
                        || !new.bytes().any(|c| c.is_ascii_uppercase())
                        || !new.bytes().any(|c| c.is_ascii_lowercase()))
                {
                    return Err(tr(
                        zh,
                        "备份密码至少 8 个字符，包含大写和小写英文字母。",
                        "Use 8 or more characters including uppercase and lowercase letters.",
                    ));
                }
                if !backup && new.chars().count() < 4 {
                    return Err(tr(
                        zh,
                        "主密码至少需要 4 个字符。",
                        "Use at least 4 characters.",
                    ));
                }
                let keys = if backup { BACKUP } else { MASTER };
                if !current.is_empty() {
                    payload[keys[0]] = current.into()
                }
                payload[keys[1]] = new.into();
            }
        }
    }
    serde_json::from_value(payload)
        .map(Mutation::Save)
        .map_err(|_| unavailable)
}

fn message(raw: &str, zh: bool) -> &'static str {
    match raw.trim_start_matches("command error: ") {
        "SECURITY_CURRENT_LOCK_PASSWORD_INVALID" | "SECURITY_CURRENT_BACKUP_PASSWORD_INVALID" => {
            tr(zh, "当前密码不正确。", "The current password is incorrect.")
        }
        "SECURITY_CURRENT_LOCK_PASSWORD_REQUIRED" | "SECURITY_CURRENT_BACKUP_PASSWORD_REQUIRED" => {
            tr(zh, "请输入当前密码。", "Enter the current password.")
        }
        "SECURITY_LOCK_PASSWORD_REQUIRED" => {
            tr(zh, "请先设置主密码。", "Set a master password first.")
        }
        "SECURITY_IDLE_LOCK_MINUTES_INVALID" => tr(zh, "空闲时间无效。", "Invalid idle timeout."),
        _ => tr(
            zh,
            "无法保存安全设置，请重试。",
            "Could not save security settings. Try again.",
        ),
    }
}

impl Workspace {
    fn save_security(
        &mut self,
        change: Change,
        reset_current: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || self.page != Page::Settings
            || self.settings.tab != "security"
            || self.settings.pending()
        {
            return;
        }
        let fields = match change {
            Change::Master => MASTER.map(|k| self.settings.text(k, cx)),
            Change::Backup => BACKUP.map(|k| self.settings.text(k, cx)),
            Change::Reset => Default::default(),
            Change::Remove => [
                reset_current.unwrap_or_default(),
                String::new(),
                String::new(),
            ],
        };
        let op = match mutation(change, &self.settings.draft, fields, self.zh) {
            Ok(op) => op,
            Err(reason) => {
                self.settings.feedback = Some(reason.into());
                cx.notify();
                return;
            }
        };
        let Some(ticket) = self.settings.begin(change.name()) else {
            return;
        };
        cx.notify();
        if cfg!(test) {
            return;
        }
        let app = self.store.app.clone();
        let started = std::time::Instant::now();
        let job = self.store.runtime.spawn_blocking(move || match op {
            Mutation::Save(input) => commands::app_set_security_settings(app, input),
            Mutation::ResetBackup => commands::app_reset_security_backup_password(app),
        });
        cx.spawn(async move |view, cx| {
            let reply = job
                .await
                .map_err(|_| String::new())
                .and_then(|r| r.map_err(|e| e.to_string()));
            if let Some(wait) = std::time::Duration::from_millis(360).checked_sub(started.elapsed())
            {
                cx.background_executor().timer(wait).await;
            }
            let _ = view.update(cx, |ws, cx| ws.security_reply(ticket, change, reply, cx));
        })
        .detach();
    }
    fn security_reply(
        &mut self,
        ticket: Ticket,
        change: Change,
        reply: Result<SecuritySettings, String>,
        cx: &mut Context<Self>,
    ) {
        if ticket.action != change.name() || self.settings.pending.get("security") != Some(&ticket)
        {
            return;
        }
        let current = self.settings.release(ticket);
        cx.notify();
        if self.store.locked {
            return;
        }
        if let Ok(next) = &reply {
            self.apply_security_flags(next);
            if !current && self.page == Page::Settings && self.settings.tab == "security" {
                // A new page may have read the old flags before this write completed.
                self.settings.draft = Value::Null;
            }
        }
        if !current || !self.settings_current(ticket.generation) {
            return;
        }
        match reply {
            Err(e) => self.settings.feedback = Some(message(&e, self.zh).into()),
            Ok(next) => {
                if change.backup() {
                    self.settings.draft["hasBackupPassword"] = next.has_backup_password.into()
                } else {
                    self.settings.draft = json!(next);
                }
                for key in if change.backup() { BACKUP } else { MASTER } {
                    self.settings.fields.remove(key);
                }
                self.settings.feedback = Some(
                    match change {
                        Change::Master => {
                            tr(self.zh, "会话安全设置已保存。", "Session security saved.")
                        }
                        Change::Backup => tr(self.zh, "备份密码已保存。", "Backup password saved."),
                        Change::Remove => tr(
                            self.zh,
                            "主密码已移除，已关闭启动和空闲锁屏。",
                            "Master password removed. Startup and idle locks are off.",
                        ),
                        Change::Reset => tr(
                            self.zh,
                            "已重置本机备份密码。",
                            "Local backup password reset.",
                        ),
                    }
                    .into(),
                );
            }
        }
    }

    fn apply_security_flags(&mut self, flags: &SecuritySettings) {
        self.store.has_lock_password = flags.has_lock_password;
        self.store.idle_lock_minutes = if flags.has_lock_password {
            flags.idle_lock_minutes
        } else {
            0
        };
    }

    /// Mainline event hook for app:security-settings-changed. Consume only public
    /// flags and never let a notification unlock an already locked workspace.
    #[allow(dead_code)]
    pub(crate) fn security_settings_changed(
        &mut self,
        data: &Value,
        cx: &mut Context<Self>,
    ) -> bool {
        let (Some(lock_enabled), Some(has_lock_password), Some(has_backup_password), Some(idle)) = (
            data["lockEnabled"].as_bool(),
            data["hasLockPassword"].as_bool(),
            data["hasBackupPassword"].as_bool(),
            data["idleLockMinutes"].as_u64(),
        ) else {
            return false;
        };
        let Ok(idle_lock_minutes) = u32::try_from(idle) else {
            return false;
        };
        if self.store.locked
            || !IDLE.contains(&idle_lock_minutes)
            || self.settings.pending.contains_key("security")
        {
            return false;
        }
        let flags = SecuritySettings {
            lock_enabled,
            has_lock_password,
            has_backup_password,
            idle_lock_minutes,
        };
        self.apply_security_flags(&flags);
        if self.page == Page::Settings
            && self.settings.tab == "security"
            && self.settings.draft != json!(flags)
        {
            self.settings.clear_secrets();
            self.settings.draft = json!(flags);
        }
        cx.notify();
        true
    }

    fn confirm_reset(&self, change: Change, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.pending()
            || !matches!(change, Change::Remove | Change::Reset)
        {
            return;
        }
        let zh = self.zh;
        let owner = cx.weak_entity();
        let generation = self.settings.generation;
        let input = (change == Change::Remove).then(|| {
            cx.new(|cx| {
                InputState::new(w, cx).masked(true).placeholder(tr(
                    zh,
                    "当前主密码",
                    "Current master password",
                ))
            })
        });
        let (title, warning) = if change == Change::Remove {
            (
                tr(zh, "移除主密码", "Remove master password"),
                tr(
                    zh,
                    "请输入当前主密码。移除后会关闭启动和空闲锁屏。",
                    "Enter the current master password. Removing it disables startup and idle locks.",
                ),
            )
        } else {
            (
                tr(zh, "重置备份密码", "Reset backup password"),
                tr(
                    zh,
                    "清除本机备份密码后，已有的加密备份仍需要原密码才能恢复。",
                    "This clears the local backup password. Existing encrypted backups still require the original password.",
                ),
            )
        };
        w.open_alert_dialog(cx, move |d, _, cx| {
            let owner = owner.clone();
            let input = input.clone();
            crate::ui::confirm::action(d, cx, title, Some(warning))
                .when_some(input.as_ref(), |d, i| {
                    d.child(
                        Input::new(i)
                            .id("remove-current")
                            .accessibility_id("remove-current"),
                    )
                })
                .ok_variant(ButtonVariant::Danger)
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, _, cx| {
                    let value = input.as_ref().map(|f| f.read(cx).value().to_string());
                    if value.as_deref() == Some("") {
                        return false;
                    }
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.settings_current(generation) {
                            ws.save_security(change, value, cx)
                        }
                    });
                    true
                })
        });
    }
}

impl Workspace {
    fn preview_security(&self, w: &mut Window, cx: &mut Context<Self>) {
        let preview = cx.new(|cx| Preview {
            loading: false,
            zh: self.zh,
            field: cx.new(|cx| {
                InputState::new(w, cx).masked(true).placeholder(tr(
                    self.zh,
                    "预览输入",
                    "Preview only",
                ))
            }),
        });
        w.open_dialog(cx, move |d, _, _| {
            d.centered().width(unit(460.)).child(preview.clone())
        });
    }
    fn password_rows(&mut self, change: Change, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let backup = change.backup();
        let keys = if backup { BACKUP } else { MASTER };
        let zh = self.zh;
        let p = self.palette;
        let has = self.settings.draft[if backup {
            "hasBackupPassword"
        } else {
            "hasLockPassword"
        }] == true;
        let mut fields = div().flex().flex_col().gap(unit(10.));
        if has {
            fields = fields.child(self.draft_field(
                keys[0],
                if backup {
                    tr(zh, "当前备份密码", "Current backup password")
                } else {
                    tr(zh, "当前主密码", "Current master password")
                },
                true,
                w,
                cx,
            ));
        }
        let label = if backup {
            tr(zh, "新备份密码", "New backup password")
        } else {
            tr(zh, "新主密码", "New master password")
        };
        let confirm = if backup {
            tr(zh, "确认备份密码", "Confirm backup password")
        } else {
            tr(zh, "确认主密码", "Confirm master password")
        };
        let busy = self.settings.pending();
        let pending = self.settings.pending.get("security");
        let reset = if backup {
            Change::Reset
        } else {
            Change::Remove
        };
        let generation = self.settings.generation;
        let actions = line()
            .flex_wrap()
            .child(
                p.action_button(change.name())
                    .primary()
                    .disabled(busy)
                    .loading(pending.is_some_and(|t| t.action == change.name()))
                    .label(if backup {
                        tr(zh, "保存备份密码", "Save backup password")
                    } else {
                        tr(zh, "应用会话设置", "Apply session settings")
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.settings_current(generation) {
                            ws.save_security(change, None, cx)
                        }
                    })),
            )
            .child(
                p.action_button(if backup {
                    "cancel-backup"
                } else {
                    "cancel-lock"
                })
                .disabled(busy)
                .label(tr(zh, "取消更改", "Cancel changes"))
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.settings.pending() || !ws.settings_current(generation) {
                        return;
                    }
                    for field in keys {
                        ws.settings.fields.remove(field);
                    }
                    if !backup {
                        ws.settings.draft = Value::Null;
                    }
                    ws.settings.feedback = None;
                    cx.notify();
                })),
            )
            .when(has, |d| {
                d.child(
                    p.action_button(reset.name())
                        .disabled(busy)
                        .label(if backup {
                            tr(zh, "重置备份密码", "Reset backup password")
                        } else {
                            tr(zh, "移除主密码", "Remove master password")
                        })
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if ws.settings_current(generation) {
                                ws.confirm_reset(reset, w, cx)
                            }
                        })),
                )
            });
        fields
            .child(
                line()
                    .flex_wrap()
                    .child(
                        field_label(p, label)
                            .min_w(unit(140.))
                            .child(self.settings_input(keys[1], label, "", true, w, cx)),
                    )
                    .child(
                        field_label(p, confirm)
                            .min_w(unit(140.))
                            .child(self.settings_input(keys[2], confirm, "", true, w, cx)),
                    ),
            )
            .child(hint(
                p,
                if backup {
                    tr(
                        zh,
                        "至少 8 个字符，并同时包含大写和小写英文字母。",
                        "Use at least 8 characters including uppercase and lowercase letters.",
                    )
                } else {
                    tr(
                        zh,
                        "主密码至少 4 个字符。留空保留原密码。",
                        "Use at least 4 characters. Leave blank to keep an existing password.",
                    )
                },
            ))
            .child(actions)
    }
    pub(super) fn security_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.palette);
        if self.settings.draft.is_null() {
            match commands::app_get_security_settings(self.store.app.clone()) {
                Ok(next) => self.settings.draft = json!(next),
                Err(_) => {
                    return panel()
                        .child(hint(
                            p,
                            tr(
                                zh,
                                "安全设置读取失败。",
                                "Could not load security settings.",
                            ),
                        ))
                        .child(
                            p.action_button("reload-security")
                                .label(tr(zh, "重试", "Retry"))
                                .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                        );
                }
            }
        }
        let busy = self.settings.pending();
        let generation = self.settings.generation;
        let timeout = select(
            "idle-lock",
            self.settings.draft["idleLockMinutes"].clone(),
            IDLE.iter().map(|n| (json!(n), duration(*n, zh))).collect(),
            p,
            cx,
            move |ws, v, _, cx| {
                if !ws.settings.pending() && ws.settings_current(generation) {
                    ws.settings.draft["idleLockMinutes"] = v;
                    cx.notify();
                }
            },
        );
        let timeout = if busy { timeout.compact(true) } else { timeout };
        let lock = section(p, tr(zh, "会话安全", "Session security"))
            .child(
                row(
                    p,
                    tr(zh, "锁屏预览", "Lock screen preview"),
                    tr(
                        zh,
                        "预览不会锁定工作区。",
                        "Preview leaves this workspace unlocked.",
                    ),
                )
                .child(
                    p.action_button("preview-security")
                        .disabled(busy)
                        .label(tr(zh, "预览", "Preview"))
                        .on_click(cx.listener(|ws, _, w, cx| ws.preview_security(w, cx))),
                )
                .when(self.store.has_lock_password, |d| {
                    d.child(
                        p.action_button("lock-now")
                            .disabled(busy)
                            .label(tr(zh, "立即锁屏", "Lock now"))
                            .on_click(cx.listener(|ws, _, w, cx| ws.lock(w, cx))),
                    )
                }),
            )
            .child(self.draft_checkbox(
                "lockEnabled",
                tr(zh, "启用启动时自动锁屏保护", "Lock on startup"),
                cx,
            ))
            .child(row(p, tr(zh, "空闲自动锁定", "Idle lock"), "").child(timeout))
            .child(self.password_rows(Change::Master, w, cx));
        let backup = section(p, tr(zh, "远程备份密码", "Remote backup password"))
            .child(hint(
                p,
                tr(
                    zh,
                    "WebDAV 与 S3 共用备份密码。忘记密码将无法恢复加密备份。",
                    "WebDAV and S3 share a backup password. Keep it to restore encrypted backups.",
                ),
            ))
            .child(self.password_rows(Change::Backup, w, cx));
        if self.settings.focus_backup {
            self.settings.focus_backup = false;
            let focus = self.settings.fields["backupPassword"].clone();
            w.defer(cx, move |w, cx| focus.update(cx, |s, cx| s.focus(w, cx)));
        }
        panel().child(lock).child(backup)
    }
}

struct Preview {
    loading: bool,
    zh: bool,
    field: Entity<InputState>,
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let p = *cx.global::<Palette>();
        panel()
            .p(unit(20.))
            .text_color(p.text)
            .child(div().text_size(crate::ui::text(22.)).child("FileTerm"))
            .child(hint(
                p,
                tr(
                    zh,
                    "仅供预览，输入不会保存。",
                    "Preview only. Input will be discarded.",
                ),
            ))
            .when_else(
                self.loading,
                |d| d.child(tr(zh, "正在加载工作区…", "Loading workspace…")),
                |d| {
                    d.child(
                        Input::new(&self.field)
                            .id("preview-field")
                            .accessibility_id("preview-field"),
                    )
                    .child(
                        p.action_button("preview-unlock")
                            .primary()
                            .label(tr(zh, "解锁", "Unlock"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    )
                },
            )
            .child(
                line()
                    .child(
                        p.action_button("preview-switch")
                            .label(if self.loading {
                                tr(zh, "预览锁屏", "Show locked")
                            } else {
                                tr(zh, "预览加载", "Show loading")
                            })
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.loading = !s.loading;
                                s.field.update(cx, |f, cx| f.set_value("", w, cx));
                                cx.notify();
                            })),
                    )
                    .child(
                        p.action_button("preview-close")
                            .label(tr(zh, "关闭预览", "Close preview"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    ),
            )
    }
}
