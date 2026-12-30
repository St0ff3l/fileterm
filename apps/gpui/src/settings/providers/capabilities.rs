//! Shared model-family rules from features/ai/ai-reasoning.ts. Explicit
//! per-model metadata takes priority over inferred preset capabilities.
use fileterm_lib::services::ai::{AiProviderKind, AiReasoningEffort as Effort};
use serde_json::{Value, json};
use std::sync::LazyLock;

// Source data: settings-modal/constants.tsx, DEFAULT_MODELS_BY_KIND and
// AI_PROVIDER_PRESETS. Suggestions are never added to a draft automatically.
pub(super) static CATALOG: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json")).expect("bundled AI provider presets")
});
pub(super) fn presets() -> &'static [Value] {
    CATALOG["presets"].as_array().unwrap()
}
pub(super) fn matching(name: &str, url: &str) -> Option<&'static Value> {
    presets().iter().find(|v| {
        v["baseUrl"] == url.trim()
            || v["name"]
                .as_str()
                .is_some_and(|label| label.to_lowercase() == name.trim().to_lowercase())
    })
}
pub(crate) fn manual(name: &str, url: &str) -> bool {
    matching(name, url)
        .is_none_or(|p| matches!(p["id"].as_str(), Some("ollama-local" | "lm-studio-local")))
}

pub(super) fn for_model(provider: &Value, model: &str) -> Value {
    let normalized = model.trim().to_lowercase();
    if let Some(caps) = provider["modelCapabilities"].as_object()
        && let Some(explicit) = caps.get(model).or_else(|| {
            caps.iter()
                .find(|(key, _)| key.trim().to_lowercase() == normalized)
                .map(|(_, v)| v)
        })
    {
        return explicit.clone();
    }
    let kind = serde_json::from_value(provider["kind"].clone())
        .unwrap_or(AiProviderKind::OpenaiCompatibleChat);
    let identity = format!(
        "{} {}",
        provider["baseUrl"].as_str().unwrap_or_default(),
        provider["name"].as_str().unwrap_or_default()
    )
    .to_lowercase();
    let options = template(&kind, &identity, &normalized);
    let mode = if options.is_empty() {
        "none"
    } else if options == [Effort::None, Effort::Low] {
        "toggle"
    } else if kind == AiProviderKind::OpenaiCompatibleChat && identity.contains("siliconflow") {
        "budget"
    } else {
        "effort"
    };
    let family = |s: &str| {
        normalized
            .strip_prefix(s)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '/']))
    };
    let image = normalized.contains("vision")
        || normalized.contains("-vl")
        || normalized.ends_with('v')
        || normalized.contains("ocr")
        || match kind {
            AiProviderKind::OpenaiResponses => family("gpt-5") || family("gpt-6"),
            AiProviderKind::AnthropicMessages => family("claude-"),
            AiProviderKind::OpenaiCompatibleChat => {
                ["kimi-k3", "kimi-k2.7", "kimi-k2.6", "doubao-seed-2-"]
                    .into_iter()
                    .any(family)
            }
        }
        || normalized == "moonshotai/kimi-k2.6"
        || normalized.ends_with("/moonshotai/kimi-k2.6");
    json!({"inputModalities":if image{vec!["text","image"]}else{vec!["text"]},"reasoning":{"mode":mode,"efforts":options,"parameter":"auto"}})
}

pub(super) const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
pub(super) const BUDGET: [&str; 6] = [
    "budget-minimal",
    "budget-low",
    "budget-medium",
    "budget-high",
    "budget-xhigh",
    "budget-max",
];
pub(super) const PARAMETERS: [(&str, &str); 7] = [
    ("auto", "Auto"),
    ("reasoning-effort", "reasoning_effort"),
    ("reasoning-object", "reasoning: { effort }"),
    ("output-config-effort", "output_config.effort"),
    ("thinking-toggle", "thinking.type"),
    ("thinking-budget", "enable_thinking + thinking_budget"),
    (
        "chat-template-reasoning-effort",
        "chat_template_kwargs.reasoning_effort",
    ),
];

pub(super) fn set_mode(caps: &mut Value, mode: &str) {
    let param = match mode {
        "none" => "auto",
        "effort" => "reasoning-effort",
        "budget" => "thinking-budget",
        "toggle" => "thinking-toggle",
        _ => return,
    };
    let reasoning = &mut caps["reasoning"];
    reasoning["mode"] = mode.into();
    reasoning["parameter"] = param.into();
    if mode == "none" {
        reasoning["efforts"] = json!([])
    } else if reasoning["efforts"].as_array().is_none_or(Vec::is_empty) {
        reasoning["efforts"] = json!(["low"])
    }
}

pub(super) fn set_budget(caps: &mut Value, effort: &str, raw: &str) -> bool {
    if !EFFORTS[1..].contains(&effort)
        || caps["reasoning"]["mode"] != "budget"
        || !caps["reasoning"]["efforts"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == effort))
    {
        return false;
    }
    if raw.trim().is_empty() {
        if let Some(budgets) = caps["reasoning"]["budgets"].as_object_mut() {
            budgets.remove(effort);
        }
        return true;
    }
    let Ok(n) = raw.trim().parse::<f64>() else {
        return false;
    };
    if !n.is_finite() {
        return false;
    }
    caps["reasoning"]["budgets"][effort] = json!(n.floor().clamp(1., 1_000_000.) as u32);
    true
}

pub(crate) fn template(kind: &AiProviderKind, identity: &str, model: &str) -> &'static [Effort] {
    use Effort::*;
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
