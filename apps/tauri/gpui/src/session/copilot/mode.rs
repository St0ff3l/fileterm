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

    pub(super) fn mode_controls(&self, p: Palette, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let busy = self.pending.is_some();
        let view = cx.weak_entity();
        let label = tr(zh, "限制危险命令", "Restrict dangerous commands");
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .justify_between()
            .gap(unit(6.))
            .child(
                select(
                    "chat-mode",
                    json!(self.mode),
                    vec![
                        (
                            json!(Mode::PureConversation),
                            tr(zh, "纯对话", "Chat only").into(),
                        ),
                        (
                            json!(Mode::SemiAutomatic),
                            tr(zh, "半自动 · 逐条审批", "Semi-auto · review each").into(),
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
                    |chat, v, _, cx| {
                        if let Ok(mode) = serde_json::from_value(v) {
                            chat.choose_mode(mode, cx)
                        }
                    },
                )
                .unavailable(vec![json!(Mode::FullyAutomatic)])
                .compact(busy),
            )
            .when(self.mode == Mode::SemiAutomatic, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(5.))
                        .text_color(if self.restricted { p.muted } else { p.warning })
                        .text_size(crate::ui::text(11.))
                        .child(label)
                        .child(
                            Toggle {
                                id: "chat-guard".into(),
                                label: label.into(),
                                checked: self.restricted,
                                disabled: busy,
                                p,
                            }
                            .on_change(move |enabled, w, cx| {
                                let _ =
                                    view.update(cx, |chat, cx| chat.change_guard(enabled, w, cx));
                            }),
                        ),
                )
            })
    }
}
