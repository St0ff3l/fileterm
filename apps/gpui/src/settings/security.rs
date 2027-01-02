//! Settings can display presence flags, never a stored password. Saving one
//! section clears only the fields submitted for that section.
use super::{controls::*, *};
use crate::ui::PanelButton as _;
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

struct ResetReply(Ticket, Option<&'static str>);
impl EventEmitter<ResetReply> for Workspace {}

#[derive(Default)]
pub(super) struct Removal(std::sync::Arc<std::sync::Mutex<RemovalState>>);

#[derive(Default)]
enum RemovalState {
    #[default]
    Pending,
    Cancelled,
    Removed,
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
        "SECURITY_CURRENT_LOCK_PASSWORD_INVALID" => tr(
            zh,
            "当前主密码不正确。",
            "The current master password is incorrect.",
        ),
        "SECURITY_CURRENT_BACKUP_PASSWORD_INVALID" => tr(
            zh,
            "当前远程备份密码不正确。",
            "The current backup password is incorrect.",
        ),
        "SECURITY_CURRENT_LOCK_PASSWORD_REQUIRED" => tr(
            zh,
            "更换或移除主密码前请输入当前主密码。",
            "Enter the current master password before changing or removing it.",
        ),
        "SECURITY_CURRENT_BACKUP_PASSWORD_REQUIRED" => tr(
            zh,
            "更换远程备份密码前请输入当前密码。",
            "Enter the current backup password before changing it.",
        ),
        "SECURITY_LOCK_PASSWORD_REQUIRED" => tr(
            zh,
            "请先设置主密码，再启用启动时或空闲自动锁定。",
            "Set a master password before enabling startup or idle auto-lock.",
        ),
        "SECURITY_IDLE_LOCK_MINUTES_INVALID" => tr(
            zh,
            "请选择有效的自动锁屏时间。",
            "Choose a valid automatic lock duration.",
        ),
        _ => tr(
            zh,
            "无法保存安全设置，请重试。",
            "Could not save security settings. Try again.",
        ),
    }
}

