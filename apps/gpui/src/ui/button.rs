//! Button sizes follow foundations.css. The kit styles its own inner label, so
//! setting a font size on the outer button alone does not change the text.
use super::{Palette, control_dpr, text, unit};
use gpui_kit::{component::button::Button, prelude::*, *};
use std::sync::LazyLock;

// .ft-btn:disabled. Legacy .flat-button and .primary-button use 0.5.
pub(crate) const DISABLED_OPACITY: f32 = 0.55;

#[derive(Clone, Copy)]
pub(crate) enum Size {
    Small,
    Panel,
    Regular,
    Large,
}

impl Size {
    pub(super) fn font_size(self, zh: bool, dpr: f32) -> f32 {
        let chinese = zh && cfg!(any(windows, target_os = "linux"));
        match (self, chinese, dpr) {
            (Self::Small, true, 1.25) => 11.5,
            (Self::Small, ..) => 11.,
            (Self::Panel, true, 1.) => 13.,
            (Self::Panel, true, 1.25 | 1.5) => 12.5,
            (Self::Panel, ..) => 12.,
            (Self::Regular, true, 1.) => 13.5,
            (Self::Regular, ..) => 13.,
            (Self::Large, ..) => 14.,
        }
    }

    pub(crate) fn label(self, value: impl Into<SharedString>) -> Label {
        Label {
            value: value.into(),
            size: self,
            weight: FontWeight::MEDIUM,
            shortcut: false,
        }
    }
}

#[derive(IntoElement)]
pub(crate) struct Label {
    value: SharedString,
    size: Size,
    weight: FontWeight,
    shortcut: bool,
}

impl Label {
    // Measure the alternative caption with the same font used for painting.
    pub(crate) fn width(&self, p: Palette, w: &Window) -> Pixels {
        self.advance(p, w).ceil()
    }

    pub(crate) fn advance(&self, p: Palette, w: &Window) -> Pixels {
        let mut style = w.text_style();
        style.font_weight = self.weight;
        let size = text(self.size.font_size(p.zh, control_dpr(w.scale_factor())));
        w.text_system()
            .shape_line(
                self.value.clone(),
                size.to_pixels(w.rem_size()),
                &[style.to_run(self.value.len())],
                None,
            )
            .width()
    }

    pub fn strong(mut self) -> Self {
        self.weight = FontWeight::SEMIBOLD;
        self
    }
    pub fn shortcut(mut self) -> Self {
        self.shortcut = true;
        self.weight = FontWeight::NORMAL;
        self
    }
}

impl RenderOnce for Label {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = text(
            self.size
                .font_size(cx.global::<Palette>().zh, control_dpr(w.scale_factor())),
        );
        div()
            .min_w_0()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(size)
            .line_height(size)
            .font_weight(self.weight)
            .child(AlignedText {
                value: self.value,
                center_ink: self.shortcut,
            })
    }
}

pub(crate) trait PanelButton: Sized {
    fn sized_label(self, size: Size, label: impl Into<SharedString>) -> Self;
    fn panel_label(self, label: impl Into<SharedString>) -> Self;
    fn compact_label(self, label: impl Into<SharedString>) -> Self;
    fn regular_label(self, label: impl Into<SharedString>) -> Self;
    fn toolbar_label(self, label: impl Into<SharedString>) -> Self {
        self.sized_label(Size::Small, label)
    }
}
impl PanelButton for Button {
    fn sized_label(self, size: Size, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.accessibility_label(label.clone())
            .child(size.label(label))
    }
    fn panel_label(self, label: impl Into<SharedString>) -> Self {
        self.h(unit(32.))
            .min_w(unit(72.))
            .px(unit(12.))
            .gap(unit(6.))
            .sized_label(Size::Panel, label)
    }
    fn compact_label(self, label: impl Into<SharedString>) -> Self {
        self.h(unit(28.))
            .px(unit(12.))
            .gap(unit(6.))
            .sized_label(Size::Small, label)
    }
    fn regular_label(self, label: impl Into<SharedString>) -> Self {
        self.h(unit(36.))
            .px(unit(20.))
            .gap(unit(8.))
            .sized_label(Size::Regular, label)
    }
}

// Like Tauri's AlignedLabel, adjust the baseline after layout. Only move
// the text, keeping the button, focus rectangle, and icon in their own boxes.
pub(super) struct AlignedText {
    value: SharedString,
    center_ink: bool,
}

impl AlignedText {
    pub(super) fn field(value: SharedString) -> Self {
        Self {
            value,
            center_ink: true,
        }
    }

    pub(super) fn button(value: SharedString) -> Self {
        Self {
            value,
            center_ink: false,
        }
    }
}

fn share_baseline(value: &str, center_ink: bool) -> bool {
    static LATIN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[\p{Latin}\p{M}\p{P}\p{N}\p{Zs}+]+$").unwrap());
    !center_ink && value.bytes().any(|b| b.is_ascii_lowercase()) && LATIN.is_match(value)
}

