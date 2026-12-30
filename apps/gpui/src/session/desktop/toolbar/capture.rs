use super::*;

impl Workspace {
    pub(super) fn dismiss_shortcut_hint(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.sessions.desktop.as_mut() {
            d.shortcut_hint = None;
            cx.notify();
        }
    }

    pub(super) fn shortcut_hint(
        &self,
        title: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let hint = if cfg!(any(windows, target_os = "macos")) {
            tr(
                self.zh,
                "快捷键已转发至远程桌面。按 Ctrl+Alt+Shift 或双击右 Alt/Option 释放。",
                "Shortcuts are forwarded to the remote desktop. Press Ctrl+Alt+Shift or double-tap Right Alt/Option to release.",
            )
        } else {
            tr(
                self.zh,
                "快捷键已转发至远程桌面。按 Ctrl+Alt+Shift 或 Shift+Esc 释放。",
                "Shortcuts are forwarded to the remote desktop. Press Ctrl+Alt+Shift or Shift+Esc to release.",
            )
        };
        div()
            .id("desktop-shortcut-hint")
            .test_support()
            .occlude()
            .absolute()
            .top(unit(30.))
            .left_0()
            .w(unit(268.))
            .py(unit(8.))
            .px(unit(10.))
            .rounded(unit(10.))
            .shadow_lg()
            .bg(p.accent)
            .text_color(p.on_accent)
            .text_size(crate::ui::text(12.))
            .flex()
            .flex_col()
            .gap(unit(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(
                        p.icon_button("desktop-shortcut-dismiss")
                            .ghost()
                            .size(unit(18.))
                            .p_0()
                            .accessibility_label(tr(self.zh, "关闭提示", "Dismiss hint"))
                            .child(icon("material-close", 12., p.on_accent))
                            .on_click(cx.listener(|ws, _, w, cx| {
                                ws.dismiss_shortcut_hint(cx);
                                ws.sessions.focus.focus(w, cx);
                            })),
                    ),
            )
            .child(hint)
    }
}