impl Workspace {
    #[cfg(all(test, windows))]
    pub(crate) fn backup_setup(&self, s3: bool, w: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::{confirm, form_input, text};
        if self.settings.draft["hasBackupPassword"] == true {
            return;
        }
        let zh = self.zh;
        let owner = cx.weak_entity();
        let generation = self.settings.generation;
        let inputs = [
            tr(zh, "至少 8 个字符", "At least 8 characters"),
            tr(zh, "再次输入密码", "Repeat password"),
        ]
        .map(|hint| {
            let field = cx.new(|cx| InputState::new(w, cx).masked(true).placeholder(hint));
            cx.subscribe_in(&field, w, |_, _, _: &InputEvent, w, _| w.refresh())
                .detach();
            field
        });
        let focus = inputs[0].clone();
        let render = move |dialog: gpui_kit::component::dialog::AlertDialog,
                           w: &mut Window,
                           cx: &mut App| {
            let p = *cx.global::<crate::Palette>();
            let values = [
                String::new(),
                inputs[0].read(cx).value().to_string(),
                inputs[1].read(cx).value().to_string(),
            ];
            let error = mutation(
                Change::Backup,
                &json!({"hasBackupPassword":false}),
                values.clone(),
                zh,
            )
            .err();
            let owner = owner.clone();
            let hint = if !values[2].is_empty() { error } else { None };
            let group=confirm::group(p,tr(zh,"常规","General"))
                .text_size(text(13.)).whitespace_normal()
                .child(div().text_color(p.muted).child(tr(zh,"备份主密码会保存在本机。已有加密备份需使用原密码，请在保存后重试同步。","The backup password is saved on this device. Use the original password for existing backups, then retry sync.")))
                .child(crate::prompts::row(cx,p,tr(zh,"同步目标","Sync target"),if s3{"S3"}else{"WebDAV"}))
                .children(inputs.iter().zip([tr(zh,"备份主密码","Backup password"),tr(zh,"再次输入备份主密码","Confirm backup password")]).map(|(input,label)|div().flex().flex_col().gap(unit(6.)).child(label).child(form_input(input,p,w,cx).aria_label(label))))
                .child(div().text_size(text(12.)).text_color(if hint.is_some(){p.warning}else{p.muted}).child(hint.unwrap_or(tr(zh,"密码至少 8 个字符，并同时包含大写字母和小写字母。","Use at least 8 characters with upper and lower case letters."))))
                .child(div().text_size(text(12.)).text_color(p.muted).child(tr(zh,"忘记密码将无法恢复加密备份。","Encrypted backups cannot be recovered without this password.")));
            confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "设置远程备份主密码", "Set remote backup password"),
                None,
                500.,
                false,
            )
            .child(group)
            .ok_disabled(error.is_some())
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_text(tr(zh, "保存", "Save"))
            .on_ok(move |_, _, cx| {
                if error.is_some() {
                    return false;
                }
                let _ = owner.update(cx, |ws, cx| {
                    if ws.settings.generation == generation
                        && ws.settings.draft["hasBackupPassword"] != true
                    {
                        ws.apply_security(Change::Backup, values.clone(), cx);
                    }
                });
                true
            })
        };
        w.open_alert_dialog(cx, render);
        focus.read(cx).focus_handle(cx).focus(w, cx);
    }

    fn save_security(
        &mut self,
        change: Change,
        reset_current: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || !self.settings_visible()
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
        self.apply_security(change, fields, cx);
    }

    fn apply_security(&mut self, change: Change, fields: [String; 3], cx: &mut Context<Self>) {
        if self.store.locked
            || !self.settings_visible()
            || self.settings.tab != "security"
            || self.settings.pending()
        {
            return;
        }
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
        self.run_security(ticket, change, op, cx);
    }

    fn run_security(
        &mut self,
        ticket: Ticket,
        change: Change,
        op: Mutation,
        cx: &mut Context<Self>,
    ) {
        let app = self.store.app.clone();
        let started = std::time::Instant::now();
        let runtime = self.store.runtime.handle().clone();
        let removal = (change == Change::Remove)
            .then(|| self.settings.removal.insert(Removal::default()).0.clone());
        cx.spawn(async move |view, cx| {
            let reply = runtime
                .spawn_blocking(move || {
                    let mut state = removal
                        .as_ref()
                        .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
                    if matches!(state.as_deref(), Some(RemovalState::Cancelled)) {
                        return Err(String::new());
                    }
                    let result = match op {
                        Mutation::Save(input) => commands::app_set_security_settings(app, input),
                        Mutation::ResetBackup => commands::app_reset_security_backup_password(app),
                    };
                    if let Some(state) = state.as_mut()
                        && result.as_ref().is_ok_and(|flags| !flags.has_lock_password)
                    {
                        **state = RemovalState::Removed;
                    }
                    result.map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|_| Err(String::new()));
            if let Some(wait) = std::time::Duration::from_millis(360).checked_sub(started.elapsed())
            {
                cx.background_executor().timer(wait).await;
            }
            let _ = view.update(cx, |ws, cx| ws.security_reply(ticket, change, reply, cx));
        })
        .detach();
    }
    // Only a concurrent local removal can invalidate the password before its UI reply.
    pub(crate) fn password_removed_before_lock(&mut self) -> bool {
        let Some(removal) = &self.settings.removal else {
            return false;
        };
        let mut state = removal.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*state, RemovalState::Removed) {
            self.store.has_lock_password = false;
            self.store.idle_lock_minutes = 0;
            return true;
        }
        *state = RemovalState::Cancelled;
        false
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
        self.settings.removal = None;
        let current = self.settings.release(ticket);
        cx.notify();
        if self.store.locked {
            return;
        }
        if let Ok(next) = &reply {
            self.apply_security_flags(next);
            if !current && self.settings_visible() && self.settings.tab == "security" {
                // A new page may have read the old flags before this write completed.
                self.settings.draft = Value::Null;
            }
        }
        if !current || !self.settings_current(ticket.generation) {
            return;
        }
        if matches!(change, Change::Remove | Change::Reset) {
            let error = reply.as_ref().err().map(|e| {
                if change == Change::Reset {
                    tr(
                        self.zh,
                        "无法重置本机备份密码，请重试。",
                        "Unable to reset the local backup password. Try again.",
                    )
                } else {
                    message(e, self.zh)
                }
            });
            cx.emit(ResetReply(ticket, error));
            if error.is_some() {
                return;
            }
        }
        match reply {
            Err(e) => self.settings.feedback = Some(message(&e, self.zh).into()),
            Ok(next) => {
                if change.backup() {
                    self.settings.draft["hasBackupPassword"] = next.has_backup_password.into()
                } else {
                    self.settings.initial_lock_enabled = next.lock_enabled;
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
                            "本机锁屏密码已移除。",
                            "The local lock password was removed.",
                        ),
                        Change::Reset => tr(
                            self.zh,
                            "本机备份密码已重置，请设置新的远程备份密码。",
                            "The local backup password was reset. Set a new remote backup password.",
                        ),
                    }
                    .into(),
                );
            }
        }
    }

    fn apply_security_flags(&mut self, flags: &SecuritySettings) {
        // Changing the timeout starts a fresh idle period. Replayed settings do not.
        if self.store.has_lock_password != flags.has_lock_password
            || (flags.has_lock_password && self.store.idle_lock_minutes != flags.idle_lock_minutes)
        {
            self.last_input = std::time::Instant::now();
        }
        self.store.has_lock_password = flags.has_lock_password;
        self.store.idle_lock_minutes = if flags.has_lock_password {
            flags.idle_lock_minutes
        } else {
            0
        };
    }

    /// Mainline event hook for app:security-settings-changed. Consume only public
    /// flags and never let a notification unlock an already locked workspace.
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
        if self.settings_visible()
            && self.settings.tab == "security"
            && self.settings.draft != json!(flags)
        {
            self.settings.clear_secrets();
            self.settings.initial_lock_enabled = flags.lock_enabled;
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
        use std::{cell::Cell, rc::Rc};
        let removing = change == Change::Remove;
        let flag = if removing {
            "hasLockPassword"
        } else {
            "hasBackupPassword"
        };
        if self.settings.draft[flag] != true {
            return;
        }
        let input = removing.then(|| {
            cx.new(|cx| {
                InputState::new(w, cx).masked(true).placeholder(tr(
                    zh,
                    "输入当前主密码",
                    "Enter the current master password",
                ))
            })
        });
        let (title, warning, confirm) = if removing {
            (
                tr(zh, "移除本机锁屏密码？", "Remove the local lock password?"),
                tr(
                    zh,
                    "这会移除本机主密码并关闭启动时锁屏和空闲自动锁定；连接配置和远程备份密码不会改变。请输入当前主密码确认，此操作不可撤销。",
                    "This removes the local master password and disables startup and idle auto-lock. Connection settings and the remote-backup password are unchanged. Enter the current master password to confirm. This cannot be undone.",
                ),
                tr(zh, "移除锁屏密码", "Remove lock password"),
            )
        } else {
            (
                tr(zh, "重置本机备份密码？", "Reset the local backup password?"),
                tr(
                    zh,
                    "这会清除本机保存的远程备份密码。已有加密备份仍需原密码恢复；连接配置和主密码不会改变。此操作不可撤销。",
                    "This clears the remote-backup password saved on this device. Existing encrypted backups still require their original password; connection settings and the master password are unchanged. This cannot be undone.",
                ),
                tr(zh, "重置备份密码", "Reset backup password"),
            )
        };
        let error = Rc::new(Cell::new(None));
        let pending = Rc::new(Cell::new(None));
        let edits = input.as_ref().map(|field| {
            let error = error.clone();
            w.subscribe(field, cx, move |_, event: &InputEvent, w, _| {
                if matches!(event, InputEvent::Change) {
                    error.set(None);
                    w.refresh();
                }
            })
        });
        let replies = {
            let error = error.clone();
            let pending = pending.clone();
            w.subscribe(&cx.entity(), cx, move |_, reply: &ResetReply, w, cx| {
                if pending.get() != Some(reply.0) {
                    return;
                }
                pending.set(None);
                error.set(reply.1);
                if reply.1.is_none() {
                    w.close_dialog(cx)
                } else {
                    w.refresh();
                }
            })
        };
        let focus = input.clone();
        w.open_alert_dialog(cx, move |d, w, cx| {
            let _subscriptions = (&edits, &replies);
            let owner = owner.clone();
            let input = input.clone();
            let pending = pending.clone();
            let busy = pending.get().is_some();
            let error = error.clone();
            let palette = *cx.global::<Palette>();
            crate::ui::confirm::action(d, cx, title, Some(warning))
                .in_window(w)
                .when_some(input.as_ref(), |d, i| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(unit(6.))
                            .mt(unit(2.))
                            .line_height(crate::ui::text(19.8))
                            .text_color(palette.muted)
                            .text_size(crate::ui::text(12.))
                            .child(tr(zh, "当前主密码", "Current master password"))
                            .child(
                                crate::ui::form_input(i, palette, w, cx)
                                    .id("remove-current")
                                    .accessibility_id("remove-current")
                                    .disabled(busy),
                            ),
                    )
                })
                .when_some(error.get(), |d, e: &str| {
                    d.child(
                        div().id("security-reset-error").test_support().child(
                            crate::interaction::modal_error(palette, e.to_owned())
                                .mt(unit(10.))
                                .aria_label(e.to_owned()),
                        ),
                    )
                })
                .ok_disabled(
                    input
                        .as_ref()
                        .is_some_and(|f| f.read(cx).value().is_empty()),
                )
                .submitting(busy)
                .ok_variant(ButtonVariant::Danger)
                .ok_text(confirm)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_cancel({
                    let pending = pending.clone();
                    move |_, _, _| pending.get().is_none()
                })
                .on_ok(move |_, w, cx| {
                    if pending.get().is_some() {
                        return false;
                    }
                    let value = input.as_ref().map(|f| f.read(cx).value().to_string());
                    if value.as_deref() == Some("") {
                        return false;
                    }
                    owner
                        .update(cx, |ws, cx| {
                            if !ws.settings_current(generation)
                                || ws.settings.tab != "security"
                                || ws.settings.draft[flag] != true
                            {
                                return true;
                            }
                            if !ws.settings.pending() {
                                error.set(None);
                                ws.save_security(change, value, cx);
                                pending.set(ws.settings.pending.get("security").copied());
                                w.refresh();
                            }
                            false
                        })
                        .unwrap_or(true)
                })
        });
        if let Some(field) = focus {
            field.read(cx).focus_handle(cx).focus(w, cx);
        }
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
        w.open_dialog(cx, move |d, w, cx| {
            d.entrance(crate::ui::confirm::ENTRANCE)
                .centered()
                .width(w.viewport_size().width)
                .close_button(false)
                .border_0()
                .rounded_none()
                .p_0()
                .bg(cx.global::<Palette>().bg)
                .child(preview.clone())
        });
    }
}

