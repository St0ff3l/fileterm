#[derive(Default)]
struct SessionLockData {
    locked: bool,
    provisional: bool,
    generation: u64,
    deferred: HashMap<String, bool>,
}

pub(crate) struct SessionLockRegistry {
    data: Mutex<SessionLockData>,
}

impl SessionLockRegistry {
    fn new(locked: bool, provisional: bool) -> Self {
        Self {
            data: Mutex::new(SessionLockData {
                locked,
                provisional,
                ..SessionLockData::default()
            }),
        }
    }
}

fn locked_quit_needs_editor_review(locked: bool, has_editors: bool) -> bool {
    locked && has_editors
}

fn menu_action_allowed_while_locked(action: &str) -> bool {
    matches!(action, "about" | "window-minimize" | "show-main" | "quit")
}

impl SessionLockData {
    fn lock(&mut self) -> u64 {
        self.locked = true;
        self.provisional = false;
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    fn allow_show(&mut self, label: &str, minimized: bool) -> bool {
        if label != "main" && self.locked {
            self.deferred.entry(label.to_owned()).or_insert(minimized);
            false
        } else {
            true
        }
    }

    fn unlock(&mut self, generation: u64) -> Option<Vec<(String, bool)>> {
        if self.generation != generation {
            return None;
        }
        self.locked = false;
        self.generation = self.generation.wrapping_add(1);
        Some(self.deferred.drain().collect())
    }

    fn reconcile_settings(
        &mut self,
        lock_enabled: bool,
        has_password: bool,
    ) -> Vec<(String, bool)> {
        let unlock = self.locked && (!has_password || (self.provisional && !lock_enabled));
        self.provisional = false;
        if unlock {
            self.unlock(self.generation).unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    fn require_unlocked(&self) -> Result<(), AppError> {
        if self.locked {
            Err(AppError::Command(
                "会话已锁定，请先解锁再修改安全设置".into(),
            ))
        } else {
            Ok(())
        }
    }
}

pub(crate) async fn lock_session_windows(app: &AppHandle<Wry>) -> Result<(), AppError> {
    let registry = app.state::<SessionLockRegistry>();
    let settings_error = {
        let mut state = registry
            .data
            .lock()
            .map_err(|error| AppError::Window(error.to_string()))?;
        if app
            .state::<QuitPreparationRegistry>()
            .in_progress
            .load(Ordering::Acquire)
        {
            if state.locked {
                state.generation = state.generation.wrapping_add(1);
            }
            return Err(AppError::Window("正在确认退出，请结束后重试锁屏".into()));
        }
        let settings_error =
            match crate::commands::app_get_security_settings(crate::runtime_app(app)) {
                Ok(settings) if !settings.has_lock_password => {
                    return Err(AppError::Command("未设置锁屏密码".into()));
                }
                Ok(_) => None,
                Err(error) => Some(error),
            };
        state.lock();
        settings_error
    };
    let (sender, receiver) = oneshot::channel();
    let target = app.clone();
    app.run_on_main_thread(move || {
        let registry = target.state::<SessionLockRegistry>();
        let result = (|| {
            let mut state = registry
                .data
                .lock()
                .map_err(|error| AppError::Window(error.to_string()))?;
            if !state.locked {
                return Ok(());
            }
            let mut failure = None;
            for (label, window) in target.webview_windows() {
                let minimized = window.is_minimized().unwrap_or(false);
                if label != "main" && (minimized || window.is_visible().unwrap_or(true)) {
                    state.deferred.entry(label).or_insert(minimized);
                    if let Err(error) = window.hide() {
                        failure.get_or_insert_with(|| AppError::Window(error.to_string()));
                    }
                }
            }
            failure.map_or(Ok(()), Err)
        })();
        let _ = sender.send(result);
    })
    .map_err(|error| AppError::Window(error.to_string()))?;
    tokio::time::timeout(std::time::Duration::from_secs(5), receiver)
        .await
        .map_err(|_| AppError::Window("锁定独立窗口超时，请重试".into()))?
        .map_err(|error| AppError::Window(error.to_string()))??;
    match settings_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

pub(crate) fn restore_session_windows(app: &AppHandle<Wry>, labels: Vec<(String, bool)>) {
    if labels.is_empty() {
        return;
    }
    let main_visible = app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(true)
    });
    if !main_visible {
        let registry = app.state::<SessionLockRegistry>();
        let mut state = registry
            .data
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        for (label, minimized) in labels {
            state.deferred.entry(label).or_insert(minimized);
        }
        return;
    }
    for (label, minimized) in labels {
        if let Some(window) = app.get_webview_window(&label) {
            if !minimized {
                restore_window(app, &window, false);
                continue;
            }
            let target = app.clone();
            let restored = window.clone();
            if let Err(error) = window.run_on_main_thread(move || {
                let registry = target.state::<SessionLockRegistry>();
                let mut state = registry
                    .data
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if !state.allow_show(restored.label(), true) {
                    return;
                }
                if let Err(error) = restored.show().and_then(|_| restored.minimize()) {
                    crate::services::logging::warn(
                        &crate::runtime_app(&target),
                        "window",
                        format!("restore minimized window failed: {error}"),
                    );
                }
            }) {
                crate::services::logging::warn(
                    &crate::runtime_app(app),
                    "window",
                    format!("schedule minimized window restore failed: {error}"),
                );
            }
        }
    }
}

pub(crate) async fn show_window_with_session_lock(
    app: &AppHandle<Wry>,
    window: &WebviewWindow<Wry>,
) -> Result<(), AppError> {
    let (sender, receiver) = oneshot::channel();
    let target = app.clone();
    let shown = window.clone();
    window
        .run_on_main_thread(move || {
            let result = (|| {
                let registry = target.state::<SessionLockRegistry>();
                let mut state = registry
                    .data
                    .lock()
                    .map_err(|error| AppError::Window(error.to_string()))?;
                if !state.allow_show(shown.label(), false) {
                    return Ok(());
                }
                if let Err(error) = shown.unminimize() {
                    crate::services::logging::warn(
                        &crate::runtime_app(&target),
                        "window",
                        format!(
                            "unminimize before show failed label={}: {error}",
                            shown.label()
                        ),
                    );
                }
                shown
                    .show()
                    .map_err(|error| AppError::Window(error.to_string()))?;
                shown
                    .set_focus()
                    .map_err(|error| AppError::Window(error.to_string()))?;
                let deferred = if shown.label() == "main" && !state.locked {
                    state.deferred.drain().collect()
                } else {
                    Vec::new()
                };
                drop(state);
                restore_session_windows(&target, deferred);
                Ok(())
            })();
            let _ = sender.send(result);
        })
        .map_err(|error| AppError::Window(error.to_string()))?;
    receiver
        .await
        .map_err(|error| AppError::Window(error.to_string()))?
}

#[cfg(test)]
mod session_lock_tests {
    use super::*;

    #[test]
    fn blocks_children_and_stale_unlocks_without_losing_deferred_windows() {
        let mut state = SessionLockData::default();
        let old = state.lock();
        assert!(state.require_unlocked().is_err());
        assert!(state.allow_show("main", false));
        assert!(!state.allow_show("editor", true));
        let current = state.lock();
        assert!(state.unlock(old).is_none());
        assert!(!state.allow_show("manager", false));
        let mut restored = state.unlock(current).unwrap();
        restored.sort();
        assert_eq!(
            restored,
            [("editor".to_string(), true), ("manager".to_string(), false)]
        );
        assert!(state.allow_show("editor", false));
        assert!(state.require_unlocked().is_ok());
        state.lock();
        assert!(!state.allow_show("editor", true));
    }

    #[test]
    fn startup_lock_defers_children_until_current_generation_unlocks() {
        let registry = SessionLockRegistry::new(true, false);
        let mut state = registry.data.lock().unwrap();
        assert!(state.allow_show("main", false));
        assert!(!state.allow_show("manager", false));
        let generation = state.generation;
        assert_eq!(
            state.unlock(generation).unwrap(),
            [("manager".to_string(), false)]
        );
        assert!(state.allow_show("manager", false));
    }

    #[test]
    fn settings_recovery_only_clears_a_provisional_or_passwordless_lock() {
        let mut provisional = SessionLockData {
            locked: true,
            provisional: true,
            ..SessionLockData::default()
        };
        assert!(!provisional.allow_show("child", false));
        assert_eq!(
            provisional.reconcile_settings(false, true),
            [("child".to_string(), false)]
        );
        assert!(!provisional.locked);

        let mut manual = SessionLockData::default();
        manual.lock();
        assert!(manual.reconcile_settings(false, true).is_empty());
        assert!(manual.locked);
        assert!(manual.reconcile_settings(false, false).is_empty());
        assert!(!manual.locked);
    }

    #[test]
    fn locked_quit_requires_unlock_when_an_editor_needs_review() {
        assert!(locked_quit_needs_editor_review(true, true));
        assert!(!locked_quit_needs_editor_review(true, false));
        assert!(!locked_quit_needs_editor_review(false, true));
    }

    #[test]
    fn locked_menu_only_allows_safe_window_actions() {
        for action in ["about", "window-minimize", "show-main", "quit"] {
            assert!(menu_action_allowed_while_locked(action));
        }
        for action in [
            "new-connection",
            "connection-manager",
            "workspace-new-tab",
            "view-ui-zoom-in",
            "window-request-close",
        ] {
            assert!(!menu_action_allowed_while_locked(action));
        }
    }
}
