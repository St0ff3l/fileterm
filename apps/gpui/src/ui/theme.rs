use super::Palette;
use gpui_kit::{Hsla, Rgba, rgb};
use serde_json::Value;

// A WebView uses the system text selection even when the app overrides its appearance.
#[cfg(target_os = "macos")]
pub(super) fn text_selection(dark: bool) -> Option<Hsla> {
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSColorSpace,
    };
    use std::cell::Cell;

    // SAFETY: Both names are immutable system constants available on the deployment target.
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    let appearance = NSAppearance::appearanceNamed(name)?;
    let result = Cell::new(None);
    appearance.performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
        if let Some(color) = NSColor::selectedTextBackgroundColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        {
            result.set(Some(
                Rgba {
                    r: color.redComponent() as f32,
                    g: color.greenComponent() as f32,
                    b: color.blueComponent() as f32,
                    a: color.alphaComponent() as f32,
                }
                .into(),
            ));
        }
    }));
    result.get()
}

pub(super) fn color(v: &Value) -> Option<Hsla> {
    parse(v.as_str()?)
}

fn parse(value: &str) -> Option<Hsla> {
    let value = value.trim();
    if value == "transparent" {
        return Some(Rgba::default().into());
    }
    if value.starts_with('#') {
        return Rgba::try_from(value).ok().map(Into::into);
    }
    let rgb = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let mut parts = rgb.split(',');
    let component = |s: &str, scale: f32| -> Option<f32> {
        let s = s.trim();
        let v = if let Some(percent) = s.strip_suffix('%') {
            percent.parse::<f32>().ok()? / 100.
        } else {
            s.parse::<f32>().ok()? / scale
        };
        v.is_finite().then(|| v.clamp(0., 1.))
    };
    let rgba = Rgba {
        r: component(parts.next()?, 255.)?,
        g: component(parts.next()?, 255.)?,
        b: component(parts.next()?, 255.)?,
        a: component(parts.next().unwrap_or("1"), 1.)?,
    };
    parts.next().is_none().then(|| rgba.into())
}

pub(super) fn token(css: &str, key: &str) -> Hsla {
    let value = css
        .split_once(&format!("--ref-{key}: "))
        .and_then(|(_, v)| v.split_once(';'))
        .map(|(v, _)| v.trim())
        .unwrap_or_else(|| panic!("Missing token {key}"));
    if value == "color-mix(in srgb, var(--ref-surface-canvas) 65%, var(--ref-surface-section))" {
        return mix(
            token(css, "surface-canvas"),
            token(css, "surface-section"),
            0.35,
        );
    }
    parse(value).unwrap_or_else(|| panic!("Unsupported token {key}: {value}"))
}

// CSS color-mix(in srgb) interpolates premultiplied channels.
pub(super) fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let x = a.a * (1. - t);
    let y = b.a * t;
    let alpha = x + y;
    if alpha == 0. {
        return a.into();
    }
    let channel = |l: f32, r: f32| (l * x + r * y) / alpha;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha,
    }
    .into()
}

#[derive(Clone, Copy)]
pub(crate) struct EditorColors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub number: Hsla,
    pub active_number: Hsla,
    pub active_line: Option<Hsla>,
}

impl EditorColors {
    pub(super) fn new(css: &str, dark: bool) -> Self {
        // file-editor-modal.tsx uses Monaco's stock vs theme in light mode.
        if !dark {
            return Self {
                background: rgb(0xffffff).into(),
                foreground: rgb(0x333333).into(),
                number: rgb(0x237893).into(),
                active_number: rgb(0x0b216f).into(),
                active_line: None,
            };
        }
        Self {
            background: token(css, "monaco-editor-bg"),
            foreground: token(css, "monaco-editor-foreground"),
            number: token(css, "monaco-line-number"),
            active_number: token(css, "monaco-line-number-active"),
            active_line: Some(token(css, "monaco-line-highlight")),
        }
    }

