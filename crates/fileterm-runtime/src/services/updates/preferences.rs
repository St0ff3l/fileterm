use serde::{Deserialize, Serialize};
use url::{Host, Url};

const ACCELERATORS: [&str; 1] = ["https://gh-proxy.com"];
const RETIRED_PRESET: &str = "https://ghfast.top";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoutePreferences {
    pub selected: String,
    pub builtins: Vec<String>,
    pub custom: Vec<String>,
}

impl Default for RoutePreferences {
    fn default() -> Self {
        Self {
            selected: "github".into(),
            builtins: ACCELERATORS.into_iter().map(String::from).collect(),
            custom: Vec::new(),
        }
    }
}

fn normalize_prefix(input: &str) -> Option<String> {
    let raw = input.trim();
    if raw.len() > 256
        || raw.contains(['%', '?', '#', '@', '\\'])
        || raw.chars().any(char::is_whitespace)
        || !raw.to_ascii_lowercase().starts_with("https://")
        || raw[8..].contains("://")
        || raw.split('/').any(|segment| matches!(segment, "." | ".."))
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    // Only public DNS names are accepted as user-supplied proxy prefixes.
    let Host::Domain(domain) = url.host()? else {
        return None;
    };
    if !domain.contains('.')
        || domain.ends_with('.')
        || domain.ends_with(".local")
        || domain.ends_with(".localhost")
        || matches!(domain, "github.com" | "api.github.com")
        || url.path().contains('%')
        || url.path().contains("//")
    {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').into())
}

impl RoutePreferences {
    pub fn validate(mut self) -> Result<Self, &'static str> {
        if self.custom.len() > 12 {
            return Err("limit");
        }
        // Drop only the former preset. A manually added prefix remains user-controlled.
        if self.builtins.iter().any(|route| route == RETIRED_PRESET) {
            self.builtins.retain(|route| route != RETIRED_PRESET);
            if self.selected == RETIRED_PRESET && !self.custom.contains(&self.selected) {
                self.selected = "github".into();
            }
        }
        let mut seen = std::collections::HashSet::new();
        for route in &self.builtins {
            if !ACCELERATORS.contains(&route.as_str()) || !seen.insert(route.clone()) {
                return Err("invalid");
            }
        }
        for prefix in &mut self.custom {
            *prefix = normalize_prefix(prefix).ok_or("invalid")?;
            if ACCELERATORS.contains(&prefix.as_str()) || !seen.insert(prefix.clone()) {
                return Err("duplicate");
            }
        }
        if self.selected != "auto" && self.selected != "github" && !seen.contains(&self.selected) {
            return Err("invalid");
        }
        Ok(self)
    }

    #[cfg(any(
        feature = "desktop",
        all(feature = "gpui", feature = "portable-updater")
    ))]
    pub(super) fn candidates(&self) -> Vec<String> {
        if self.selected != "auto" {
            return vec![self.selected.clone()];
        }
        std::iter::once(String::from("github"))
            .chain(self.builtins.iter().cloned())
            .chain(self.custom.iter().cloned())
            .collect()
    }
}
