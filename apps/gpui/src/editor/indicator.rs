use crate::ui::unit;
use gpui_kit::{App, BoxShadow, Hsla, RenderOnce, Window, canvas, fill, prelude::*, rgba};

#[derive(IntoElement)]
pub(super) enum Indicator {
    Navigation(usize, Hsla),
    Protocol(usize, Hsla),
}

impl RenderOnce for Indicator {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let (key, index, color) = match self {
            Self::Navigation(i, c) => ("section-indicator", i, c),
            Self::Protocol(i, c) => ("protocol-indicator", i, c),
        };
        let position = crate::ui::segmented::position(key, index as f32, w, cx);
        let nav = matches!(self, Self::Navigation(..));
        let bar = canvas(
            |_, _, _| (),
            move |mut rect, _, w, _| {
                if nav {
                    rect.origin.y += unit(36. * position);
                    w.paint_quad(fill(rect, color).corner_radii(unit(6.)));
                } else {
                    let gap = unit(4.);
                    let step = (rect.size.width + gap) / 5.;
                    rect.size.width = step - gap;
                    rect.origin.x += step * position;
                    w.paint_drop_shadows(
                        rect,
                        unit(2.).into(),
                        &[BoxShadow::new(unit(0.), unit(1.), rgba(0x0000000d).into())
                            .blur_radius(unit(2.))],
                    );
                    w.paint_quad(fill(rect, color).corner_radii(unit(2.)));
                }
            },
        )
        .absolute();
        if nav {
            bar.left(unit(8.))
                .right(unit(8.))
                .top(unit(12.))
                .h(unit(32.))
        } else {
            bar.inset(unit(3.))
        }
    }
}
