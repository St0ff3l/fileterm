use super::Palette;
use crate::Workspace;
use crate::ui::unit;
use gpui_kit::{prelude::*, *};
fn interpolate(from: f32, to: f32, seconds: f32) -> f32 {
    let elapsed = (seconds * 1000. / crate::motion::MOVE_MS as f32).clamp(0., 1.);
    from + (to - from) * crate::motion::ease_in_out(elapsed)
}

pub(crate) fn position(key: &'static str, target: f32, w: &mut Window, cx: &mut App) -> f32 {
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
    position
}

fn label(title: &'static str, font: f32) -> Div {
    div()
        .text_size(super::text(font))
        .font_weight(FontWeight::MEDIUM)
        .child(title)
}

#[derive(IntoElement)]
pub struct Segments<const N: usize> {
    pub key: &'static str,
    pub selected: usize,
    pub neutral: bool,
    pub titles: [&'static str; N],
    pub font: f32,
    pub palette: Palette,
    pub disabled: [bool; N],
}

impl<const N: usize> Segments<N> {
    pub fn control(
        self,
        title: &'static str,
        ids: [&'static str; N],
        width: f32,
        cx: &Context<Workspace>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> Stateful<Div> {
        let disabled = self.disabled;
        let p = self.palette;
        let current = self.selected;
        let neutral = self.neutral;
        let change = std::rc::Rc::new(change);
        let keyboard = change.clone();
        let mut group = div()
            .id(self.key)
            .role(Role::RadioGroup)
            .aria_label(title)
            .relative()
            .flex()
            .items_center()
            .w(unit(width))
            .min_w_0()
            .max_w_full()
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .p(unit(3.))
            .gap(unit(if neutral { 4. } else { 2. }))
            .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, _, cx| {
                if e.keystroke.modifiers != Modifiers::default() {
                    return;
                }
                let step = match e.keystroke.key.as_str() {
                    "up" | "left" => N - 1,
                    "right" | "down" => 1,
                    _ => return,
                };
                if let Some(next) = (1..N)
                    .map(|i| (current + i * step) % N)
                    .find(|&i| !disabled[i])
                {
                    keyboard(ws, next, cx);
                }
                cx.stop_propagation();
            }));
        for (i, id) in ids.into_iter().enumerate() {
            let selected = current == i;
            let change = change.clone();
            let button = div()
                .id(id)
                .role(Role::RadioButton)
                .aria_label(self.titles[i])
                .aria_selected(selected)
                .flex()
                .flex_1()
                .min_w_0()
                .h(unit(28.))
                .px(unit(2.))
                .rounded(unit(2.))
                .justify_center()
                .items_center()
                .text_color(if disabled[i] { p.faint } else { p.muted })
                .when(disabled[i], |d| d.opacity(0.5).cursor_not_allowed())
                .when(!disabled[i], |d| {
                    d.focusable()
                        .tab_stop(
                            selected
                                || (disabled[current]
                                    && disabled.iter().position(|v| !*v) == Some(i)),
                        )
                        .cursor_pointer()
                        .focus_visible(move |s| {
                            s.shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                    .spread_radius(unit(2.)),
                            ])
                        })
                        .when(!selected, |d| {
                            d.hover(move |s| {
                                let s = s.text_color(p.text);
                                if neutral { s } else { s.bg(p.section) }
                            })
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if !selected {
                                change(ws, i, cx)
                            }
                        }))
                })
                .child(
                    label(self.titles[i], self.font)
                        .when(neutral, |d| d.font_weight(FontWeight::SEMIBOLD)),
                )
                .test_support();
            group = group.child(button);
        }
        group.child(self)
    }
}

fn slot(mut bounds: Bounds<Pixels>, count: usize, position: f32, gap: f32) -> Bounds<Pixels> {
    let step = (bounds.size.width + unit(gap)) / count as f32;
    bounds.origin.x += step * position;
    bounds.size.width = step - unit(gap);
    bounds
}

impl<const N: usize> RenderOnce for Segments<N> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        let neutral = self.neutral;
        let gap = if neutral { 4. } else { 2. };
        let target = self.selected as f32;
        let x = position(self.key, target, w, cx);
        let enabled = !self.disabled[self.selected];
        // Paint a second copy of each intersecting label through the moving clip.
        canvas(
            move |bounds, w, cx| {
                let clip = ContentMask {
                    bounds: slot(bounds, N, x, gap),
                };
                let mut labels = Vec::with_capacity(2);
                w.with_content_mask(Some(clip), |w| {
                    for (i, title) in self.titles.into_iter().enumerate() {
                        let cell = slot(bounds, N, i as f32, gap);
                        if !cell.intersects(&clip.bounds) {
                            continue;
                        }
                        let mut element = div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(cell.size.width)
                            .h(cell.size.height)
                            .text_color(if neutral { p.text } else { p.on_accent })
                            .child(
                                label(title, self.font)
                                    .when(neutral, |d| d.font_weight(FontWeight::SEMIBOLD)),
                            )
                            .into_any_element();
                        element.layout_as_root(cell.size.map(AvailableSpace::Definite), w, cx);
                        element.prepaint_at(cell.origin, w, cx);
                        labels.push(element);
                    }
                });
                (clip, labels)
            },
            move |bounds, (clip, mut labels), w, cx| {
                let hover = enabled && slot(bounds, N, target, gap).contains(&w.mouse_position());
                let color = if neutral {
                    p.section
                } else if hover {
                    p.accent_hover
                } else {
                    p.accent
                };
                w.paint_drop_shadows(
                    clip.bounds,
                    unit(2.).into(),
                    &[BoxShadow::new(unit(0.), unit(1.), rgba(0x0000000d).into())
                        .blur_radius(unit(2.))],
                );
                w.paint_quad(fill(clip.bounds, color).corner_radii(unit(2.)));
                w.with_content_mask(Some(clip), |w| {
                    for label in &mut labels {
                        label.paint(w, cx)
                    }
                });
            },
        )
        .absolute()
        .inset(unit(3.))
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
    #[test]
    fn clip_straddles_adjacent_labels_during_move() {
        use super::*;
        let bounds = Bounds::new(point(px(4.), px(4.)), size(px(256.), px(28.)));
        let clip = slot(bounds, 3, 0.5, 2.);
        assert_eq!(clip.left(), px(47.));
        assert_eq!(clip.right(), px(131.));
        assert!(clip.intersects(&slot(bounds, 3, 0., 2.)));
        assert!(clip.intersects(&slot(bounds, 3, 1., 2.)));
        assert!(!clip.intersects(&slot(bounds, 3, 2., 2.)));
    }
}
