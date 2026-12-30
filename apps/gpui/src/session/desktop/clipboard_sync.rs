use super::*;

#[derive(Default)]
pub(super) struct ClipboardSync {
    pub(super) last: String,
    pub(super) file_busy: bool,
    pub(super) menu_refresh: Option<Task<()>>,
    version: u64,
    task: Option<Task<()>>,
}

impl ClipboardSync {
    pub(super) fn remember(&mut self, version: u64, text: &str) {
        self.version = version;
        self.last = text.into();
    }

    fn changed(&self, text: &str) -> bool {
        !text.is_empty() && text.len() <= 16 * 1024 && text != self.last
    }

    fn remote(&mut self, version: u64, text: Option<String>) -> Option<String> {
        if self.version == version {
            return None;
        }
        self.version = version;
        let value = text.filter(|v| self.changed(v))?;
        self.last.clone_from(&value);
        Some(value)
    }
}

impl Workspace {
    fn clipboard_desktop(&mut self, w: &Window) -> Option<&mut Desktop> {
        let d = self.sessions.desktop.as_mut()?;
        let o = self.sessions.desktop_settings.get(&d.id)?;
        let session = &self.sessions.snapshot["sessions"][&d.id];
        if !o.sync_clipboard
            || o.read_only
            || self.store.locked
            || !w.is_window_active()
            || self.sessions.active.as_ref() != Some(&d.id)
            || d.size.0 == 0
            || session["connected"] != true
            || session["rdpStandardSecurity"] == true
            || d.surface.as_ref().is_none_or(Surface::closed)
        {
            return None;
        }
        Some(d)
    }

    pub(super) fn sync_desktop_clipboard(&mut self, w: &Window, cx: &mut Context<Self>) {
        let Some(d) = self.clipboard_desktop(w) else {
            if let Some(d) = self.sessions.desktop.as_mut() {
                d.clipboard.task = None;
                if self.store.locked
                    || self
                        .sessions
                        .desktop_settings
                        .get(&d.id)
                        .is_none_or(|o| !o.sync_clipboard || o.read_only)
                {
                    d.clipboard.last.clear();
                }
            }
            return;
        };
        if d.clipboard.task.is_some() {
            return;
        }
        let Some(generation) = d.surface.as_ref().map(Surface::generation) else {
            return;
        };
        let id = d.id.clone();
        d.clipboard.task = Some(cx.spawn_in(w, async move |view, cx| {
            let mut first = true;
            loop {
                if view
                    .update_in(cx, |ws, w, cx| {
                        let Some(d) = ws.clipboard_desktop(w).filter(|d| d.id == id) else {
                            return;
                        };
                        let Some(surface) =
                            d.surface.as_ref().filter(|s| s.generation() == generation)
                        else {
                            return;
                        };
                        let Ok((version, text)) = surface.clipboard_snapshot() else {
                            return;
                        };
                        if let Some(value) = d.clipboard.remote(version, text) {
                            cx.write_to_clipboard(ClipboardItem::new_string(value));
                        } else if first
                            && let Some(text) =
                                cx.read_from_clipboard().and_then(|item| item.text())
                            && d.clipboard.changed(&text)
                            && surface
                                .send(DesktopInput::Clipboard { text: text.clone() })
                                .is_ok()
                        {
                            d.clipboard.last = text;
                        }
                        first = false;
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::ClipboardSync;
    #[test]
    fn remote_sync_ignores_duplicates_empty_and_oversized_values() {
        let mut sync = ClipboardSync::default();
        assert_eq!(sync.remote(1, Some("中".into())), Some("中".into()));
        assert!(!sync.changed("中"));
        assert_eq!(sync.remote(1, Some("stale".into())), None);
        assert_eq!(sync.remote(2, Some("中".into())), None);
        assert_eq!(sync.remote(3, None), None);
        assert_eq!(sync.remote(4, Some(String::new())), None);
        assert_eq!(sync.remote(5, Some("中".repeat(5500))), None);
        assert!(sync.changed("next"));
    }
}
