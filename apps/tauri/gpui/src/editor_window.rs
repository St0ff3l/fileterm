use crate::{Workspace, tr};
use gpui_kit::{component::TitleBar, prelude::*, *};

impl Workspace {
    pub(crate) fn open_editor_window(&mut self, parent: &Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        if self.embedded_editor {
            return;
        }
        self.editor_opening = true;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                parent.display(cx).map(|d| d.id()),
                size(px(860.), px(680.)),
                cx,
            ))),
            window_min_size: Some(size(px(760.), px(620.))),
            titlebar: Some(TitlebarOptions {
                title: Some(tr(self.zh, "连接", "Connection").into()),
                ..TitleBar::title_bar_options()
            }),
            show: !cfg!(test),
            focus: !cfg!(test),
            ..TitleBar::window_options()
        };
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
