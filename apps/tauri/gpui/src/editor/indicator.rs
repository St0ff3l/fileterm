use gpui_kit::{
    App, BoxShadow, Hsla, RenderOnce, Window, base::animation::cubic_bezier, canvas, fill,
    prelude::*, px, rgba,
};

#[derive(IntoElement)]
pub(super) enum Indicator {
    Navigation(usize, Hsla),
    Target(usize, Hsla, Hsla),
    Route(usize, Hsla, Hsla),
    Protocol(usize, Hsla),
}

fn interpolate(from: f32, to: f32, seconds: f32) -> f32 {
    let elapsed = (seconds / 0.18).clamp(0., 1.);
    from + (to - from) * cubic_bezier(0.42, 0., 0.58, 1.)(elapsed)
}

impl RenderOnce for Indicator {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let (key, index, color) = match self {
            Self::Navigation(i, c) => ("section-indicator", i, c),
            Self::Target(i, c, _) => ("target-indicator", i, c),
            Self::Route(i, c, _) => ("route-indicator", i, c),
            Self::Protocol(i, c) => ("protocol-indicator", i, c),
        };
        let target = index as f32;
        let now = cx.background_executor().now();
        let motion = w.use_keyed_state(key, cx, |_, _| (target, target, now));
        // Start an interrupted move from the currently painted position.
        let position = motion.update(cx, |state, cx| {
            let (from, to, start) = *state;
            let current = interpolate(from, to, (now - start).as_secs_f32());
            if cx.reduce_motion() {
                *state = (target, target, now);
                return target;
            }
            if target != to {
                *state = (current, target, now);
            }
            current
        });
        if (position - target).abs() > 0.001 {
            w.request_animation_frame();
        }
        let nav = matches!(self, Self::Navigation(..));
        let bar = canvas(
            |_, _, _| (),
            move |mut rect, _, w, _| {
                if nav {
                    rect.origin.y += px(36. * position);
                    w.paint_quad(fill(rect, color).corner_radii(px(6.)));
                } else {
                    let (cols, gap) = match self {
                        Self::Target(..) => (3., px(2.)),
                        Self::Route(..) => (2., px(2.)),
                        _ => (5., px(4.)),
                    };
                    let step = (rect.size.width + gap) / cols;
                    rect.size.width = step - gap;
                    let mut selected = rect;
                    selected.origin.x += step * target;
                    let color = match self {
                        Self::Target(_, _, hover) | Self::Route(_, _, hover)
                            if selected.contains(&w.mouse_position()) =>
                        {
                            hover
                        }
                        _ => color,
                    };
                    rect.origin.x += step * position;
                    w.paint_drop_shadows(
                        rect,
                        px(2.).into(),
                        &[BoxShadow::new(px(0.), px(1.), rgba(0x0000000d).into())
                            .blur_radius(px(2.))],
                    );
                    w.paint_quad(fill(rect, color).corner_radii(px(2.)));
                }
            },
        )
        .absolute();
        if nav {
            bar.left(px(8.)).right(px(8.)).top(px(12.)).h(px(32.))
        } else {
            bar.inset(px(3.))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::interpolate;
    #[test]
    fn interrupted_selection_restarts_at_visible_position() {
        let midway = interpolate(0., 4., 0.09);
        assert!((midway - 2.).abs() < 0.001);
        assert_eq!(interpolate(midway, 1., 0.), midway);
        assert_eq!(interpolate(midway, 1., 0.18), 1.);
    }
}
