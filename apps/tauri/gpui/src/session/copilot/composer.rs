use super::{Chat, api, reasoning, tr};
use crate::ui::unit;
use crate::{Palette, ui::select::select};
use fileterm_lib::services::ai::AiReasoningEffort;
use gpui_kit::{Context, Div, div, prelude::*};
use serde_json::json;
pub(super) const EFFORT: &str = "ai-copilot.reasoning-effort.v1";

impl Chat {
    pub(super) fn reconcile_catalog(&mut self) {
        self.catalog_changed = false;
        let id = self.provider.as_ref().map(|v| v.id.clone());
        let selected = self.model.clone();
        self.refresh_providers(id.as_deref());
        if let Some(current) = &self.provider
            && Some(&current.id) == id.as_ref()
        {
            self.model = selected.filter(|m| current.models.contains(m) && m != &current.model);
        }
    }

    pub(super) fn refresh_providers(&mut self, requested: Option<&str>) {
        self.model = None;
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
        self.provider = requested
            .and_then(|id| self.providers.iter().find(|p| p.id == id))
            .or_else(|| self.providers.iter().find(|p| p.is_default))
            .or_else(|| self.providers.first())
            .cloned();
    }
    pub(super) fn selected_effort(&self) -> Option<AiReasoningEffort> {
        let provider = self.provider.as_ref()?;
        let model = self.model.as_deref().unwrap_or(&provider.model);
        (self.effort != AiReasoningEffort::Auto
            && reasoning::options(provider, model).contains(&self.effort))
        .then_some(self.effort)
    }
    pub(super) fn model_controls(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let Some(provider) = &self.provider else {
            return div();
        };
        let busy = self.pending.is_some();
        let divider = || {
            div()
                .flex_none()
                .w(unit(1.))
                .h(unit(16.))
                .mx(unit(1.))
                .bg(p.muted.opacity(0.7))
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
                    |chat, value, _, cx| {
                        if chat.pending.is_none()
                            && chat.live(cx)
                            && let Some(provider) = chat.providers.iter().find(|p| value == p.id)
                        {
                            chat.provider = Some(provider.clone());
                            chat.model = None;
                            cx.notify();
                        }
                    },
                )
                .compact(busy),
            )
            .child(divider())
            .child(
                select(
                    "chat-model",
                    json!(model),
                    models.iter().map(|m| (json!(m), m.clone())).collect(),
                    p,
                    cx,
                    |chat, value, _, cx| {
                        if chat.pending.is_none()
                            && chat.live(cx)
                            && let Some(provider) = &chat.provider
                            && let Some(name) = value.as_str()
                            && (name == provider.model || provider.models.iter().any(|m| m == name))
                        {
                            chat.model = (name != provider.model).then(|| name.to_owned());
                            cx.notify();
                        }
                    },
                )
                .compact(busy || models.len() <= 1),
            );
        let options = reasoning::options(provider, model);
        if let Some(first) = options.first() {
            let selected = if options.contains(&self.effort) {
                self.effort
            } else {
                *first
            };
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
                    |chat, value, _, cx| {
                        if chat.pending.is_some() || !chat.live(cx) {
                            return;
                        }
                        if let Ok(effort) = serde_json::from_value(value.clone())
                            && chat.provider.as_ref().is_some_and(|p| {
                                reasoning::options(p, chat.model.as_deref().unwrap_or(&p.model))
                                    .contains(&effort)
                            })
                        {
                            match api::app_set_ui_state_item(
                                chat.app.clone(),
                                EFFORT.into(),
                                value.as_str().unwrap_or_default().into(),
                            ) {
                                Ok(()) => chat.effort = effort,
                                Err(e) => chat.error = Some(e.to_string()),
                            }
                            cx.notify();
                        }
                    },
                )
                .compact(busy || options.len() == 1),
            );
        }
        row.child(divider()).child(
            div()
                .text_color(p.muted)
                .text_size(crate::ui::text(12.))
                .child(tr(zh, "对话", "Chat")),
        )
    }
}
