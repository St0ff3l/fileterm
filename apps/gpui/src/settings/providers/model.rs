use super::{capabilities::*, *};

pub(super) const KINDS: [(&str, &str); 3] = [
    ("openai-compatible-chat", "OpenAI Chat Completions"),
    ("openai-responses", "OpenAI Responses"),
    ("anthropic-messages", "Anthropic Messages"),
];

#[derive(Default)]
pub(in crate::settings) struct Form {
    pub(super) delete_dialog: Option<(AnyWindowHandle, gpui_kit::component::dialog::DialogId)>,
    pub(super) choices: Vec<String>,
    pub(super) candidate: Option<String>,
    pub(super) custom: bool,
    pub(super) clear_key: bool,
    pub(super) has_key: bool,
    pub(super) preset: Option<String>,
}

fn unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .filter(|s| !s.trim().is_empty() && seen.insert(s.clone()))
        .collect()
}

pub(super) fn strings(v: &Value) -> Vec<String> {
    unique(
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    )
}

pub(super) fn from_saved(saved: Option<&AiProviderSummary>, first: bool) -> (Value, Form) {
    let mut draft = if let Some(p) = saved {
        let mut public = json!(p);
        let v = public.as_object_mut().unwrap();
        v.remove("hasApiKey");
        v.remove("usable");
        if p.models.is_empty() && !p.model.is_empty() {
            public["models"] = json!([p.model]);
        }
        if !manual(&p.name, &p.base_url) {
            public["modelCapabilities"] = json!({})
        }
        public
    } else {
        json!({"name":"","kind":KINDS[0].0,"baseUrl":"","model":"","models":[],
            "modelCapabilities":{},"enabled":true,"isDefault":first,"allowNoAuth":false,"allowInsecureHttp":false})
    };
    let name = draft["name"].as_str().unwrap_or_default();
    let url = draft["baseUrl"].as_str().unwrap_or_default();
    let preset = matching(name, url);
    let suggestions = match preset {
        Some(p) => &p["models"],
        None => &CATALOG["defaults"][draft["kind"].as_str().unwrap_or_default()],
    };
    let configured = strings(&draft["models"]);
    if draft["model"].as_str().is_none_or(str::is_empty)
        && let Some(first) = configured.first()
    {
        draft["model"] = json!(first);
    }
    let choices = unique(
        configured
            .iter()
            .cloned()
            .chain(draft["model"].as_str().map(str::to_owned))
            .chain(strings(suggestions)),
    );
    let form = Form {
        choices,
        has_key: saved.is_some_and(|p| p.has_api_key),
        preset: preset.and_then(|p| p["id"].as_str()).map(str::to_owned),
        ..Default::default()
    };
    draft["models"] = json!(configured);
    (draft, form)
}

impl Form {
    pub(in crate::settings) fn key_placeholder(&self, zh: bool) -> &'static str {
        if self.clear_key {
            "已标记保存时清除已保存的 API Key"
        } else if self.has_key {
            tr(
                zh,
                "留空保留已保存的 API Key",
                "Leave blank to retain the saved API key",
            )
        } else {
            tr(
                zh,
                "保存后不会再回显",
                "It is never shown again after saving",
            )
        }
    }

    pub(super) fn apply_preset(&mut self, draft: &mut Value, id: &str) -> bool {
        let Some(p) = presets().iter().find(|p| p["id"] == id) else {
            return false;
        };
        for key in [
            "name",
            "baseUrl",
            "kind",
            "allowNoAuth",
            "allowInsecureHttp",
        ] {
            draft[key] = p[key].clone()
        }
        draft["models"] = json!([]);
        draft["model"] = "".into();
        draft["modelCapabilities"] = json!({});
        self.choices = strings(&p["models"]);
        self.preset = Some(id.to_owned());
        self.candidate = None;
        self.custom = false;
        true
    }
    pub(super) fn suggest(&mut self, models: Vec<String>) {
        self.choices = unique(models.into_iter().chain(std::mem::take(&mut self.choices)));
    }
    pub(super) fn add(&mut self, draft: &mut Value, raw: &str) -> bool {
        let model = raw.trim();
        if model.is_empty() || model.len() > 240 || model.chars().any(char::is_control) {
            return false;
        }
        let mut configured = strings(&draft["models"]);
        if !configured.iter().any(|s| s == model) {
            configured.push(model.to_owned());
        }
        self.suggest(vec![model.to_owned()]);
        draft["models"] = json!(configured);
        draft["model"] = model.into();
        self.custom = false;
        self.candidate = None;
        true
    }
}

