use super::Workspace;
use crate::ui::unit;
use gpui_kit::{prelude::*, *};

mod tools;
const GAP: f32 = 8.;
const AI_MIN: f32 = 340.;
const AI_DEFAULT: f32 = 368.;

#[derive(Default, Clone, Copy)]
pub(super) struct Widths {
    host: f32,
    monitor: f32,
    pub(super) ai: f32,
}

impl Widths {
    fn fit(self, viewport: f32) -> Self {
        let host = if self.host > 44. { 190. } else { self.host };
        let monitor = if self.monitor > 44. {
            220.
        } else {
            self.monitor
        };
        let ai = if self.ai > 0. { AI_MIN } else { 0. };
        let available = viewport - host - monitor - ai - 430.;
        let extra = (self.host - host) + (self.monitor - monitor) + (self.ai - ai);
        let ratio = if extra > 0. {
            (available / extra).clamp(0., 1.)
        } else {
            0.
        };
        Self {
            host: host + (self.host - host) * ratio,
            monitor: monitor + (self.monitor - monitor) * ratio,
            ai: ai + (self.ai - ai) * ratio,
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    start: f32,
    widths: Widths,
}
pub(super) struct Wings {
    tools: tools::Dock,
    pub(super) layout: Widths,
    ai: f32,
    drag: Option<Drag>,
}

impl Wings {
    pub(super) fn new() -> Self {
        Self {
            layout: Widths::default(),
            tools: Default::default(),
            ai: AI_DEFAULT,
            drag: None,
        }
    }
    fn resize(&mut self, x: f32, viewport: f32) {
        let Some(Drag { start, widths }) = self.drag else {
            return;
        };
        let max = (viewport - widths.host - widths.monitor - 430.).clamp(AI_MIN, 600.);
        let next = (widths.ai + start - x).clamp(AI_MIN, max);
        self.ai = if (next - AI_DEFAULT).abs() <= 12. {
            AI_DEFAULT.min(max)
        } else {
            next
        };
    }
}

impl Workspace {
    pub(super) fn finish_wing_resize(&mut self, cx: &mut Context<Self>) {
        if self.sessions.wings.drag.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn fit_session_panes(&mut self, width: f32) {
        let s = &self.sessions;
        let dimensions = Widths {
            host: self.preferred_host_width(),
            monitor: self.preferred_monitor(),
            ai: if s.copilot_open { s.wings.ai } else { 0. },
        };
        self.sessions.wings.layout = dimensions.fit(width);
    }
    pub(crate) fn fitted_host_width(&self) -> f32 {
        self.sessions.wings.layout.host
    }
    pub(crate) fn session_sidebar_width(&self) -> f32 {
        self.sessions.wings.layout.monitor
    }

    fn resize_strip(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let strip = div()
            .id("copilot-divider")
            .w(unit(GAP))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .absolute()
            .left(unit(-4.))
            .top_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |ws, e: &MouseDownEvent, _, cx| {
                    let wings = &mut ws.sessions.wings;
                    wings.drag = Some(Drag {
                        start: crate::ui::design(e.position.x),
                        widths: wings.layout,
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        crate::chrome::HoverButton::new(strip, move |d, t| {
            d.child(div().w(unit(1. + t)).h_full().bg(p.outline.opacity(t)))
        })
        .sidebar(self.sessions.wings.drag.is_some())
    }

    pub(super) fn with_wings(
        &mut self,
        mut row: Div,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let widths = self.sessions.wings.layout;
        if widths.ai > 0. {
            row = row.child(
                div()
                    .relative()
                    .w(unit(widths.ai))
                    .h_full()
                    .flex_none()
                    .id("copilot-panel")
                    .test_support()
                    .child(self.copilot(w, cx))
                    .child(self.resize_strip(cx)),
            );
        }
        row.on_mouse_move(cx.listener(|ws, e: &MouseMoveEvent, w, cx| {
            if ws.sessions.wings.drag.is_some() {
                if e.dragging() {
                    ws.sessions.wings.resize(
                        crate::ui::design(e.position.x),
                        crate::ui::design(w.viewport_size().width) - ws.tools_reserved_width(),
                    );
                } else {
                    ws.finish_wing_resize(cx);
                }
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|ws, _, _, cx| {
                ws.finish_wing_resize(cx);
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Widths;
    #[test]
    fn distributes_width_between_terminal_and_copilot() {
        let wanted = Widths {
            host: 220.,
            monitor: 240.,
            ai: 368.,
        };
        let compact = wanted.fit(1150.);
        assert_eq!(
            (compact.host, compact.monitor, compact.ai),
            (190., 220., 340.)
        );
        let full = wanted.fit(1300.);
        assert_eq!((full.host, full.monitor, full.ai), (220., 240., 368.));
        let middle = wanted.fit(1219.);
        assert_eq!((middle.host, middle.monitor, middle.ai), (205., 230., 354.));
    }
}
