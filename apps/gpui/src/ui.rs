pub mod confirm;
mod file_icon;
pub mod presets;
pub mod segmented;
pub mod select;
pub mod selection;
mod terminal;
mod theme;
pub mod toggle;
use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};
use serde_json::Value;
pub use terminal::TerminalColors;

pub fn menu_item(label: &'static str, shortcut: String) -> component::menu::PopupMenuItem {
    use component::menu::PopupMenuItem;
    PopupMenuItem::element(move |_, _| {
        div()
            .flex_1()
            .flex()
            .justify_between()
            .items_center()
            .min_w_0()
            .h(unit(26.))
            .px(unit(2.))
            .text_size(crate::ui::text(12.))
            .line_height(crate::ui::text(15.))
            .child(div().truncate().child(label))
            .when(!shortcut.is_empty(), |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .opacity(0.7)
                        .text_size(crate::ui::text(11.))
                        .child(shortcut.clone()),
                )
            })
    })
    .accessibility_label(label)
}

pub(crate) fn small_control_font_size(p: Palette, w: &Window) -> f32 {
    if p.zh && cfg!(any(windows, target_os = "linux")) && control_dpr(w.scale_factor()) == 1.25 {
        11.5
    } else {
        11.
    }
}

fn field_font_size(p: Palette, w: &Window) -> f32 {
    if p.zh && !cfg!(target_os = "macos") && control_dpr(w.scale_factor()) == 1. {
        13.5
    } else {
        13.
    }
}

pub(crate) fn form_input(
    state: &Entity<component::input::InputState>,
    p: Palette,
    w: &Window,
    cx: &App,
) -> component::input::Input {
    let focused = state.read(cx).focus_handle(cx).is_focused(w);
    // A custom kit Size also derives the font from the control height.
    Styled::h(component::input::Input::new(state), unit(36.))
        .focus_bordered(false)
        .bg(if focused { p.input_focus } else { p.input })
        .border_color(p.border)
        .when(focused, |field| {
            let mut shadows = vec![
                BoxShadow::new(unit(0.), unit(0.), p.input_focus_inset)
                    .spread_radius(unit(1.))
                    .inset(),
            ];
            if p.input_focus_outer.a > 0. {
                shadows.push(
                    BoxShadow::new(unit(0.), unit(2.), p.input_focus_outer)
                        .blur_radius(unit(6.))
                        .spread_radius(unit(1.)),
                );
            }
            field.shadow(shadows)
        })
        .font_weight(FontWeight::NORMAL)
        .px(unit(10.))
        .py_0()
        .rounded(unit(4.))
        .text_size(text(field_font_size(p, w)))
}