    fn apply(&mut self, theme: &Value) {
        // theme-config.ts resolves the terminal colors over the static FileTerm CSS.
        let overrides = &theme["overrides"];
        let read = |key: &str| {
            color(&overrides[format!("--monaco-{key}")])
                .or_else(|| color(&overrides[format!("--ref-monaco-{key}")]))
        };
        for (key, slot, fallback) in [
            (
                "editor-bg",
                &mut self.background,
                color(&theme["terminal"]["background"]),
            ),
            (
                "editor-foreground",
                &mut self.foreground,
                color(&theme["terminal"]["foreground"]),
            ),
            ("line-number", &mut self.number, None),
            ("line-number-active", &mut self.active_number, None),
        ] {
            if let Some(c) = read(key).or(fallback) {
                *slot = c;
            }
        }
        self.active_line = read("line-highlight").or(self.active_line);
    }
}

fn action_text(bg: Hsla, card: Hsla) -> Hsla {
    let ink = rgb(0x1a1c1f);
    let luminance = |c: Rgba| {
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        linear(c.r) * 0.2126 + linear(c.g) * 0.7152 + linear(c.b) * 0.0722
    };
    let l = luminance(Rgba::from(card).blend(bg.into())) + 0.05;
    let white = 1.05 / l;
    if white < 4.5 && l / (luminance(ink) + 0.05) > white {
        ink.into()
    } else {
        rgb(0xffffff).into()
    }
}

impl Palette {
    pub(crate) fn workspace_divider(self) -> Hsla {
        if self.dark {
            self.border_default
        } else {
            self.border
        }
    }

