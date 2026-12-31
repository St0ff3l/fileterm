use super::*;
impl Workspace {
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
        let mut fields = line()
            .gap(unit(14.))
            .flex_wrap()
            .border_t_1()
            .border_color(p.border)
            .pt(unit(10.));
        let current = if backup {
            tr(zh, "当前远程备份密码", "Current backup password")
        } else {
            tr(zh, "当前主密码", "Current master password")
        };
        let label = if backup {
            tr(
                zh,
                if has {
                    "新远程备份密码"
                } else {
                    "远程备份密码"
                },
                "New remote backup password",
            )
        } else if !has {
            tr(zh, "设置主密码", "Set master password")
        } else {
            tr(zh, "新主密码", "New master password")
        };
        let confirm = if backup {
            tr(
                zh,
                if has {
                    "确认新远程备份密码"
                } else {
                    "确认远程备份密码"
                },
                "Confirm backup password",
            )
        } else {
            tr(
                zh,
                if has {
                    "确认新主密码"
                } else {
                    "确认主密码"
                },
                "Confirm master password",
            )
        };
        let busy = self.settings.pending();
        let pending = self.settings.pending.get("security");
        let reset = if backup {
            Change::Reset
        } else {
            Change::Remove
        };
        let generation = self.settings.generation;
        let editing = (!backup
            && (self.settings.draft["lockEnabled"] != self.settings.initial_lock_enabled
                || self.settings.draft["idleLockMinutes"] != self.store.idle_lock_minutes))
            || keys.iter().any(|key| {
                self.settings
                    .fields
                    .get(*key)
                    .is_some_and(|field| !field.read(cx).value().is_empty())
            });
        let actions = line()
            .pt(unit(4.))
            .gap_y(unit(8.))
            .flex_wrap()
            .child(
                p.action_button(change.name())
                    .primary()
                    .h(unit(32.))
                    .when(!busy, |b| b.child(icon("app-check", 12., p.on_accent)))
                    .disabled(busy)
                    .loading(pending.is_some_and(|t| t.action == change.name()))
                    .panel_label(if backup {
                        if has {
                            tr(zh, "更换备份密码", "Change backup password")
                        } else {
                            tr(zh, "保存备份密码", "Save backup password")
                        }
                    } else {
                        tr(zh, "应用会话设置", "Apply session settings")
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.settings_current(generation) {
                            ws.save_security(change, None, cx)
                        }
                    })),
            )
            .when(!backup, |d| {
                d.child(
                    p.action_button("preview-security")
                        .h(unit(32.))
                        .disabled(busy)
                        .child(icon("app-shield-check", 12., p.text))
                        .panel_label(tr(zh, "预览会话锁屏", "Preview lock screen"))
                        .on_click(cx.listener(|ws, _, w, cx| ws.preview_security(w, cx))),
                )
            })
            .when(editing, |d| {
                d.child(
                    p.action_button(if backup {
                        "cancel-backup"
                    } else {
                        "cancel-lock"
                    })
                    .disabled(busy)
                    .panel_label(tr(zh, "取消更改", "Cancel changes"))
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
            })
            .when(has, |d| {
                d.child(
                    p.action_button(reset.name())
                        .custom(
                            gpui_kit::component::button::ButtonCustomVariant::new(cx)
                                .foreground(p.danger)
                                .hover(p.danger_surface)
                                .hover_foreground(p.danger)
                                .active(p.danger_surface),
                        )
                        .border_1()
                        .border_color(p.danger)
                        .child(icon("app-refresh", 12., p.danger))
                        .disabled(busy)
                        .panel_label(if backup {
                            tr(
                                zh,
                                "忘记密码？重置本机备份密码",
                                "Forgot password? Reset local backup password",
                            )
                        } else {
                            tr(zh, "移除锁屏密码", "Remove master password")
                        })
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if ws.settings_current(generation) {
                                ws.confirm_reset(reset, w, cx)
                            }
                        })),
                )
            });
        for (key, title) in keys
            .iter()
            .zip([current, label, confirm])
            .skip(usize::from(!has))
        {
            fields = fields.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(unit(6.))
                    .min_w(unit(140.))
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(15.))
                            .text_color(p.muted)
                            .child(title),
                    )
                    .child(self.settings_input(key, title, "", true, w, cx)),
            );
        }
        let policy = match (backup, has) {
            (true, true) => tr(
                zh,
                "更换备份密码需要当前密码；已有远程备份仍需使用旧密码恢复。",
                "Enter the current password to change it. Keep the old password to restore previous backups.",
            ),
            (true, false) => tr(
                zh,
                "至少 8 个字符，并同时包含大写和小写英文字母。",
                "Use at least 8 characters including uppercase and lowercase letters.",
            ),
            (false, true) => tr(
                zh,
                "更换或移除主密码需要当前主密码；只调整锁屏设置时可以留空。",
                "Enter the current password to change or remove it. Leave blank to adjust lock settings only.",
            ),
            (false, false) => tr(
                zh,
                "主密码至少 4 个字符。密码只在本机验证，不会写入日志。",
                "Use at least 4 characters. The password is verified locally and never logged.",
            ),
        };
        panel()
            .gap(unit(14.))
            .flex_none()
            .child(fields)
            .child(
                hint(p, policy)
                    .mt(-unit(4.))
                    .text_size(crate::ui::text(11.))
                    .line_height(crate::ui::text(16.5)),
            )
            .child(actions)
    }
    pub(in crate::settings) fn security_settings(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (zh, p) = (self.zh, self.palette);
        if self.settings.draft.is_null() {
            match commands::app_get_security_settings(self.store.app.clone()) {
                Ok(next) => {
                    self.settings.initial_lock_enabled = next.lock_enabled;
                    self.settings.draft = json!(next)
                }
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
                                .panel_label(tr(zh, "重试", "Retry"))
                                .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                        );
                }
            }
        }
        let busy = self.settings.pending();
        let generation = self.settings.generation;
        let has_master = self.settings.draft["hasLockPassword"] == true;
        let has_backup = self.settings.draft["hasBackupPassword"] == true;
        let disabled = busy
            || (!has_master
                && self
                    .settings
                    .fields
                    .get(MASTER[1])
                    .is_none_or(|field| field.read(cx).value().is_empty()));
        let timeout = select(
            "idle-lock",
            self.settings.draft["idleLockMinutes"].clone(),
            IDLE.iter().map(|n| (json!(n), duration(*n, zh))).collect(),
            p,
            cx,
            move |ws, v, _, cx| {
                if !disabled && !ws.settings.pending() && ws.settings_current(generation) {
                    ws.settings.draft["idleLockMinutes"] = v;
                    cx.notify();
                }
            },
        );
        let startup = tr(zh, "启用启动时自动锁屏保护", "Lock on startup");
        let toggle = cx.listener(move |ws, enabled: &bool, _, cx| {
            if !disabled && !ws.settings.pending() && ws.settings_current(generation) {
                ws.settings.draft["lockEnabled"] = json!(enabled);
                cx.notify();
            }
        });
        let check = crate::ui::selection::SelectionControl::new("lockEnabled")
            .label(startup)
            .checked(self.settings.draft["lockEnabled"] == true)
            .disabled(disabled)
            .into_checkbox(w, cx, toggle);
        let card = |title: &'static str, detail: &'static str, has: bool| {
            panel()
                .flex_none()
                .gap(unit(14.))
                .px(unit(16.))
                .py(unit(14.))
                .rounded(unit(6.))
                .border_1()
                .border_color(p.border)
                .bg(p.card)
                .child(
                    row(p, title, detail)
                        .line_height(crate::ui::text(15.6))
                        .items_start()
                        .child(configured_badge(
                            p,
                            if has {
                                tr(zh, "已配置", "Configured")
                            } else {
                                tr(zh, "未配置", "Not configured")
                            },
                            has,
                        )),
                )
        };
        let preference = |label: &'static str, detail: &'static str| {
            row(p, label, detail)
                .line_height(crate::ui::text(15.6))
                .border_t_1()
                .border_color(p.border)
                .pt(unit(10.))
                .gap(unit(16.))
        };
        let lock=section(p,tr(zh,"会话安全","Session security")).gap(unit(12.))
            .child(hint(p,tr(
zh,
"用主密码保护当前工作区，并统一管理 WebDAV / S3 远程备份密码；配置主密码后可从左下角随时手动锁屏。",
"Protect this workspace with a master password and manage WebDAV / S3 backup passwords. Once configured, you can lock the workspace from the lower left.",
)).max_w(unit(440.)).mb(unit(4.)))
            .child(card(tr(zh,"主密码","Master password"),tr(
zh,
"主密码只用于本机锁屏验证，不会显示或通过桥接层返回。",
"The master password is verified locally and never returned to the interface.",
),has_master)
                .child(preference(startup,tr(
zh,
"开启后，应用程序在启动时会自动锁定；空闲自动锁定由下方设置单独控制。",
"Lock when the application starts. Idle locking is controlled separately below.",
)).child(check))
                .child(preference(tr(zh,"空闲自动锁定","Idle lock"),tr(
zh,
"应用程序空闲达到所选时间后自动锁定；选择“永不”可关闭空闲自动锁定。",
"Lock after the selected period of inactivity. Choose Never to disable idle locking.",
)).flex_wrap().child(div().w(unit(180.)).max_w_full().child(timeout.disabled(disabled))))
                .child(self.password_rows(Change::Master,w,cx)));
        let title = tr(zh, "远程备份密码", "Remote backup password");
        let detail = tr(
            zh,
            "WebDAV 与 S3 使用同一个密码加密远程备份包，其中包含 FileTerm SSH 密钥库。",
            "WebDAV and S3 use the same password to encrypt remote backups, including the FileTerm SSH key store.",
        );
        let backup=section(p,title).gap(unit(12.)).child(hint(p,detail).mb(unit(4.)))
            .child(card(title,detail,has_backup)
                .child(line().px(unit(12.)).py(unit(10.)).rounded(unit(6.)).bg(p.highlight.opacity(0.06)).border_1().border_color(p.border)
                    .child(icon("app-shield",14.,p.highlight))
                    .child(hint(p,tr(
zh,
"上传和下载会自动使用这里保存的备份密码；未配置时会自动跳转回本页。",
"Uploads and downloads use the saved backup password. If unset, you will return here to configure it.",
)).flex_1()))
                .child(self.password_rows(Change::Backup,w,cx)));
        if self.settings.focus_backup {
            self.settings.focus_backup = false;
            let focus = self.settings.fields["backupPassword"].clone();
            w.defer(cx, move |w, cx| focus.update(cx, |s, cx| s.focus(w, cx)));
        }
        panel().child(lock).child(backup).child(line().gap(unit(6.)).pt(unit(2.)).child(icon("app-terminal-file",12.,p.faint)).child(hint(p,tr(
zh,
"密码不会写入日志，也不会通过前端读取；Windows 便携版保存在程序目录 config/security.json。",
"Passwords are not logged or returned to the interface. Portable Windows builds use config/security.json in the application directory.",
)).flex_1().text_size(crate::ui::text(11.))))
    }
}