pub fn ui_font(prefs: &Value) -> Font {
    let name = prefs["themeConfig"]["theme"]["fonts"]["ui"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(if cfg!(target_os = "macos") {
            "SF Pro Text"
        } else {
            "HarmonyOS Sans"
        });
    let mut fallback = Vec::new();
    let family = match name {
        "FileTerm.SystemUI." => {
            if cfg!(windows) {
                fallback.extend(["Microsoft YaHei UI".into(), "Microsoft YaHei".into()]);
            } else {
                fallback.push("Noto Sans CJK SC".into());
            }
            ".SystemUIFont"
        }
        "SF Pro Text" if cfg!(target_os = "macos") => ".SystemUIFont",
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

mod scale;
pub(crate) use scale::control_dpr;
pub use scale::{design, layout, unit};
pub fn text(size: f32) -> Rems {
    rems(size / 16.)
}

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    inherited_icon(name, size).text_color(color)
}

pub(crate) fn inherited_icon(name: &'static str, size: f32) -> Svg {
    let data: &str = include!(concat!(env!("OUT_DIR"), "/icons.rs"));
    svg().data(data.as_bytes()).size(unit(size)).flex_shrink_0()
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
    pill_buttons: bool,
    pub(crate) jetbrains_icons: bool,
    zh: bool,
    secondary_button: Option<[Hsla; 4]>,
    pub tab_active: Hsla,
    pub border_strong: Hsla,
    pub bg: Hsla,
    pub sidebar: Hsla,
    pub card: Hsla,
    pub section: Hsla,
    pub chip: Hsla,
    pub terminal_surface: Hsla,
    pub modal: Hsla,
    pub panel: Hsla,
    pub context_menu: Hsla,
    pub menu_text: Hsla,
    pub menu_border: Hsla,
    pub titlebar: Hsla,
    pub outline: Hsla,
    pub info: Hsla,
    pub skill: Hsla,
    pub network_rx: Hsla,
    pub network_tx: Hsla,
    pub input: Hsla,
    pub input_focus: Hsla,
    pub(crate) input_focus_inset: Hsla,
    input_focus_outer: Hsla,
    pub overlay: Hsla,
    pub border_default: Hsla,
    pub accent_hover: Hsla,
    pub accent_active: Hsla,
    pub active: Hsla,
    pub focus_ring: Hsla,
    pub highlight: Hsla,
    pub accent_muted: Hsla,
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
    pub danger_action: Hsla,
    pub danger_hover: Hsla,
    pub danger_active: Hsla,
    pub on_danger: Hsla,
    pub elevated: Hsla,
    pub disabled_text: Hsla,
    pub danger: Hsla,
    pub danger_surface: Hsla,
    window_danger: Hsla,
    window_danger_text: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub warning_text: Hsla,
    pub warning_surface: Hsla,
    pub purple: Hsla,
    pub cyan: Hsla,
}

impl Global for Palette {}
impl Palette {
    pub(crate) fn focused_field(self, field: Stateful<Div>, id: &'static str) -> Stateful<Div> {
        field
            .child(
                div()
                    .id(id)
                    .absolute()
                    .inset_0()
                    .rounded(unit(3.))
                    .border(unit(1.))
                    .border_color(self.input_focus_inset)
                    .test_support(),
            )
            .when(self.input_focus_outer.a > 0., |d| {
                d.shadow(vec![
                    BoxShadow::new(unit(0.), unit(2.), self.input_focus_outer)
                        .blur_radius(unit(6.))
                        .spread_radius(unit(1.)),
                ])
            })
    }

    pub(crate) fn field_hover_border(self) -> Hsla {
        theme::mix(self.border, self.text, 0.35)
    }

    pub fn with_preferences(mut self, prefs: &Value, config: &Value) -> Self {
        self.apply_config(config);
        self.zh = prefs["locale"] != "enUS";
        self.jetbrains_icons = prefs["fileIconTheme"] == "jetbrains";
        self.pill_buttons = prefs["pillButtons"] == true;
        self.tab_active = if config["baseThemeId"] == "codex"
            || config["codeThemeId"]
                .as_str()
                .is_some_and(|id| id.starts_with("iterm2-"))
        {
            theme::mix(self.titlebar, self.active, 0.25)
        } else if self.dark {
            self.panel
        } else if config["codeThemeId"] == "custom" {
            theme::mix(self.active, self.border_strong, 0.16)
        } else {
            self.bg
        };
        self
    }

    pub fn caption_colors(self, linux: bool, close: bool, hover: f32) -> (Hsla, Hsla) {
        let (bg, fg) = match (linux, close) {
            (true, true) => (self.window_danger, self.window_danger_text),
            (false, true) => (self.danger_surface, self.danger),
            (_, false) => (self.hover, self.text),
        };
        let idle = if linux {
            (self.elevated, self.muted)
        } else {
            (transparent_black(), self.text)
        };
        match hover {
            0. => idle,
            1. => (bg, fg),
            _ => (theme::mix(idle.0, bg, hover), theme::mix(idle.1, fg, hover)),
        }
    }

    fn button_radius(self, square: bool) -> Pixels {
        match (self.pill_buttons, square) {
            (false, _) => unit(4.),
            (true, true) => unit(12.),
            (true, false) => unit(9999.),
        }
    }

    fn secondary_colors(self) -> [Hsla; 4] {
        self.secondary_button.unwrap_or([
            Rgba::default().into(),
            self.hover,
            self.active,
            self.text,
        ])
    }

    pub fn action_button(self, id: impl Into<ElementId>) -> component::button::Button {
        component::button::Button::new(id).rounded(self.button_radius(false))
    }

    pub fn panel_button(
        self,
        id: impl Into<ElementId>,
        zh: bool,
        w: &Window,
    ) -> component::button::Button {
        use component::button::ButtonVariants;
        let size = panel_size(zh, w);
        self.action_button(id)
            .ghost()
            .h(unit(32.))
            .min_w(unit(72.))
            .px(unit(12.))
            .gap(unit(6.))
            .text_size(text(size))
            .line_height(text(size))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.muted)
    }

    pub fn status_indicator(self, status: &str, scale: f32) -> Div {
        let color = match status {
            "connected" => self.success,
            "connecting" => self.warning,
            "error" | "closed" | "disconnected" => self.danger,
            _ => self.faint,
        };
        let glow = |radius, opacity| {
            BoxShadow::new(unit(0.), unit(0.), color.opacity(opacity))
                .blur_radius(unit(radius * scale))
        };
        let dot = div()
            .size(unit(5. * scale))
            .rounded_full()
            .flex_none()
            .bg(color);
        match status {
            "connected" => dot.shadow(vec![glow(4., 0.9), glow(10., 0.68)]),
            "connecting" | "error" | "closed" | "disconnected" => dot.shadow(vec![glow(6., 0.35)]),
            _ => dot,
        }
    }

    pub fn message_border(self) -> Hsla {
        theme::mix(self.border, self.outline, 0.36)
    }
    pub fn icon_button(self, id: impl Into<ElementId>) -> component::button::Button {
        component::button::Button::new(id).rounded(self.button_radius(true))
    }

    pub fn close_button(
        self,
        id: &'static str,
        compact: bool,
        cx: &App,
    ) -> component::button::Button {
        use component::button::{Button, ButtonCustomVariant, ButtonVariants};
        let (side, radius, glyph) = if compact {
            (24., 4., 14.)
        } else {
            (28., 6., 16.)
        };
        Button::new(id)
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(self.faint)
                    .hover(self.danger_surface)
                    .hover_foreground(self.danger)
                    .active(self.danger_surface),
            )
            .border_0()
            .rounded(unit(radius))
            .size(unit(side))
            .p_0()
            .child(icon("window-app-close", glyph - 4., self.faint))
    }

    fn base_css(name: &str) -> &'static str {
        match name {
            "fileterm-light" | "default-light" => {
                include_str!("../../tauri/src/renderer/styles/tokens/fileterm-light.css")
            }
            "codex-dark" => include_str!("../../tauri/src/renderer/styles/tokens/codex-dark.css"),
            "codex-light" => include_str!("../../tauri/src/renderer/styles/tokens/codex-light.css"),
            _ => include_str!("../../tauri/src/renderer/styles/tokens/fileterm-dark.css"),
        }
    }

    pub(crate) fn preview_color(name: &str, key: &str) -> Hsla {
        theme::token(Self::base_css(name), key)
    }

    pub fn new(name: &str) -> Self {
        let css = Self::base_css(name);
        let dark = !name.ends_with("light");
        Self::from_tokens(css, dark, name == "fileterm-dark" || name == "default")
    }

    fn from_tokens(css: &str, dark: bool, sidebar_title: bool) -> Self {
        let color = |key| theme::token(css, key);
        // Skins can inherit FileTerm's terminal, focus and window control colors.
        let inherited = if dark {
            include_str!("../../tauri/src/renderer/styles/tokens/fileterm-dark.css")
        } else {
            include_str!("../../tauri/src/renderer/styles/tokens/fileterm-light.css")
        };
        let control = |key| {
            if css.contains(&format!("--ref-{key}:")) {
                color(key)
            } else {
                theme::token(inherited, key)
            }
        };
        Self {
            dark,
            pill_buttons: false,
            jetbrains_icons: false,
            zh: false,
            secondary_button: css.contains("--ref-action-secondary-bg:").then(|| {
                [
                    color("action-secondary-bg"),
                    color("action-secondary-hover"),
                    color("action-secondary-active"),
                    color("action-secondary-text"),
                ]
            }),
            tab_active: color(if dark {
                "surface-panel"
            } else {
                "surface-canvas"
            }),
            border_strong: color("border-strong"),
            bg: color("surface-canvas"),
            sidebar: color("surface-sidebar"),
            card: color("surface-card"),
            section: color("surface-section"),
            chip: color("surface-chip"),
            terminal_surface: control("surface-terminal"),
            modal: color("surface-modal"),
            panel: color("surface-panel"),
            context_menu: color("surface-context-menu"),
            menu_text: color("text-context-menu"),
            menu_border: color("border-context-menu"),
            titlebar: color(if sidebar_title {
                "surface-sidebar"
            } else {
                "surface-titlebar"
            }),
            outline: color("focus-outline"),
            info: color("status-info"),
            skill: color("color-skill"),
            network_rx: color("color-network-rx"),
            network_tx: color("color-network-tx"),
            input: color("surface-input"),
            input_focus: color("surface-input-focus"),
            input_focus_inset: control("input-focus-inset"),
            input_focus_outer: control("input-focus-outer"),
            overlay: color("surface-overlay"),
            border_default: color("border-default"),
            accent_hover: color("action-primary-hover"),
            accent_active: color("action-primary-active"),
            active: color("surface-active"),
            focus_ring: color("accent-focus"),
            highlight: color("accent-secondary"),
            accent_muted: color("accent-muted"),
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
            danger_action: color("action-danger-bg"),
            danger_hover: color("action-danger-hover"),
            danger_active: color("action-danger-active"),
            on_danger: color("action-danger-text"),
            elevated: color("surface-elevated"),
            disabled_text: color("text-disabled"),
            danger: color("status-danger"),
            danger_surface: color("status-danger-bg"),
            window_danger: control("window-control-danger-bg"),
            window_danger_text: control("window-control-danger-text"),
            success: color("status-success"),
            warning: color("status-warning"),
            warning_text: color("status-warning-text"),
            warning_surface: color("status-warning-bg"),
            purple: color("color-ftp"),
            cyan: color("color-telnet"),
        }
    }

    pub fn install(self, prefs: &Value, cx: &mut App) {
        let ratio = scale::install(prefs);
        cx.set_global(self);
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
            t.font_size = px(16. * ratio);
            t.font_family = ui_font(prefs).family;
            t.mono_font_family = code_family(prefs);
            t.colors.background = self.bg;
            t.colors.foreground = self.text;
            t.colors.muted_foreground = self.faint;
            let [bg, hover, active, text] = self.secondary_colors();
            t.colors.button = bg;
            t.colors.button_hover = hover;
            t.colors.button_active = active;
            t.colors.button_foreground = text;
            t.colors.button_secondary = bg;
            t.colors.button_secondary_hover = hover;
            t.colors.button_secondary_active = active;
            t.colors.button_secondary_foreground = text;
            t.colors.button_danger = self.danger_action;
            t.colors.button_danger_hover = self.danger_hover;
            t.colors.button_danger_active = self.danger_active;
            t.colors.button_danger_foreground = self.on_danger;
            t.colors.button_primary = self.accent;
            t.colors.button_primary_hover = self.accent_hover;
            t.colors.button_primary_active = self.accent_active;
            t.colors.button_primary_foreground = self.on_accent;
            t.colors.primary = self.accent;
            t.colors.primary_hover = self.accent_hover;
            t.colors.primary_active = self.accent_active;
            t.colors.secondary_hover = self.hover;
            t.colors.secondary_active = self.active;
            t.colors.danger = self.danger_action;
            t.colors.danger_foreground = self.on_danger;
            t.colors.danger_hover = self.danger_hover;
            t.colors.danger_active = self.danger_active;
            t.colors.overlay = self.overlay;
            t.colors.caret = self.text;
            t.colors.selection = self.active;
            t.colors.title_bar = self.titlebar;
            t.colors.title_bar_border = self.border;
            t.colors.success = self.success;
            t.colors.warning = self.warning;
            t.colors.info = self.info;
            t.colors.sidebar = self.sidebar;
            t.colors.primary_foreground = self.on_accent;
            t.colors.border = self.border;
            t.colors.input = self.border;
            t.colors.ring = self.focus_ring;
            t.colors.list_hover = self.active;
            t.colors.list_active = self.active;
            t.colors.list_active_border = self.outline;
            t.colors.popover = self.context_menu;
            t.colors.popover_foreground = self.menu_text;
            t.colors.accent = self.active;
            t.colors.accent_foreground = self.text;
            t.colors.muted = self.section;
            t.colors.secondary = self.chip;
            t.colors.secondary_foreground = self.text;
        });
    }
}