fn ink_center(line: &LineLayout, value: &str, latin: bool, cx: &App) -> Option<Pixels> {
    let fonts = cx.text_system();
    let size = line.font_size;
    if latin {
        let id = line.runs.first()?.font_id;
        let top = |c, fallback| {
            fonts
                .typographic_bounds(id, size, c)
                .ok()
                .map(|b| b.bottom())
                .filter(|h| !cfg!(target_os = "linux") && *h > px(0.))
                .unwrap_or(fallback)
        };
        let cap = top('H', fonts.cap_height(id, size));
        let lower = top('x', fonts.x_height(id, size));
        if cap > px(0.) && lower > px(0.) {
            return Some((cap + lower) / 4.);
        }
    }
    // Cosmic Text returns advances instead of glyph outlines. Preserve its
    // native line baseline when there is no usable ink measurement.
    if cfg!(target_os = "linux") {
        return None;
    }
    let mut limits: Option<(Pixels, Pixels)> = None;
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            let Some(ch) = value.get(glyph.index..).and_then(|s| s.chars().next()) else {
                continue;
            };
            if ch.is_whitespace() {
                continue;
            }
            let Ok(b) = fonts.typographic_bounds(run.font_id, size, ch) else {
                continue;
            };
            if b.size.height <= px(0.) {
                continue;
            }
            // Font design coordinates increase upwards from the baseline.
            let low = b.top() - glyph.position.y;
            let high = b.bottom() - glyph.position.y;
            limits = Some(limits.map_or((low, high), |(l, h)| (l.min(low), h.max(high))));
        }
    }
    limits.map(|(l, h)| (l + h) / 2.)
}

fn baseline(top: f32, bottom: f32, ink: f32, scale: f32, latin: bool) -> f32 {
    let target = ((top * scale).round() + (bottom * scale).round()) * 0.5 + ink * scale;
    let physical = if latin {
        (target - 0.5).ceil()
    } else {
        target.round()
    };
    physical / scale
}

impl Element for AlignedText {
    type RequestLayoutState = TextLayout;
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        w: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, TextLayout) {
        self.value.request_layout(id, inspector, w, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        mut bounds: Bounds<Pixels>,
        layout: &mut TextLayout,
        w: &mut Window,
        cx: &mut App,
    ) {
        let latin = share_baseline(&self.value, self.center_ink);
        if let [wrapped] = layout.line_layouts().as_slice() {
            let line = &wrapped.unwrapped_layout;
            if let Some(ink) = ink_center(line, &self.value, latin, cx) {
                let target = baseline(
                    bounds.top().into(),
                    bounds.bottom().into(),
                    ink.into(),
                    w.scale_factor(),
                    latin,
                );
                bounds.origin.y =
                    px(target) - (layout.line_height() + line.ascent - line.descent) / 2.;
            }
        }
        self.value.prepaint(id, inspector, bounds, layout, w, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut TextLayout,
        state: &mut (),
        w: &mut Window,
        cx: &mut App,
    ) {
        self.value
            .paint(id, inspector, bounds, layout, state, w, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{Size, baseline, share_baseline};
    #[test]
    fn control_sizes_follow_platform_language_and_effective_dpr() {
        for (dpr, zh) in [
            (1., [11., 13., 13.5, 14.]),
            (1.25, [11.5, 12.5, 13., 14.]),
            (1.5, [11., 12.5, 13., 14.]),
            (2., [11., 12., 13., 14.]),
        ] {
            for chinese in [false, true] {
                let expected = if chinese && cfg!(any(windows, target_os = "linux")) {
                    zh
                } else {
                    [11., 12., 13., 14.]
                };
                assert_eq!(
                    [Size::Small, Size::Panel, Size::Regular, Size::Large]
                        .map(|s| s.font_size(chinese, dpr)),
                    expected
                );
            }
        }
    }
    #[test]
    fn latin_baselines_share_descender_space_and_keycaps_center_as_one_label() {
        assert!(share_baseline("Import Folder", false));
        assert!(share_baseline("New Folder", false));
        for s in ["保存", "MCP / CLI", "连接 SSH", "6000"] {
            assert!(!share_baseline(s, false));
        }
        assert!(!share_baseline("Ctrl+Shift+T", true));
        for value in ["WebGL", "Regular (400)"] {
            assert!(!share_baseline(value, true));
            assert!(share_baseline(value, false));
        }
        assert_eq!(baseline(0., 13., 4., 1., true), 10.);
        assert_eq!(baseline(0., 13., 4., 1., false), 11.);
        for scale in [1., 1.25, 1.5, 2.] {
            let y = baseline(0.25, 13.75, 4.2, scale, false);
            assert!((y * scale - (y * scale).round()).abs() < 0.001);
        }
    }
}
