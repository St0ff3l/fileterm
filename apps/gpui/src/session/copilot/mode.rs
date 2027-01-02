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

fn restorable(mode: Mode) -> bool {
    matches!(mode, Mode::PureConversation | Mode::SemiAutomatic)
}

impl Chat {
    pub(super) fn restore_mode(&mut self) {
        let stored = api::app_get_ui_state_item(self.app.clone(), MODE.into())
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(json!(v)).ok())
            .filter(|m| restorable(*m));
        let result =
            api::app_get_ai_copilot_mode_state(self.window_label.clone()).and_then(|current| {
                let mode = stored.unwrap_or(current.mode);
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
        let Some(state) =
            state.filter(|s| s.mode == Mode::PureConversation || s.attach_terminal_context)
        else {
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

    pub(super) fn refresh_after_tool(&mut self, cx: &mut Context<Self>) -> bool {
        let Ok(state) = api::app_get_ai_copilot_mode_state(self.window_label.clone()) else {
            return true;
        };
        let changed = state.mode != self.mode || state.attach_terminal_context != self.attach;
        if changed {
            // Never carry approvals from an older mode into a new context.
            self.abandon();
            self.reload_conversation();
            self.error = Some(
                tr(
                    self.zh,
                    "模式已变更，请核对后重新发送。",
                    "Mode changed. Check it and resend.",
                )
                .into(),
            );
        }
        self.accept_mode(Some(state));
        cx.notify();
        !changed
    }

    pub(super) fn mode_current(&self) -> bool {
        self.mode_ready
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
        if restorable(mode) {
            self.set_mode(mode, false, cx);
        }
    }

    fn confirm_autopilot(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some()
            || !self.live(cx)
            || !self.mode_current()
            || self.mode == Mode::FullyAutomatic
        {
            return;
        }
        let generation = self.generation;
        let view = cx.weak_entity();
        let zh = self.zh;
        let warning = if self.restricted {
            tr(
                zh,
                "托管模式允许工具调用在检查通过后不经逐次审批执行。当前 SSH 目标仍会校验，危险命令限制已开启。",
                "Checked tool calls can run without per-call approval. The SSH target is validated and dangerous-command restrictions are on.",
            )
        } else {
            tr(
                zh,
                "危险命令限制已关闭。托管模式下，通过检查的工具调用无需逐次审批即可在当前 SSH 目标执行。",
                "Dangerous-command restrictions are off. Checked tool calls can run on the current SSH target without per-call approval.",
            )
        };
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "启用托管模式？", "Enable Autopilot mode?"),
                Some(warning),
            )
            .ok_text(tr(zh, "我了解风险并启用", "I understand and enable"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                let _ = view.update(cx, |chat, cx| {
                    if chat.generation == generation
                        && chat.history.is_none()
                        && chat.mode_current()
                    {
                        chat.set_mode(Mode::FullyAutomatic, true, cx);
                    }
                });
                true
            })
        });
    }

    fn set_mode(&mut self, mode: Mode, confirmed: bool, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.live(cx) {
            return;
        }
        let result = api::app_set_ai_copilot_mode(
            self.window_label.clone(),
            SetAiCopilotModeInput { mode, confirmed },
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
            || self.mode == Mode::PureConversation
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
            || self.mode == Mode::PureConversation
            || !self.restricted
        {
            return;
        }
        let view = cx.weak_entity();
        let zh = self.zh;
        let auto = self.mode == Mode::FullyAutomatic;
        w.open_alert_dialog(cx,move|dialog,_,cx|{
            let view=view.clone();
            crate::ui::confirm::action(dialog,cx,tr(zh,"关闭危险命令限制？","Disable dangerous command restrictions?"),
                Some(if auto {tr(zh,"托管模式下危险命令可能无需逐次审批即执行。","Autopilot may execute dangerous commands without individual approval.")} else {tr(zh,"风险命令可能进入审批队列。每条命令仍须你明确批准。","Risky commands may reach review. Each command still requires your explicit approval.")}))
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
                    tr(zh, "托管", "Autopilot").into(),
                ),
            ],
            p,
            cx,
            move |chat, v, w, cx| {
                if ticket == chat.generation
                    && chat.history.is_none()
                    && let Ok(mode) = serde_json::from_value(v)
                {
                    if mode == Mode::FullyAutomatic {
                        chat.confirm_autopilot(w, cx)
                    } else {
                        chat.choose_mode(mode, cx)
                    }
                }
            },
        )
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
        } else if self.mode == Mode::FullyAutomatic {
            tr(
                zh,
                "托管模式 · 危险命令限制已关闭",
                "Autopilot · restrictions off",
            )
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
            .when(self.mode != Mode::PureConversation, |d| {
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
