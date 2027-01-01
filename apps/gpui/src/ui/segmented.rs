use super::Palette;
use crate::Workspace;
use crate::ui::unit;
use gpui_kit::{prelude::*, *};
use std::{cell::Cell, rc::Rc};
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

pub(crate) enum SegmentShape {
    Control,
    SettingsTabs,
}

impl SegmentShape {
    fn radii(self) -> (Pixels, Pixels) {
        match self {
            Self::Control => (unit(4.), unit(2.)),
            Self::SettingsTabs => (unit(10.), unit(7.)),
        }
    }
}

type SegmentDecorations<const N: usize> = (
    Option<[&'static str; N]>,
    Option<[(Option<Hsla>, usize); N]>,
);
pub struct Segments<const N: usize> {
    pub key: &'static str,
    pub selected: usize,
    pub neutral: bool,
    pub titles: [&'static str; N],
    pub font: f32,
    pub palette: Palette,
    pub disabled: [bool; N],
}

type SelectOption = Box<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct Options<const N: usize> {
    row: Div,
    buttons: Vec<Stateful<Div>>,
    ids: [&'static str; N],
    disabled: [bool; N],
    selected: usize,
    select: SelectOption,
}

fn next_enabled(disabled: &[bool], current: usize, forward: bool) -> Option<usize> {
    let count = disabled.len();
    (1..count)
        .map(|i| (current + if forward { i } else { count - i }) % count)
        .find(|&i| !disabled[i])
}

impl<const N: usize> RenderOnce for Options<N> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            mut row,
            buttons,
            ids,
            disabled,
            selected,
            select,
        } = self;
        let tab_stop = if disabled[selected] {
            disabled.iter().position(|v| !*v)
        } else {
            Some(selected)
        };
        let handles = ids.map(|id| {
            w.use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        for (i, button) in buttons.into_iter().enumerate() {
            row = row.child(button.test_support().when(!disabled[i], |d| {
                d.track_focus(&handles[i].clone().tab_stop(tab_stop == Some(i)))
            }));
        }
        row.on_key_down(move |e, w, cx| {
            if w.default_prevented() || e.keystroke.modifiers != Modifiers::default() {
                return;
            }
            let forward = match e.keystroke.key.as_str() {
                "up" | "left" => false,
                "right" | "down" => true,
                _ => return,
            };
            let Some(current) = handles.iter().position(|h| h.is_focused(w)) else {
                return;
            };
            w.prevent_default();
            cx.stop_propagation();
            if let Some(next) = next_enabled(&disabled, current, forward) {
                handles[next].focus(w, cx);
                select(&next, w, cx);
            }
        })
    }
}

#[derive(IntoElement)]
struct Indicator<const N: usize> {
    radius: Pixels,
    segments: Segments<N>,
    icons: Option<[&'static str; N]>,
    counts: Option<[(Option<Hsla>, usize); N]>,
    cells: Rc<Cell<Vec<Bounds<Pixels>>>>,
}

impl<const N: usize> Segments<N> {
    fn label(
        &self,
        i: usize,
        icon: Option<&'static str>,
        count: Option<(Option<Hsla>, usize)>,
        color: Hsla,
    ) -> Div {
        div()
            .text_size(super::text(self.font))
            .line_height(super::text(self.font * 1.3))
            .font_weight(if self.neutral && icon.is_none() {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .min_w_0()
            .truncate()
            .when_some(icon, |d, name| {
                d.flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(crate::icon(name, 14., color))
            })
            .when_some(count, |d, (dot, _)| {
                d.flex()
                    .items_center()
                    .gap(unit(6.))
                    .when_some(dot, |d, c| {
                        d.child(div().size(unit(6.)).rounded_full().bg(c))
                    })
            })
            .child(self.titles[i])
            .when_some(count, |d, (_, n)| {
                d.child(div().text_color(self.palette.muted).child(n.to_string()))
            })
    }

    pub fn control(
        self,
        title: &'static str,
        ids: [&'static str; N],
        width: f32,
        cx: &Context<Workspace>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> Stateful<Div> {
        self.sized_control(title, ids, width, 28., cx, change)
    }

    pub fn sized_control(
        self,
        title: &'static str,
        ids: [&'static str; N],
        width: f32,
        height: f32,
        cx: &Context<Workspace>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> Stateful<Div> {
        let gap = if self.neutral { 4. } else { 2. };
        self.layout_control(
            title,
            ids,
            (Some(width), height, 3., gap, SegmentShape::Control),
            None,
            cx,
            change,
        )
    }

    pub fn layout_control(
        self,
        title: &'static str,
        ids: [&'static str; N],
        (width, height, inset, gap, shape): (Option<f32>, f32, f32, f32, SegmentShape),
        icons: Option<[&'static str; N]>,
        cx: &Context<Workspace>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> Stateful<Div> {
        self.decorated_control(
            title,
            ids,
            (width, height, inset, gap, shape),
            (icons, None),
            cx,
            move |owner, index, _, cx| change(owner, index, cx),
        )
    }
    pub fn counted_control(
        self,
        title: &'static str,
        ids: [&'static str; N],
        width: f32,
        counts: [(Option<Hsla>, usize); N],
        cx: &Context<Workspace>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> Stateful<Div> {
        self.decorated_control(
            title,
            ids,
            (Some(width), 28., 3., 4., SegmentShape::Control),
            (None, Some(counts)),
            cx,
            move |owner, index, _, cx| change(owner, index, cx),
        )
    }
    pub(crate) fn decorated_control<T: 'static>(
        self,
        title: &'static str,
        ids: [&'static str; N],
        (width, height, inset, gap, shape): (Option<f32>, f32, f32, f32, SegmentShape),
        (icons, counts): SegmentDecorations<N>,
        cx: &Context<T>,
        change: impl Fn(&mut T, usize, &mut Window, &mut Context<T>) + 'static,
    ) -> Stateful<Div> {
        let (outer, radius) = shape.radii();
        let disabled = self.disabled;
        let p = self.palette;
        let current = self.selected;
        let neutral = self.neutral;
        let change = Rc::new(change);
        let keyboard = change.clone();
        let group = div()
            .id(self.key)
            .role(Role::RadioGroup)
            .aria_label(title)
            .relative()
            .flex()
            .items_center()
            .when_some(width, |d, width| d.w(unit(width)).max_w_full())
            .min_w_0()
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .rounded(outer)
            .p(unit(inset));
        // Reuse GPUI's device-snapped button bounds, including uneven column widths.
        let cells = Rc::new(Cell::new(Vec::new()));
        let measured = cells.clone();
        let mut buttons = Vec::with_capacity(N);
        let row = div()
            .flex()
            .w_full()
            .min_w_0()
            .gap(unit(gap))
            .on_children_prepainted(move |bounds, _, _| measured.set(bounds));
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
                .h(unit(height))
                .px(unit(2.))
                .rounded(radius)
                .justify_center()
                .items_center()
                .text_color(if disabled[i] { p.faint } else { p.muted })
                .when(disabled[i], |d| d.opacity(0.5).cursor_not_allowed())
                .when(!disabled[i], |d| {
                    d.cursor_pointer()
                        .focus_visible(move |s| {
                            s.shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.outline)
                                    .spread_radius(unit(4.)),
                                BoxShadow::new(unit(0.), unit(0.), p.bg).spread_radius(unit(2.)),
                            ])
                        })
                        .when(!selected, |d| {
                            d.hover(move |s| {
                                let s = s.text_color(p.text);
                                if neutral { s } else { s.bg(p.section) }
                            })
                        })
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if !selected {
                                change(ws, i, w, cx)
                            }
                        }))
                })
                .child(self.label(
                    i,
                    icons.map(|names| names[i]),
                    counts.map(|v| v[i]),
                    p.muted,
                ));
            buttons.push(button);
        }
        let options = Options {
            row,
            buttons,
            ids,
            disabled,
            selected: current,
            select: Box::new(cx.listener(move |ws, i: &usize, w, cx| keyboard(ws, *i, w, cx))),
        };
        group.child(options).child(Indicator {
            radius,
            segments: self,
            icons,
            counts,
            cells,
        })
    }
}

fn slot(cells: &[Bounds<Pixels>], position: f32) -> Bounds<Pixels> {
    let from = cells[position.floor() as usize];
    let to = cells[position.ceil() as usize];
    let t = position.fract();
    let mut result = from;
    result.origin.x += (to.origin.x - from.origin.x) * t;
    result.size.width += (to.size.width - from.size.width) * t;
    result
}

impl<const N: usize> RenderOnce for Indicator<N> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Indicator {
            radius,
            segments,
            icons,
            counts,
            cells,
        } = self;
        let p = segments.palette;
        let neutral = segments.neutral;
        let target = segments.selected as f32;
        let x = position(segments.key, target, w, cx);
        let enabled = !segments.disabled[segments.selected];
        // Paint a second copy of each intersecting label through the moving clip.
        canvas(
            move |_, w, cx| {
                let cells = cells.take();
                if cells.len() != N {
                    return None;
                }
                let clip = ContentMask {
                    bounds: slot(&cells, x),
                };
                let mut labels = Vec::with_capacity(2);
                w.with_content_mask(Some(clip), |w| {
                    for (i, cell) in cells.iter().copied().enumerate() {
                        if !cell.intersects(&clip.bounds) {
                            continue;
                        }
                        let mut element = div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(cell.size.width)
                            .h(cell.size.height)
                            .px(unit(2.))
                            .text_color(if neutral { p.text } else { p.on_accent })
                            .when(segments.disabled[i], |d| d.text_color(p.faint).opacity(0.5))
                            .child(segments.label(
                                i,
                                icons.map(|names| names[i]),
                                counts.map(|v| v[i]),
                                if neutral { p.text } else { p.on_accent },
                            ))
                            .into_any_element();
                        element.layout_as_root(cell.size.map(AvailableSpace::Definite), w, cx);
                        element.prepaint_at(cell.origin, w, cx);
                        labels.push(element);
                    }
                });
                Some((clip, labels, cells[segments.selected]))
            },
            move |_, state, w, cx| {
                let Some((clip, mut labels, target_cell)) = state else {
                    return;
                };
                let hover = enabled && target_cell.contains(&w.mouse_position());
                let color = if neutral {
                    p.section
                } else if hover {
                    p.accent_hover
                } else {
                    p.accent
                };
                w.paint_drop_shadows(
                    clip.bounds,
                    radius.into(),
                    &[BoxShadow::new(unit(0.), unit(1.), rgba(0x0000000d).into())
                        .blur_radius(unit(2.))],
                );
                w.paint_quad(fill(clip.bounds, color).corner_radii(radius));
                w.with_content_mask(Some(clip), |w| {
                    for label in &mut labels {
                        label.paint(w, cx)
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::interpolate;
    #[test]
    fn settings_tabs_keep_their_own_frame_and_indicator_corners() {
        use super::{SegmentShape, unit};
        assert_eq!(SegmentShape::Control.radii(), (unit(4.), unit(2.)));
        assert_eq!(SegmentShape::SettingsTabs.radii(), (unit(10.), unit(7.)));
    }

    #[test]
    fn arrows_skip_disabled_options_and_wrap() {
        use super::next_enabled;
        let disabled = [false, true, false, true];
        for forward in [false, true] {
            assert_eq!(next_enabled(&disabled, 0, forward), Some(2));
            assert_eq!(next_enabled(&disabled, 2, forward), Some(0));
            assert_eq!(next_enabled(&[true, false, true], 1, forward), None);
        }
    }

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
        let cells = [
            Bounds::new(point(px(4.), px(4.)), size(px(83.), px(28.))),
            Bounds::new(point(px(91.), px(4.)), size(px(84.), px(28.))),
            Bounds::new(point(px(179.), px(4.)), size(px(83.), px(28.))),
        ];
        assert_eq!(slot(&cells, 1.), cells[1]);
        assert_eq!(slot(&cells, 2.), cells[2]);
        let clip = slot(&cells, 0.5);
        assert_eq!(clip.left(), px(47.5));
        assert_eq!(clip.right(), px(131.));
        assert!(clip.intersects(&cells[0]));
        assert!(clip.intersects(&cells[1]));
        assert!(!clip.intersects(&cells[2]));
    }
}
