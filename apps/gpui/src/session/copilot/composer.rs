use super::{Chat, api, reasoning};
use crate::tr;
use crate::ui::unit;
use crate::{Palette, ui::select::select};
use fileterm_lib::services::ai::AiReasoningEffort;
use gpui_kit::{Context, Div, Window, div, prelude::*};
use serde_json::json;
pub(super) const EFFORT: &str = "ai-copilot.reasoning-effort.v1";

impl Chat {
    pub(super) fn reconcile_catalog(&mut self) {
        self.catalog_changed = false;
        self.refresh_providers(None);
    }

    pub(super) fn refresh_providers(&mut self, requested: Option<&str>) {
        let previous = self.provider.take();
        let previous_model = self.model.take();
        self.providers = match api::app_list_ai_providers(self.app.clone()) {
            Ok(items) => items
                .into_iter()
                .filter(|p| p.enabled && p.usable)
                .collect(),
            Err(e) => {
                self.error = Some(e.to_string());
                Vec::new()
            }
        };
        // Loading a chat with an available provider explicitly selects that
        // provider's default model. Starting a blank chat keeps the user's choice.
        let requested = requested.and_then(|id| self.providers.iter().find(|p| p.id == id));
        let active = previous
            .as_ref()
            .and_then(|old| self.providers.iter().find(|p| p.id == old.id));
        self.provider = requested
            .or(active)
            .or_else(|| self.providers.iter().find(|p| p.is_default))
            .or_else(|| self.providers.first())
            .cloned();
        if requested.is_none()
            && let Some(current) = active
        {
            self.model =
                previous_model.filter(|m| current.models.contains(m) && m != &current.model);
        }
        self.reconcile_effort();
    }

    fn remember_effort(&mut self, effort: AiReasoningEffort) {
        self.effort = effort;
        let key = json!(effort);
        if api::app_set_ui_state_item(
            self.app.clone(),
            EFFORT.into(),
            key.as_str().unwrap_or("auto").into(),
        )
        .is_err()
        {
            self.error = Some(
                tr(
                    self.zh,
                    "推理选项已更改，但无法保存。",
                    "Reasoning changed but could not be saved.",
                )
                .into(),
            );
        }
    }

    fn visible_effort(&self) -> Option<AiReasoningEffort> {
        let p = self.provider.as_ref()?;
        let choices = reasoning::options(p, self.model.as_deref().unwrap_or(&p.model));
        choices
            .iter()
            .find(|e| **e == self.effort)
            .or(choices.first())
            .copied()
    }

    pub(super) fn reconcile_effort(&mut self) {
        if let Some(next) = self.visible_effort()
            && next != self.effort
        {
            self.remember_effort(next);
        }
    }

    pub(super) fn selected_effort(&self) -> Option<AiReasoningEffort> {
        self.visible_effort()
            .filter(|e| *e != AiReasoningEffort::Auto)
    }

    pub(super) fn model_controls(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let Some(provider) = &self.provider else {
            return div();
        };
        let busy = self.pending.is_some();
        let ticket = self.generation;
        let provider_id = provider.id.clone();
        let active_model = self.model.clone();
        let current = move |chat: &Chat, cx: &Context<Chat>| {
            !busy
                && chat.pending.is_none()
                && chat.history.is_none()
                && chat.generation == ticket
                && chat.live(cx)
                && chat.provider.as_ref().is_some_and(|p| p.id == provider_id)
                && chat.model == active_model
        };
        let provider_current = current.clone();
        let model_current = current.clone();
        let narrow = w.viewport_size().width <= unit(920.);
        let divider = || {
            div()
                .flex_none()
                .w(unit(1.))
                .h(unit(16.))
                .mx(unit(1.))
                .bg(p.faint.opacity(0.7))
        };
        let model = self.model.as_deref().unwrap_or(&provider.model);
        let models = if provider.models.is_empty() {
            std::slice::from_ref(&provider.model)
        } else {
            &provider.models
        };
        let mut row = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden()
            .child(
                select(
                    "chat-provider",
                    json!(provider.id),
                    self.providers
                        .iter()
                        .map(|p| (json!(p.id), p.name.clone()))
                        .collect(),
                    p,
                    cx,
                    move |chat, value, _, cx| {
                        if provider_current(chat, cx)
                            && let Some(provider) = chat.providers.iter().find(|p| value == p.id)
                        {
                            chat.provider = Some(provider.clone());
                            chat.model = None;
                            chat.reconcile_effort();
                            cx.notify();
                        }
                    },
                )
                .inline_value(if narrow { 72 } else { 104 }, None, busy),
            )
            .child(divider())
            .child(
                select(
                    "chat-model",
                    json!(model),
                    models.iter().map(|m| (json!(m), m.clone())).collect(),
                    p,
                    cx,
                    move |chat, value, _, cx| {
                        if model_current(chat, cx)
                            && let Some(provider) = &chat.provider
                            && let Some(name) = value.as_str()
                            && (name == provider.model || provider.models.iter().any(|m| m == name))
                        {
                            chat.model = (name != provider.model).then(|| name.to_owned());
                            chat.reconcile_effort();
                            cx.notify();
                        }
                    },
                )
                .inline_value(if narrow { 112 } else { 154 }, None, busy),
            );
        let options = reasoning::options(provider, model);
        if let Some(selected) = self.visible_effort() {
            row = row.child(divider()).child(
                select(
                    "chat-reasoning",
                    json!(selected),
                    options
                        .iter()
                        .map(|effort| {
                            let key = json!(effort);
                            let label = key.as_str().unwrap_or_default().to_string();
                            (key, label)
                        })
                        .collect(),
                    p,
                    cx,
                    move |chat, value, _, cx| {
                        if !current(chat, cx) {
                            return;
                        }
                        if let Ok(effort) = serde_json::from_value(value)
                            && chat.provider.as_ref().is_some_and(|p| {
                                reasoning::options(p, chat.model.as_deref().unwrap_or(&p.model))
                                    .contains(&effort)
                            })
                        {
                            chat.remember_effort(effort);
                            cx.notify();
                        }
                    },
                )
                .inline_value(
                    if narrow { 76 } else { 86 },
                    None,
                    busy || options.len() == 1,
                ),
            );
        }
        row.child(divider()).child(self.mode_picker(p, cx))
    }
}
