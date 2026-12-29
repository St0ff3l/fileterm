use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};
use serde_json::Value;

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    let data: &str = include!(concat!(env!("OUT_DIR"), "/icons.rs"));
    svg()
        .data(data.as_bytes())
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
}

pub fn tr(zh: bool, cn: &'static str, en: &'static str) -> &'static str {
    if zh { cn } else { en }
}

pub fn summary(profile: &Value, masked: bool) -> String {
    let string = |field: &str| profile[field].as_str().unwrap_or_default();
    if profile["type"] == "serial" {
        let parity = string("parity")
            .chars()
            .next()
            .unwrap_or('n')
            .to_ascii_uppercase();
        format!(
            "{} · {} baud · {}{}{}",
            string("devicePath"),
            profile["baudRate"].as_u64().unwrap_or(115200),
            profile["dataBits"].as_u64().unwrap_or(8),
            parity,
            profile["stopBits"].as_u64().unwrap_or(1)
        )
    } else if masked {
        "••••@••••".into()
    } else {
        format!("{}@{}", string("username"), string("host"))
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub sidebar: Hsla,
    pub card: Hsla,
    pub section: Hsla,
    pub chip: Hsla,
    pub panel: Hsla,
    pub context_menu: Hsla,
    pub info: Hsla,
    pub skill: Hsla,
    pub network_rx: Hsla,
    pub network_tx: Hsla,
    pub input: Hsla,
    pub input_focus: Hsla,
    pub overlay: Hsla,
    pub border_default: Hsla,
    pub accent_hover: Hsla,
    pub active: Hsla,
    pub focus_ring: Hsla,
    pub highlight: Hsla,
    pub folder: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub hero: Hsla,
    pub total: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub purple: Hsla,
    pub cyan: Hsla,
}

impl Palette {
    pub fn new(name: &str) -> Self {
        let css = match name {
            "fileterm-light" | "default-light" => {
                include_str!("../../src/renderer/styles/tokens/fileterm-light.css")
            }
            "codex-dark" => include_str!("../../src/renderer/styles/tokens/codex-dark.css"),
            "codex-light" => include_str!("../../src/renderer/styles/tokens/codex-light.css"),
            _ => include_str!("../../src/renderer/styles/tokens/fileterm-dark.css"),
        };
        let dark = !name.ends_with("light");
        let color = |token: &str| -> Hsla {
            let value = css
                .split_once(&format!("--ref-{token}: "))
                .unwrap_or_else(|| panic!("Missing token {token}"))
                .1
                .split(';')
                .next()
                .unwrap();
            if let Some(hex) = value.strip_prefix('#') {
                return rgb(u32::from_str_radix(hex, 16).unwrap()).into();
            }
            let mut rgba = value
                .trim_start_matches("rgba(")
                .trim_end_matches(')')
                .split(',')
                .map(|v| v.trim().parse::<f32>().unwrap());
            let mut channel = || rgba.next().unwrap() / 255.;
            Rgba {
                r: channel(),
                g: channel(),
                b: channel(),
                a: rgba.next().unwrap(),
            }
            .into()
        };
        Self {
            dark,
            bg: color("surface-canvas"),
            sidebar: color("surface-sidebar"),
            card: color("surface-card"),
            section: color("surface-section"),
            chip: color("surface-chip"),
            panel: color("surface-panel"),
            context_menu: color("surface-context-menu"),
            info: color("status-info"),
            skill: color("color-skill"),
            network_rx: color("color-network-rx"),
            network_tx: color("color-network-tx"),
            input: color("surface-input"),
            input_focus: color("surface-input-focus"),
            overlay: color("surface-overlay"),
            border_default: color("border-default"),
            accent_hover: color("action-primary-hover"),
            active: color("surface-active"),
            focus_ring: color("accent-focus"),
            highlight: color("accent-secondary"),
            folder: color("color-folder"),
            hover: color("surface-hover"),
            selected: color(if css.contains("--ref-sidebar-navigation-highlight:") {
                "sidebar-navigation-highlight"
            } else {
                "surface-hover"
            }),
            border: color("border-subtle"),
            text: color("text-primary"),
            muted: color("text-secondary"),
            faint: color("text-muted"),
            accent: color("action-primary-bg"),
            on_accent: color("action-primary-text"),
            hero: color(if css.contains("--ref-hero-primary-bg:") {
                "hero-primary-bg"
            } else {
                "text-primary"
            }),
            total: color("color-total"),
            danger: color("status-danger"),
            success: color("status-success"),
            warning: color("status-warning"),
            purple: color("color-ftp"),
            cyan: color("color-telnet"),
        }
    }

    pub fn install(self, cx: &mut App) {
        Theme::change(
            if self.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        Theme::update(cx, |t| {
            if !cfg!(target_os = "macos") {
                t.font_family = "HarmonyOS Sans SC".into();
            }
            t.mono_font_family = "JetBrains Mono".into();
            t.colors.background = self.bg;
            t.colors.foreground = self.text;
            t.colors.muted_foreground = self.faint;
            t.colors.primary = self.accent;
            t.colors.primary_foreground = self.on_accent;
            t.colors.border = self.border;
            t.colors.input = self.border;
            t.colors.ring = self.faint;
            t.colors.popover = self.card;
            t.colors.popover_foreground = self.text;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Palette, summary};
    use serde_json::json;
    #[test]
    fn built_in_themes_resolve_native_tokens() {
        for name in [
            "fileterm-dark",
            "fileterm-light",
            "codex-dark",
            "codex-light",
        ] {
            let p = Palette::new(name);
            assert_ne!(p.bg, p.text);
            assert_ne!(p.accent, p.on_accent);
            assert!(p.border.a > 0.);
        }
    }
    #[test]
    fn connection_card_summary_respects_mask() {
        let p = json!({"host":"server.example","username":"demo","type":"ssh"});
        assert_eq!(summary(&p, false), "demo@server.example");
        assert_eq!(summary(&p, true), "••••@••••");
        assert_eq!(
            summary(&json!({"type":"serial","devicePath":"COM3"}), false),
            "COM3 · 115200 baud · 8N1"
        );
    }
}
