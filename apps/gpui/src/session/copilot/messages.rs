use super::{Chat, icon, tr};
use crate::Palette;
use crate::ui::unit;
use fileterm_lib::services::{ai::AiMessageRole, external_links::validate_url};
use gpui_kit::{
    component::{
        Sizable, WindowExt,
        button::{Button, ButtonVariant, ButtonVariants},
        text::{TextView, TextViewStyle},
    },
    prelude::*,
    *,
};

#[derive(IntoElement)]
pub(super) struct CopyButton {
    id: &'static str,
    value: SharedString,
    title: &'static str,
    p: Palette,
    zh: bool,
}

pub(super) fn copy_button(
    id: &'static str,
    value: SharedString,
    title: &'static str,
    p: Palette,
    zh: bool,
) -> CopyButton {
    CopyButton {
        id,
        value,
        title,
        p,
        zh,
    }
}

impl RenderOnce for CopyButton {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            value,
            title,
            p,
            zh,
        } = self;
        let state = w.use_keyed_state(format!("{id}-feedback"), cx, |_, _| None::<Task<()>>);
        let copied = state.read(cx).is_some();
        let title = if copied {
            tr(zh, "已复制", "Copied")
        } else {
            title
        };
        let symbol = if copied { "app-check" } else { "app-copy" };
        p.icon_button(id)
            .ghost()
            .small()
            .size(unit(22.))
            .p_0()
            .map(crate::ui::button_tip(title))
            .child(icon(symbol, 12., if copied { p.success } else { p.muted }))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                state.update(cx, |reset, cx| {
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1400));
                    *reset = Some(cx.spawn(async move |state, cx| {
                        timer.await;
                        let _ = state.update(cx, |reset, cx| {
                            *reset = None;
                            cx.notify();
                        });
                    }));
                    cx.notify();
                });
            })
    }
}

