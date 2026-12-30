use super::{Panel, tr};
use gpui_kit::{App, Role, TestSupportExt, div, prelude::*};
use std::time::Duration;

pub(super) const WORKSPACE_SWITCH: Duration = Duration::from_millis(240);
pub(super) const VIEW_SWITCH: Duration = Duration::from_millis(180);

impl Panel {
    pub(super) fn workspace_cover(&mut self, switching: bool, connecting: bool) -> bool {
        // A workspace transition owns both panes until the last visible listing settles.
        let pending = (!self.tree_mode && self.local.loading)
            || (self.remote_state.is_none() && (self.remote.loading || self.opening_remote));
        self.refreshing = self.view == super::View::Files
            && (switching || connecting || (self.refreshing && pending));
        switching || self.refreshing
    }

    pub(super) fn loading_mask(&self, id: &'static str, cx: &App) -> impl IntoElement + use<> {
        let p = self.palette;
        div()
            .id(id)
            .role(Role::Status)
            .aria_label(tr(self.zh, "正在加载工作区…", "Loading workspace…"))
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.card.opacity(0.86))
            .flex()
            .items_center()
            .justify_center()
            .child(crate::motion::loading_ring(
                18.,
                p.outline.opacity(0.24),
                p.outline,
                Duration::from_millis(750),
                cx,
            ))
            .test_support()
    }
}