mod view;

struct Preview {
    loading: bool,
    zh: bool,
    field: Entity<InputState>,
}
impl Render for Preview {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let p = *cx.global::<Palette>();
        // A preview owns a disposable input and never invokes Workspace::unlock.
        let screen = if self.loading {
            div().flex().items_center().justify_center().child(tr(
                zh,
                "正在加载工作区…",
                "Loading workspace…",
            ))
        } else {
            crate::lock_screen::LockUi::default().surface(
                &self.field,
                zh,
                w,
                cx,
                true,
                |_, w, cx| w.close_dialog(cx),
            )
        };
        screen
            .relative()
            .w_full()
            .h((w.viewport_size().height - unit(64.)).max(unit(240.)))
            .text_color(p.text)
            .child(
                line()
                    .absolute()
                    .top(unit(20.))
                    .right(unit(24.))
                    .gap(unit(8.))
                    .child(
                        p.action_button("preview-switch")
                            .child(icon("app-refresh", 14., p.text))
                            .compact_label(if self.loading {
                                tr(zh, "切换为锁屏状态", "Show locked")
                            } else {
                                tr(zh, "切换为加载状态", "Show loading")
                            })
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.loading = !s.loading;
                                s.field.update(cx, |f, cx| f.set_value("", w, cx));
                                cx.notify();
                            })),
                    )
                    .child(
                        p.action_button("preview-close")
                            .primary()
                            .child(icon("material-close", 14., p.on_accent))
                            .compact_label(tr(zh, "关闭预览", "Close preview"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    ),
            )
    }
}