fn message(
    id: &str,
    user: bool,
    content: &str,
    p: Palette,
    zh: bool,
    delete: Option<Button>,
) -> impl IntoElement + use<> {
    let role = if user { tr(zh, "你", "You") } else { "AI" };
    let text: SharedString = content.to_owned().into();
    let mut bubble = div()
        .min_w_0()
        .w_full()
        .px(unit(10.))
        .py(unit(9.))
        .border_1()
        .rounded(unit(10.))
        .whitespace_normal()
        .text_size(crate::ui::text(12.))
        .line_height(crate::ui::text(18.6));
    bubble = if user {
        bubble
            .rounded_br(unit(3.))
            .bg(p.accent_muted)
            .border_color(p.message_border())
            .text_color(p.text)
            .child(gpui_kit::base::SelectableText::new(
                "user-content",
                text.clone(),
            ))
    } else {
        let mut code = StyleRefinement::default()
            .bg(p.terminal_surface)
            .border_color(p.border_strong)
            .rounded(unit(7.))
            .p(unit(10.))
            .pr(unit(36.))
            .text_size(crate::ui::text(10.))
            .line_height(crate::ui::text(14.5))
            .text_color(p.text)
            .max_h(unit(168.));
        code.overflow.y = Some(Overflow::Scroll);
        let markdown = TextView::markdown("answer", text.clone())
            .style(
                TextViewStyle::default()
                    .paragraph_gap(rems(0.5))
                    .code_block(code),
            )
            .selectable(true)
            .scrollable(false)
            .stream_fade(false)
            // Document content must never cause an implicit network or file read.
            .image_source(|_| ImageSource::Custom(std::sync::Arc::new(|_, _| None)))
            .link(|link, _| validate_url(&link.url).ok().map(|_| link.clone()))
            .on_link_click(|href, _, _, cx| {
                if let Ok(url) = validate_url(href) {
                    cx.open_url(url.as_str());
                }
            })
            .code_block_actions(move |block, _, _| {
                copy_button(
                    "copy-code",
                    block.code(),
                    tr(zh, "复制代码", "Copy code"),
                    p,
                    zh,
                )
            });
        bubble
            .rounded_bl(unit(3.))
            .bg(p.section)
            .border_color(p.border)
            .text_color(p.muted)
            .child(markdown)
    };
    div()
        .id(SharedString::from(format!("message-{id}")))
        .flex()
        .flex_col()
        .gap(unit(4.))
        .min_w_0()
        .max_w(relative(0.92))
        .when(user, |d| d.self_end().items_end())
        .when(!user, |d| d.self_start().items_start())
        .child(
            div()
                .text_color(p.faint)
                .text_size(crate::ui::text(9.))
                .line_height(crate::ui::text(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(role),
        )
        .child(bubble)
        .child(
            div()
                .flex()
                .gap(unit(3.))
                .child(copy_button(
                    "copy-message",
                    text,
                    tr(zh, "复制消息", "Copy message"),
                    p,
                    zh,
                ))
                .children(delete),
        )
}

impl Chat {
    fn confirm_message(&self, id: String, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(conversation) = self.conversation.as_ref().map(|c| c.id.clone()) else {
            return;
        };
        let view = cx.weak_entity();
        let generation = self.generation;
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let conversation = conversation.clone();
            let id = id.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "删除消息", "Delete message"),
                Some(tr(
                    zh,
                    "删除这条消息？此操作无法撤销。",
                    "Delete this message? This cannot be undone.",
                )),
            )
            .ok_text(tr(zh, "删除", "Delete"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                let _ = view.update(cx, |chat, cx| {
                    if chat.pending.is_some()
                        || !chat.live(cx)
                        || chat.generation != generation
                        || !chat.conversation.as_ref().is_some_and(|c| {
                            c.id == conversation && c.messages.iter().any(|m| m.id == id)
                        })
                    {
                        return;
                    }
                    let input = fileterm_lib::services::ai::DeleteAiMessageInput {
                        conversation_id: conversation.clone(),
                        message_id: id.clone(),
                    };
                    match super::api::app_delete_ai_message(chat.app.clone(), input) {
                        Ok(c) => {
                            chat.generation += 1;
                            chat.conversation = Some(c);
                            chat.error = None;
                        }
                        Err(e) => chat.error = Some(e.to_string()),
                    }
                    cx.notify();
                });
                true
            })
        });
    }
    pub(super) fn messages(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let mut list = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(unit(10.))
            .py(unit(16.))
            .px(unit(14.));
        let items = self
            .conversation
            .as_ref()
            .map_or(&[][..], |c| c.messages.as_slice());
        if items.is_empty() && self.pending.is_none() {
            let hint = if self.attach {
                tr(
                    zh,
                    "发送前先检查终端预览，只在确认后附加本次上下文。",
                    "Review the terminal preview before sending. Only your confirmation attaches it to this turn.",
                )
            } else {
                tr(
                    zh,
                    "这一轮只会发送你输入的文字和本地对话历史，不会读取终端、主机、路径或文件。",
                    "This turn sends only the text you enter and local chat history. It does not read terminal, host, path, or file data.",
                )
            };
            return list
                .items_center()
                .text_center()
                .text_color(p.muted)
                .child(icon("material-forum", 24., p.faint))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(tr(zh, "开始一段安全对话", "Start a safe conversation")),
                )
                .child(
                    div()
                        .text_size(crate::ui::text(12.))
                        .whitespace_normal()
                        .child(hint),
                );
        }
        for item in items {
            if let Some(context) = &item.context {
                let redactions = context
                    .redactions
                    .iter()
                    .fold(0usize, |total, r| total.saturating_add(r.count));
                list = list.child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.muted)
                        .child(format!(
                            "{} · {} · {} {}{}",
                            tr(zh, "已附加终端上下文", "Terminal context attached"),
                            context.target.display_host,
                            redactions,
                            tr(zh, "处已脱敏", "redactions"),
                            if context.truncated {
                                tr(zh, " · 已截断", " · truncated")
                            } else {
                                ""
                            }
                        )),
                );
            }
            list = list.child(message(
                &item.id,
                item.role == AiMessageRole::User,
                &item.content,
                p,
                zh,
                self.pending.is_none().then(|| {
                    let id = item.id.clone();
                    let label = tr(zh, "删除消息", "Delete message");
                    p.icon_button("delete-message")
                        .ghost()
                        .small()
                        .size(unit(22.))
                        .p_0()
                        .map(crate::ui::button_tip(label))
                        .child(icon("material-delete", 12., p.muted))
                        .on_click(cx.listener(move |chat, _, w, cx| {
                            chat.confirm_message(id.clone(), zh, w, cx)
                        }))
                }),
            ));
            for activity in &item.tool_activities {
                list = list.child(super::activity::card(&item.id, activity, p, zh, None));
            }
        }
        if let Some(turn) = &self.pending {
            if !turn.message.is_empty() && !turn.in_preview() {
                list = list.child(message("pending", true, &turn.message, p, zh, None));
            }
            for part in &turn.transcript.segments {
                if !part.text.is_empty() {
                    list = list.child(message(&part.id, false, &part.text, p, zh, None));
                }
                for activity in &part.activities {
                    let review = self.approval_controls(activity, p, cx);
                    list = list.child(super::activity::card(&part.id, activity, p, zh, review));
                }
            }
            let hint = match turn.phase {
                super::request::Phase::Reading => {
                    tr(zh, "正在读取终端预览…", "Preparing terminal preview…")
                }
                super::request::Phase::Review(_) => {
                    tr(zh, "等待核对上下文", "Waiting for context review")
                }
                _ => tr(zh, "正在组织建议…", "Preparing a suggestion…"),
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .text_color(p.muted)
                    .when(!turn.in_preview(), |row| {
                        let dots = icon("material-more_horiz", 17., p.highlight);
                        let row = row.text_size(crate::ui::text(11.));
                        if cx.reduce_motion() {
                            row.child(dots)
                        } else {
                            row.child(dots.with_animation(
                                "copilot-streaming",
                                Animation::new(std::time::Duration::from_millis(2200)).repeat(),
                                |dots, t| {
                                    let phase = 1. - (2. * t - 1.).abs();
                                    dots.opacity(0.45 + 0.55 * crate::motion::ease_in_out(phase))
                                },
                            ))
                        }
                    })
                    .child(hint),
            );
        }
        if self.report.stopped {
            list = list.child(div().text_color(p.muted).child(tr(
                zh,
                "已停止生成",
                "Generation stopped",
            )));
        }
        if self.report.finish.as_deref() == Some("length") {
            list = list.child(div().text_color(p.warning).child(tr(
                zh,
                "已达回答长度上限。",
                "Response length limit reached.",
            )));
        }
        list
    }

    pub(super) fn usage_bar(&self, p: Palette) -> Option<Div> {
        if self.history.is_some() || self.report.input.is_none() && self.report.output.is_none() {
            return None;
        }
        let tokens = |v: Option<u64>| v.map_or_else(|| "—".into(), |x| x.to_string());
        let label = tr(
            self.zh,
            "Token 用量（输入 / 输出）",
            "Token usage (input / output)",
        );
        Some(
            div()
                .flex_none()
                .px(unit(14.))
                .py(unit(7.))
                .bg(p.section)
                .text_size(crate::ui::text(9.))
                .text_color(p.muted)
                .child(format!(
                    "{label}  {} / {}",
                    tokens(self.report.input),
                    tokens(self.report.output)
                )),
        )
    }
}
