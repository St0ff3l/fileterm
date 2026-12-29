use fileterm_lib::services::ai::{
    AiModelReasoningMode, AiProviderKind, AiProviderSummary,
    AiReasoningEffort::{self as Effort, *},
};

const PRESETS: &[(&str, &str)] = &[
    ("Anthropic", "https://api.anthropic.com/v1"),
    ("OpenAI Responses", "https://api.openai.com/v1"),
    ("DeepSeek", "https://api.deepseek.com"),
    ("Kimi (Moonshot)", "https://api.moonshot.ai/v1"),
    ("GLM (智谱)", "https://open.bigmodel.cn/api/paas/v4"),
    ("火山方舟 (Ark)", "https://ark.cn-beijing.volces.com/api/v3"),
    ("硅基流动 (SiliconFlow)", "https://api.siliconflow.cn/v1"),
];

pub(super) fn options(provider: &AiProviderSummary, model: &str) -> Vec<Effort> {
    let manual = !PRESETS.iter().any(|(name, url)| {
        provider.name.trim().eq_ignore_ascii_case(name) || provider.base_url.trim() == *url
    });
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

fn template(kind: &AiProviderKind, identity: &str, model: &str) -> &'static [Effort] {
    let is = |names: &[&str]| {
        names
            .iter()
            .any(|s| model == *s || model.strip_suffix(s).is_some_and(|v| v.ends_with('/')))
    };
    let family = |names: &[&str]| {
        names.iter().any(|s| {
            model
                .strip_prefix(s)
                .is_some_and(|v| v.is_empty() || v.starts_with(['-', '/']))
        })
    };
    let named = |names: &[&str]| names.iter().any(|s| identity.contains(s));
    if *kind == AiProviderKind::AnthropicMessages {
        return if family(&[
            "claude-fable-5",
            "claude-opus-5",
            "claude-sonnet-5",
            "claude-haiku-5-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ]) {
            &[Low, Medium, High, Xhigh, Max]
        } else {
            &[]
        };
    }
    if *kind == AiProviderKind::OpenaiCompatibleChat {
        if named(&["siliconflow"]) {
            return if family(&["qwen/qwen3"])
                || is(&[
                    "deepseek-ai/deepseek-v3.2",
                    "deepseek-ai/deepseek-v3.1-terminus",
                    "deepseek-ai/deepseek-r1",
                    "moonshotai/kimi-k2.6",
                    "zai-org/glm-5.1",
                    "zai-org/glm-5",
                    "zai-org/glm-4.7",
                    "minimaxai/minimax-m2.5",
                ]) {
                &[Low, Medium, High, Max]
            } else {
                &[]
            };
        }
        if named(&["volces", "火山", "volcengine"]) {
            return if family(&["doubao-seed-2-0", "doubao-seed-2-1"]) {
                &[Minimal, Low, Medium, High]
            } else {
                &[]
            };
        }
        let glm = named(&["bigmodel", "智谱", "zhipu"]);
        let kimi = named(&["moonshot", "kimi"]);
        let deep = named(&["deepseek"]);
        if glm || !(kimi || deep) {
            if is(&["glm-5.2"]) {
                return &[None, Minimal, Low, Medium, High, Xhigh, Max];
            }
            if glm {
                return if is(&[
                    "glm-5.1",
                    "glm-5-turbo",
                    "glm-5",
                    "glm-5v-turbo",
                    "glm-4.7",
                    "glm-4.6",
                    "glm-4.6v",
                    "glm-4.5",
                    "glm-4.5v",
                ]) {
                    &[None, Low]
                } else {
                    &[]
                };
            }
        }
        if !kimi && family(&["deepseek-flash", "deepseek-v4-flash", "deepseek-v4-pro"]) {
            return &[None, Low, High, Max];
        }
        if kimi || !deep {
            if is(&["kimi-k3"]) || family(&["kimi-k3.1-pro"]) {
                return &[Low, High, Max];
            }
            if kimi && is(&["kimi-k2.6"]) {
                return &[None, Low];
            }
        }
        if deep || kimi {
            return &[];
        }
    }
    if is(&["gpt-5.6-pro", "gpt-5.5-pro", "gpt-5.4-pro"]) {
        return &[Medium, High, Xhigh];
    }
    if family(&["gpt-5.6", "gpt-6"]) {
        return &[None, Low, Medium, High, Xhigh, Max];
    }
    if family(&["gpt-5.5", "gpt-5.4", "gpt-5.3-codex", "gpt-5.2"]) {
        return &[None, Low, Medium, High, Xhigh];
    }
    if is(&["o3"]) {
        return &[Low, Medium, High];
    }
    &[]
}

#[test]
fn model_families_respect_provider_and_suffix() {
    use AiProviderKind::*;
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
