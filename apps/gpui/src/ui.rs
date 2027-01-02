pub(crate) mod button;
pub(crate) use button::PanelButton;
pub mod confirm;
pub(crate) mod file_field;
mod file_icon;
pub mod presets;
pub(crate) mod secret_input;
pub mod segmented;
pub mod select;
pub mod selection;
mod terminal;
mod theme;
pub mod toggle;
pub(crate) mod typography;
use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};
use serde_json::Value;
pub use terminal::TerminalColors;

pub(crate) fn inline_notice(base: Div) -> Div {
    base.border_1().rounded(unit(4.))
}

pub(crate) fn compact_tip(value: impl Into<SharedString>, w: &mut Window, cx: &mut App) -> AnyView {
    let p = *cx.global::<Palette>();
    let value = value.into();
    component::tooltip::Tooltip::element(move |_, _| div().whitespace_normal().child(value.clone()))
        .text_size(text(11.))
        .line_height(text(14.85))
        .font_weight(FontWeight::MEDIUM)
        .bg(p.card)
        .text_color(p.text)
        .border_color(p.border)
        .max_w(unit(280.).min(w.viewport_size().width - unit(16.)))
        .px(unit(8.))
        .py(unit(6.))
        .rounded(unit(6.))
        .build(w, cx)
}

/// The kit's string tooltip uses its own typography. Name icon buttons here
/// and let callers supply a more specific accessible name afterwards.
pub(crate) fn button_tip(
    value: impl Into<SharedString>,
) -> impl FnOnce(component::button::Button) -> component::button::Button {
    let value = value.into();
    move |mut button| {
        button = button.accessibility_label(value.clone());
        button
            .interactivity()
            .tooltip(move |w, cx| compact_tip(value.clone(), w, cx));
        button
    }
}

pub fn menu_item(
    label: impl Into<SharedString>,
    shortcut: String,
) -> component::menu::PopupMenuItem {
    menu_caption(label.into(), shortcut, false)
}

pub(crate) fn menu_action(
    label: impl Into<SharedString>,
    danger: bool,
) -> component::menu::PopupMenuItem {
    menu_caption(label.into(), String::new(), danger)
}

