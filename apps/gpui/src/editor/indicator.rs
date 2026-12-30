use crate::ui::unit;
use gpui_kit::{App, Hsla, RenderOnce, Window, canvas, fill, prelude::*};

#[derive(IntoElement)]
pub(super) struct Indicator(pub usize, pub Hsla);

impl RenderOnce for Indicator {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self(index, color) = self;
        let position = crate::ui::segmented::position("section-indicator", index as f32, w, cx);
        canvas(
            |_, _, _| (),
            move |mut rect, _, w, _| {
                rect.origin.y += unit(36. * position);
                w.paint_quad(fill(rect, color).corner_radii(unit(6.)));
            },
        )
        .absolute()
        .left(unit(8.))
        .right(unit(8.))
        .top(unit(12.))
        .h(unit(32.))
    }
}
