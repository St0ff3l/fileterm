use crate::{Workspace, tr};
use gpui_kit::{component::TitleBar, prelude::*, *};

#[cfg(windows)]
pub(crate) mod placement;

fn child_bounds(
    parent: Bounds<Pixels>,
    area: Option<Bounds<Pixels>>,
    desired: Size<Pixels>,
    minimum: Size<Pixels>,
) -> (Bounds<Pixels>, Size<Pixels>) {
    let area = area.filter(|a| a.size.width > px(0.) && a.size.height > px(0.));
    let (fitted, minimum) = area.map_or((desired, minimum.min(&desired)), |a| {
        crate::window_geometry::fit(desired, minimum, a.size)
    });
    let mut origin = parent.center() - point(fitted.width / 2., fitted.height / 2.);
    if let Some(area) = area {
        origin.x = origin.x.clamp(area.left(), area.right() - fitted.width);
        origin.y = origin.y.clamp(area.top(), area.bottom() - fitted.height);
    }
    (Bounds::new(origin, fitted), minimum)
}

pub(crate) fn form_minimum(kind: &str) -> Size<Pixels> {
    if kind == "command-form" {
        return size(px(500.), px(400.));
    }
    if kind == "host-tools" {
        return size(px(280.), px(360.));
    }
    size(
        px(if kind == "file-editor" { 1040. } else { 760. }),
        px(if kind == "connection-manager" {
            520.
        } else {
            620.
        }),
    )
}

