use super::*;
use crate::{icon, tr, ui::design};
const TOOLS_WIDTH: &str = "fileterm.hostToolsWingWidth.v2";
#[derive(Default)]
pub(super) struct Dock {
    width: f32,
    preferred: f32,
    growth: Pixels,
    dragging: bool,
}
// Match fitWorkspacePanes: between the two minimum widths the terminal
// gains 30 logical pixels and the tools wing gains 40.
fn fit_tools(available: f32, preferred: f32) -> f32 {
    let progress = ((available - 680.) / 70.).clamp(0., 1.);
    preferred.min(available - 400. - 30. * progress).max(280.)
}

impl Workspace {
    pub(crate) fn tools_reserved_width(&self) -> f32 {
        if self.sessions.host_tools_open {
            self.sessions.wings.tools.width + GAP
        } else {
            0.
        }
    }
    pub(crate) fn undocked_bounds(&self, w: &Window) -> WindowBounds {
        let mut bounds = w.window_bounds();
        if let WindowBounds::Windowed(b) = &mut bounds {
            b.size.width -= self.sessions.wings.tools.growth;
        }
        bounds
    }
    pub(crate) fn sync_tools(&mut self, w: &mut Window) {
        if self.sessions.host_tools_open
            && (self.store.locked
                || self.sessions.active.is_none()
                || self.sessions.desktop_expanded())
        {
            self.hide_tools(w);
        } else if self.sessions.host_tools_open {
            let host = self.preferred_host_width().min(190.);
            let monitor = self.preferred_monitor().min(220.);
            let ai = if self.sessions.copilot_open {
                super::AI_MIN
            } else {
                0.
            };
            let available = design(w.viewport_size().width) - GAP - host - monitor - ai;
            let dock = &mut self.sessions.wings.tools;
            dock.width = fit_tools(available, dock.preferred);
        }
    }
    fn hide_tools(&mut self, w: &mut Window) {
        self.sessions.host_tools_open = false;
        let dock = std::mem::take(&mut self.sessions.wings.tools);
        if dock.growth > px(0.) && !w.is_maximized() && !w.is_fullscreen() {
            let mut target = w.bounds().size;
            target.width -= dock.growth;
            w.resize(target);
        }
    }
    pub(crate) fn toggle_host_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.sessions.host_tools_open {
            self.hide_tools(w);
        } else if !self.store.locked && self.sessions.active.is_some() {
            let width = fileterm_lib::commands::app_get_ui_state_item(
                self.store.app.clone(),
                TOOLS_WIDTH.into(),
            )
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(320.)
            .clamp(320., 480.);
            self.sessions.host_tools_open = true;
            let dock = &mut self.sessions.wings.tools;
            dock.preferred = width;
            dock.width = width;
            if !w.is_maximized() && !w.is_fullscreen() {
                let mut target = w.bounds().size;
                let room = w
                    .display(cx)
                    .map(|d| d.visible_bounds().size.width - target.width)
                    .unwrap_or_default();
                dock.growth = unit(width + GAP).min(room.max(px(0.)));
                if dock.growth > px(0.) {
                    target.width += dock.growth;
                    w.resize(target);
                    #[cfg(windows)]
                    w.on_next_frame(|w, _| {
                        crate::editor_window::placement::Anchor::keep_visible(w)
                    });
                }
            }
        }
        cx.notify();
    }
    fn finish_tools_drag(&mut self) {
        let dock = &mut self.sessions.wings.tools;
        if std::mem::take(&mut dock.dragging)
            && let Err(e) = fileterm_lib::commands::app_set_ui_state_item(
                self.store.app.clone(),
                TOOLS_WIDTH.into(),
                dock.preferred.to_string(),
            )
        {
            fileterm_lib::services::logging::warn(&self.store.app, "host-tools", e.to_string());
        }
    }
    pub(crate) fn attach_tools(&self, shell: Div, w: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.sessions.host_tools_open {
            return shell;
        }
        let p = self.palette;
        let width = self.sessions.wings.tools.width;
        let id = self.sessions.active.as_deref().unwrap_or_default();
        let linux = cfg!(target_os = "linux");
        let close = div()
            .id("host-tools-close")
            .role(Role::Button)
            .aria_label(tr(self.zh, "关闭", "Close"))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_1().border_color(p.focus_ring))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(linux, |d| d.size(unit(20.)).rounded_full().mr(unit(6.)))
            .when(!linux, |d| d.w(unit(40.)).h(unit(28.)))
            .on_click(cx.listener(|ws, _, w, cx| {
                cx.stop_propagation();
                ws.toggle_host_tools(w, cx);
            }));
        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.border_default)
            .h(unit(28.))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(crate::chrome::HoverButton::new(close, move |d, t| {
                let (bg, fg) = p.caption_colors(linux, true, t);
                d.bg(bg).child(crate::icon("window-app-close", 12., fg))
            }));

        let grip = div()
            .id("host-tools-handle")
            .test_support()
            .role(Role::Button)
            .aria_label(tr(self.zh, "收起主机工具", "Collapse host tools"))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_color(p.focus_ring))
            .w(unit(17.))
            .h(unit(42.))
            .rounded(unit(10.))
            .flex()
            .items_center()
            .justify_center()
            .bg(p.input)
            .border_1()
            .border_color(p.border_default)
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover))
            .child(icon("manager-app-chevron-right", 12., p.faint))
            .on_click(cx.listener(|ws, _, w, cx| ws.toggle_host_tools(w, cx)));
        div()
            .relative()
            .size_full()
            .flex()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .rounded_r(unit(8.))
                    .child(shell)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_1()
                            .border_l_0()
                            .border_color(p.border_default)
                            .rounded_r(unit(8.)),
                    ),
            )
            .child(
                div()
                    .w(unit(GAP))
                    .h_full()
                    .flex_none()
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|ws, _, _, cx| {
                            ws.sessions.wings.tools.dragging = true;
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                div()
                    .id("host-tools-wing")
                    .test_support()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(unit(width))
                    .h_full()
                    .when(!cfg!(target_os = "macos"), |d| {
                        d.bg(p.sidebar).rounded_l(unit(8.))
                    })
                    .overflow_hidden()
                    .when(!cfg!(target_os = "macos"), |d| d.child(bar))
                    .child(div().flex_1().min_h_0().child(self.host_tools(id, w, cx)))
                    .when(!cfg!(target_os = "macos"), |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .border_1()
                                .border_r_0()
                                .border_color(p.border_default)
                                .rounded_l(unit(8.)),
                        )
                    }),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(unit(width - 8.5))
                    .flex()
                    .items_center()
                    .child(grip),
            )
            .on_mouse_move(cx.listener(|ws, e: &MouseMoveEvent, w, cx| {
                if ws.sessions.wings.tools.dragging {
                    if e.dragging() {
                        ws.sessions.wings.tools.preferred =
                            (design(w.viewport_size().width - e.position.x) - GAP / 2.)
                                .round()
                                .clamp(320., 480.);
                        cx.notify();
                    } else {
                        ws.finish_tools_drag();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|ws, _, _, _| ws.finish_tools_drag()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::fit_tools;
    #[test]
    fn compact_tools_preserve_space_for_terminal() {
        assert_eq!(fit_tools(680., 480.), 280.);
        assert_eq!(fit_tools(715., 480.), 300.);
        assert_eq!(fit_tools(750., 480.), 320.);
        assert_eq!(fit_tools(990., 420.), 420.);
    }
}