    pub(super) fn apply_config(&mut self, config: &Value) {
        if config["variant"] != if self.dark { "dark" } else { "light" } {
            return;
        }
        let theme = &config["theme"];
        if !theme["overrides"].is_object()
            && let Some((_, _, styles)) = super::presets::PRESETS
                .iter()
                .find(|(id, _, _)| config["codeThemeId"] == *id)
        {
            *self = Self::from_tokens(styles[usize::from(!self.dark)], self.dark, false);
            return;
        }
        if self.dark {
            self.editor.apply(theme);
        }
        self.diff_editor.apply(theme);
        self.terminal_magenta =
            color(&theme["terminal"]["ansi"]["magenta"]).or(self.terminal_magenta);
        let original = *self;
        let mut comparison = None;
        if config["codeThemeId"] != "fileterm" || theme["overrides"].is_object() {
            self.apply_compact(config);
            // FileTerm's historical CSS differs from the compact skin. Only
            // variables changed relative to the compact base replace that CSS.
            if config["codeThemeId"] == "custom" && config["baseThemeId"] == "fileterm" {
                let mut base = original;
                base.apply_compact(super::presets::base(
                    "fileterm",
                    if self.dark { "dark" } else { "light" },
                ));
                comparison = Some(base);
            }
        }
        let overrides = &theme["overrides"];
        macro_rules! apply {
            ($($key:literal => $field:ident),+ $(,)?)=>{$(
                if let Some(c)=color(&overrides[$key]){
                    self.$field=c;
                }else if comparison.is_some_and(|base|base.$field==self.$field){
                    self.$field=original.$field;
                }
            )+};
        }
        apply! {
            "--ref-border-strong"=>border_strong,
            "--ref-surface-canvas" => bg,
            "--ref-surface-sidebar" => sidebar,
            "--ref-surface-modal" => modal,
            "--ref-surface-terminal" => terminal_surface,
            "--ref-surface-panel" => panel,
            "--ref-surface-inset" => inset,
            "--ref-surface-card" => card,
            "--ref-surface-section" => section,
            "--ref-surface-chip" => chip,
            "--ref-surface-toolbar" => toolbar,
            "--ref-status-success-bg" => success_surface,
            "--ref-surface-overlay" => overlay,
            "--ref-surface-context-menu" => context_menu,
            "--ref-surface-titlebar" => titlebar,
            "--ref-surface-input" => input,
            "--ref-surface-input-focus" => input_focus,
            "--ref-input-focus-inset" => input_focus_inset,
            "--ref-input-focus-outer" => input_focus_outer,
            "--ref-surface-hover" => hover,
            "--ref-surface-active" => active,
            "--ref-text-primary" => text,
            "--ref-text-secondary" => muted,
            "--ref-text-muted" => faint,
            "--ref-text-context-menu" => menu_text,
            "--ref-border-context-menu" => menu_border,
            "--ref-border-subtle" => border,
            "--ref-border-default" => border_default,
            "--ref-accent-secondary" => highlight,
            "--ref-accent-muted" => accent_muted,
            "--ref-accent-focus" => focus_ring,
            "--ref-focus-outline" => outline,
            "--ref-action-primary-bg" => accent,
            "--ref-action-primary-text" => on_accent,
            "--ref-action-primary-active" => accent_active,
            "--ref-action-primary-hover" => accent_hover,
            "--ref-hero-primary-bg" => hero,
            "--ref-sidebar-navigation-highlight" => selected,
            "--ref-color-network-rx" => network_rx,
            "--ref-color-network-tx" => network_tx,
            "--ref-color-folder" => folder,
            "--ref-color-total" => total,
            "--ref-color-skill" => skill,
            "--ref-color-ftp" => purple,
            "--ref-color-telnet" => cyan,
            "--ref-action-danger-bg" => danger_action,
            "--ref-action-danger-hover" => danger_hover,
            "--ref-action-danger-active" => danger_active,
            "--ref-action-danger-text" => on_danger,
            "--ref-surface-elevated" => elevated,
            "--ref-text-disabled" => disabled_text,
            "--ref-status-danger" => danger,
            "--ref-status-danger-bg" => danger_surface,
            "--ref-window-control-danger-bg" => window_danger,
            "--ref-window-control-danger-text" => window_danger_text,
            "--ref-status-warning" => warning,
            "--ref-status-warning-text" => warning_text,
            "--ref-status-warning-bg" => warning_surface,
            "--ref-status-info" => info,
            "--ref-status-success" => success,
        }
        // Explicit semantic colors take precedence over their reference tokens.
        for (key, slot) in [
            ("--surface-toolbar", &mut self.toolbar),
            ("--status-success-bg", &mut self.success_surface),
            ("--action-primary-bg", &mut self.accent),
            ("--action-primary-hover", &mut self.accent_hover),
            ("--action-primary-active", &mut self.accent_active),
            ("--action-primary-text", &mut self.on_accent),
            ("--action-danger-bg", &mut self.danger_action),
            ("--action-danger-hover", &mut self.danger_hover),
            ("--action-danger-active", &mut self.danger_active),
            ("--action-danger-text", &mut self.on_danger),
        ] {
            if let Some(value) = color(&overrides[key]) {
                *slot = value;
            }
        }
        let mut secondary = self.secondary_colors();
        for (slot, state) in secondary.iter_mut().zip(["bg", "hover", "active", "text"]) {
            if let Some(value) = color(&overrides[format!("--action-secondary-{state}")])
                .or_else(|| color(&overrides[format!("--ref-action-secondary-{state}")]))
            {
                *slot = value;
            }
        }
        self.secondary_button = Some(secondary);
        self.secondary_border = color(&overrides["--action-secondary-border"])
            .or_else(|| color(&overrides["--ref-action-secondary-border"]))
            .or(self.secondary_border);
    }

