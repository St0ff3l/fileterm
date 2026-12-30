use super::*;
use crate::ui::{text, unit};
use gpui_kit::component::{
    Disableable, Sizable,
    button::ButtonVariants,
    input::{Input, InputEvent, InputState},
};

pub(super) struct Entry {
    pub field: Entity<InputState>,
    pub trigger: FocusHandle,
    pub open: bool,
}

impl Entry {
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let field = cx.new(|cx| InputState::new(w, cx));
        cx.subscribe(&field, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            field,
            trigger: cx.focus_handle().tab_stop(true),
            open: false,
        }
    }
}

impl Workspace {
    pub(super) fn desktop_text_action(
        &mut self,
        field: &Entity<InputState>,
        submit: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.sessions.desktop else {
            return;
        };
        if self.store.locked
            || self.sessions.active.as_ref() != Some(&d.id)
            || d.entry.field != *field
            || d.size.0 == 0
            || self.sessions.desktop_settings[&d.id].read_only
            || self.sessions.snapshot["sessions"][&d.id]["connected"] != true
        {
            return;
        }
        if !submit {
            d.release();
            d.entry.open = !d.entry.open;
            if d.entry.open {
                let placeholder = tr(
                    self.zh,
                    "输入要发到远端的文字",
                    "Enter text to send to the remote desktop",
                );
                field.update(cx, |input, cx| {
                    input.set_placeholder(placeholder, w, cx);
                    input.focus(w, cx);
                });
            } else {
                d.entry.trigger.focus(w, cx);
            }
        } else {
            let input = field.read(cx);
            let value = input.value();
            if !d.entry.open || input.is_composing() || value.is_empty() || value.len() > 256 {
                return;
            }
            if let Err(error) = d.send(DesktopInput::Text {
                text: value.to_string(),
            }) {
                self.show_error(error.into(), cx);
                return;
            }
            d.entry.open = false;
            field.update(cx, |input, cx| input.set_value("", w, cx));
            self.sessions.focus.focus(w, cx);
        }
        cx.notify();
    }

    pub(super) fn desktop_text_panel(&self, entry: &Entry, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let field = &entry.field;
        let input = field.read(cx);
        let len = input.value().len();
        let disabled = len == 0 || len > 256 || input.is_composing();
        let label = tr(zh, "输入文本", "Type text");
        let send = tr(zh, "发送", "Send");
        let close = tr(zh, "关闭", "Close");
        let (keys, submit, cancel) = (field.clone(), field.clone(), field.clone());
        div()
            .absolute()
            .left(unit(12.))
            .right(unit(12.))
            .bottom(unit(12.))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("desktop-text-panel")
                    .test_support()
                    .occlude()
                    .w_full()
                    .max_w(unit(480.))
                    .flex()
                    .flex_col()
                    .bg(p.context_menu)
                    .border_1()
                    .border_color(p.menu_border)
                    .rounded(unit(10.))
                    .shadow_lg()
                    .p(unit(8.))
                    .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                        if !matches!(e.keystroke.key.as_str(), "enter" | "escape")
                            || keys.read(cx).is_composing()
                        {
                            return;
                        }
                        if e.keystroke.key == "enter"
                            && !keys.read(cx).focus_handle(cx).is_focused(w)
                        {
                            return;
                        }
                        cx.stop_propagation();
                        w.prevent_default();
                        if !e.is_held {
                            ws.desktop_text_action(&keys, e.keystroke.key == "enter", w, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .rounded(unit(6.))
                                    .bg(p
                                        .bg
                                        .blend(p.context_menu.opacity(0.35))
                                        .blend(p.accent.opacity(0.045)))
                                    .child(
                                        Input::new(field)
                                            .aria_label(label)
                                            .small()
                                            .appearance(false),
                                    ),
                            )
                            .child(
                                p.icon_button("desktop-text-send")
                                    .when(!disabled, |b| b.primary())
                                    .when(disabled, |b| b.ghost().opacity(0.45))
                                    .size(unit(28.))
                                    .p_0()
                                    .disabled(disabled)
                                    .accessibility_label(send)
                                    .tooltip(send)
                                    .child(icon(
                                        "app-arrow-up",
                                        16.,
                                        if disabled { p.muted } else { p.on_accent },
                                    ))
                                    .on_click(cx.listener(move |ws, _, w, cx| {
                                        ws.desktop_text_action(&submit, true, w, cx)
                                    })),
                            )
                            .child(
                                p.icon_button("desktop-text-close")
                                    .ghost()
                                    .size(unit(24.))
                                    .p_0()
                                    .accessibility_label(close)
                                    .tooltip(close)
                                    .child(icon("material-close", 14., p.muted))
                                    .on_click(cx.listener(move |ws, _, w, cx| {
                                        ws.desktop_text_action(&cancel, false, w, cx)
                                    })),
                            ),
                    )
                    .when(len > 256, |el| {
                        el.child(
                            div()
                                .id("desktop-text-limit")
                                .test_support()
                                .pt(unit(4.))
                                .px(unit(2.))
                                .text_size(text(11.))
                                .text_color(p.muted)
                                .child(tr(
                                    zh,
                                    "每次可输入最多 256 字节。",
                                    "Enter up to 256 bytes at a time.",
                                )),
                        )
                    }),
            )
    }
}
