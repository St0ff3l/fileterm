use super::{Panel, tr};
use gpui_kit::{App, Role, TestSupportExt, div, prelude::*};
use std::time::Duration;

pub(super) const WORKSPACE_SWITCH: Duration = Duration::from_millis(240);
pub(super) const VIEW_SWITCH: Duration = Duration::from_millis(180);

impl Panel {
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
