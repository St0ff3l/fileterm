use super::{Chat, api, icon, tr};
use crate::Palette;
use crate::ui::PanelButton as _;
use crate::ui::unit;
use gpui_kit::{
    component::{
        Disableable, Sizable, WindowExt,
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
        if self.pending.is_some() || !self.live(cx) {
            return;
        }
        self.generation += 1;
        self.cancel_title();
        self.conversation = None;
        self.history = None;
        self.rename = None;
        self.error = None;
        self.report = Default::default();
        self.scroll.scroll_to_bottom();
        self.draft.update(cx, |s, cx| s.set_value("", w, cx));
        self.refresh_providers(None);
        cx.notify();
    }
    pub(super) fn toggle_history(&mut self, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.live(cx) {
            return;
        }
        self.error = None;
        self.generation += 1;
        if self.history.take().is_none() {
            self.query = cx.new(|cx| {
                gpui_kit::component::input::InputState::new(w, cx).placeholder(tr(
                    zh,
                    "按标题筛选历史",
                    "Filter history by title",
                ))
            });
            cx.observe(&self.query, |_, _, cx| cx.notify()).detach();
            self.rename = None;
            match api::app_list_ai_conversations(self.app.clone()) {
                Ok(mut items) => {
                    sort(&mut items);
                    self.history = Some(items);
                    self.query.update(cx, |s, cx| s.focus(w, cx));
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        cx.notify();
    }
    fn load_history(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.live(cx) {
            return;
        }
        if !self
            .history
            .as_ref()
            .is_some_and(|items| items.iter().any(|c| c.id == id))
        {
            return;
        }
        match api::app_get_ai_conversation(self.app.clone(), id) {
            Ok(conversation) => {
                self.error = None;
                self.generation += 1;
                self.rename = None;
                self.refresh_providers(Some(&conversation.provider_id));
                self.cancel_title();
                self.conversation = Some(conversation);
                self.history = None;
                self.report = Default::default();
                self.scroll.scroll_to_bottom();
                self.draft.update(cx, |s, cx| s.set_value("", w, cx));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }
    fn confirm_delete(&self, id: String, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();
        let generation = self.generation;
        let list = self.history.is_some();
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
                    let still_present = if list {
                        chat.history
                            .as_ref()
                            .is_some_and(|items| items.iter().any(|c| c.id == id))
                    } else {
                        chat.history.is_none()
                            && chat.conversation.as_ref().is_some_and(|c| c.id == id)
                    };
                    if chat.pending.is_some()
                        || !chat.live(cx)
                        || chat.generation != generation
                        || !still_present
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
                                chat.generation += 1;
                                chat.rename = None;
                                chat.cancel_title();
                                chat.conversation = None;
                                chat.report = Default::default();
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
                .map(crate::ui::button_tip(delete))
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
                    .gap(unit(4.))
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .text_color(p.muted)
                            .child(tr(zh, "本地对话", "Local chats")),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(zh, "本地对话", "Local chats")),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .text_color(p.muted)
                            .child(tr(
                                zh,
                                "选择一段本地对话，或开始新的安全对话。",
                                "Choose a local conversation or start a new safe chat.",
                            )),
                    ),
            )
            .child(
                p.action_button("history-new-chat")
                    .ghost()
                    .small()
                    .h(unit(29.))
                    .px(unit(8.))
                    .gap(unit(4.))
                    .rounded(unit(6.))
                    .bg(p.accent_muted)
                    .border_1()
                    .border_color(p.message_border())
                    .accessibility_label(label)
                    .child(icon("material-add", 12., p.outline))
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .text_color(p.outline)
                            .child(label),
                    )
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
                    .small()
                    .h(unit(28.))
                    .text_size(crate::ui::text(11.))
                    .aria_label(tr(zh, "搜索本地对话", "Search local chats"))
                    .id("chat-search")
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
            .capture_key_down(cx.listener(move |chat, e: &KeyDownEvent, w, cx| {
                if e.prefer_character_input || e.is_held || chat.query.read(cx).is_composing() {
                    return;
                }
                if e.keystroke.key == "escape" {
                    if chat.query.read(cx).value().is_empty() {
                        chat.toggle_history(zh, w, cx)
                    } else {
                        chat.query.update(cx, |s, cx| s.set_value("", w, cx));
                        cx.notify()
                    }
                    cx.stop_propagation();
                } else if e.keystroke.key == "enter" && chat.query.focus_handle(cx).is_focused(w) {
                    let q = chat.query.read(cx).value().trim().to_lowercase();
                    if let Some(id) = chat
                        .history
                        .iter()
                        .flatten()
                        .find(|c| c.title.to_lowercase().contains(&q))
                        .map(|c| c.id.clone())
                    {
                        chat.load_history(id, w, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(div().flex_1().min_h_0().child(crate::scroll::pane(
                "chat-history-list".into(),
                list,
                p,
            )))
    }
}

fn sort(items: &mut [super::AiConversationSummary]) {
    items.sort_by(|a, b| {
        let key = |v: &str| v.parse::<u128>().unwrap_or_default();
        key(&b.updated_at)
            .cmp(&key(&a.updated_at))
            .then_with(|| a.id.cmp(&b.id))
    });
}

impl Chat {
    fn edit_title(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if !self.live(cx) || self.pending.is_some() || self.history.is_some() {
            return;
        }
        let Some(item) = self.conversation.as_ref().filter(|c| c.id == id) else {
            return;
        };
        let field = cx.new(|cx| {
            super::InputState::new(w, cx)
                .default_value(item.title.clone())
                .validate(|s, _| s.encode_utf16().count() <= 120)
        });
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        field.update(cx, |s, cx| s.focus(w, cx));
        self.rename = Some(field);
        self.error = None;
        cx.notify();
    }
    fn save_title(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.live(cx)
            || self.pending.is_some()
            || self.history.is_some()
            || !self.conversation.as_ref().is_some_and(|c| c.id == id)
        {
            return;
        }
        let Some(field) = &self.rename else { return };
        let title = field
            .read(cx)
            .value()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if title.is_empty() || title.encode_utf16().count() > 120 {
            self.error = Some(
                tr(
                    self.zh,
                    "标题需要 1 到 120 个字符。",
                    "Use 1 to 120 characters for the title.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let input = fileterm_lib::services::ai::RenameAiConversationInput {
            conversation_id: id.into(),
            title,
        };
        match api::app_rename_ai_conversation(self.app.clone(), input) {
            Ok(next) => {
                self.generation += 1;
                self.error = None;
                self.rename = None;
                self.conversation = Some(next);
            }
            Err(_) => {
                self.error = Some(
                    tr(
                        self.zh,
                        "重命名失败，可重试。",
                        "Could not rename the chat. Retry.",
                    )
                    .into(),
                )
            }
        }
        cx.notify();
    }

    pub(super) fn chat_meta(&self, p: Palette, zh: bool, w: &Window, cx: &Context<Self>) -> Div {
        let mut row = div()
            .flex()
            .items_center()
            .flex_none()
            .min_w_0()
            .gap(unit(8.))
            .px(unit(12.))
            .pt(unit(12.))
            .pb(unit(8.))
            .bg(p.section)
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border);
        let busy = self.pending.is_some();
        let label = tr(zh, "返回对话列表", "Back to local chats");
        let title = |name: String| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(2.))
                .child(
                    div()
                        .line_height(crate::ui::text(12.))
                        .text_size(crate::ui::text(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(tr(zh, "本地对话", "Local chat")),
                )
                .child(
                    div()
                        .text_size(crate::ui::text(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(crate::ui::text(16.25))
                        .truncate()
                        .child(name),
                )
        };
        row = row.child(
            p.icon_button("chat-history")
                .ghost()
                .size(unit(26.))
                .rounded(unit(6.))
                .bg(p.hover)
                .p_0()
                .disabled(busy)
                .map(crate::ui::button_tip(label))
                .child(icon("material-arrow_back", 16., p.muted))
                .on_click(cx.listener(move |chat, _, w, cx| chat.toggle_history(zh, w, cx))),
        );
        let Some(item) = &self.conversation else {
            return row.child(title(tr(zh, "新建对话", "New chat").into()));
        };
        let id = item.id.clone();
        if let Some(field) = &self.rename {
            let current = id.clone();
            let invalid = field.read(cx).value().trim().is_empty();
            row = row
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            crate::ui::form_input(field, p, w, cx)
                                .id("chat-title")
                                .aria_label(tr(zh, "对话标题", "Chat title")),
                        )
                        .capture_key_down(cx.listener(move |chat, e: &KeyDownEvent, _, cx| {
                            if e.prefer_character_input
                                || e.is_held
                                || chat
                                    .rename
                                    .as_ref()
                                    .is_none_or(|f| f.read(cx).is_composing())
                            {
                                return;
                            }
                            match e.keystroke.key.as_str() {
                                "enter" => chat.save_title(&current, cx),
                                "escape" => {
                                    chat.rename = None;
                                    chat.error = None;
                                    cx.notify()
                                }
                                _ => return,
                            }
                            cx.stop_propagation();
                        })),
                )
                .child(
                    p.action_button("save-chat-title")
                        .small()
                        .compact_label(tr(zh, "保存", "Save"))
                        .disabled(invalid || busy)
                        .on_click(cx.listener(move |chat, _, _, cx| chat.save_title(&id, cx))),
                )
                .child(
                    p.action_button("cancel-chat-title")
                        .small()
                        .compact_label(tr(zh, "取消", "Cancel"))
                        .on_click(cx.listener(|chat, _, _, cx| {
                            chat.rename = None;
                            chat.error = None;
                            cx.notify()
                        })),
                );
        } else {
            let key = id.clone();
            let button = |id: &'static str, glyph: &'static str, name: &'static str| {
                p.icon_button(id)
                    .ghost()
                    .size(unit(25.))
                    .rounded(unit(6.))
                    .bg(p.hover)
                    .p_0()
                    .disabled(busy)
                    .map(crate::ui::button_tip(name))
                    .child(icon(
                        glyph,
                        14.,
                        if id == "delete-current-chat" {
                            p.danger
                        } else {
                            p.muted
                        },
                    ))
            };
            row =
                row.child(title(item.title.clone()))
                    .child(
                        button("rename-chat", "app-edit", tr(zh, "重命名", "Rename")).on_click(
                            cx.listener(move |chat, _, w, cx| chat.edit_title(&key, w, cx)),
                        ),
                    )
                    .child(
                        button(
                            "delete-current-chat",
                            "material-delete",
                            tr(zh, "删除本地对话", "Delete local chat"),
                        )
                        .on_click(cx.listener(move |chat, _, w, cx| {
                            chat.confirm_delete(id.clone(), zh, w, cx)
                        })),
                    );
        }
        row
    }
}
