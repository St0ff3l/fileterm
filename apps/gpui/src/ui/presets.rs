use serde_json::{Value, json};
use std::sync::LazyLock;

// Generated from packages/core with node apps/gpui/scripts/sync-gpui-themes.mjs.
static DEFAULTS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("defaults.json")).unwrap());

macro_rules! preset {
    ($id:literal,$label:literal) => {
        (
            concat!("iterm2-", $id),
            $label,
            [
                include_str!(concat!(
                    "../../../tauri/src/renderer/styles/tokens/iterm2-",
                    $id,
                    "-dark.css"
                )),
                include_str!(concat!(
                    "../../../tauri/src/renderer/styles/tokens/iterm2-",
                    $id,
                    "-light.css"
                )),
            ],
        )
    };
}

pub const PRESETS: [(&str, &str, [&str; 2]); 6] = [
    preset!("dracula", "Dracula"),
    preset!("nord", "Nord"),
    preset!("gruvbox", "Gruvbox"),
    preset!("catppuccin", "Catppuccin"),
    preset!("solarized", "Solarized"),
    preset!("tokyonight", "Tokyo Night"),
];

pub fn base(family: &str, mode: &str) -> &'static Value {
    &DEFAULTS[format!(
        "{}-{mode}",
        if family == "codex" {
            "codex"
        } else {
            "fileterm"
        }
    )]
}

// Mirrors getThemeConfigFromTokenPreset. Only read bundled color declarations.
pub fn preset(id: &str, mode: &str) -> Value {
    let mut config = base(id, mode).clone();
    let Some((_, _, css)) = PRESETS.iter().find(|p| p.0 == id) else {
        return config;
    };
    let css = css[usize::from(mode == "light")];
    let token = |key: &str| {
        let c = gpui_kit::Rgba::from(super::theme::token(css, key));
        let byte = |v: f32| (v * 255.).round() as u8;
        let mut value = format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b));
        if c.a < 1. {
            value.push_str(&format!("{:02x}", byte(c.a)))
        }
        Value::from(value)
    };
    config["codeThemeId"] = id.into();
    let t = &mut config["theme"];
    for (key, name) in [
        ("accent", "accent"),
        ("ink", "text-primary"),
        ("surface", "surface-canvas"),
        ("surfaceSecondary", "surface-panel"),
        ("surfaceElevated", "surface-elevated"),
        ("surfaceSidebar", "surface-sidebar"),
        ("surfaceInput", "surface-input"),
        ("surfaceContextMenu", "surface-context-menu"),
    ] {
        t[key] = token(name);
    }
    for (key, name) in [
        ("diffAdded", "color-diff-added"),
        ("diffRemoved", "color-diff-removed"),
        ("skill", "color-skill"),
        ("keyword", "color-keyword"),
        ("total", "color-total"),
        ("telnet", "color-telnet"),
        ("ftp", "color-ftp"),
        ("networkRx", "color-network-rx"),
        ("networkTx", "color-network-tx"),
        ("secondary", "accent-secondary"),
        ("textSecondary", "text-secondary"),
        ("info", "status-info"),
        ("warning", "status-warning"),
        ("error", "status-danger"),
        ("success", "status-success"),
        ("primaryAction", "action-primary-bg"),
        ("dangerAction", "action-danger-bg"),
    ] {
        t["semanticColors"][key] = token(name);
    }
    let terminal = &mut t["terminal"];
    for (key, name) in [
        ("background", "background"),
        ("foreground", "foreground"),
        ("cursor", "cursor"),
        ("cursorAccent", "cursor-accent"),
        ("selectionBackground", "selection-background"),
        ("selectionForeground", "selection-foreground"),
    ] {
        terminal[key] = token(&format!("terminal-{name}"));
    }
    for (key, name) in [
        ("matchBackground", "match-background"),
        ("matchRuler", "match-ruler"),
        ("activeMatchBackground", "active-background"),
        ("activeMatchText", "active-text"),
        ("activeMatchBorder", "active-border"),
        ("activeMatchRuler", "active-ruler"),
    ] {
        terminal["search"][key] = token(&format!("terminal-search-{name}"));
    }
    for (name, slot) in terminal["ansi"].as_object_mut().unwrap() {
        let name = name.replace("bright", "bright-").to_ascii_lowercase();
        *slot = token(&format!("terminal-{name}"));
    }
    config
}

