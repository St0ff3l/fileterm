//! Shared preference commits and change events have one application path.
//! The backend emits whole snapshots but has no monotonic event revision.
use super::{controls::pref, *};

const THEME: [&str; 4] = ["theme", "themeConfig", "followSystemTheme", "customThemes"];

// A successful local write can include a change from another window before
// its event is delivered. Only keep the controls owned by this write.
#[derive(Default)]
pub(super) struct LocalEdit {
    socket: bool,
    scrollback: bool,
    shell: bool,
    theme: bool,
    update: bool,
}

impl LocalEdit {
    pub(super) fn from_patch(patch: &Value) -> Self {
        Self {
            socket: patch["connectionDefaults"]
                .get("sshAgentSocketPath")
                .is_some(),
            scrollback: patch["terminalInteraction"]
                .get("scrollbackLines")
                .is_some(),
            shell: patch["localTerminalShells"]
                .get(terminal::PLATFORM)
                .is_some(),
            theme: THEME.iter().any(|k| patch.get(*k).is_some()),
            update: patch.get("updateChannel").is_some() || patch.get("updateRoutes").is_some(),
        }
    }
}

impl Settings {
    fn refresh_bound_fields(&mut self, old: &Value, next: &Value, local: LocalEdit) {
        // Recreate just the controls whose persisted value changed. This
        // invalidates a queued Blur from the old editor without touching an
        // unrelated shell, sync, password or provider draft.
        for (key, path, own_change) in [
            (
                "agent-socket",
                "connectionDefaults.sshAgentSocketPath",
                local.socket,
            ),
            (
                "history-limit",
                "terminalInteraction.scrollbackLines",
                local.scrollback,
            ),
            (
                "history-limit",
                "terminalInteraction.unlimitedScrollback",
                false,
            ),
        ] {
            if !own_change && pref(old, path) != pref(next, path) {
                self.fields.remove(key);
            }
        }
        if !local.shell
            && old["localTerminalShells"][terminal::PLATFORM]
                != next["localTerminalShells"][terminal::PLATFORM]
        {
            self.fields.remove("local-shell");
        }
        if !local.theme && THEME.iter().any(|&k| old[k] != next[k]) {
            self.theme_epoch += 1;
            self.editing_theme = None;
            self.fields.remove("theme-name");
        }
        if !local.update
            && self.tab == "updates"
            && (old["updateChannel"] != next["updateChannel"]
                || old["updateRoutes"] != next["updateRoutes"])
        {
            self.clear_secrets();
        }
    }
}

impl Workspace {
    /// Mainline hook for app:ui-preferences-changed. Pass None to reconcile
    /// after event lag or unlock. Local echo is common and needs no disk read.
    pub(crate) fn ui_preferences_changed(
        &mut self,
        payload: Option<&Value>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.store.locked
            || payload.is_some_and(|v| !v.is_object() || v == &self.store.preferences)
        {
            return false;
        }
        let latest = commands::app_get_ui_preferences(self.store.app.clone())
            .ok()
            .and_then(|prefs| serde_json::to_value(prefs).ok());
        let Some(latest) = latest else {
            self.show_error(
                tr(
                    self.zh,
                    "无法读取最新偏好设置。",
                    "Could not load the latest preferences.",
                )
                .into(),
                cx,
            );
            return false;
        };
        if latest == self.store.preferences {
            return false;
        }
        self.apply_settings_preferences(latest, LocalEdit::default(), w, cx);
        true
    }

