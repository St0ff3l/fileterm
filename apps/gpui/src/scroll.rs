//! The renderer's VerticalScrollbar: reserve no layout space, and show only on interaction.
use crate::ui::unit;
use crate::{Palette, motion};
use gpui_kit::{base::transition, prelude::*, *};
use std::time::Duration;

pub fn horizontal<T: 'static>(
    row: Stateful<Div>,
    handle: &ScrollHandle,
    cx: &Context<T>,
) -> Stateful<Div> {
    let h = handle.clone();
    row.overflow_x_scroll()
        .track_scroll(handle)
        .on_scroll(cx.listener(move |_, e: &ScrollEvent, _, cx| {
            let delta = e.delta.pixel_delta(unit(16.));
            let dx = if delta.x.abs() > delta.y.abs() {
                delta.x
            } else {
                delta.y
            };
            let x = (h.offset().x + dx).clamp(-h.max_offset().x, px(0.));
            if x != h.offset().x {
                h.set_offset(point(x, h.offset().y));
                cx.stop_propagation();
                cx.notify();
            }
        }))
}

pub fn pane(id: String, content: impl IntoElement, p: Palette) -> impl IntoElement {
    Viewport {
        list: div().id(id).size_full().overflow_y_scroll().child(content),
        handle: None,
        fit_content: false,
        snap: None,
        p,
    }
}

pub fn bounded(
    id: &'static str,
    height: f32,
    content: impl IntoElement,
    p: Palette,
) -> impl IntoElement {
    Viewport {
        list: div()
            .id(id)
            .w_full()
            .max_h(unit(height))
            .overflow_y_scroll()
            .child(content),
        handle: None,
        fit_content: true,
        snap: None,
        p,
    }
}

pub fn metrics(
    id: &str,
    content: impl IntoElement,
    p: Palette,
    offsets: Vec<f32>,
) -> impl IntoElement {
    Viewport {
        list: div()
            .id(format!("resource-meters:{id}"))
            .size_full()
            .overflow_y_scroll()
            .child(content),
        handle: None,
        fit_content: false,
        snap: Some(Snap::Metrics(offsets)),
        p,
    }
}

pub fn vertical(list: Stateful<Div>, handle: &ScrollHandle, p: Palette) -> impl IntoElement {
    Viewport {
        list,
        handle: Some(handle.clone()),
        fit_content: false,
        snap: None,
        p,
    }
}

pub fn table(
    list: Stateful<Div>,
    handle: &ScrollHandle,
    p: Palette,
    row_height: Pixels,
) -> impl IntoElement {
    Viewport {
        list,
        handle: Some(handle.clone()),
        fit_content: false,
        snap: Some(Snap::Rows(row_height.into())),
        p,
    }
}

enum Snap {
    Metrics(Vec<f32>),
    Rows(f32),
}

impl Snap {
    fn target(&self, offset: f32) -> f32 {
        match self {
            Self::Metrics(values) => nearest_row(values, offset),
            Self::Rows(height) => (offset / height).round() * height,
        }
    }
}

#[derive(IntoElement)]
struct Viewport {
    fit_content: bool,
    list: Stateful<Div>,
    handle: Option<ScrollHandle>,
    snap: Option<Snap>,
    p: Palette,
}

#[derive(Default)]
struct State {
    handle: ScrollHandle,
    visible: bool,
    dragging: Option<(Pixels, f32)>,
    last: f32,
    hide: Option<Task<()>>,
    snap: Option<Task<()>>,
}

fn reveal(state: &Entity<State>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.visible = true;
        state.hide = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            let _ = weak.update(cx, |state, cx| {
                state.visible = false;
                cx.notify();
            });
        }));
        cx.notify();
    });
}

#[derive(Clone, Copy)]
struct Geometry {
    height: f32,
    max: f32,
    offset: f32,
    thumb: f32,
}

impl Geometry {
    fn read(handle: &ScrollHandle) -> Self {
        let height = f32::from(handle.bounds().size.height);
        let max = f32::from(handle.max_offset().y).max(0.);
        let offset = f32::from(-handle.offset().y).clamp(0., max);
        Self {
            height,
            max,
            offset,
            thumb: (height * height / (height + max).max(1.))
                .max(f32::from(unit(24.)))
                .min(height),
        }
    }

    fn ratio(self) -> f32 {
        self.max / (self.height - self.thumb).max(1.)
    }

    fn scroll_to(self, handle: &ScrollHandle, top: f32) {
        handle.set_offset(point(handle.offset().x, px(-top.clamp(0., self.max))));
    }

    fn scroll_key(self, handle: &ScrollHandle, key: &str, line: f32, page: f32) -> bool {
        let to = match key {
            "home" => 0.,
            "end" => self.max,
            "up" => self.offset - line,
            "down" => self.offset + line,
            "pageup" => self.offset - page,
            "pagedown" => self.offset + page,
            _ => return false,
        };
        self.scroll_to(handle, to);
        true
    }
}

pub fn content_key(handle: &ScrollHandle, key: &str) -> bool {
    let g = Geometry::read(handle);
    // A focused renderer <pre> scrolls 40 CSS pixels or seven eighths of its viewport.
    g.max > 0. && g.scroll_key(handle, key, unit(40.).into(), g.height * 0.875)
}

fn nearest_row(offsets: &[f32], y: f32) -> f32 {
    offsets
        .iter()
        .copied()
        .filter(|v| (v - y).abs() <= 7.)
        .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
        .unwrap_or(y)
}