    fn apply_compact(&mut self, config: &Value) {
        let theme = &config["theme"];
        let codex = config["baseThemeId"] == "codex";
        if let Some(surface) = color(&theme["surface"]) {
            let s = &theme["semanticColors"];
            let black = rgb(0).into();
            let white = rgb(0xffffff).into();
            self.bg = surface;
            self.card = color(&theme["surfaceSecondary"]).unwrap_or(self.card);
            self.panel = self.card;
            self.modal = self.card;
            let elevated = color(&theme["surfaceElevated"]).unwrap_or(self.card);
            self.elevated = elevated;
            self.sidebar = color(&theme["surfaceSidebar"]).unwrap_or(if codex || self.dark {
                self.card
            } else {
                elevated
            });
            self.toolbar = color(&theme["surfaceSidebar"]).unwrap_or(if !codex && !self.dark {
                surface
            } else {
                self.card
            });
            self.input = color(&theme["surfaceInput"]).unwrap_or(if codex || !self.dark {
                elevated
            } else {
                mix(surface, black, 0.1)
            });
            self.context_menu =
                color(&theme["surfaceContextMenu"]).unwrap_or(if codex && self.dark {
                    rgb(0x242424).into()
                } else {
                    elevated
                });
            self.titlebar = if codex {
                elevated
            } else if self.dark {
                self.card
            } else {
                surface
            };
            self.text = color(&theme["ink"]).unwrap_or(self.text);
            self.menu_text = self.text;
            if let Some(button) = &mut self.secondary_button {
                button[3] = self.text;
            }
            self.muted = color(&s["textSecondary"]).unwrap_or(self.muted);
            self.faint = mix(surface, self.muted, if self.dark { 0.68 } else { 0.72 });
            self.disabled_text = mix(surface, self.muted, if self.dark { 0.42 } else { 0.46 });
            self.border = self.text.opacity(if self.dark { 0.06 } else { 0.08 });
            self.border_default = self.text.opacity(if self.dark { 0.10 } else { 0.12 });
            self.menu_border = self.border_default;
            self.chip = self.text.opacity(if self.dark { 0.14 } else { 0.08 });
            self.inset = self.text.opacity(if self.dark { 0.05 } else { 0.03 });
            self.overlay = black.opacity(if self.dark { 0.62 } else { 0.32 });
            let accent = color(&theme["accent"]).unwrap_or(self.accent);
            self.input_focus = mix(self.input, accent, if self.dark { 0.12 } else { 0.08 });
            self.hover = match (codex, self.dark) {
                (true, true) => rgb(0x2a2a2a).into(),
                (_, true) => mix(elevated, white, 0.08),
                _ => mix(elevated, black, 0.055),
            };
            self.active = if codex {
                rgb(if self.dark { 0x333338 } else { 0xe4e4e7 }).into()
            } else {
                mix(elevated, accent, if self.dark { 0.18 } else { 0.12 })
            };
            self.section = match (codex, self.dark) {
                (true, true) => rgb(0x1d1d20).into(),
                (true, false) => rgb(0xf6f6f8).into(),
                (false, true) => mix(self.card, elevated, 0.2),
                (false, false) => rgb(0xf5f5f7).into(),
            };
            self.highlight = color(&s["secondary"]).unwrap_or(self.highlight);
            self.accent_muted = accent.opacity(if self.dark { 0.15 } else { 0.12 });
            self.outline = self.highlight;
            self.focus_ring = self.highlight.opacity(if self.dark { 0.28 } else { 0.24 });
            if !codex {
                self.folder = self.highlight
            }
            self.accent = color(&s["primaryAction"]).unwrap_or(accent);
            self.accent_active = mix(self.accent, black, if self.dark { 0.28 } else { 0.22 });
            self.danger_action = color(&s["dangerAction"])
                .unwrap_or_else(|| rgb(if self.dark { 0xc93b3b } else { 0xd32f2f }).into());
            self.on_danger = action_text(self.danger_action, self.card);
            self.danger_hover = mix(self.danger_action, black, 0.12);
            self.danger_active = mix(self.danger_action, black, 0.20);
            self.on_accent = action_text(self.accent, self.card);
            self.accent_hover = if !self.dark {
                mix(self.accent, black, 0.12)
            } else if self.accent == rgb(0x276bcc).into() {
                rgb(0x195cb9).into()
            } else {
                mix(self.accent, white, 0.15)
            };
            for (dst, key) in [
                (&mut self.danger, "error"),
                (&mut self.success, "success"),
                (&mut self.info, "info"),
                (&mut self.warning, "warning"),
                (&mut self.skill, "skill"),
                (&mut self.network_rx, "networkRx"),
                (&mut self.network_tx, "networkTx"),
                (&mut self.purple, "ftp"),
                (&mut self.cyan, "telnet"),
                (&mut self.total, "total"),
            ] {
                if let Some(c) = color(&s[key]) {
                    *dst = c;
                }
            }
            self.success_surface = self.success.opacity(if self.dark { 0.14 } else { 0.10 });
            self.warning_text = if self.dark && self.warning == Hsla::from(rgb(0xffcc00)) {
                rgb(0xe7c65b).into()
            } else {
                self.warning
            };
            self.warning_surface = self.warning.opacity(if self.dark { 0.08 } else { 0.10 });
            self.danger_surface = self.danger.opacity(if self.dark { 0.12 } else { 0.10 });
        }
    }
}

