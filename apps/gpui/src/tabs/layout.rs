use crate::Workspace;
use gpui_kit::Context;
use std::collections::HashMap;

fn home_limit(viewport: f32) -> f32 {
    (viewport - 930.).clamp(190., 360.)
}

impl Workspace {
    // Width and focus only live until the tab closes, unlike saved collapse preferences.
    pub(crate) fn observe_layout(&mut self, cx: &mut Context<Self>) {
        let mut previous = self.sessions.layout_key().map(str::to_owned);
        let mut session = self.sessions.active.is_some();
        let mut saved = HashMap::new();
        cx.observe_self(move |ws, _| {
            let current = ws.sessions.layout_key();
            if previous.as_deref() != current {
                let key = current.map(str::to_owned);
                if let Some(id) = previous.take() {
                    let width = if session {
                        ws.sessions.sidebar_width
                    } else {
                        ws.home_width
                    };
                    if width != 220. || ws.focus_mode {
                        saved.insert(id, (width, ws.focus_mode));
                    }
                }
                let (width, focus) = key
                    .as_ref()
                    .and_then(|id| saved.remove(id))
                    .unwrap_or((220., false));
                session = ws.sessions.active.is_some();
                if session {
                    ws.sessions.sidebar_width = width;
                } else {
                    ws.home_width = width;
                }
                ws.focus_mode = focus;
                ws.collapsed = !session && focus;
                ws.resizing = false;
                previous = key;
            }
            saved.retain(|id, _| ws.sessions.layout_open(id));
        })
        .detach();
    }

    pub(crate) fn toggle_workspace_focus(&mut self) {
        self.focus_mode = !self.focus_mode;
        self.collapsed = self.sessions.active.is_none() && self.focus_mode;
        if self.server_mode() {
            self.hosts.collapsed = self.focus_mode;
            if !self.focus_mode {
                self.sessions.sidebar_collapsed = false;
            }
        }
        if !self.focus_mode {
            if self.sessions.active.is_some() {
                self.sessions.sidebar_width = 220.;
            } else {
                self.home_width = 220.;
            }
        }
    }

    pub(crate) fn fit_navigation(&mut self, viewport: f32) {
        self.sidebar_width = if self.server_mode() {
            self.rail_width
        } else {
            self.home_width.min(home_limit(viewport))
        };
    }

    pub(crate) fn set_navigation(&mut self, width: f32) {
        if self.server_mode() {
            self.rail_width = width;
        } else {
            self.home_width = width;
        }
    }

    pub(crate) fn resize_navigation(&mut self, x: f32, viewport: f32) {
        let max = if self.server_mode() {
            360.
        } else {
            home_limit(viewport)
        };
        let width = x.clamp(190., max);
        self.set_navigation(if (width - 220.).abs() <= 10. {
            220.
        } else {
            width
        });
    }
}

#[gpui_kit::test]
fn navigation_drag_ends_on_window_blur(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{MouseButton, point, px, size, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1450.), px(900.)));
    let pos = cx.update(|w, cx| {
        w.activate_window();
        w.render_frame(cx);
        w.find("navigation-resizer").bounds().center()
    });
    cx.simulate_mouse_down(pos, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(
        point(px(300.), pos.y),
        MouseButton::Left,
        Default::default(),
    );
    cx.update(|_, cx| assert_eq!(view.read(cx).home_width, 300.));
    cx.deactivate_window();
    cx.update(|_, cx| assert!(!view.read(cx).resizing));
    cx.simulate_mouse_move(
        point(px(335.), pos.y),
        MouseButton::Left,
        Default::default(),
    );
    cx.update(|_, cx| assert_eq!(view.read(cx).home_width, 300.));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn local_layout_follows_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.resize_navigation(110., 1400.);
            assert_eq!(ws.home_width, 190.);
            assert!(!ws.collapsed);
            ws.resize_navigation(230., 1400.);
            assert_eq!(ws.home_width, 220.);
            ws.resize_navigation(320., 1400.);
            ws.fit_navigation(1130.);
            assert_eq!(ws.sidebar_width, 200.);
            ws.toggle_workspace_focus();
            ws.new_home(cx);
            cx.notify();
        })
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(!ws.focus_mode);
            assert_eq!(ws.home_width, 220.);
            ws.set_navigation(280.);
            ws.sessions.reorder(0, 1);
            ws.switch_tab(1, w, cx);
            cx.notify();
        })
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(ws.collapsed && ws.focus_mode);
            assert_eq!(ws.home_width, 320.);
            ws.toggle_workspace_focus();
            assert_eq!(ws.home_width, 220.);
            ws.switch_tab(0, w, cx);
            cx.notify();
        })
    });
    cx.update(|_, cx| view.update(cx, |ws, _| assert_eq!(ws.home_width, 280.)));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn session_width_is_independent_of_host_rail(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.store.preferences["workspaceMode"] = "server-management".into();
            ws.resize_navigation(310., 1000.);
            ws.sessions.tabs = vec![serde_json::json!({"id":"a"}), serde_json::json!({"id":"b"})];
            ws.sessions.sync_tabs();
            ws.sessions.active = Some("a".into());
            cx.notify();
        })
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.sidebar_width = 280.;
            ws.sessions.active = Some("b".into());
            cx.notify();
        })
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            assert_eq!(ws.sessions.sidebar_width, 220.);
            ws.sessions.active = Some("a".into());
            cx.notify();
        })
    });
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            assert_eq!(ws.sessions.sidebar_width, 280.);
            ws.fit_navigation(1000.);
            ws.toggle_workspace_focus();
            assert_eq!(ws.preferred_host_width(), 44.);
            ws.sessions.sidebar_collapsed = true;
            ws.toggle_workspace_focus();
            assert_eq!(ws.preferred_host_width(), 310.);
            assert!(!ws.sessions.sidebar_collapsed);
            assert_eq!(ws.sessions.sidebar_width, 220.);
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}
