use super::theme::color;
use gpui_kit::{Hsla, rgb};
use serde_json::Value;

#[derive(Clone, Copy)]
pub struct TerminalColors {
    pub bg: Hsla,
    pub text: Hsla,
    pub cursor: Hsla,
    pub cursor_accent: Hsla,
    pub selection: Hsla,
    pub selected_text: Hsla,
    pub ansi: [Hsla; 16],
    pub match_bg: Hsla,
    pub match_ruler: Hsla,
    pub active_bg: Hsla,
    pub active_text: Hsla,
    pub active_border: Hsla,
    pub active_ruler: Hsla,
}

impl TerminalColors {
    pub fn new(config: &Value) -> Self {
        let dark = config["variant"] == "dark";
        let preset = config["codeThemeId"] == "fileterm";
        let base = super::presets::base(
            config["baseThemeId"].as_str().unwrap_or("fileterm"),
            if dark { "dark" } else { "light" },
        );
        let defaults = &base["theme"]["terminal"];
        let terminal = &config["theme"]["terminal"];
        let read =
            |key: &str| color(&terminal[key]).unwrap_or_else(|| color(&defaults[key]).unwrap());
        let search = |key: &str| {
            color(&terminal["search"][key])
                .unwrap_or_else(|| color(&defaults["search"][key]).unwrap())
        };
        let names = [
            "black",
            "red",
            "green",
            "yellow",
            "blue",
            "magenta",
            "cyan",
            "white",
            "brightBlack",
            "brightRed",
            "brightGreen",
            "brightYellow",
            "brightBlue",
            "brightMagenta",
            "brightCyan",
            "brightWhite",
        ];
        let mut palette = Self {
            bg: if dark
                && (preset
                    || (config["codeThemeId"] == "custom"
                        && config["baseThemeId"] == "fileterm"
                        && color(&terminal["background"]) == color(&defaults["background"])))
            {
                rgb(0x151515).into()
            } else {
                read("background")
            },
            text: read("foreground"),
            cursor: read("cursor"),
            cursor_accent: read("cursorAccent"),
            selection: read("selectionBackground"),
            selected_text: read("selectionForeground"),
            match_bg: search("matchBackground"),
            match_ruler: search("matchRuler"),
            active_bg: search("activeMatchBackground"),
            active_text: search("activeMatchText"),
            active_border: search("activeMatchBorder"),
            active_ruler: search("activeMatchRuler"),
            ansi: std::array::from_fn(|i| {
                color(&terminal["ansi"][names[i]])
                    .unwrap_or_else(|| color(&defaults["ansi"][names[i]]).unwrap())
            }),
        };
        let overrides = &config["theme"]["overrides"];
        for (key, dst) in [
            ("background", &mut palette.bg),
            ("foreground", &mut palette.text),
            ("cursor", &mut palette.cursor),
            ("cursor-accent", &mut palette.cursor_accent),
            ("selection-background", &mut palette.selection),
            ("selection-foreground", &mut palette.selected_text),
            ("search-match-background", &mut palette.match_bg),
            ("search-match-ruler", &mut palette.match_ruler),
            ("search-active-background", &mut palette.active_bg),
            ("search-active-text", &mut palette.active_text),
            ("search-active-border", &mut palette.active_border),
            ("search-active-ruler", &mut palette.active_ruler),
        ] {
            if let Some(c) = color(&overrides[format!("--terminal-{key}")]) {
                *dst = c;
            }
        }
        palette
    }
}

#[test]
fn custom_ansi_and_selection_are_variant_specific() {
    let prefs = serde_json::json!({"themeConfig":{"variant":"dark","theme":{"terminal":{"ansi":{"brightRed":"#ff0011"},"selectionBackground":"#11223380","cursorAccent":"#000"}}}});
    let dark = TerminalColors::new(&prefs["themeConfig"]);
    assert_eq!(dark.ansi[9], Hsla::from(rgb(0xff0011)));
    assert_eq!(dark.selection, Hsla::from(gpui_kit::rgba(0x11223380)));
    assert_eq!(dark.cursor_accent, Hsla::from(rgb(0)));
    assert_eq!(
        TerminalColors::new(super::presets::base("fileterm", "light")).ansi[9],
        Hsla::from(rgb(0xef4444))
    );
}
