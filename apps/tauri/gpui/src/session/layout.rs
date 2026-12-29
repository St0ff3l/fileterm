use super::{Sessions, Workspace, sidebar, tr};
use crate::Page;
use gpui_kit::{
    component::button::{Button, ButtonCustomVariant, ButtonVariants},
    prelude::*,
    *,
};

const STRIP: f32 = 24.;
const FRAME: f32 = 12.;

#[derive(Clone, Copy)]
pub(super) enum Divider {
    Side,
    Files,
}
#[derive(Default, Clone, Copy)]
pub(super) struct PanelSize {
    ratio: Option<f32>,
    anchor: Option<usize>,
    collapsed: bool,
}

impl PanelSize {
    fn height(self, height: f32, sidebar: bool) -> f32 {
        if self.collapsed {
            return 0.;
        }
        if sidebar && let Some(anchor) = self.anchor.or(self.ratio.is_none().then_some(0)) {
            let snap = sidebar::snap_heights(height)[anchor];
            if (25. ..=height - 120.).contains(&snap) {
                return snap;
            }
        }
        (self.ratio.unwrap_or(0.3).min(0.7) * height).clamp(25., (height - 120.).max(25.))
    }

    fn resize(&mut self, height: f32, desired: f32, sidebar: bool) {
        self.anchor = sidebar
            .then(|| {
                sidebar::snap_heights(height).iter().position(|&h| {
                    (desired - h).abs() <= 10. && (25. ..=height - 120.).contains(&h)
                })
            })
            .flatten();
        self.ratio = Some((desired / height).clamp(0., 0.7));
    }
}

impl Sessions {
    fn is_local(&self) -> bool {
        self.active.as_ref().is_some_and(|id| {
            self.tabs
                .iter()
                .any(|t| t["id"] == *id && t["sessionType"] == "local")
        })
    }
}

impl Workspace {
    pub(super) fn toggle_files(&mut self, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        if let Some(id) = self.sessions.active.clone() {
            let split = self.sessions.panels.entry(id).or_default();
            if self.focus_mode {
                self.focus_mode = false;
                split.collapsed = false;
            } else {
                split.collapsed = !split.collapsed;
            }
            cx.notify();
        }
    }

    pub(crate) fn session_sidebar_width(&self) -> f32 {
        if self.sessions.is_local() {
            0.
        } else if self.sessions.sidebar_collapsed || self.focus_mode {
            44.
        } else {
            self.sessions.sidebar_width
        }
    }