fn menu_caption(
    label: SharedString,
    shortcut: String,
    danger: bool,
) -> component::menu::PopupMenuItem {
    let caption = label.clone();
    component::menu::PopupMenuItem::element(move |_, cx| {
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
            // The kit's danger flag only colors built-in labels.
            .when(danger, |d| d.text_color(cx.global::<Palette>().danger))
            .child(div().truncate().child(caption.clone()))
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
    button::Size::Small.font_size(p.zh, control_dpr(w.scale_factor()))
}

fn field_font_size(p: Palette, w: &Window) -> f32 {
    button::Size::Regular.font_size(p.zh, control_dpr(w.scale_factor()))
}

// The parent owns the border, focus ring and padding of composite fields.
pub(crate) fn embedded_input(
    state: &Entity<component::input::InputState>,
) -> component::input::Input {
    component::input::Input::new(state)
        .appearance(false)
        .bordered(false)
        .focus_bordered(false)
}

pub(crate) fn embedded_textarea(
    state: &Entity<component::input::TextareaState>,
) -> component::input::Textarea {
    component::input::Textarea::new(state)
        .appearance(false)
        .bordered(false)
}

pub(crate) fn form_input(
    state: &Entity<component::input::InputState>,
    p: Palette,
    w: &Window,
    cx: &App,
) -> component::input::Input {
    let focused = state.read(cx).focus_handle(cx).is_focused(w);
    // A custom kit Size also derives the font from the control height.
    p.input_surface(
        Styled::h(component::input::Input::new(state), unit(36.)).focus_bordered(false),
        focused,
    )
    .font_weight(FontWeight::NORMAL)
    .px(unit(10.))
    .py_0()
    .rounded(unit(4.))
    .text_size(text(field_font_size(p, w)))
}

/// A form field inside a table row or tool strip. Keep the shared focus
/// treatment without letting the toolkit derive font size from row height.
pub(crate) fn compact_input(
    state: &Entity<component::input::InputState>,
    p: Palette,
    w: &Window,
    cx: &App,
    height: f32,
) -> component::input::Input {
    Styled::h(form_input(state, p, w, cx), unit(height))
        .min_w_0()
        .px(unit(6.))
        .text_size(text(11.))
        .line_height(text(14.))
}

pub(crate) fn form_textarea(
    state: &Entity<component::input::TextareaState>,
    p: Palette,
    w: &Window,
    cx: &App,
) -> component::input::Textarea {
    let focused = state.read(cx).focus_handle(cx).is_focused(w);
    p.input_surface(
        component::input::Textarea::new(state)
            .bordered(false)
            .border_1(),
        focused,
    )
    .rounded(unit(4.))
    .text_size(text(field_font_size(p, w)))
}

#[cfg(target_os = "macos")]
pub(crate) use typography::detect_ui_family;
pub use typography::{code_family, code_font, mono, ui_font};

mod scale;
pub(crate) use scale::control_dpr;
pub use scale::{design, layout, unit};
pub fn text(size: f32) -> Rems {
    rems(size / 16.)
}

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    svg()
        .data(icon_data(name))
        .size(unit(size))
        .flex_shrink_0()
        .text_color(color)
}

fn icon_data(name: &'static str) -> &'static [u8] {
    let data: &str = include!(concat!(env!("OUT_DIR"), "/icons.rs"));
    data.as_bytes()
}

// Raw GPUI SVGs skip painting without an explicit color. Icon resolves the parent's current state.
pub(crate) fn inherited_icon(name: &'static str, size: f32) -> component::Icon {
    component::Icon::default()
        .data(icon_data(name))
        .size(unit(size))
}

pub fn tr(zh: bool, cn: &'static str, en: &'static str) -> &'static str {
    if zh { cn } else { en }
}

// Only the label is decoded, never the URL used for credentials or svn commands.
pub(crate) fn display_svn_address(address: &str) -> std::borrow::Cow<'_, str> {
    static ESCAPES: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new("(?i)(?:%[89a-f][0-9a-f])+|%20").unwrap());
    ESCAPES.replace_all(address, |m: &regex::Captures<'_>| {
        let bytes = m[0]
            .split('%')
            .skip(1)
            .map(|part| u8::from_str_radix(part, 16).unwrap())
            .collect();
        String::from_utf8(bytes)
            .ok()
            .filter(|text| {
                !text.chars().any(|c| {
                    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                })
            })
            .unwrap_or_else(|| m[0].to_owned())
    })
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
    } else if profile["type"] == "svn" {
        display_svn_address(string("remotePath")).into_owned()
    } else {
        format!("{}@{}", string("username"), string("host"))
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub(crate) editor: theme::EditorColors,
    pub(crate) diff_editor: theme::EditorColors,
    pub dark: bool,
    pill_buttons: bool,
    pub(crate) jetbrains_icons: bool,
    pub(crate) zh: bool,
    secondary_button: Option<[Hsla; 4]>,
    secondary_border: Option<Hsla>,
    pub tab_active: Hsla,
    pub border_strong: Hsla,
    pub bg: Hsla,
    pub sidebar: Hsla,
    pub card: Hsla,
    pub section: Hsla,
    pub chip: Hsla,
    pub toolbar: Hsla,
    pub success_surface: Hsla,
    terminal_magenta: Option<Hsla>,
    pub terminal_surface: Hsla,
    pub modal: Hsla,
    pub panel: Hsla,
    pub inset: Hsla,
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
    pub(crate) input_focus_outer: Hsla,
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
    pub(crate) fn input_surface<T: Styled>(self, field: T, focused: bool) -> T {
        if !focused {
            return field.bg(self.input).border_color(self.border);
        }
        // Native input widgets cannot host the inset overlay used by a select.
        self.focus_surface(field)
            .border_color(self.input_focus.blend(self.input_focus_inset))
    }
    fn focus_surface<T: Styled>(self, field: T) -> T {
        let field = field.bg(self.input_focus);
        if self.input_focus_outer.a == 0. {
            return field;
        }
        field.shadow(vec![
            BoxShadow::new(unit(0.), unit(2.), self.input_focus_outer)
                .blur_radius(unit(6.))
                .spread_radius(unit(1.)),
        ])
    }
    pub(crate) fn focused_field(self, field: Stateful<Div>, id: &'static str) -> Stateful<Div> {
        self.focus_surface(field).child(
            div()
                .id(id)
                .absolute()
                .inset_0()
                .rounded(unit(3.))
                .border(unit(1.))
                .border_color(self.input_focus_inset)
                .test_support(),
        )
    }

    pub(crate) fn terminal_magenta(self) -> Hsla {
        self.terminal_magenta.unwrap_or(self.skill)
    }

    pub(crate) fn hover_color(self, from: Hsla, to: Hsla, amount: f32) -> Hsla {
        // HSL hue interpolation sweeps through green when starting from gray.
        theme::mix(from, to, amount)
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

    pub(crate) fn button_radius(self, square: bool) -> Pixels {
        match (self.pill_buttons, square) {
            (false, _) => unit(4.),
            (true, true) => unit(12.),
            (true, false) => unit(9999.),
        }
    }

    pub(crate) fn secondary_colors(self) -> [Hsla; 4] {
        self.secondary_button.unwrap_or([
            Rgba::default().into(),
            self.hover,
            self.active,
            self.text,
        ])
    }

    pub(crate) fn secondary_border(self) -> Hsla {
        self.secondary_border.unwrap_or(self.border)
    }

    pub fn action_button(self, id: impl Into<ElementId>) -> component::button::Button {
        component::button::Button::new(id).rounded(self.button_radius(false))
    }

    pub(crate) fn flat_button(
        self,
        id: impl Into<ElementId>,
        cx: &App,
    ) -> component::button::Button {
        use component::button::{ButtonCustomVariant, ButtonVariants};
        self.icon_button(id).custom(
            ButtonCustomVariant::new(cx)
                .foreground(self.text)
                .hover(self.hover)
                .active(self.active),
        )
    }

    pub(crate) fn serial_button(
        self,
        id: impl Into<ElementId>,
        cx: &App,
    ) -> component::button::Button {
        self.flat_button(id, cx)
            .bg(self.input)
            .border_1()
            .border_color(self.border)
            .h(unit(23.))
            .px(unit(7.))
            .rounded(unit(5.))
            .text_size(text(11.))
    }

    pub fn panel_button(
        self,
        id: impl Into<ElementId>,
        zh: bool,
        w: &Window,
    ) -> component::button::Button {
        use component::button::ButtonVariants;
        let size = button::Size::Panel.font_size(zh, control_dpr(w.scale_factor()));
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

    pub fn close_button(self, id: impl Into<ElementId>, compact: bool) -> base::Button {
        self.style_close(base::Button::new(id), compact)
    }

    // DialogClose supplies its own button so cancellation stays scoped to that dialog.
    fn style_close(self, button: base::Button, compact: bool) -> base::Button {
        let (side, radius, glyph) = if compact {
            (24., 4., 10.)
        } else {
            (28., 6., 12.)
        };
        let highlight = |s: StyleRefinement| s.bg(self.danger_surface).text_color(self.danger);
        button
            .flex_none()
            .cursor_pointer()
            .rounded(unit(radius))
            .size(unit(side))
            .text_color(self.faint)
            .hover(highlight)
            .active(highlight)
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), self.danger).spread_radius(unit(2.)),
                ])
            })
            .styles(|s| s.disabled(|s| s.opacity(0.4).cursor_not_allowed()))
            .child(inherited_icon("window-app-close", glyph))
    }

    fn base_css(name: &str) -> &'static str {
        match name {
            "fileterm-light" | "default-light" => {
                include_str!("../../../assets/styles/tokens/fileterm-light.css")
            }
            "codex-dark" => include_str!("../../../assets/styles/tokens/codex-dark.css"),
            "codex-light" => include_str!("../../../assets/styles/tokens/codex-light.css"),
            _ => include_str!("../../../assets/styles/tokens/fileterm-dark.css"),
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
            include_str!("../../../assets/styles/tokens/fileterm-dark.css")
        } else {
            include_str!("../../../assets/styles/tokens/fileterm-light.css")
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
            editor: theme::EditorColors::new(css, dark),
            // ChangeDiff reads Monaco theme tokens in both light and dark mode.
            diff_editor: theme::EditorColors {
                background: control("monaco-editor-bg"),
                foreground: control("monaco-editor-foreground"),
                number: control("monaco-line-number"),
                active_number: control("monaco-line-number-active"),
                active_line: None,
            },
            pill_buttons: false,
            jetbrains_icons: false,
            zh: false,
            secondary_border: css
                .contains("--ref-action-secondary-border:")
                .then(|| color("action-secondary-border")),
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
            toolbar: control("surface-toolbar"),
            success_surface: control("status-success-bg"),
            terminal_magenta: css
                .contains("--ref-terminal-magenta:")
                .then(|| color("terminal-magenta")),
            terminal_surface: control("surface-terminal"),
            modal: color("surface-modal"),
            panel: color("surface-panel"),
            inset: control("surface-inset"),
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
            // PopupMenu and Select inset their row radius by the 4px popup padding.
            t.radius = unit(11.);
            t.font_family = ui_font(prefs).family;
            t.mono_font_family = code_family(prefs);
            let style = &mut std::sync::Arc::make_mut(&mut t.highlight_theme).style;
            style.editor_background = Some(self.editor.background);
            style.editor_gutter_background = Some(self.editor.background);
            style.editor_active_line = self.editor.active_line;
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
            #[cfg(target_os = "macos")]
            let selection = theme::text_selection(self.dark).unwrap_or(self.active);
            #[cfg(not(target_os = "macos"))]
            let selection = self.active;
            t.colors.selection = selection;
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
                let style = &theme.highlight_theme.style;
                assert_eq!(style.editor_background, Some(p.editor.background));
                assert_eq!(style.editor_gutter_background, style.editor_background);
                assert_eq!(style.editor_active_line, p.editor.active_line);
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
        if cfg!(target_os = "macos") {
            let default = super::ui_font(&json!({}));
            assert!(matches!(
                default.family.as_ref(),
                "SF Pro Text" | "PingFang SC" | ".SystemUIFont"
            ));
            assert_eq!(default, super::ui_font(&prefs("")));
            for p in [prefs("SF Pro Text"), prefs("FileTerm.SystemUI.")] {
                let font = super::ui_font(&p);
                assert_eq!(font.family.as_ref(), ".SystemUIFont");
                assert_eq!(font.fallbacks.unwrap().fallback_list()[0], "PingFang SC");
            }
        } else {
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
    fn svn_address_only_decodes_display_text_once() {
        let url = "https://repo.test/%E7%A0%94%20A%2FB%25/%ff/%E2%80%AE";
        let p = json!({"type":"svn","remotePath":url});
        assert_eq!(
            summary(&p, false),
            "https://repo.test/研 A%2FB%25/%ff/%E2%80%AE"
        );
        assert_eq!(summary(&p, true), "••••@••••");
        assert_eq!(p["remotePath"], url);
    }

    #[test]
    fn connection_card_summary_respects_mask() {
        let p = json!({"host":"server.example","username":"demo","type":"ssh"});
        assert_eq!(summary(&p, false), "demo@server.example");
        assert_eq!(summary(&p, true), "••••@••••");
        let svn = json!({"type":"svn","remotePath":"https://svn.example.com/docs","host":"svn.example.com"});
        assert_eq!(summary(&svn, false), "https://svn.example.com/docs");
        assert_eq!(summary(&svn, true), "••••@••••");
        assert_eq!(
            summary(&json!({"type":"serial","devicePath":"COM3"}), false),
            "COM3 · 115200 baud · 8N1"
        );
    }
}