fn panel_size(zh: bool, w: &Window) -> f32 {
    match (
        zh && !cfg!(target_os = "macos"),
        control_dpr(w.scale_factor()),
    ) {
        (true, 1.) => 13.,
        (true, 1.25 | 1.5) => 12.5,
        _ => 12.,
    }
}

// The kit sets its own text size inside the button, after the outer style.
#[derive(IntoElement)]
struct PanelLabel(SharedString);
impl RenderOnce for PanelLabel {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = text(panel_size(cx.global::<Palette>().zh, w));
        div()
            .min_w_0()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(size)
            .line_height(size)
            .font_weight(FontWeight::MEDIUM)
            .child(self.0)
    }
}
pub(crate) trait PanelButton {
    fn panel_label(self, label: impl Into<SharedString>) -> Self;
}
impl PanelButton for component::button::Button {
    fn panel_label(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.h(unit(32.))
            .min_w(unit(82.))
            .px(unit(12.))
            .gap(unit(6.))
            .accessibility_label(label.clone())
            .child(PanelLabel(label))
    }
}

#[cfg(test)]
mod tests {
    use super::{Palette, summary};

    #[gpui_kit::test]
    fn action_buttons_track_theme_changes(cx: &mut gpui_kit::TestAppContext) {
        let (_view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            for name in ["fileterm-dark", "fileterm-light", "codex-dark"] {
                let p = Palette::new(name);
                p.install(&serde_json::json!({}), cx);
                let theme = gpui_kit::component::Theme::global(cx);
                assert_eq!(theme.tokens.button_primary.background, p.accent.into());
                assert_eq!(
                    theme.tokens.button_primary_hover.background,
                    p.accent_hover.into()
                );
                assert_eq!(
                    theme.tokens.button_primary_active.background,
                    p.accent_active.into()
                );
                assert_eq!(theme.button_primary_foreground, p.on_accent);
                assert_eq!(
                    theme.tokens.button_danger.background,
                    p.danger_action.into()
                );
                assert_eq!(theme.button_danger_foreground, p.on_danger);
                assert_eq!(
                    theme.tokens.button.background,
                    theme.tokens.button_secondary.background
                );
                if name == "fileterm-light" {
                    assert_eq!(theme.button_secondary, gpui_kit::rgb(0xf1f2f4).into());
                } else {
                    assert_eq!(theme.button_secondary.a, 0.);
                    assert_eq!(theme.button_secondary_hover, p.hover);
                }
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    use serde_json::json;
    #[gpui_kit::test]
    fn mono_tracks_code_preferences(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            let palette = Palette::new("codex-dark");
            for (name, index) in [("Custom, Mono", 1), ("JetBrains Mono", 0)] {
                let prefs = serde_json::json!({"themeConfig":{"theme":{"fonts":{"code":name}}}});
                palette.install(&prefs, cx);
                let font = super::mono(cx);
                assert_eq!(font.family.as_ref(), name);
                assert_eq!(
                    font.fallbacks.unwrap().fallback_list()[index],
                    "Noto Sans SC"
                );
            }
        });
    }

    #[test]
    fn ui_font_keeps_custom_families_and_covers_windows_cjk() {
        let prefs = |name: &str| json!({"themeConfig":{"theme":{"fonts":{"ui":name}}}});
        assert_eq!(
            super::ui_font(&prefs("Custom UI")).family.as_ref(),
            "Custom UI"
        );
        if !cfg!(target_os = "macos") {
            for p in [json!({}), prefs(""), prefs("HarmonyOS Sans")] {
                let font = super::ui_font(&p);
                assert_eq!(font.family.as_ref(), "HarmonyOS Sans");
                assert_eq!(
                    font.fallbacks.unwrap().fallback_list()[0],
                    "HarmonyOS Sans SC"
                );
            }
        }
        if cfg!(windows) {
            let system = super::ui_font(&prefs("FileTerm.SystemUI."));
            assert_eq!(
                system.fallbacks.unwrap().fallback_list()[0],
                "Microsoft YaHei UI"
            );
            let custom = super::ui_font(&prefs("Custom UI"));
            assert_eq!(
                custom.fallbacks.unwrap().fallback_list(),
                &["Inter", "Noto Sans SC", "Segoe UI"]
            );
        }
    }
    #[test]
    fn button_shape_follows_preferences() {
        let p = Palette::new("codex-dark");
        for value in [json!(null), json!(false), json!("true"), json!(true)] {
            let theme =
                p.with_preferences(&json!({"pillButtons": value}), &serde_json::Value::Null);
            let pill = value == true;
            assert_eq!(
                theme.button_radius(false),
                super::px(if pill { 9999. } else { 4. })
            );
            assert_eq!(
                theme.button_radius(true),
                super::px(if pill { 12. } else { 4. })
            );
        }
    }

    #[test]
    fn built_in_themes_resolve_native_tokens() {
        for name in [
            "fileterm-dark",
            "fileterm-light",
            "codex-dark",
            "codex-light",
        ] {
            let p = Palette::new(name);
            assert_eq!(
                p.caption_colors(false, true, 1.),
                (p.danger_surface, p.danger)
            );
            assert_eq!(
                p.caption_colors(true, true, 1.),
                (gpui_kit::rgb(0xc42b1c).into(), gpui_kit::white())
            );
            assert_eq!(
                p.caption_colors(false, true, 0.5).0.a,
                p.danger_surface.a * 0.5
            );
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
