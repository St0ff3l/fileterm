mod preferences;
use super::{Sessions, Workspace, sidebar};
use crate::ui::unit;
use gpui_kit::{prelude::*, *};

const STRIP: f32 = 24.;
const FRAME: f32 = 12.;

#[derive(Clone, Copy)]
pub(super) enum Divider {
    Side,
    Files { moved: bool },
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
        let actual = self
            .anchor
            .map(|index| sidebar::snap_heights(height)[index])
            .unwrap_or_else(|| desired.clamp(25., (height - 120.).max(25.)));
        self.ratio = Some((actual / height).clamp(0., 0.7));
    }
}

impl Sessions {
    pub(crate) fn is_local(&self) -> bool {
        self.active.as_ref().is_some_and(|id| {
            self.tabs
                .iter()
                .any(|t| t["id"] == *id && t["sessionType"] == "local")
        })
    }
}

impl Workspace {
    pub(crate) fn finish_workspace_resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.resizing = false;
        self.finish_divider(cx);
        self.finish_pane_resize(w, cx);
        self.finish_wing_resize(cx);
    }

    pub(super) fn toggle_files(&mut self, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        if let Some(id) = self.sessions.active.clone() {
            self.panel_size(&id);
            let split = self.sessions.panels.get_mut(&id).unwrap();
            if self.focus_mode {
                self.focus_mode = false;
                split.collapsed = false;
            } else {
                split.collapsed = !split.collapsed;
            }
            self.commit_panel(&id, cx);
            cx.notify();
        }
    }

    pub(super) fn preferred_monitor(&self) -> f32 {
        if self.sessions.is_local() || self.sessions.is_desktop() {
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
        let opacity = if self.sessions.inspector.is_some() {
            1.
        } else {
            self.sessions
                .entrance
                .opacity(&id, cx.reduce_motion(), std::time::Instant::now())
        };
        if opacity < 1. {
            w.request_animation_frame();
        }
        let tab = self.sessions.tabs.iter().find(|t| t["id"] == id);
        let kind = tab
            .and_then(|t| t["sessionType"].as_str())
            .unwrap_or_default();
        if kind == "svn" {
            let connected = tab.is_some_and(|t| t["status"] == "connected");
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(self.server_mode(), |d| d.child(self.sidebar(cx)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(div().flex().flex_1().min_h_0().child(if connected {
                            self.svn_page(&id, w, cx)
                        } else {
                            self.svn_disconnected(&id, cx)
                        }))
                        .child(self.transfer_strip(Some(&id), w, cx)),
                );
        }
        if matches!(kind, "rdp" | "vnc") {
            let expanded = self.sessions.desktop_expanded();
            let desktop = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .when(!expanded, |d| d.px(unit(FRAME)))
                        .child(self.desktop_view(&id, w, cx).opacity(opacity)),
                )
                .when(!expanded, |d| {
                    d.child(self.transfer_strip(Some(&id), w, cx))
                });
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(self.server_mode() && !expanded, |d| {
                    d.child(self.sidebar(cx))
                })
                .relative()
                .child(desktop)
                .children(self.status_banner(cx));
        }
        let layout = tab.and_then(|t| t["layout"].as_str()).unwrap_or_default();
        let local = self.sessions.is_local();
        let inspecting = self.sessions.inspector.is_some();
        let terminal = !inspecting && layout != "file-only" && !matches!(kind, "sftp" | "ftp");
        let can_files = !inspecting
            && !local
            && layout != "terminal-only"
            && matches!(kind, "sftp" | "ftp" | "ssh");
        let top = if cfg!(target_os = "macos") { 0. } else { 28. }
            + if self.store.preferences["compactTabBar"] == true {
                36.
            } else {
                48.
            };
        let server = self.server_mode();
        let side = self.session_sidebar_width();
        let wide = side >= 220.;
        let wing = self.sessions.wings.layout.ai + self.tools_reserved_width();
        let left_frame = local && !server;
        let right_frame = !server && !self.sessions.copilot_open;
        let width = (crate::ui::design(w.viewport_size().width)
            - self.host_width()
            - side
            - wing
            - if left_frame { FRAME } else { 0. }
            - if right_frame { FRAME } else { 0. })
        .max(1.);
        let height =
            (crate::ui::design(w.viewport_size().height) - top - if local { FRAME } else { STRIP })
                .max(1.);
        let commands = local
            && terminal
            && !self.focus_mode
            && self.store.preferences["showLocalTerminalCommands"] == true;
        let open = self.sessions.local_commands.contains(&id);
        let bar_height = if !commands {
            0.
        } else if open {
            ((height + FRAME) * 0.46).clamp(25., 360.)
        } else {
            25.
        };
        let bar = commands.then(|| {
            use gpui_kit::component::{Sizable, button::ButtonVariants};
            use crate::ui::PanelButton as _;
            let zh=self.zh;
            let title=self.sessions.pane_id().and_then(|pane|self.sessions.session_tabs().find(|t|t["id"]==pane)).and_then(|t|t["title"].as_str()).unwrap_or_default();
            let target=format!("{}{title}",crate::tr(zh,"发送到本地终端：","Send to local terminal: "));
            let key=id.clone();
            let header=div().flex().flex_none().items_center().h(unit(25.)).gap(unit(8.)).bg(p.panel).border_b_1().border_color(p.border)
                .child(p.action_button("local-commands").ghost().small().h(unit(22.)).compact_label(crate::tr(zh,"命令","Commands")).when(open,|d|d.bg(p.active)).on_click(cx.listener(move|ws,_,_,cx|{
                    if !ws.sessions.local_commands.remove(&key) { ws.sessions.local_commands.insert(key.clone()); }
                    cx.notify();
                })))
                .when(open,|d|d.child(div().min_w_0().flex_1().truncate().child(target)).child(p.action_button("local-command-manager").ghost().small().h(unit(22.)).compact_label(crate::tr(zh,"命令管理","Command manager")).on_click(cx.listener(|ws,_,_,cx|ws.navigate(crate::Page::Commands,cx)))));
            div().id("local-command-panel").flex().flex_col().flex_none().h(unit(bar_height)).overflow_hidden().text_size(crate::ui::text(11.)).child(header)
                .when(open,|d|d.child(div().flex_none().py(unit(4.)).px(unit(12.)).border_b_1().border_color(p.border).bg(p.panel).text_color(p.muted).child(crate::tr(zh,"相对路径由当前 Shell 按其工作目录解析。发送前请确认模板中的命令语法和路径适用于本地 Shell。","Relative paths use the current shell working directory. Check that template syntax and paths work in this local shell before sending.")))
                .child(self.command_center(width,w,cx))).test_support()
        });
        let height = (height - bar_height).max(1.);
        let split = if can_files && terminal {
            self.panel_size(&id)
        } else {
            PanelSize::default()
        };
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
        let mut sidebar = (!local).then(|| self.session_sidebar(&id, session, w, cx));
        let files = (files_height > 0.).then(|| {
            self.file_panel(
                &id,
                session,
                size(unit(width), unit(files_height)),
                terminal,
                w,
                cx,
            )
        });
        let mut center = div()
            .id("connected-workspace")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden();
        if inspecting {
            center = center.child(self.monitor_workspace(&id, width, height, w, cx));
        }
        if terminal {
            let dock = !local;
            let area = size(unit(width), unit(terminal_height));
            let mut upper = div()
                .id("terminal-area")
                .when(local, |d| d.opacity(opacity))
                .test_support()
                .relative()
                .flex()
                .flex_col()
                .h(unit(terminal_height))
                .w_full()
                .flex_none()
                .bg(p.bg)
                .overflow_hidden()
                .child(self.terminal_tree(&id, area, w, cx));
            if dock {
                let pane = self.sessions.pane_id().unwrap_or(&id).to_owned();
                upper = upper
                    .on_modifiers_changed(cx.listener(Self::dock_modifiers))
                    .capture_key_down(cx.listener(Self::dock_key))
                    .child(self.terminal_dock(&pane, can_files, files_height == 0., w, cx));
            }
            center = center.child(upper.child(self.terminal_frame()));
        }
        center = center.children(files);
        if terminal && files_height > 0. {
            let handle = div()
                .id("session-split-resizer")
                .absolute()
                .bottom(unit(files_height - 4.))
                .h(unit(8.))
                .w_full()
                .cursor_row_resize()
                .flex()
                .items_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|ws, e: &MouseDownEvent, _, cx| {
                        if e.click_count == 2 {
                            if let Some(id) = ws.sessions.active.clone() {
                                ws.sessions.panels.insert(id.clone(), PanelSize::default());
                                ws.commit_panel(&id, cx);
                            }
                            cx.notify();
                        } else {
                            ws.sessions.dragging = Some(Divider::Files { moved: false });
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }),
                );
            center = center.child(
                crate::chrome::HoverButton::new(handle, move |d, t| {
                    d.child(div().h(unit(1. + t)).w_full().bg(p.outline.opacity(t)))
                })
                .sidebar(matches!(
                    self.sessions.dragging,
                    Some(Divider::Files { .. })
                )),
            );
        }
        let frame = || {
            div()
                .h_full()
                .flex_none()
                .w(unit(FRAME))
                .border_l_1()
                .border_r_1()
                .border_color(p.border_default)
        };
        let strip = (!local).then(|| self.transfer_strip(Some(&id), w, cx));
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
                    .when(server, |d| d.child(self.sidebar(cx)))
                    .when(left_frame, |d| d.child(frame()))
                    .when(!server, |d| d.children(sidebar.take()))
                    .child(center.children(self.status_banner(cx)))
                    .when(server, |d| d.children(sidebar))
                    .when(right_frame, |d| d.child(frame()))
                    .when(wide, |d| {
                        let handle = div()
                            .id("session-sidebar-resizer")
                            .absolute()
                            .when(server, |d| d.right(unit(side - 3.)))
                            .when(!server, |d| d.left(unit(side - 3.)))
                            .top_0()
                            .w(unit(6.))
                            .h_full()
                            .cursor_col_resize()
                            .pl(unit(3.))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|ws, e: &MouseDownEvent, _, cx| {
                                    if e.click_count == 2 {
                                        ws.sessions.sidebar_width = 220.;
                                        cx.notify();
                                    } else {
                                        ws.sessions.dragging = Some(Divider::Side);
                                        cx.notify();
                                    }
                                    cx.stop_propagation();
                                }),
                            );
                        d.child(
                            crate::chrome::HoverButton::new(handle, move |d, t| {
                                d.child(div().w(unit(1.)).h_full().opacity(t).bg(linear_gradient(
                                    180.,
                                    linear_color_stop(p.border_default, 0.),
                                    linear_color_stop(p.border, 1.),
                                )))
                            })
                            .sidebar(matches!(self.sessions.dragging, Some(Divider::Side))),
                        )
                    }),
            )
            .children(bar)
            .when(!local, |d| d.opacity(opacity))
            .when(local, |d| {
                d.child(
                    div()
                        .flex_none()
                        .h(unit(FRAME))
                        .border_t_1()
                        .border_color(p.border_default),
                )
            })
            .children(strip)
            .on_mouse_move(cx.listener(move |ws, e: &MouseMoveEvent, w, cx| {
                let Some(target) = ws.sessions.dragging else {
                    return;
                };
                if !e.dragging() {
                    ws.finish_divider(cx);
                    return;
                }
                match target {
                    Divider::Side => {
                        let x = if server {
                            crate::ui::design(w.viewport_size().width - e.position.x) - wing
                        } else {
                            crate::ui::design(e.position.x)
                        };
                        ws.sessions.sidebar_width = if x <= 230. { 220. } else { x.min(360.) };
                    }
                    Divider::Files { .. } => {
                        ws.sessions.dragging = Some(Divider::Files { moved: true });
                        let desired =
                            crate::ui::design(w.viewport_size().height - e.position.y) - STRIP;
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
                cx.listener(|ws, _, _, cx| {
                    ws.finish_divider(cx);
                }),
            )
    }

    pub(crate) fn connected_view(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.sessions.desktop_expanded() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.session_view(w, cx));
        }
        let row = div().flex().flex_1().min_h_0().w_full().child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(self.tabs(w, cx))
                .child(self.session_view(w, cx)),
        );
        self.with_wings(row, w, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{PanelSize, sidebar};

    #[gpui_kit::test]
    fn local_frame_and_host_tools_preserve_terminal_width(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{px, size, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                ws.sessions
                    .tabs
                    .iter_mut()
                    .find(|t| t["id"] == "terminal-demo")
                    .unwrap()["sessionType"] = "local".into();
                cx.notify();
            });
            w.render_frame(cx);
            let area = w.find("terminal-area").bounds();
            assert_eq!(area.left(), px(12.));
            assert_eq!(area.right(), px(988.));
            assert_eq!(area.bottom(), px(728.));
            view.update(cx, |ws, cx| {
                ws.store.preferences["showLocalTerminalCommands"] = true.into();
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find("local-command-panel").bounds().size.height, px(25.));
            w.click("local-commands", cx);
            w.render_frame(cx);
            assert!(w.find("local-command-panel").bounds().size.height > px(200.));
            view.update(cx, |ws, cx| {
                ws.store.preferences["showLocalTerminalCommands"] = false.into();
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("local-command-panel").is_none());
            w.click("app-server", cx);

            assert_eq!(w.bounds().size.width, px(1328.));
        });
        cx.simulate_resize(size(px(1328.), px(740.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("terminal-area").bounds().size.width, px(976.));
            let tools = w.find("host-tools-wing").bounds();
            assert_eq!(tools.left(), px(1008.));
            assert_eq!(tools.top(), px(0.));
            assert_eq!(tools.size.width, px(320.));
            w.click("host-tools-handle", cx);
            assert!(view.read(cx).forms.is_empty());
            assert_eq!(w.bounds().size.width, px(1000.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn ssh_multiple_scroll_regions_keep_distinct_accessibility_nodes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::{px, size, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1280.), px(900.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut snapshot = crate::session::monitor_fixture();
                for files in ["/localFiles", "/sessions/terminal-demo/remoteFiles"] {
                    let items = snapshot.pointer_mut(files).unwrap();
                    let sample = items[0].clone();
                    *items = serde_json::Value::Array(
                        (0..80)
                            .map(|i| {
                                let mut item = sample.clone();
                                item["name"] = format!("folder-{i}").into();
                                item["path"] =
                                    format!("{}-{i}", sample["path"].as_str().unwrap()).into();
                                item
                            })
                            .collect(),
                    );
                }
                ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                cx.notify();
            });
            w.render_frame(cx);
            w.click("app-server", cx);
            for _ in 0..3 {
                w.render_frame(cx);
            }
            assert!(view.read(cx).sessions.host_tools_open);
            assert!(w.try_find("host-tools-handle").is_some());
            assert!(w.try_find(("remote-item", 0usize)).is_some());
            assert!(w.try_find("memory-composition").is_some());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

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
        assert!((split.height(height, false) - 25.).abs() < 0.001);
        assert_eq!(split.encode()["ratio"], 3.57);
    }
}
