use crate::{Workspace, tr};
use gpui_kit::{component::TitleBar, prelude::*, *};

fn child_bounds(
    parent: Bounds<Pixels>,
    area: Option<Bounds<Pixels>>,
    desired: Size<Pixels>,
    minimum: Size<Pixels>,
) -> (Bounds<Pixels>, Size<Pixels>) {
    let area = area.filter(|a| a.size.width > px(0.) && a.size.height > px(0.));
    let limit = area
        .map(|a| {
            size(
                (a.size.width - px(24.)).max(px(1.)),
                (a.size.height - px(48.)).max(px(1.)),
            )
        })
        .unwrap_or(desired);
    let minimum = minimum.min(&limit);
    let fitted = desired.min(&limit).max(&minimum);
    let mut origin = parent.center() - point(fitted.width / 2., fitted.height / 2.);
    if let Some(area) = area {
        origin.x = origin.x.clamp(area.left(), area.right() - fitted.width);
        origin.y = origin.y.clamp(area.top(), area.bottom() - fitted.height);
    }
    (Bounds::new(origin, fitted), minimum)
}

pub(crate) fn form_options(
    parent: &Window,
    title: SharedString,
    kind: &str,
    cx: &App,
) -> WindowOptions {
    let display = parent.display(cx);
    let (bounds, minimum) = child_bounds(
        parent.bounds(),
        display.as_ref().map(|d| d.visible_bounds()),
        if kind == "file-editor" {
            size(px(1220.), px(780.))
        } else {
            size(px(860.), px(680.))
        },
        size(
            px(if kind == "file-editor" { 1040. } else { 760. }),
            px(if kind == "connection-manager" {
                520.
            } else {
                620.
            }),
        ),
    );
    WindowOptions {
        display_id: display.map(|d| d.id()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(minimum),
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
                        ws.editor_window = Some(child);
                        ws.editor_opening = false;
                        if let Some(editor) = &ws.editor {
                            w.focus(&editor.focus, cx);
                        }
                        cx.notify();
                    });
                    let weak = view.downgrade();
                    w.on_window_should_close(cx, move |w, cx| {
                        let _ = weak.update(cx, |ws, cx| ws.close_editor(w, cx));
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
