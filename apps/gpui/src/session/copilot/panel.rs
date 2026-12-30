//! The three independent surfaces of the copilot wing.
use super::{Chat, icon, tr};
use crate::{Palette, ui::unit};
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::Textarea,
    },
    prelude::*,
    *,
};

fn tool(p: Palette, id: &'static str, label: &'static str, name: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .size(unit(28.))
        .p_0()
        .tooltip(label)
        .accessibility_label(label)
        .child(icon(name, 15., p.faint))
}

impl Chat {
    pub(super) fn header(
        &self,
        p: Palette,
        height: f32,
        show_meta: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let zh = self.zh;
        let busy = self.pending.is_some();
        let owner = self.owner.clone();
        let chat_view = cx.weak_entity();
        div()
            .id("copilot-header")
            .h(unit(height))
            .bg(p.sidebar)
            .test_support()
            .flex_none()
            .flex()
            .items_center()
            .gap(unit(2.))
            .pl(unit(14.))
            .pr(unit(12.))
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .size(unit(28.))
                    .rounded(unit(9.))
                    .bg(p.highlight.opacity(0.1))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("material-auto_awesome", 16., p.highlight)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .ml(unit(6.))
                    .mr(unit(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("AI Copilot"),
            )
            .child(
                tool(p, "new-chat", tr(zh, "新建对话", "New chat"), "app-plus")
                    .disabled(busy || self.provider.is_none())
                    .on_click(cx.listener(Chat::new_conversation)),
            )
            .when(!show_meta && self.history.is_none(), |d| {
                d.child(
                    tool(
                        p,
                        "chat-history",
                        tr(zh, "本地对话", "Local chat"),
                        "app-history",
                    )
                    .disabled(busy)
                    .on_click(cx.listener(move |chat, _, w, cx| chat.toggle_history(zh, w, cx))),
                )
            })
            .child(
                tool(
                    p,
                    "chat-settings",
                    tr(zh, "配置 AI 服务", "Provider settings"),
                    "material-settings",
                )
                .disabled(busy)
                .on_click(cx.listener(|chat, _, w, cx| chat.configure(w, cx))),
            )
            .child(
                tool(p, "close-copilot", tr(zh, "关闭", "Close"), "app-close").on_click(
                    move |_, _, cx| {
                        let _ = owner.update(cx, |ws, cx| {
                            if ws.sessions.chat.as_ref() != chat_view.upgrade().as_ref() {
                                return;
                            }
                            ws.sessions.clear_copilot();
                            cx.notify()
                        });
                    },
                ),
            )
    }

    pub(super) fn setup(&self, p: Palette, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let principle = |name, title: &'static str, detail: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(unit(9.))
                .p(unit(10.))
                .w_full()
                .border_1()
                .border_color(p.border)
                .rounded(unit(10.))
                .bg(p.panel.opacity(0.76))
                .child(icon(name, 16., p.faint))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(3.))
                        .child(
                            div()
                                .text_size(crate::ui::text(11.))
                                .line_height(crate::ui::text(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_color(p.muted)
                                .text_size(crate::ui::text(10.))
                                .line_height(crate::ui::text(14.5))
                                .child(detail),
                        ),
                )
        };
        let configure = Button::new("configure-provider")
            .ghost()
            .w_full()
            .h(unit(38.))
            .rounded(unit(10.))
            .border_1()
            .border_color(p.border.blend(p.outline.opacity(0.58)))
            .bg(p.accent_muted)
            .accessibility_label(tr(zh, "配置 AI Provider", "Configure AI Provider"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .w_full()
                    .text_color(p.highlight)
                    .child(icon("material-tune", 16., p.highlight))
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::ui::text(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(zh, "配置 AI Provider", "Configure AI Provider")),
                    )
                    .child(icon("app-arrow-right", 15., p.highlight)),
            )
            .on_click(cx.listener(|chat, _, w, cx| chat.configure(w, cx)));
        let cards = div()
            .mt(unit(22.))
            .w_full()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .child(principle(
                "app-shield",
                tr(zh, "上下文始终由你授权", "You control the context"),
                tr(
                    zh,
                    "默认不读取、不上传终端内容。",
                    "Terminal contents stay private by default.",
                ),
            ))
            .child(principle(
                "material-terminal",
                tr(zh, "执行权限由模式决定", "Execution permissions"),
                tr(
                    zh,
                    "纯对话模式不会执行终端命令。",
                    "Chat mode cannot run terminal commands.",
                ),
            ));
        let content = div()
            .w_full()
            .max_w(unit(300.))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .size(unit(48.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(unit(16.))
                    .border_1()
                    .border_color(p.border.blend(p.outline.opacity(0.38)))
                    .bg(p.accent_muted)
                    .child(icon("material-auto_awesome", 22., p.highlight)),
            )
            .child(
                div()
                    .mt(unit(16.))
                    .text_size(crate::ui::text(10.))
                    .line_height(crate::ui::text(14.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.highlight)
                    .child(tr(zh, "开始使用", "Get started")),
            )
            .child(
                div()
                    .mt(unit(7.))
                    .text_center()
                    .text_size(crate::ui::text(17.))
                    .line_height(crate::ui::text(21.25))
                    .font_weight(FontWeight::BOLD)
                    .child(tr(zh, "还没有配置 AI 服务", "No AI provider configured")),
            )
            .child(
                div()
                    .mt(unit(9.))
                    .mb(unit(18.))
                    .text_center()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(19.2))
                    .child(tr(
                        zh,
                        "添加你自己的 API Provider 后，再决定是否让 AI 协助处理当前会话。",
                        "Add an API provider, then decide whether AI can help with this session.",
                    )),
            )
            .child(configure)
            .child(cards);
        div()
            .w_full()
            .min_h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(unit(18.))
            .py(unit(24.))
            .child(content)
    }

    pub(super) fn compose(&self, p: Palette, available: bool, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let can_chat = self.provider.is_some();
        let busy = self.pending.is_some();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .mx(unit(12.))
            .my(unit(10.))
            .pt(unit(9.))
            .pb(unit(10.))
            .px(unit(10.))
            .bg(if can_chat { p.hover } else { p.panel })
            .border_1()
            .border_color(if can_chat { p.border } else { p.border_default })
            .rounded(unit(12.))
            .when(can_chat, |d| d.child(self.context_switch(p, available, cx)))
            .child(
                div()
                    .capture_key_down(cx.listener(|chat, event: &KeyDownEvent, w, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "return")
                            && !event.keystroke.modifiers.shift
                            && !event.prefer_character_input
                            && !chat.draft.read(cx).is_composing()
                        {
                            cx.stop_propagation();
                            w.prevent_default();
                            if !event.is_held {
                                chat.send(w, cx);
                            }
                        }
                    }))
                    .child(
                        Textarea::new(&self.draft)
                            .accessibility_id("chat-draft")
                            .appearance(false)
                            .h(unit(56.))
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(18.6))
                            .aria_label(tr(zh, "消息", "Message"))
                            .disabled(busy || self.provider.is_none() || self.rename.is_some()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(unit(8.))
                    .child(self.model_controls(p, cx))
                    .child(if busy {
                        tool(
                            p,
                            "stop-message",
                            tr(zh, "停止生成", "Stop generating"),
                            "app-stop",
                        )
                        .on_click(cx.listener(|chat, _, _, cx| chat.stop(cx)))
                    } else {
                        tool(p, "send-message", tr(zh, "发送", "Send"), "app-arrow-up")
                            .disabled(
                                !can_chat
                                    || !self.mode_ready
                                    || (self.attach && !available)
                                    || self.rename.is_some()
                                    || self.draft.read(cx).value().trim().is_empty(),
                            )
                            .on_click(cx.listener(|chat, _, w, cx| chat.send(w, cx)))
                    }),
            )
    }
}
