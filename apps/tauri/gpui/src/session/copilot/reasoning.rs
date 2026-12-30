use fileterm_lib::services::ai::{
    AiModelReasoningMode, AiProviderSummary,
    AiReasoningEffort::{self as Effort, *},
};

use crate::settings::providers::capabilities::{manual, template};

pub(super) fn options(provider: &AiProviderSummary, model: &str) -> Vec<Effort> {
    let manual = manual(&provider.name, &provider.base_url);
    let normalized = model.trim().to_lowercase();
    let explicit = provider.model_capabilities.get(model).or_else(|| {
        provider
            .model_capabilities
            .iter()
            .find(|(k, _)| k.trim().to_lowercase() == normalized)
            .map(|(_, v)| v)
    });
    let choices = if normalized.is_empty() {
        &[][..]
    } else if let Some(c) = explicit {
        match c.reasoning.mode {
            AiModelReasoningMode::None => &[][..],
            AiModelReasoningMode::Toggle if c.reasoning.efforts.is_empty() => &[None, Low],
            _ => c.reasoning.efforts.as_slice(),
        }
    } else {
        template(
            &provider.kind,
            &format!("{} {}", provider.base_url, provider.name).to_lowercase(),
            &normalized,
        )
    };
    manual
        .then_some(Auto)
        .into_iter()
        .chain(choices.iter().copied().filter(|e| *e != Auto))
        .collect()
}

#[test]
fn model_families_respect_provider_and_suffix() {
    use fileterm_lib::services::ai::AiProviderKind::*;
    assert_eq!(
        template(&OpenaiResponses, "", "vendor/gpt-5.6-pro"),
        [Medium, High, Xhigh]
    );
    assert_eq!(
        template(&OpenaiCompatibleChat, "siliconflow", "qwen/qwen3-32b"),
        [Low, Medium, High, Max]
    );
    assert_eq!(
        template(&OpenaiCompatibleChat, "moonshot", "kimi-k2.6"),
        [None, Low]
    );
    assert!(template(&OpenaiResponses, "", "gpt-60").is_empty());
}