    pub(super) fn apply_settings_preferences(
        &mut self,
        value: Value,
        local: LocalEdit,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings
            .refresh_bound_fields(&self.store.preferences, &value, local);
        self.replace_preferences(value, cx);
        let zh = self.store.preferences["locale"] != "enUS";
        if self.zh != zh {
            self.zh = zh;
            self.manager.set_locale(Page::Connections, w, cx, zh);
            self.dashboard.set_locale(zh, w, cx);
            self.topology.set_locale(zh, w, cx);
            self.commands.controls.set_locale(Page::Commands, w, cx, zh);
            self.library.set_locale(w, cx, zh);
            self.settings.search.update(cx, |input, cx| {
                input.set_placeholder(tr(zh, "筛选设置...", "Filter settings..."), w, cx)
            });
            for (&key, field) in &self.settings.fields {
                if let Some(text) =
                    controls::field_placeholder(key, zh, &self.settings.ai, &self.settings.sync)
                {
                    field.update(cx, |input, cx| input.set_placeholder(text, w, cx));
                }
            }
            self.password.update(cx, |input, cx| {
                input.set_placeholder(tr(zh, "输入密码以解锁", "Enter password to unlock"), w, cx)
            });
        }
        self.refresh_palette(w, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Workspace, commands, terminal};
    use crate::{Page, visual::open_workspace};
    use gpui_kit::test::TestWindowExt;
    use serde_json::{Value, json};

    fn change(ws: &Workspace, update: Value) -> Value {
        let _runtime = ws.store.runtime.enter();
        json!(
            commands::app_set_ui_preferences(
                ws.store.app.clone(),
                serde_json::from_value(update).unwrap()
            )
            .unwrap()
        )
    }

    #[gpui_kit::test]
    fn preference_events_reconcile_out_of_order_and_preserve_other_drafts(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (owner, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            owner.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("terminal");
                ws.set_preference(json!({"locale":"zhCN","uiZoomPercent":100}), w, cx);
            });
            w.render_frame(cx);
            let old = owner.update(cx, |ws, cx| {
                ws.settings.fields["local-shell"]
                    .update(cx, |f, cx| f.set_value("draft-shell", w, cx));
                let history = ws.settings.fields["history-limit"].clone();
                history.update(cx, |f, cx| f.set_value("111", w, cx));
                let echo = ws.store.preferences.clone();
                assert!(!ws.ui_preferences_changed(Some(&echo), w, cx));
                assert!(!ws.ui_preferences_changed(Some(&Value::Null), w, cx));
                let first = change(ws, json!({"uiZoomPercent":110, "locale":"enUS"}));
                let mut interaction = first["terminalInteraction"].clone();
                interaction["scrollbackLines"] = json!(2222);
                let second = change(
                    ws,
                    json!({"uiZoomPercent":120,"terminalInteraction":interaction}),
                );
                assert!(ws.ui_preferences_changed(Some(&first), w, cx));
                assert_eq!(ws.store.preferences["uiZoomPercent"], 120);
                assert!(!ws.zh);
                assert!(!ws.ui_preferences_changed(Some(&second), w, cx));
                assert!(!ws.ui_preferences_changed(Some(&first), w, cx));
                history
            });
            w.render_frame(cx);
            owner.update(cx, |ws, cx| {
                assert_eq!(ws.settings.text("local-shell", cx), "draft-shell");
                assert_ne!(ws.settings.fields["history-limit"], old);
                assert_eq!(ws.settings.text("history-limit", cx), "2222");
                old.update(cx, |f, cx| f.set_value("1", w, cx));
                let shell = change(
                    ws,
                    json!({"localTerminalShells":{(terminal::PLATFORM):"selected-shell"}}),
                );
                ws.store.locked = true;
                assert!(!ws.ui_preferences_changed(Some(&shell), w, cx));
                ws.store.locked = false;
                assert!(ws.ui_preferences_changed(None, w, cx));
            });
            w.render_frame(cx);
            owner.update(cx, |ws, cx| {
                assert_eq!(ws.settings.text("local-shell", cx), "selected-shell");
                assert_eq!(
                    ws.store.preferences["terminalInteraction"]["scrollbackLines"],
                    2222
                );
                let saved = json!(commands::app_get_ui_preferences(ws.store.app.clone()).unwrap());
                assert_eq!(saved, ws.store.preferences);
            });
        });
        crate::settings::tests::cleanup(root);
    }

    #[gpui_kit::test]
    fn local_save_observes_a_remote_write_before_its_event(cx: &mut gpui_kit::TestAppContext) {
        let (owner, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            owner.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("connections");
            });
            w.render_frame(cx);
            owner.update(cx, |ws, cx| {
                let stale = ws.settings.fields["agent-socket"].clone();
                let other = change(
                    ws,
                    json!({"connectionDefaults":{"sshAgentSocketPath":"synthetic-agent"}}),
                );
                ws.set_preference(
                    json!({"connectionDefaults":{"enableExecChannel":false}}),
                    w,
                    cx,
                );
                assert!(!ws.ui_preferences_changed(Some(&other), w, cx));
                assert!(!ws.settings.fields.contains_key("agent-socket"));
                stale.update(cx, |field, cx| field.set_value("obsolete", w, cx));
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = owner.read(cx);
            assert_eq!(ws.settings.text("agent-socket", cx), "synthetic-agent");
            assert_eq!(
                ws.store.preferences["connectionDefaults"]["enableExecChannel"],
                false
            );
            assert_eq!(
                json!(commands::app_get_ui_preferences(ws.store.app.clone()).unwrap()),
                ws.store.preferences
            );
        });
        crate::settings::tests::cleanup(root);
    }

    #[gpui_kit::test]
    fn preference_read_failure_keeps_last_snapshot_and_channel_switch_invalidates_pending_status(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (owner, cx, root) = open_workspace(cx);
        cx.update(|w, cx| {
            owner.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("updates");
                ws.set_preference(json!({"updateChannel":"stable"}), w, cx);
                let ticket = ws.settings.begin("status").unwrap();
                let next = change(ws, json!({"updateChannel":"beta"}));
                assert!(ws.ui_preferences_changed(Some(&next), w, cx));
                assert!(!ws.settings.release(ticket));
                assert!(!ws.settings.pending());
                let path = fileterm_lib::storage::state_path(&ws.store.app).unwrap();
                assert!(path.starts_with(&root));
                std::fs::write(&path, b"{broken").unwrap();
                assert!(!ws.ui_preferences_changed(None, w, cx));
                assert_eq!(ws.store.preferences, next);
                assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
                assert!(ws.error.is_some());
            });
        });
        crate::settings::tests::cleanup(root);
    }
    #[gpui_kit::test]
    fn workspace_bus_reconciles_preferences_and_keeps_locked_state(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = open_workspace(cx);
        let app = cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                ws.settings.select("updates");
                change(ws, json!({"uiZoomPercent":125}));
                ws.store.app.clone()
            })
        });
        cx.run_until_parked();
        let flags = json!({"lockEnabled":true,"hasLockPassword":true,"hasBackupPassword":false,"idleLockMinutes":10});
        app.emit("app:security-settings-changed", &flags).unwrap();
        app.emit(
            "app:update-status",
            json!({"state":"downloading","percent":28}),
        )
        .unwrap();
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.store.preferences["uiZoomPercent"], 125);
                assert_eq!(ws.store.idle_lock_minutes, 10);
                assert_eq!(ws.settings.draft["status"]["percent"], 28);
                assert_eq!(ws.update_status["percent"], 28);
                ws.lock(w, cx);
            })
        });
        app.emit("app:security-settings-changed",json!({"lockEnabled":false,"hasLockPassword":false,"hasBackupPassword":false,"idleLockMinutes":0})).unwrap();
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(ws.store.locked && ws.store.has_lock_password);
            assert_eq!(ws.store.idle_lock_minutes, 10);
        });
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
