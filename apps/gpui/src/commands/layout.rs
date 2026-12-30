//! The section and left-column width belong to the outer session tab. They
//! survive a view remount, but never move to another tab or to disk.
use super::Workspace;
use gpui_kit::Context;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Files,
    Commands,
    Tunnels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub width: f32,
    pub section: Section,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            width: 300.,
            section: Section::Files,
        }
    }
}

#[derive(Default)]
pub(super) struct Panels(HashMap<String, Layout>);

impl Panels {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        cx.observe_self(|ws, _| {
            let panels = &mut ws.commands.panels.0;
            if ws.store.locked {
                panels.clear();
            } else if !panels.is_empty() {
                panels.retain(|id, _| {
                    ws.sessions
                        .tabs
                        .iter()
                        .any(|tab| tab["id"].as_str() == Some(id))
                });
            }
        })
        .detach();
        Self::default()
    }
}

impl Workspace {
    pub(crate) fn panel_layout(&self) -> Layout {
        if self.store.locked {
            return Layout::default();
        }
        self.sessions
            .active
            .as_deref()
            .and_then(|id| self.commands.panels.0.get(id))
            .copied()
            .unwrap_or_default()
    }

    fn live_panel(&mut self) -> Option<&mut Layout> {
        let id = self.sessions.active.as_deref()?;
        if self.store.locked || !self.sessions.tabs.iter().any(|tab| tab["id"] == id) {
            return None;
        }
        Some(self.commands.panels.0.entry(id.to_owned()).or_default())
    }

    pub(crate) fn resize_session_panel(&mut self, width: f32) -> bool {
        if width.is_finite()
            && width >= 140.
            && let Some(layout) = self.live_panel()
        {
            layout.width = width;
            return true;
        }
        false
    }

    pub(crate) fn remember_section(&mut self, section: Section) {
        if let Some(layout) = self.live_panel() {
            layout.section = section;
        }
    }
}
