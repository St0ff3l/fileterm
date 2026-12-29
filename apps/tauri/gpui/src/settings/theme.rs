//! Presets, saved themes and the active color edits are distinct. A mode
//! change derives the other variant only when the active one has local edits.
use super::*;
use crate::ui::presets;

pub(super) fn saved_config(prefs: &Value, id: &str, mode: &str) -> Option<Value> {
    let theme = prefs["customThemes"]
        .as_array()?
        .iter()
        .find(|item| item["id"] == id)?;
    if theme["variants"][mode].is_object() {
        return Some(theme["variants"][mode].clone());
    }
    if !theme["config"].is_object() {
        return None;
    }
    Some(presets::resolve(
        &json!({"themeConfig":theme["config"]}),
        "custom",
        mode,
    ))
}
pub(super) fn variant(prefs: &Value, editing: Option<&str>, mode: &str) -> Value {
    if mode == "system" {
        return json!({"followSystemTheme":true});
    }
    let current = &prefs["themeConfig"];
    if current["variant"] == mode {
        return json!({"theme":prefs["theme"],"themeConfig":current,"followSystemTheme":false});
    }
    if let Some(id) = editing.filter(|id| {
        prefs["customThemes"]
            .as_array()
            .is_some_and(|v| v.iter().any(|t| t["id"] == *id))
    }) {
        let previous = if mode == "light" { "dark" } else { "light" };
        if saved_config(prefs, id, previous).as_ref() == Some(current)
            && let Some(next) = preset_patch(prefs, &format!("saved:{id}"), mode)
        {
            return next;
        }
        return presets::patch(&json!({"themeConfig":current}), "custom", mode);
    }
    presets::patch(prefs, presets::selected(prefs), mode)
}

pub(super) fn preset_patch(prefs: &Value, key: &str, mode: &str) -> Option<Value> {
    let config = if let Some(id) = key.strip_prefix("saved:") {
        saved_config(prefs, id, mode)?
    } else if key == "custom" {
        let mut base = presets::base("fileterm", mode).clone();
        base["codeThemeId"] = "custom".into();
        base["baseThemeId"] = "fileterm".into();
        base
    } else if matches!(key, "fileterm" | "codex") || presets::PRESETS.iter().any(|t| t.0 == key) {
        presets::preset(key, mode)
    } else {
        return None;
    };
    let family = config["baseThemeId"].as_str().unwrap_or("fileterm");
    Some(json!({"theme":format!("{family}-{mode}"),"themeConfig":config,"followSystemTheme":false}))
}

impl Workspace {
    pub(super) fn choose_preset(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.settings.tab != "interface" || self.store.locked {
            return;
        }
        let mode = if self.palette.dark { "dark" } else { "light" };
        let Some(next) = preset_patch(&self.store.preferences, key, mode) else {
            return;
        };
        if self.persist_preference(next, w, cx) {
            self.settings.editing_theme = key.strip_prefix("saved:").map(str::to_owned);
            self.settings.fields.remove("theme-name");
            self.settings.theme_epoch += 1;
            self.settings.feedback = Some(tr(self.zh, "已应用主题。", "Theme applied.").into());
        }
    }
}

pub(super) fn effective_scale(prefs: &Value, zh: bool) -> String {
    let zoom = prefs["uiZoomPercent"]
        .as_u64()
        .unwrap_or(100)
        .clamp(80, 200);
    let scale = prefs["uiFontScalePercent"]
        .as_u64()
        .unwrap_or(100)
        .clamp(80, 150);
    let percent = zoom * scale / 100;
    let actual = percent.min(200);
    let label = tr(zh, "实际字号", "Effective text scale");
    let suffix = if percent > 200 {
        tr(zh, "（已达上限）", " (capped)")
    } else {
        ""
    };
    format!("{label} {actual}%{suffix}")
}

#[cfg(test)]
mod tests {
    use super::{effective_scale, preset_patch, variant};
    use crate::ui::presets;
    use serde_json::{Value, json};

    #[test]
    fn saved_and_unsaved_colors_choose_different_variant_sources() {
        let mut dark = preset_patch(&Value::Null, "custom", "dark").unwrap()["themeConfig"].clone();
        let mut light =
            preset_patch(&Value::Null, "custom", "light").unwrap()["themeConfig"].clone();
        dark["theme"]["surface"] = "#224466".into();
        light["theme"]["surface"] = "#DDFFAA".into();
        let mut prefs = json!({"theme":"fileterm-dark","themeConfig":dark,
            "customThemes":[{"id":"codex","name":"Fixture","config":dark,"variants":{"dark":dark,"light":light}}]});
        assert_eq!(
            variant(&prefs, Some("codex"), "light")["themeConfig"],
            light
        );
        prefs["themeConfig"]["theme"]["surface"] = "#123456".into();
        assert_eq!(
            variant(&prefs, Some("codex"), "light")["themeConfig"]["theme"]["surface"],
            "#123456"
        );
        assert_eq!(
            variant(&prefs, Some("codex"), "system"),
            json!({"followSystemTheme":true})
        );
        assert!(preset_patch(&prefs, "saved:missing", "dark").is_none());
        for id in presets::PRESETS
            .iter()
            .map(|t| t.0)
            .chain(["codex", "fileterm"])
        {
            for mode in ["dark", "light"] {
                let next = preset_patch(&prefs, id, mode).unwrap();
                assert_eq!(next["themeConfig"]["variant"], mode);
                assert_eq!(next["followSystemTheme"], false);
            }
        }
        assert_eq!(
            effective_scale(
                &json!({"uiZoomPercent":190,"uiFontScalePercent":150}),
                false
            ),
            "Effective text scale 200% (capped)"
        );
        assert_eq!(
            effective_scale(&json!({"uiZoomPercent":80,"uiFontScalePercent":90}), false),
            "Effective text scale 72%"
        );
    }
}