#[test]
fn file_editor_uses_resolved_monaco_colors() {
    let p = Palette::new("fileterm-dark")
        .with_preferences(&Value::Null, super::presets::base("fileterm", "dark"));
    assert_eq!(p.editor.background, Hsla::from(rgb(0x181818)));
    assert_eq!(p.editor.active_line, Some(rgb(0x161b22).into()));
    assert_eq!(p.editor.number, Hsla::from(rgb(0x5f6875)));
    let mut p = p;
    p.apply_config(&serde_json::json!({"variant":"dark","theme":{"overrides":{
        "--ref-monaco-editor-bg":"#111111", "--monaco-editor-bg":"#202020",
        "--monaco-line-number-active":"#abcdef"
    }}}));
    assert_eq!(p.editor.background, Hsla::from(rgb(0x202020)));
    assert_eq!(p.editor.active_number, Hsla::from(rgb(0xabcdef)));
}

#[test]
fn version_control_uses_toolbar_status_and_ansi_colors() {
    for mode in ["dark", "light"] {
        let base = super::presets::base("fileterm", mode);
        let mut p = Palette::new(&format!("fileterm-{mode}"));
        assert_eq!(p.terminal_magenta(), p.skill);
        p.apply_config(base);
        assert_eq!(
            Some(p.terminal_magenta()),
            color(&base["theme"]["terminal"]["ansi"]["magenta"])
        );
        assert_eq!(p.success_surface.a, if p.dark { 0.12 } else { 0.10 });
        p.apply_config(&serde_json::json!({"variant":mode, "theme":{"overrides":{
            "--ref-surface-toolbar":"#112233","--status-success-bg":"#123456"
        }}}));
        assert_eq!(p.toolbar, Hsla::from(rgb(0x112233)));
        assert_eq!(p.success_surface, Hsla::from(rgb(0x123456)));
    }
}

#[test]
fn button_and_status_colors_are_independent() {
    let mut p = Palette::new("fileterm-dark");
    assert_eq!(p.danger, Hsla::from(rgb(0xff5f57)));
    assert_eq!(p.danger_action, Hsla::from(rgb(0xc93b3b)));
    let prefs = serde_json::json!({"themeConfig":{"variant":"dark","codeThemeId":"fileterm","theme":{"overrides":{"--ref-action-danger-bg":"rgb(12, 34, 56)","--ref-surface-overlay":"rgba(0,0,0,35%)","--ref-status-danger":"rgba(1,2,3,NaN)"}}}});
    p.apply_config(&super::presets::resolve(&prefs, "fileterm", "dark"));
    assert_eq!(p.danger_action, Hsla::from(rgb(0x0c2238)));
    assert_eq!(p.overlay.a, 0.35);
    assert_eq!(p.danger, Hsla::from(rgb(0xff5f57)));
    assert_eq!(parse("transparent").unwrap().a, 0.);
}