impl RenderOnce for Viewport {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.list).expect("scroll viewport id");
        w.with_element_namespace(id, |w| {
            let state = w.use_keyed_state("scroll-state", cx, |w, _| {
                w.request_animation_frame();
                State::default()
            });
            let external = self.handle.is_some();
            let h = self.handle.unwrap_or_else(|| state.read(cx).handle.clone());
            let list = self.list.when(!external, |d| d.track_scroll(&h));
            let mut view = div()
                .relative()
                .w_full()
                .when(!self.fit_content, |d| d.h_full().flex_1())
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .child(list);
            let g = Geometry::read(&h);
            let dragging = state.read(cx).dragging.is_some();
            if g.offset != state.read(cx).last {
                state.update(cx, |s, cx| {
                    s.last = g.offset;
                    if let Some(snap) = self.snap.as_ref().filter(|_| !dragging) {
                        let to = snap.target(g.offset);
                        let handle = h.clone();
                        s.snap = (to != g.offset && g.offset < g.max).then(|| {
                            cx.spawn(async move |weak, cx| {
                                cx.background_executor()
                                    .timer(Duration::from_millis(110))
                                    .await;
                                let _ = weak.update(cx, |s, cx| {
                                    if s.dragging.is_none()
                                        && Geometry::read(&handle).offset == g.offset
                                    {
                                        g.scroll_to(&handle, to);
                                        cx.notify();
                                    }
                                });
                            })
                        });
                    }
                });
                reveal(&state, cx);
            }
            if g.max <= 0. || g.height <= 0. {
                return view;
            }
            let top = g.offset / g.ratio();
            let focus = w
                .use_keyed_state("scroll-focus", cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let visible = state.read(cx).visible || dragging || focus.is_focused(w);
            let opacity = transition(
                "scroll-opacity",
                if visible { 1f32 } else { 0. },
                motion::hover(),
                w,
                cx,
            );
            let p = self.p;
            let track = div()
                .id(("vertical-track", state.entity_id()))
                .absolute()
                .top(unit(2.))
                .bottom(unit(2.))
                .right(unit(if matches!(self.snap, Some(Snap::Metrics(_))) {
                    -10.
                } else {
                    2.
                }))
                .w(unit(8.))
                .role(Role::ScrollBar)
                .aria_label("Scroll")
                .aria_min_numeric_value(0.)
                .aria_max_numeric_value(g.max.into())
                .aria_numeric_value(g.offset.into())
                .track_focus(&focus)
                .tab_stop(true)
                .on_hover({
                    let state = state.clone();
                    move |_, _, cx| reveal(&state, cx)
                })
                .on_key_down({
                    let h = h.clone();
                    let state = state.clone();
                    move |e, _, cx| {
                        if !g.scroll_key(&h, &e.keystroke.key, 32., (g.height - 32.).max(32.)) {
                            return;
                        }
                        reveal(&state, cx);
                        cx.stop_propagation();
                    }
                })
                .on_scroll({
                    let h = h.clone();
                    let state = state.clone();
                    move |e, _, cx| {
                        g.scroll_to(&h, g.offset - f32::from(e.delta.pixel_delta(unit(16.)).y));
                        reveal(&state, cx);
                        cx.stop_propagation();
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let h = h.clone();
                    let state = state.clone();
                    move |e, w, cx| {
                        let y = f32::from(e.position.y - h.bounds().top() - unit(2.));
                        if (top..=top + g.thumb).contains(&y) {
                            state.update(cx, |s, _| s.dragging = Some((e.position.y, g.offset)));
                        } else {
                            g.scroll_to(&h, (y - g.thumb / 2.) * g.ratio());
                        }
                        reveal(&state, cx);
                        w.prevent_default();
                        cx.stop_propagation();
                    }
                })
                .child(
                    div()
                        .id("vertical-thumb")
                        .absolute()
                        .top(px(top))
                        .w(unit(8.))
                        .h(px(g.thumb))
                        .rounded_full()
                        .cursor_grab()
                        .opacity(opacity)
                        .bg(if dragging { p.faint } else { p.border })
                        .hover(move |d| d.bg(p.faint))
                        .test_support(),
                );
            view = view.child(track);
            // Capture the release even when the pointer leaves the narrow grip.
            if let Some((start, offset)) = state.read(cx).dragging {
                view = view.child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                                if phase.capture() && e.dragging() {
                                    g.scroll_to(
                                        &h,
                                        offset + f32::from(e.position.y - start) * g.ratio(),
                                    );
                                    w.refresh();
                                    cx.stop_propagation();
                                }
                            });
                            w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                                if phase.capture() && e.button == MouseButton::Left {
                                    state.update(cx, |s, _| {
                                        s.dragging = None;
                                        s.last = -1.;
                                    });
                                    reveal(&state, cx);
                                    cx.stop_propagation();
                                }
                            });
                        },
                    )
                    .absolute(),
                );
            }
            view
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Geometry, nearest_row};
    #[test]
    fn table_scroll_snaps_at_half_a_row() {
        let snap = super::Snap::Rows(30.);
        assert_eq!(snap.target(14.), 0.);
        assert_eq!(snap.target(15.), 30.);
        assert_eq!(snap.target(59.), 60.);
    }
    #[test]
    fn compact_metrics_match_the_reference_viewport() {
        let g = Geometry {
            height: 168.,
            max: 208.,
            offset: 152.,
            thumb: 168. * 168. / 376.,
        };
        assert!((g.offset / g.ratio() - 67.91).abs() < 0.01);
        assert_eq!(nearest_row(&[0., 20., 40., 68.], 66.), 68.);
        assert_eq!(nearest_row(&[0., 20., 40., 68.], 56.), 56.);
    }
}