pub(crate) fn form_options(
    main: AnyWindowHandle,
    parent: &Window,
    title: SharedString,
    kind: &str,
    cx: &mut App,
) -> WindowOptions {
    // A detached manager can be on a different monitor from the main window.
    let (anchor, display) = (main != parent.window_handle())
        .then(|| main.update(cx, |_, w, cx| (w.bounds(), w.display(cx))).ok())
        .flatten()
        .unwrap_or_else(|| (parent.bounds(), parent.display(cx)));
    let dark = cx.global::<crate::Palette>().dark;
    let (bounds, minimum) = child_bounds(
        anchor,
        display.as_ref().map(|d| d.visible_bounds()),
        if kind == "host-tools" {
            size(crate::ui::unit(320.), anchor.size.height)
        } else if kind == "command-form" {
            size(
                crate::ui::unit(660.),
                crate::ui::unit(if dark { 502. } else { 506. }),
            )
        } else if matches!(kind, "proxy-form" | "tunnel-form") {
            size(
                crate::ui::unit(if dark { 900. } else { 860. }),
                crate::ui::unit(680.),
            )
        } else if matches!(kind, "settings" | "connection-manager" | "command-manager") {
            size(crate::ui::unit(1040.), crate::ui::unit(680.))
        } else if kind == "file-editor" {
            size(px(1220.), px(780.))
        } else {
            size(px(860.), px(680.))
        },
        form_minimum(kind),
    );
    WindowOptions {
        #[cfg(target_os = "linux")]
        app_id: Some(crate::window_icon::app_id(cx.compositor_name()).into()),
        display_id: display.map(|d| d.id()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(if cfg!(windows) {
            form_minimum(kind)
        } else {
            minimum
        }),
        titlebar: Some(TitlebarOptions {
            title: Some(title),
            ..TitleBar::title_bar_options()
        }),
        show: !cfg!(test),
        focus: !cfg!(test),
        ..TitleBar::window_options()
    }
}

impl Workspace {
    pub(crate) fn open_editor_window(&mut self, parent: &Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        if self.embedded_editor {
            return;
        }
        self.editor_opening = true;
        let options = form_options(
            self.main_window,
            parent,
            tr(self.zh, "连接", "Connection").into(),
            "connection-form",
            cx,
        );
        let view = cx.entity();
        cx.spawn(async move |this, cx| {
            let opening = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |w, cx| {
                    let child = w.window_handle();
                    view.update(cx, |ws, cx| {
                        crate::window_geometry::watch_display(
                            w,
                            form_minimum("connection-form"),
                            cx,
                        );
                        ws.editor_window = Some(child);
                        ws.editor_opening = false;
                        if let Some(editor) = &ws.editor {
                            w.focus(&editor.focus, cx);
                        }
                        cx.notify();
                    });
                    let weak = view.downgrade();
                    w.on_window_should_close(cx, move |w, cx| {
                        let _ = weak.update(cx, |ws, cx| {
                            if ws.store.locked {
                                ws.return_to_unlock(cx);
                            } else {
                                ws.close_editor(w, cx);
                            }
                        });
                        false
                    });
                    view
                })
            });
            if let Err(error) = opening.await {
                let _ = this.update(cx, |ws, cx| {
                    ws.editor_opening = false;
                    ws.show_error(error.to_string(), cx);
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::child_bounds;
    use gpui_kit::{Bounds, point, px, size};
    #[gpui_kit::test]
    fn detached_editor_keeps_tab_shortcuts_local_to_main(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let key = if cfg!(target_os = "macos") {
            "cmd-t"
        } else {
            "ctrl-shift-t"
        };
        cx.update(|w, cx| {
            view.update(cx, |ws, _| ws.embedded_editor = false);
            w.render_frame(cx);
            w.click("overview-new", cx);
            assert!(!view.read(cx).can_navigate());
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let child = view.read(cx).editor_window.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.press(key, cx);
                })
                .unwrap();
            assert_eq!(view.read(cx).sessions.order.len(), 1);
            w.render_frame(cx);
            w.press(key, cx);
            assert_eq!(view.read(cx).sessions.order.len(), 2);
            assert!(view.read(cx).editor.is_some());
            assert_eq!(view.read(cx).editor_window, Some(child));
            view.update(cx, |ws, cx| {
                let test = serde_json::json!({"tabId":"connection-test-demo"});
                let session = serde_json::json!({"tabId":"demo","kind":"host-verification","requestId":"one"});
                assert_eq!(ws.interaction_owner(&test), child);
                assert_eq!(ws.interaction_owner(&session), w.window_handle());
                ws.request_interaction(session, w, cx);
                assert!(!ws.can_navigate());
                assert_eq!(ws.interaction_owner(&test), w.window_handle());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn detached_manager_uses_main_window_geometry(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, main, root) = crate::visual::open_workspace(cx);
        main.simulate_resize(size(px(1400.), px(900.)));
        let (handle, expected) = main.update(|w, cx| {
            let handle = w.window_handle();
            (
                handle,
                super::form_options(handle, w, "Test".into(), "command-form", cx),
            )
        });
        let (_, manager) = cx.add_window_view(|w, cx| gpui_kit::base::Root::new(workspace, w, cx));
        manager.simulate_resize(size(px(860.), px(680.)));
        manager.update(|w, cx| {
            let options = super::form_options(handle, w, "Test".into(), "command-form", cx);
            let local =
                super::form_options(w.window_handle(), w, "Test".into(), "command-form", cx);
            assert_ne!(local.window_bounds, expected.window_bounds);
            assert_eq!(options.window_bounds, expected.window_bounds);
            assert_eq!(options.display_id, expected.display_id);
            assert_eq!(options.window_min_size, expected.window_min_size);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn centers_on_parent_and_fits_small_secondary_display() {
        let parent = Bounds::new(point(px(-1200.), px(100.)), size(px(1000.), px(800.)));
        let desired = size(px(860.), px(680.));
        let minimum = size(px(760.), px(620.));
        let (normal, _) = child_bounds(parent, None, desired, minimum);
        assert_eq!(normal.center(), parent.center());
        let area = Bounds::new(point(px(-800.), px(0.)), size(px(800.), px(600.)));
        let (small, min) = child_bounds(parent, Some(area), desired, minimum);
        assert_eq!(small.size, size(px(776.), px(552.)));
        assert_eq!(min, size(px(760.), px(552.)));
        assert_eq!(small.left(), area.left());
        assert_eq!(small.bottom(), area.bottom());
    }
}