#[test]
fn focus_inset_and_outer_shadow_can_be_overridden_independently() {
    let mut p = Palette::new("fileterm-dark");
    assert_eq!(p.input_focus_inset.a, 0.38);
    assert_eq!(p.input_focus_outer.a, 0.);
    let border = p.border;
    p.apply_config(&serde_json::json!({"variant":"dark","theme":{"overrides":{
        "--ref-input-focus-inset":"#abcdef",
        "--ref-input-focus-outer":"rgba(20,40,60,0.25)"
    }}}));
    assert_eq!(p.input_focus_inset, Hsla::from(rgb(0xabcdef)));
    assert_eq!(p.input_focus_outer.a, 0.25);
    assert_eq!(p.border, border);
}

#[test]
fn action_overrides_preserve_unrelated_states() {
    for variant in ["light", "dark"] {
        let mut p = Palette::new(&format!("fileterm-{variant}"));
        let original = p.secondary_colors();
        if p.dark {
            assert_eq!(p.secondary_border(), p.border);
        } else {
            assert_eq!(p.secondary_border().a, 0.);
        }
        p.apply_config(
            &serde_json::json!({"variant":variant, "theme":{"overrides":{
                "--ref-action-primary-bg":"#111111",
                "--action-primary-bg":"#eeeeee",
                "--action-primary-text":"#121212",
                "--ref-action-secondary-hover":"#333333",
                "--action-secondary-active":"#444444",
            "--ref-action-secondary-border":"#aaaaaa",
            "--action-secondary-border":"#888888",
                "--action-danger-text":"#555555"
            }}}),
        );
        assert_eq!(p.accent, Hsla::from(rgb(0xeeeeee)));
        assert_eq!(p.on_accent, Hsla::from(rgb(0x121212)));
        assert_eq!(p.on_danger, Hsla::from(rgb(0x555555)));
        assert_eq!(p.secondary_border(), Hsla::from(rgb(0x888888)));
        assert_eq!(
            p.secondary_colors(),
            [
                original[0],
                rgb(0x333333).into(),
                rgb(0x444444).into(),
                original[3]
            ]
        );
    }
}

#[test]
fn custom_surface_and_action_contrast() {
    let mut p = Palette::new("fileterm-dark");
    let config = serde_json::json!({"variant":"dark","codeThemeId":"custom","theme":{"surface":"#123456","accent":"#fff","ink":"#abcdef","semanticColors":{"networkRx":"#fedcba","error":"#ed3456"}}});
    p.apply_config(&config);
    assert_eq!(p.bg, Hsla::from(rgb(0x123456)));
    assert_eq!(p.on_accent, Hsla::from(rgb(0x1a1c1f)));
    assert_eq!(p.network_rx, Hsla::from(rgb(0xfedcba)));
    assert_eq!(p.danger_surface, Hsla::from(rgb(0xed3456)).opacity(0.12));
    assert_eq!(p.border.a, 0.06);
    p.apply_config(&serde_json::json!({"variant":"dark","theme":{"overrides":{"--ref-surface-canvas":"#1234","--ref-status-info":"oops"}}}));
    assert_eq!(p.bg, Hsla::from(gpui_kit::rgba(0x11223344)));
    assert_eq!(
        action_text(rgb(0x276bcc).into(), p.card),
        Hsla::from(rgb(0xffffff))
    );
}

#[test]
fn terminal_only_edit_preserves_historical_fileterm_surfaces() {
    for variant in ["light", "dark"] {
        let base = Palette::new(&format!("fileterm-{variant}"));
        let mut cfg = super::presets::base("fileterm", variant).clone();
        cfg["codeThemeId"] = "custom".into();
        cfg["theme"]["terminal"]["cursor"] = "#ABCDEF".into();
        let mut custom = base;
        custom.apply_config(&cfg);
        assert_eq!(base.hover, custom.hover);
        assert_eq!(base.border, custom.border);
        assert_eq!(base.section, custom.section);
        assert_eq!(base.danger_action, custom.danger_action);
    }
}
