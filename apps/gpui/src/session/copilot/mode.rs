//! The Rust mode registry is window-scoped. A stored preference never authorizes execution.
use super::{Chat, api, tr};
use crate::{
    Palette,
    ui::{select::select, toggle::Toggle, unit},
};
use fileterm_lib::services::ai::{
    AiCopilotMode as Mode, AiCopilotModeState, SetAiContextAttachInput, SetAiCopilotModeInput,
    SetAiDangerousCommandRestrictionsInput,
};
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use serde_json::json;

const MODE: &str = "ai-copilot.last-mode.v1";

#[cfg(not(test))]
pub(super) fn window_label() -> String {
    "main".into()
}

#[cfg(test)]
pub(super) fn window_label() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("isolated-copilot-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn allowed(mode: Mode) -> bool {
    matches!(mode, Mode::PureConversation | Mode::SemiAutomatic)
}

impl Chat {
    pub(super) fn restore_mode(&mut self) {
        let stored = api::app_get_ui_state_item(self.app.clone(), MODE.into())
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(json!(v)).ok())
            .filter(|m| allowed(*m));
        let result =
            api::app_get_ai_copilot_mode_state(self.window_label.clone()).and_then(|current| {
                let mode = stored.unwrap_or_else(|| {
                    if allowed(current.mode) {
                        current.mode
                    } else {
                        Mode::PureConversation
                    }
                });
                if mode == current.mode {
                    Ok(current)
                } else {
                    api::app_set_ai_copilot_mode(
                        self.window_label.clone(),
                        SetAiCopilotModeInput {
                            mode,
                            confirmed: false,
                        },
                    )
                }
            });
        self.accept_mode(result.ok());
    }

    fn accept_mode(&mut self, state: Option<AiCopilotModeState>) -> bool {
        let Some(state) = state.filter(|s| {
            allowed(s.mode) && (s.mode == Mode::PureConversation || s.attach_terminal_context)
        }) else {
            self.error = Some(
                tr(
                    self.zh,
                    "模式不可用，请重新选择。",
                    "Mode unavailable. Select a mode again.",
                )
                .into(),
            );
            self.mode_ready = false;
            return false;
        };
        self.mode_ready = true;
        self.mode = state.mode;
        self.attach = state.attach_terminal_context;
        self.restricted = state
            .auto_mode_guardrails
            .dangerous_command_restrictions_enabled;
        true
    }

    pub(super) fn mode_current(&self) -> bool {
        self.mode_ready
            && allowed(self.mode)
            && api::app_get_ai_copilot_mode_state(self.window_label.clone()).is_ok_and(|state| {
                state.mode == self.mode
                    && state.attach_terminal_context == self.attach
                    && state
                        .auto_mode_guardrails
                        .dangerous_command_restrictions_enabled
                        == self.restricted
            })
    }

    pub(super) fn choose_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if !allowed(mode) || self.pending.is_some() || !self.live(cx) {
            return;
        }
        let result = api::app_set_ai_copilot_mode(
            self.window_label.clone(),
            SetAiCopilotModeInput {
                mode,
                confirmed: false,
            },
        );
        if self.accept_mode(result.ok()) {
            self.generation += 1;
            if api::app_set_ui_state_item(
                self.app.clone(),
                MODE.into(),
                json!(mode).as_str().unwrap_or_default().to_owned(),
            )
            .is_err()
            {
                self.error = Some(
                    tr(
                        self.zh,
                        "本次模式已生效，未能保存偏好。",
                        "Mode changed but preference could not be saved.",
                    )
                    .into(),
                );
            }
        }
        cx.notify();
    }

    pub(super) fn change_attach(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_some()
            || self.mode != Mode::PureConversation
            || !self.live(cx)
            || (!self.attach && self.target(cx).is_none())
        {
            return;
        }
        let state = api::app_set_ai_context_attach(
            self.window_label.clone(),
            SetAiContextAttachInput {
                attach_terminal_context: !self.attach,
            },
        );
        self.accept_mode(state.ok());
        self.generation += 1;
        cx.notify();
    }

    fn apply_guard(&mut self, generation: u64, enabled: bool, cx: &mut Context<Self>) {
        if self.generation != generation
            || self.pending.is_some()
            || !self.live(cx)
            || self.mode != Mode::SemiAutomatic
            || self.restricted == enabled
            || !self.mode_current()
        {
            return;
        }
        let state = api::app_set_ai_dangerous_command_restrictions(
            self.window_label.clone(),
            SetAiDangerousCommandRestrictionsInput { enabled },
        );
        self.accept_mode(state.ok());
        self.generation += 1;
        cx.notify();
    }

    fn change_guard(&mut self, enabled: bool, w: &mut Window, cx: &mut Context<Self>) {
        let generation = self.generation;
        if enabled {
            self.apply_guard(generation, true, cx);
            return;
        }
        if self.pending.is_some()
            || !self.live(cx)
            || self.mode != Mode::SemiAutomatic
            || !self.restricted
        {
            return;
        }
        let view = cx.weak_entity();
        let zh = self.zh;
        w.open_alert_dialog(cx,move|dialog,_,cx|{
            let view=view.clone();
            crate::ui::confirm::action(dialog,cx,tr(zh,"关闭危险命令限制？","Disable dangerous command restrictions?"),
                Some(tr(zh,"风险命令可能进入审批队列。每条命令仍须你明确批准。","Risky commands may reach review. Each command still requires your explicit approval.")))
                .ok_text(tr(zh,"关闭限制","Disable restrictions")).cancel_text(tr(zh,"取消","Cancel")).ok_variant(ButtonVariant::Danger)
                .on_ok(move|_,_,cx|{let _=view.update(cx,|chat,cx| chat.apply_guard(generation,false,cx));true})
        });
    }

    pub(super) fn mode_picker(
        &self,
        p: Palette,
        cx: &Context<Self>,
    ) -> crate::ui::select::Dropdown {
        let zh = self.zh;
        let ticket = self.generation;
        select(
            "chat-mode",
            json!(self.mode),
            vec![
                (json!(Mode::PureConversation), tr(zh, "对话", "Chat").into()),
                (
                    json!(Mode::SemiAutomatic),
                    tr(zh, "协作", "Collaborate").into(),
                ),
                (
                    json!(Mode::FullyAutomatic),
                    tr(
                        zh,
                        "全自动不可用 · 须逐条审批",
                        "Full auto unavailable · review required",
                    )
                    .into(),
                ),
            ],
            p,
            cx,
            move |chat, v, _, cx| {
                if ticket == chat.generation
                    && chat.history.is_none()
                    && let Ok(mode) = serde_json::from_value(v)
                {
                    chat.choose_mode(mode, cx)
                }
            },
        )
        .unavailable(vec![json!(Mode::FullyAutomatic)])
        .inline_value(
            84,
            Some(match self.mode {
                Mode::PureConversation => "app-message",
                Mode::SemiAutomatic => "app-shield",
                Mode::FullyAutomatic => "app-flash",
            }),
            self.pending.is_some(),
        )
    }

    pub(super) fn guard_dock(&self, p: Palette, cx: &Context<Self>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let label = tr(zh, "限制危险命令", "Restrict dangerous commands");
        let view = cx.weak_entity();
        let ticket = self.generation;
        let disabled = self.pending.is_some() || !self.mode_ready;
        let state = if self.restricted {
            tr(zh, "已开启", "On")
        } else {
            tr(zh, "已关闭", "Off")
        };
        let hint = if self.restricted {
            tr(zh, "限制破坏性操作", "Block destructive actions")
        } else {
            tr(zh, "风险命令仍须逐条审批", "Review every command")
        };
        div()
            .id("chat-guard-dock")
            .test_support()
            .flex()
            .flex_none()
            .h(unit(24.))
            .min_w_0()
            .items_center()
            .px(unit(8.))
            .gap(unit(6.))
            .border_t_1()
            .border_color(p.border)
            .bg(p.bg)
            .when(self.mode == Mode::SemiAutomatic, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.muted)
                        .text_size(crate::ui::text(9.))
                        .child(hint),
                )
                .child(
                    div()
                        .text_color(if self.restricted { p.text } else { p.warning })
                        .text_size(crate::ui::text(10.))
                        .child(format!("{label} · {state}")),
                )
                .child(
                    Toggle {
                        id: "chat-guard".into(),
                        label: format!("{label} · {state}").into(),
                        checked: self.restricted,
                        disabled,
                        p,
                    }
                    .on_change(move |enabled, w, cx| {
                        let _ = view.update(cx, |chat, cx| {
                            if chat.generation == ticket && chat.history.is_none() && !disabled {
                                chat.change_guard(enabled, w, cx)
                            }
                        });
                    }),
                )
            })
    }
}