pub(super) fn remove(draft: &mut Value, name: &str) {
    let mut models = strings(&draft["models"]);
    models.retain(|v| v != name);
    if draft["model"] == name {
        draft["model"] = models.first().cloned().unwrap_or_default().into()
    }
    draft["models"] = json!(models);
    if let Some(caps) = draft["modelCapabilities"].as_object_mut() {
        caps.remove(name);
    }
}

pub(super) fn reordered(
    order: &[String],
    source: &str,
    target: &str,
    after: bool,
) -> Option<Vec<String>> {
    if source == target {
        return None;
    }
    let mut next = order.to_owned();
    let moved = next.remove(next.iter().position(|k| k == source)?);
    next.insert(
        next.iter().position(|k| k == target)? + usize::from(after),
        moved,
    );
    (next != order).then_some(next)
}

pub(super) fn preview(url: &str, kind: &str) -> Option<String> {
    let path = match kind {
        "openai-compatible-chat" => "/chat/completions",
        "openai-responses" => "/responses",
        "anthropic-messages" => "/messages",
        _ => return None,
    };
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https") {
        return None;
    }
    let safe = rest.split(['?', '#']).next()?.trim_end_matches('/');
    let (authority, suffix) = safe.split_once('/').unwrap_or((safe, ""));
    let host = authority.rsplit('@').next()?;
    if host.is_empty() || safe.contains('\\') || safe.chars().any(char::is_whitespace) {
        return None;
    }
    let prefix = if suffix.is_empty() {
        String::new()
    } else {
        format!("/{suffix}")
    };
    Some(format!("{scheme}://{host}{prefix}{path}"))
}

fn loopback(host: &str) -> bool {
    let name = host
        .strip_prefix('[')
        .and_then(|s| s.split_once(']').map(|p| p.0))
        .unwrap_or_else(|| host.split(':').next().unwrap_or_default());
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|addr| addr.is_loopback())
}

pub(super) fn payload(
    mut d: Value,
    secret: String,
    clear: bool,
    providers: &[AiProviderSummary],
    op: Action,
    zh: bool,
) -> Result<Value, &'static str> {
    let name = d["name"].as_str().unwrap_or_default().trim().to_owned();
    if name.is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
        return Err(tr(
            zh,
            "请填写有效的服务商名称。",
            "Enter a valid provider name.",
        ));
    }
    if op == Action::Save
        && providers
            .iter()
            .any(|p| d["id"] != p.id && p.name.trim().to_lowercase() == name.to_lowercase())
    {
        return Err(tr(
            zh,
            "服务商名称已存在。",
            "That provider name already exists.",
        ));
    }
    let url = d["baseUrl"].as_str().unwrap_or_default().trim().to_string();
    let kind = d["kind"].as_str().unwrap_or_default();
    let host = url
        .split_once("://")
        .and_then(|(_, after)| after.split('/').next())
        .unwrap_or_default();
    if url.len() > 2048
        || preview(&url, kind).is_none()
        || host.contains('@')
        || url.contains(['?', '#'])
        || url.chars().any(char::is_control)
        || ["/chat/completions", "/responses", "/messages"]
            .iter()
            .any(|p| url.trim_end_matches('/').to_ascii_lowercase().ends_with(p))
    {
        return Err(tr(
            zh,
            "请输入基础地址，移除凭据、查询、片段和请求路径。",
            "Use the base URL without credentials, a query, fragment or request path.",
        ));
    }
    if url.to_lowercase().starts_with("http://") && d["allowInsecureHttp"] != true {
        return Err(tr(
            zh,
            "HTTP 需要明确启用不安全连接。",
            "Explicitly enable insecure connections to use HTTP.",
        ));
    }
    if d["allowNoAuth"] == true && !loopback(host) {
        return Err(tr(
            zh,
            "只有本机回环地址可以免认证。",
            "No authentication is limited to loopback hosts.",
        ));
    }
    if secret.contains(['\r', '\n', '\0']) {
        return Err(tr(zh, "API Key 格式无效。", "Invalid API key format."));
    }
    let models = strings(&d["models"]);
    if models.is_empty() && op != Action::Models {
        return Err(tr(zh, "请至少添加一个模型。", "Add at least one model."));
    }
    if !models.iter().any(|m| d["model"] == *m) {
        d["model"] = models.first().cloned().unwrap_or_default().into()
    }
    if manual(&name, &url) {
        if let Some(caps) = d["modelCapabilities"].as_object_mut() {
            caps.retain(|key, _| models.contains(key))
        }
    } else {
        d["modelCapabilities"] = json!({})
    }
    d["name"] = name.into();
    d["baseUrl"] = url.into();
    d["models"] = json!(models);
    let mut body = json!({"provider":d});
    if clear {
        body["secrets"] = json!({"apiKey":null})
    } else if !secret.trim().is_empty() {
        body["secrets"] = json!({"apiKey":secret})
    }
    Ok(body)
}
