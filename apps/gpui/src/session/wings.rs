use super::{Store, Workspace, commands};
use crate::ui::unit;
use gpui_kit::{prelude::*, *};

const KEY: &str = "fileterm.hostToolsWingWidth.v2";
const GAP: f32 = 8.;
const AI_MIN: f32 = 340.;
const AI_DEFAULT: f32 = 368.;

#[derive(Default, Clone, Copy)]
pub(super) struct Widths {
    host: f32,
    monitor: f32,
    ai: f32,
    tools: f32,
}

impl Widths {
    pub(super) fn total_right(self) -> f32 {
        self.ai + self.tools + if self.tools > 0. { GAP } else { 0. }
    }
    // Mirrors fitWorkspacePanes in app-shell-utils.ts. The terminal and tools
    // enter compact mode together before the sidebars yield more space.
    fn fit(self, viewport: f32) -> Self {
        let host = if self.host > 44. { 190. } else { self.host };
        let monitor = if self.monitor > 44. {
            220.
        } else {
            self.monitor
        };
        let ai = if self.ai > 0. { AI_MIN } else { 0. };
        let tools = self.tools > 0.;
        let gap = if tools { GAP } else { 0. };
        let floor = host + monitor + ai + 400.;
        let minimum = floor + gap + if tools { 280. } else { 0. };
        let t = ((viewport - minimum) / if tools { 70. } else { 30. }).clamp(0., 1.);
        let workspace = floor + 30. * t;
        let available = viewport.max(minimum) - gap - workspace;
        let tools = if tools {
            self.tools.max(280. + 40. * t).min(available)
        } else {
            0.
        };
        let extra = (self.host - host) + (self.monitor - monitor) + (self.ai - ai);
        let ratio = if extra > 0. {
            ((available - tools) / extra).clamp(0., 1.)
        } else {
            0.
        };
        Self {
            host: host + (self.host - host) * ratio,
            monitor: monitor + (self.monitor - monitor) * ratio,
            ai: ai + (self.ai - ai) * ratio,
            tools,
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    tools: bool,
    start: f32,
    widths: Widths,
}
pub(super) struct Wings {
    pub(super) layout: Widths,
    ai: f32,
    tools: f32,
    drag: Option<Drag>,
    expansion: Option<(Pixels, Pixels)>,
}

impl Wings {
    pub(super) fn new(store: &Store) -> Self {
        let tools = commands::app_get_ui_state_item(store.app.clone(), KEY.into())
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(320.)
            .clamp(320., 480.);
        Self {
            layout: Widths::default(),
            ai: AI_DEFAULT,
            tools,
            drag: None,
            expansion: None,
        }
    }
    fn resize(&mut self, x: f32, viewport: f32) {
        let Some(Drag {
            tools,
            start,
            widths,
        }) = self.drag
        else {
            return;
        };
        let delta = start - x;
        if tools {
            self.tools = (widths.tools + delta).round().clamp(320., 480.);
            if widths.ai > 0. {
                let total = widths.tools + widths.ai;
                self.tools = self.tools.min(total - AI_MIN);
                self.ai = (total - self.tools).clamp(AI_MIN, 600.);
            }
        } else {
            let max = (viewport
                - widths.host
                - widths.monitor
                - widths.tools
                - 430.
                - if widths.tools > 0. { GAP } else { 0. })
            .clamp(AI_MIN, 600.);
            let next = (widths.ai + delta).clamp(AI_MIN, max);
            self.ai = if (next - AI_DEFAULT).abs() <= 12. {
                AI_DEFAULT.min(max)
            } else {
                next
            };
        }
    }
}

impl Workspace {
    pub(super) fn finish_wing_resize(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.sessions.wings.drag.take() {
            if d.tools
                && let Err(e) = commands::app_set_ui_state_item(
                    self.store.app.clone(),
                    KEY.into(),
                    self.sessions.wings.tools.round().to_string(),
                )
            {
                self.show_error(e.to_string(), cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn toggle_host_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.sessions;
        s.host_tools_open = !s.host_tools_open;
        let mut size = w.viewport_size();
        let expansion = s.wings.expansion.take();
        if !w.is_maximized() && !w.is_fullscreen() {
            if s.host_tools_open {
                if let Some(display) = w.display(cx) {
                    let room = display.visible_bounds().right() - w.bounds().right();
                    let extra = unit(s.wings.tools + GAP);
                    if room >= extra {
                        s.wings.expansion = Some((size.width, size.width + extra));
                        size.width += extra;
                        w.resize(size);
                    }
                }
            } else if let Some((original, expanded)) = expansion
                && (size.width - expanded).abs() <= px(1.)
            {
                size.width = original;
                w.resize(size);
            }
        }
        cx.notify();
    }

    pub(crate) fn fit_session_panes(&mut self, width: f32) {
        let s = &self.sessions;
        let show_tools = s.host_tools_open && !s.is_desktop();
        let dimensions = Widths {
            host: self.preferred_host_width(),
            monitor: self.preferred_monitor(),
            ai: if s.copilot_open { s.wings.ai } else { 0. },
            tools: if show_tools { s.wings.tools } else { 0. },
        };
        self.sessions.wings.layout = dimensions.fit(width);
    }
    pub(crate) fn fitted_host_width(&self) -> f32 {
        self.sessions.wings.layout.host
    }
    pub(crate) fn session_sidebar_width(&self) -> f32 {
        self.sessions.wings.layout.monitor
    }

    fn resize_strip(&self, tools: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let strip = div()
            .id(if tools {
                "tools-divider"
            } else {
                "copilot-divider"
            })
            .w(unit(GAP))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .when(!tools, |d| d.absolute().left(unit(-4.)).top_0())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |ws, e: &MouseDownEvent, _, cx| {
                    let wings = &mut ws.sessions.wings;
                    wings.drag = Some(Drag {
                        tools,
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
        .sidebar(self.sessions.wings.drag.is_some_and(|d| d.tools == tools))
    }

    pub(super) fn with_wings(
        &mut self,
        mut row: Div,
        id: &str,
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
                    .child(self.copilot(w, cx))
                    .child(self.resize_strip(false, cx)),
            );
        }
        if widths.tools > 0. {
            row = row.child(self.resize_strip(true, cx)).child(
                div()
                    .w(unit(widths.tools))
                    .h_full()
                    .flex_none()
                    .child(self.host_tools(id, w, cx)),
            );
        }
        row.on_mouse_move(cx.listener(|ws, e: &MouseMoveEvent, w, cx| {
            if ws.sessions.wings.drag.is_some() {
                if e.dragging() {
                    ws.sessions.wings.resize(
                        crate::ui::design(e.position.x),
                        crate::ui::design(w.viewport_size().width),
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
    fn distributes_width_between_terminal_and_both_wings() {
        let wanted = Widths {
            host: 220.,
            monitor: 240.,
            tools: 320.,
            ai: 368.,
        };
        let compact = wanted.fit(1438.);
        assert_eq!(
            (compact.host, compact.monitor, compact.ai, compact.tools),
            (190., 220., 340., 280.)
        );
        let full = wanted.fit(1700.);
        assert_eq!(full.total_right(), 696.);
        assert_eq!(full.monitor, 240.);
        let middle = wanted.fit(1547.);
        assert_eq!((middle.host, middle.monitor, middle.ai), (205., 230., 354.));
    }
}
