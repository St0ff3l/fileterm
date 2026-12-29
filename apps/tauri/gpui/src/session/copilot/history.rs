use super::{Chat, api, icon, tr};
use crate::Palette;
use crate::ui::unit;
use gpui_kit::{
    component::{
        Sizable, WindowExt,
        button::{ButtonVariant, ButtonVariants},
        input::Input,
    },
    prelude::*,
    *,
};

impl Chat {
    pub(super) fn new_conversation(
        &mut self,
        _: &ClickEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pending.is_some() {
            return;
        }
        self.conversation = None;
        self.history = None;
        self.setup = None;
        self.error = None;
        self.output.clear();
        self.draft.update(cx, |s, cx| s.set_value("", w, cx));
        self.refresh_providers(None);
        cx.notify();
    }
    pub(super) fn toggle_history(&mut self, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.error = None;
        if self.history.take().is_none() {
            self.query = cx.new(|cx| {
                gpui_kit::component::input::InputState::new(w, cx).placeholder(tr(
                    zh,
                    "按标题筛选历史",
                    "Filter history by title",
                ))
            });
            cx.observe(&self.query, |_, _, cx| cx.notify()).detach();
            self.setup = None;
            match api::app_list_ai_conversations(self.app.clone()) {
                Ok(items) => self.history = Some(items),
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        cx.notify();
    }
    fn load_history(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        match api::app_get_ai_conversation(self.app.clone(), id) {
            Ok(conversation) => {
                self.error = None;
                self.refresh_providers(Some(&conversation.provider_id));
                self.conversation = Some(conversation);
                self.history = None;
                self.output.clear();
                self.draft.update(cx, |s, cx| s.set_value("", w, cx));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }
    fn confirm_delete(&self, id: String, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let id = id.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "删除本地对话", "Delete local chat"),
                Some(tr(
                    zh,
                    "删除这段本地对话？此操作无法撤销。",
                    "Delete this local chat? This cannot be undone.",
                )),
            )
            .ok_text(tr(zh, "删除", "Delete"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                let _ = view.update(cx, |chat, cx| {
                    if chat.pending.is_some()
                        || !chat
                            .history
                            .as_ref()
                            .is_some_and(|items| items.iter().any(|c| c.id == id))
                    {
                        return;
                    }
                    match api::app_delete_ai_conversation(chat.app.clone(), id.clone()) {
                        Ok(()) => {
                            chat.error = None;
                            if let Some(items) = &mut chat.history {
                                items.retain(|c| c.id != id);
                            }
                            if chat.conversation.as_ref().is_some_and(|c| c.id == id) {
                                chat.conversation = None;
                                chat.refresh_providers(None);
                            }
                        }
                        Err(e) => chat.error = Some(e.to_string()),
                    }
                    cx.notify();
                });
                true
            })
        });
    }
    pub(super) fn history_page(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let q = self.query.read(cx).value().trim().to_lowercase();
        let mut list = div().flex().flex_col().gap(unit(6.)).pr(unit(2.));
        let mut empty = true;
        for item in self
            .history
            .iter()
            .flatten()
            .filter(|i| i.title.to_lowercase().contains(&q))
        {
            empty = false;
            let id = item.id.clone();
            let remove = id.clone();
            let active = self.conversation.as_ref().is_some_and(|c| c.id == id);
            let n = item.message_count;
            let count = if n == 0 {
                tr(zh, "空对话", "Empty chat").to_string()
            } else if zh {
                format!("{n} 条消息")
            } else {
                format!("{n} messages")
            };
            let delete = tr(zh, "删除本地对话", "Delete local chat");
            let open = p
                .action_button(SharedString::from(format!("open-chat-{id}")))
                .ghost()
                .min_w_0()
                .flex_1()
                .h(unit(46.))
                .p_0()
                .gap(unit(7.))
                .rounded(unit(6.))
                .aria_selected(active)
                .accessibility_label(item.title.clone())
                .child(icon("material-forum", 19., p.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_start()
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(crate::ui::text(13.))
                                .child(item.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(crate::ui::text(11.))
                                .text_color(p.muted)
                                .child(count),
                        ),
                )
                .child(icon("material-chevron_right", 16., p.muted))
                .on_click(cx.listener(move |chat, _, w, cx| chat.load_history(id.clone(), w, cx)));
            let trash = p
                .icon_button(SharedString::from(format!("delete-chat-{remove}")))
                .ghost()
                .small()
                .size(unit(26.))
                .p_0()
                .tooltip(delete)
                .accessibility_label(delete)
                .child(icon("material-delete", 16., p.muted))
                .on_click(cx.listener(move |chat, _, w, cx| {
                    chat.confirm_delete(remove.clone(), zh, w, cx)
                }));
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .gap(unit(4.))
                    .pl(unit(8.))
                    .pr(unit(5.))
                    .min_h(unit(48.))
                    .border_1()
                    .border_color(if active { p.outline } else { p.border })
                    .rounded(unit(9.))
                    .bg(if active { p.active } else { p.section })
                    .child(open)
                    .child(trash),
            );
        }
        if empty {
            list = list.child(div().text_color(p.muted).child(tr(
                zh,
                "还没有符合条件的本地对话",
                "No local conversations match this search",
            )));
        }
        let label = tr(zh, "新建 AI 对话", "New AI chat");
        let heading = div()
            .flex()
            .gap(unit(10.))
            .pb(unit(12.))
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
                        zh,
                        "本地对话",
                        "Local chat",
                    )))
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .text_color(p.muted)
                            .child(tr(
                                zh,
                                "选择一段本地对话，或开始新的安全对话。",
                                "Choose a local conversation or start a new safe chat.",
                            )),
                    ),
            )
            .child(
                p.icon_button("history-new-chat")
                    .ghost()
                    .small()
                    .tooltip(label)
                    .accessibility_label(label)
                    .child(icon("material-add", 18., p.text))
                    .on_click(cx.listener(Self::new_conversation)),
            );
        let search = div()
            .flex()
            .items_center()
            .h(unit(30.))
            .flex_none()
            .gap(unit(6.))
            .px(unit(8.))
            .border_1()
            .border_color(p.border)
            .rounded(unit(7.))
            .bg(p.input)
            .child(icon("material-search", 16., p.muted))
            .child(
                Input::new(&self.query)
                    .appearance(false)
                    .with_size(unit(28.))
                    .aria_label(tr(zh, "搜索本地对话", "Search local chats"))
                    .accessibility_id("chat-search"),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p(unit(14.))
            .gap(unit(12.))
            .child(heading)
            .child(search)
            .child(div().flex_1().min_h_0().child(crate::scroll::pane(
                "chat-history-list".into(),
                list,
                p,
            )))
    }
}
