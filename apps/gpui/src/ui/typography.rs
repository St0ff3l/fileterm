#[cfg(target_os = "macos")]
use gpui_kit::TextSystem;
use gpui_kit::{
    App, Font, FontFallbacks, Pixels, RenderOnce, SharedString, Window, component::Theme, div,
    font, prelude::*,
};
use serde_json::Value;

// foundations.css prefers the installed SF Pro Text face, then PingFang SC.
// The protected system-ui face is a distinct, explicit preference.
#[cfg(target_os = "macos")]
static MAC_UI_FAMILY: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

#[cfg(target_os = "macos")]
pub(crate) fn detect_ui_family(fonts: &TextSystem) {
    MAC_UI_FAMILY.get_or_init(|| mac_family(&fonts.all_font_names()));
}

#[cfg(any(test, target_os = "macos"))]
fn mac_family(names: &[String]) -> &'static str {
    ["SF Pro Text", "PingFang SC"]
        .into_iter()
        .find(|name| names.iter().any(|s| s == *name))
        .unwrap_or(".SystemUIFont")
}

pub fn ui_font(prefs: &Value) -> Font {
    let name = prefs["themeConfig"]["theme"]["fonts"]["ui"]
        .as_str()
        .filter(|s| !s.is_empty());
    #[cfg(target_os = "macos")]
    if name.is_none() {
        let family = MAC_UI_FAMILY.get().copied().unwrap_or("PingFang SC");
        let fallback = [
            "PingFang SC",
            "Microsoft YaHei",
            "Segoe UI",
            ".SystemUIFont",
            "Roboto",
            "Helvetica",
            "Arial",
        ];
        return Font {
            fallbacks: Some(FontFallbacks::from_fonts(
                fallback
                    .into_iter()
                    .filter(|s| *s != family)
                    .map(Into::into)
                    .collect(),
            )),
            ..font(family)
        };
    }
    let name = name.unwrap_or("HarmonyOS Sans");
    let mut fallback = Vec::new();
    let family = match name {
        "SF Pro Text" | "FileTerm.SystemUI." if cfg!(target_os = "macos") => {
            fallback.push("PingFang SC".into());
            ".SystemUIFont"
        }
        "FileTerm.SystemUI." => {
            if cfg!(windows) {
                fallback.extend(["Microsoft YaHei UI".into(), "Microsoft YaHei".into()]);
            } else {
                fallback.push("Noto Sans CJK SC".into());
            }
            ".SystemUIFont"
        }
        "HarmonyOS Sans" => {
            fallback.push("HarmonyOS Sans SC".into());
            name
        }
        _ => name,
    };
    fallback.extend(["Inter".into(), "Noto Sans SC".into(), "Segoe UI".into()]);
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(fallback)),
        ..font(family.to_owned())
    }
}

pub fn code_font(family: SharedString) -> Font {
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(
            [
                "JetBrains Mono",
                "Noto Sans SC",
                "Menlo",
                "Consolas",
                "Liberation Mono",
            ]
            .into_iter()
            .filter(|name| *name != family.as_ref())
            .map(Into::into)
            .collect(),
        )),
        ..font(family)
    }
}

pub fn mono(cx: &App) -> Font {
    code_font(Theme::global(cx).mono_font_family.clone())
}

pub fn code_family(prefs: &Value) -> SharedString {
    match prefs["themeConfig"]["theme"]["fonts"]["code"].as_str() {
        Some(name) if !name.is_empty() => name.to_owned().into(),
        _ if cfg!(windows) => "Consolas".into(),
        _ if cfg!(target_os = "macos") => "Menlo".into(),
        _ => "JetBrains Mono".into(),
    }
}

// GPUI has no letter-spacing property. Shape these short, static labels as one
// line to retain kerning and avoid rounding each advance at fractional scales.
#[derive(IntoElement)]
pub(crate) struct TrackedLabel(pub SharedString, pub f32, pub Option<Pixels>);

impl RenderOnce for TrackedLabel {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Self(text, em, limit) = self;
        let style = window.text_style();
        let run = style.to_run(text.len());
        let size = style.font_size.to_pixels(window.rem_size());
        let spacing = size * em;
        let line = window
            .text_system()
            .shape_line(text.clone(), size, &[run], None);
        let width = line.width() + spacing * text.chars().count() as f32;
        if limit.is_some_and(|available| width > available) {
            return div().w_full().child(text);
        }
        div()
            .relative()
            .flex_none()
            .text_left()
            .w(width)
            .h(style.line_height_in_pixels(window.rem_size()))
            .children(text.char_indices().enumerate().map(|(index, (byte, c))| {
                div()
                    .absolute()
                    .left(line.x_for_index(byte) + spacing * index as f32)
                    .child(c.to_string())
            }))
    }
}

#[test]
fn mac_family_follows_css_availability_order() {
    assert_eq!(mac_family(&[]), ".SystemUIFont");
    assert_eq!(mac_family(&["PingFang SC".into()]), "PingFang SC");
    assert_eq!(
        mac_family(&["PingFang SC".into(), "SF Pro Text".into()]),
        "SF Pro Text"
    );
}