    pub fn session_view(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let id = self.sessions.active.clone().unwrap();
        let tab = self.sessions.tabs.iter().find(|t| t["id"] == id);
        let kind = tab
            .and_then(|t| t["sessionType"].as_str())
            .unwrap_or_default();
        let layout = tab.and_then(|t| t["layout"].as_str()).unwrap_or_default();
        let local = self.sessions.is_local();
        let terminal = layout != "file-only" && !matches!(kind, "sftp" | "ftp");
        let can_files =
            !local && layout != "terminal-only" && matches!(kind, "sftp" | "ftp" | "ssh");
        let top = if cfg!(target_os = "macos") { 0. } else { 28. }
            + if self.store.preferences["compactTabBar"] == true {
                36.
            } else {
                48.
            };
        let side = self.session_sidebar_width();
        let wide = side >= 220.;
        let wing = self.session_wing_width();
        let width =
            (f32::from(w.viewport_size().width) - side - wing - if local { 0. } else { FRAME })
                .max(1.);
        let height =
            (f32::from(w.viewport_size().height) - top - if local { 0. } else { STRIP }).max(1.);
        let split = *self.sessions.panels.entry(id.clone()).or_default();
        let files_height = if !can_files {
            0.
        } else if !terminal {
            height
        } else if self.focus_mode {
            0.
        } else {
            split.height(height, wide)
        };
        let terminal_height = height - files_height;
        let session = &self.sessions.snapshot["sessions"][&id];
        let sidebar = (!local).then(|| self.session_sidebar(&id, session, w, cx));
        let files = (files_height > 0.)
            .then(|| self.file_panel(&id, session, size(px(width), px(files_height)), w, cx));
        let mut center = div()
            .id("connected-workspace")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden();
        if terminal {
            let dock = !local;
            let area = size(
                px(width),
                px((terminal_height - if dock { 40. } else { 0. }).max(1.)),
            );
            let mut upper = div()
                .id("terminal-area")
                .test_support()
                .relative()
                .flex()
                .flex_col()
                .h(px(terminal_height))
                .w_full()
                .flex_none()
                .bg(p.bg)
                .overflow_hidden()
                .child(self.terminal(&id, area, w, cx));
            if dock {
                upper = upper.child(self.terminal_dock(&id, can_files, files_height == 0., w, cx));
            }
            center = center.child(upper.child(self.terminal_frame()));
        }
        center = center.children(files);
        if terminal && files_height > 0. {
            center = center.child(
                div()
                    .id("session-split-resizer")
                    .absolute()
                    .bottom(px(files_height - 4.))
                    .h(px(8.))
                    .w_full()
                    .cursor_row_resize()
                    .hover(move |s| s.bg(p.highlight.opacity(0.23)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|ws, e: &MouseDownEvent, _, cx| {
                            if e.click_count == 2 {
                                if let Some(id) = &ws.sessions.active {
                                    ws.sessions.panels.remove(id);
                                }
                                cx.notify();
                            } else {
                                ws.sessions.dragging = Some(Divider::Files);
                            }
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        let strip = (!local).then(|| self.transfer_strip(&id, cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(p.sidebar)
            .child(
                div()
                    .relative()
                    .flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children(sidebar)
                    .child(center)
                    .when(!local, |d| {
                        d.child(
                            div()
                                .h_full()
                                .w(px(FRAME))
                                .border_l_1()
                                .border_r_1()
                                .border_color(p.border_default),
                        )
                    })
                    .when(wide, |d| {
                        d.child(
                            div()
                                .id("session-sidebar-resizer")
                                .absolute()
                                .left(px(side - 3.))
                                .top_0()
                                .w(px(6.))
                                .h_full()
                                .cursor_col_resize()
                                .hover(move |s| s.bg(p.highlight.opacity(0.2)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|ws, e: &MouseDownEvent, _, cx| {
                                        if e.click_count == 2 {
                                            ws.sessions.sidebar_width = 220.;
                                            cx.notify();
                                        } else {
                                            ws.sessions.dragging = Some(Divider::Side);
                                        }
                                        cx.stop_propagation();
                                    }),
                                ),
                        )
                    }),
            )
            .children(strip)
            .on_mouse_move(cx.listener(move |ws, e: &MouseMoveEvent, w, cx| {
                let Some(target) = ws.sessions.dragging else {
                    return;
                };
                if !e.dragging() {
                    ws.sessions.dragging = None;
                    return;
                }
                match target {
                    Divider::Side => {
                        let x = f32::from(e.position.x);
                        ws.sessions.sidebar_width = if x < 230. { 220. } else { x.min(360.) };
                    }
                    Divider::Files => {
                        let desired = f32::from(w.viewport_size().height - e.position.y) - STRIP;
                        ws.sessions
                            .panels
                            .entry(id.clone())
                            .or_default()
                            .resize(height, desired, wide);
                    }
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|ws, _, _, _| ws.sessions.dragging = None),
            )
    }

    fn session_wing_width(&self) -> f32 {
        if self.sessions.host_tools_open && !self.sessions.is_local() {
            328.
        } else if self.sessions.copilot_open {
            368.
        } else {
            0.
        }
    }

    pub(crate) fn connected_view(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let id = self.sessions.active.clone().unwrap();
        let wing = self.session_wing_width();
        let row = div().flex().flex_1().min_h_0().w_full().child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(self.tabs(cx))
                .child(self.session_view(w, cx)),
        );
        if self.sessions.host_tools_open && wing > 0. {
            row.child(
                div()
                    .w(px(wing))
                    .pl(px(8.))
                    .h_full()
                    .flex_none()
                    .child(self.host_tools(&id, w, cx)),
            )
        } else if self.sessions.copilot_open {
            row.child(
                div()
                    .w(px(wing))
                    .h_full()
                    .flex_none()
                    .child(self.copilot(w, cx)),
            )
        } else {
            row
        }
    }

    fn transfer_strip(&self, id: &str, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let pending = self.sessions.snapshot["transfers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| {
                matches!(
                    item["status"].as_str(),
                    Some("queued" | "running" | "verifying" | "finalizing")
                )
            })
            .count();
        let connected = self.sessions.snapshot["sessions"][id]["connected"] == true;
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .w_full()
            .flex_none()
            .h(px(STRIP))
            .bg(p.bg)
            .border_t_1()
            .border_color(p.border_default)
            .pl(px(self.session_sidebar_width() + 12.))
            .pr(px(10.))
            .text_size(px(11.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(zh, "传输任务", "Transfers")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .overflow_hidden()
                    .rounded_full()
                    .border_1()
                    .border_color(p.border)
                    .bg(p.panel)
                    .h(px(18.))
                    .px(px(8.))
                    .child(div().size(px(5.)).rounded_full().bg(if connected {
                        p.success
                    } else {
                        p.warning
                    }))
                    .child(div().text_color(p.muted).text_size(px(10.)).child(tr(
                        zh,
                        "会话 ID",
                        "Session ID",
                    )))
                    .child(
                        div()
                            .font_family("JetBrains Mono")
                            .text_size(px(10.))
                            .truncate()
                            .child(id.to_owned()),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("session-transfers")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(p.faint)
                            .hover(p.hover)
                            .hover_foreground(p.text),
                    )
                    .h(px(22.))
                    .px(px(8.))
                    .child(div().text_size(px(12.)).child(if zh {
                        format!("{pending} 个任务运行中")
                    } else {
                        format!("{pending} running")
                    }))
                    .on_click(cx.listener(|ws, _, _, cx| ws.navigate(Page::Transfers, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{PanelSize, sidebar};
    #[test]
    fn split_snaps_to_resources_then_tracks_resizing() {
        let mut split = PanelSize::default();
        let height = 700.;
        let disk = sidebar::snap_heights(height)[0];
        assert_eq!(split.height(height, true), disk);
        split.resize(height, disk + 6., true);
        assert_eq!(split.height(height, true), disk);
        split.resize(height, 280., false);
        assert_eq!(split.height(800., false), 320.);
        split.resize(height, 800., false);
        assert_eq!(split.height(height, false), 490.);
        split.resize(height, 0., false);
        assert_eq!(split.height(height, false), 25.);
    }
}
