use super::{Panel, tr, unit};
use gpui_kit::{
    Animation, AnimationExt, App, Role, TestSupportExt, Transformation, div, percentage,
    prelude::*, svg,
};
use std::time::Duration;

pub(super) const WORKSPACE_SWITCH: Duration = Duration::from_millis(240);
pub(super) const VIEW_SWITCH: Duration = Duration::from_millis(180);

impl Panel {
    pub(super) fn loading_mask(&self, id: &'static str, cx: &App) -> impl IntoElement + use<> {
        let p = self.palette;
        let arc = svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><path d="M3.343 3.343a8 8 0 0 1 11.314 0" stroke="black" stroke-width="2" fill="none"/></svg>"#.as_slice())
            .absolute().inset_0().size(unit(18.)).text_color(p.outline);
        let ring = div().relative().size(unit(18.)).child(
            div()
                .absolute()
                .inset_0()
                .rounded_full()
                .border(unit(2.))
                .border_color(p.outline.opacity(0.24)),
        );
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
            .child(if cx.reduce_motion() {
                ring.child(arc)
            } else {
                ring.child(arc.with_animation(
                    "spin",
                    Animation::new(Duration::from_millis(750)).repeat(),
                    |icon, t| icon.with_transformation(Transformation::rotate(percentage(t))),
                ))
            })
            .test_support()
    }
}