pub fn selected(prefs: &Value) -> &str {
    let cfg = &prefs["themeConfig"];
    let id = cfg["codeThemeId"].as_str().unwrap_or("");
    if PRESETS.iter().any(|p| p.0 == id) {
        return id;
    }
    if id == "custom"
        && let Some(item) = prefs["customThemes"].as_array().and_then(|list| {
            list.iter().find(|v| {
                &v["config"] == cfg
                    || &v["variants"]["light"] == cfg
                    || &v["variants"]["dark"] == cfg
            })
        })
    {
        return item["id"].as_str().unwrap_or("custom");
    }
    if id == "custom" {
        return id;
    }
    if prefs["theme"]
        .as_str()
        .is_some_and(|v| v.starts_with("codex"))
    {
        "codex"
    } else {
        "fileterm"
    }
}

// Rust storage normalizes hex strings to uppercase, the bundled defaults
// use mixed case. A casing change must not pin a dark value in light mode.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(x), Value::String(y)) if x.starts_with('#') => x.eq_ignore_ascii_case(y),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|u| same_value(v, u)))
        }
        _ => a == b,
    }
}
pub fn resolve(prefs: &Value, id: &str, mode: &str) -> Value {
    let current = &prefs["themeConfig"];
    if id == "fileterm" || id == "codex" || PRESETS.iter().any(|p| p.0 == id) {
        if current["codeThemeId"] == id
            && current["variant"] == mode
            && current["theme"]["overrides"].is_object()
        {
            return current.clone();
        }
        let mut result = preset(id, mode);
        if current["theme"]["fonts"].is_object() {
            result["theme"]["fonts"] = current["theme"]["fonts"].clone()
        }
        return result;
    }
    let saved = prefs["customThemes"]
        .as_array()
        .and_then(|list| list.iter().find(|v| v["id"] == id));
    if let Some(item) = saved
        && item["variants"][mode].is_object()
    {
        return item["variants"][mode].clone();
    }
    let source = saved.map(|s| &s["config"]).unwrap_or(current);
    if source["variant"] == mode {
        return source.clone();
    }
    let family = source["baseThemeId"].as_str().unwrap_or("fileterm");
    let original = base(family, source["variant"].as_str().unwrap_or("dark"));
    let mut target = base(family, mode).clone();
    target["codeThemeId"] = "custom".into();
    if let Some(fields) = source["theme"].as_object() {
        for (key, value) in fields {
            if !same_value(&original["theme"][key], value) {
                target["theme"][key] = value.clone()
            }
        }
    }
    target
}

pub fn patch(prefs: &Value, id: &str, mode: &str) -> Value {
    let config = resolve(prefs, id, mode);
    let family = config["baseThemeId"].as_str().unwrap_or("fileterm");
    json!({"theme":format!("{family}-{mode}"),"themeConfig":config,"followSystemTheme":false})
}

#[test]
fn derived_variant_ignores_hex_case() {
    let mut dark = base("fileterm", "dark").clone();
    dark["codeThemeId"] = "custom".into();
    dark["theme"]["semanticColors"]["error"] = "#FF5F57".into();
    let light = resolve(&json!({"themeConfig":dark}), "custom", "light");
    assert_eq!(
        light["theme"]["semanticColors"],
        base("fileterm", "light")["theme"]["semanticColors"]
    );
}

#[test]
fn all_presets_supply_both_variants_and_preserve_fonts() {
    let prefs = json!({"themeConfig":{"theme":{"fonts":{"ui":"Test"}}}});
    for (id, _, css) in PRESETS {
        for variant in ["dark", "light"] {
            let config = resolve(&prefs, id, variant);
            let palette = super::Palette::new(&format!("fileterm-{variant}"))
                .with_preferences(&prefs, &config);
            let css = css[usize::from(variant == "light")];
            for (key, actual) in [
                ("surface-section", palette.section),
                ("surface-hover", palette.hover),
                ("border-subtle", palette.border),
                ("surface-modal", palette.modal),
                ("action-primary-text", palette.on_accent),
            ] {
                assert_eq!(
                    actual,
                    super::theme::token(css, key),
                    "{id} {variant} {key}"
                );
            }
            assert_eq!(config["codeThemeId"], id);
            assert_eq!(config["theme"]["fonts"]["ui"], "Test");
            assert_eq!(
                config["theme"]["terminal"]["ansi"]
                    .as_object()
                    .unwrap()
                    .len(),
                16
            );
            serde_json::from_value::<fileterm_lib::commands::ThemeConfig>(config).unwrap();
        }
    }
    assert_eq!(preset("iterm2-nord", "dark")["theme"]["surface"], "#2e3440");
}
