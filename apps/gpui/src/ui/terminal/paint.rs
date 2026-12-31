use super::engine::Color;
use super::{Terminal, nonzero};
use crate::ui::TerminalColors;
use crate::ui::unit;
use crate::{Palette, Workspace};
use alacritty_terminal::vte::ansi::CursorShape;
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::num::NonZeroU16;

pub(super) const LEFT: f32 = 14.;
pub(super) const TOP: f32 = 10.;
const SCROLLBAR: f32 = 14.;

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub rows: NonZeroU16,
    pub cols: NonZeroU16,
    pub width: f32,
    pub height: f32,
    font_size: f32,
    pub(super) bold_weight: FontWeight,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            rows: nonzero(24),
            cols: nonzero(80),
            width: 6.6,
            height: 14.4,
            font_size: 12.,
            bold_weight: FontWeight::BOLD,
        }
    }
}

pub(super) fn terminal_font(preferences: &Value, fonts: &TextSystem) -> Font {
    let configured = preferences["themeConfig"]["theme"]["fonts"]["code"]
        .as_str()
        .unwrap_or("");
    let (family, fallbacks) = match configured {
        // Chromium's default monospace stack reaches NSimSun before bundled CJK fonts.
        "" if cfg!(windows) => ("Consolas", ["Liberation Mono", "Courier New", "NSimSun"]),
        "" | "SF Mono" if cfg!(target_os = "macos") => {
            // CoreText doesn't always expose the face behind CSS ui-monospace.
            static NATIVE: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
            let family = *NATIVE.get_or_init(|| {
                let names = fonts.all_font_names();
                ["SF Mono", "SFMono-Regular"]
                    .into_iter()
                    .find(|name| names.iter().any(|n| n.as_str() == *name))
                    .unwrap_or("Menlo")
            });
            (family, ["Menlo", "Monaco", "PingFang SC"])
        }
        _ => return crate::ui::code_font(crate::ui::code_family(preferences)),
    };
    let names = fallbacks
        .into_iter()
        .filter(|name| *name != family)
        .chain(["JetBrains Mono", "Noto Sans SC"])
        .map(Into::into)
        .collect();
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(names)),
        ..font(family)
    }
}

fn cell_height(ascent: Pixels, descent: Pixels, factor: f64, scale: f32) -> f32 {
    // xterm measures the CSS font box first, then snaps the scaled line to device pixels.
    let height = f32::from(ascent).round() + f32::from(descent).abs().round();
    (f64::from((height * scale).ceil()) * factor)
        .floor()
        .max(1.) as f32
        / scale
}

pub(super) fn font_weight(preferences: &Value) -> FontWeight {
    match preferences["terminalFontWeight"].as_u64() {
        Some(500) => FontWeight::MEDIUM,
        Some(600) => FontWeight::SEMIBOLD,
        _ => FontWeight::NORMAL,
    }
}

impl Grid {
    pub(super) fn new(
        area: Size<Pixels>,
        font_size: f32,
        preferences: &Value,
        face: &mut Font,
        w: &Window,
    ) -> Self {
        // xterm measures a regular W even when terminal text uses a heavier weight.
        let fonts = w.text_system();
        let id = fonts.resolve_font(face);
        let size = px(font_size);
        let width = fonts
            .advance(id, size, 'W')
            .map(|advance| f32::from(advance.width))
            .unwrap_or(font_size * 0.6)
            .max(1.);
        let height = cell_height(
            fonts.ascent(id, size),
            fonts.descent(id, size),
            preferences["terminalLineHeight"].as_f64().unwrap_or(1.05),
            w.scale_factor(),
        );
        face.weight = font_weight(preferences);
        let cols = ((f32::from(area.width) - f32::from(unit(LEFT * 2. + SCROLLBAR))) / width)
            .floor() as u16;
        // The shell has already reserved the 40px dock within the 44px inset.
        let rows = ((f32::from(area.height) - f32::from(unit(TOP + 4.))) / height).floor() as u16;
        Self {
            rows: nonzero(rows),
            cols: nonzero(cols.max(2)),
            width,
            height,
            font_size,
            bold_weight: FontWeight::BOLD,
        }
    }

    fn match_rects(
        self,
        bounds: Bounds<Pixels>,
        top: usize,
        hit: super::Selection,
    ) -> impl Iterator<Item = Bounds<Pixels>> {
        let first = top.max(hit.anchor.0);
        let end = (top + usize::from(self.rows.get())).min(hit.head.0 + 1);
        (first..end).filter_map(move |line| {
            let left = if line == hit.anchor.0 {
                hit.anchor.1
            } else {
                0
            };
            let right = if line == hit.head.0 {
                hit.head.1.min(self.cols.get())
            } else {
                self.cols.get()
            };
            if right <= left {
                return None;
            }
            let mut rect = self.cell_bounds(bounds, (line - top) as u16, left);
            rect.size.width = px(self.width * f32::from(right - left));
            Some(rect)
        })
    }

    pub(super) fn cell_bounds(
        self,
        bounds: Bounds<Pixels>,
        row: u16,
        column: u16,
    ) -> Bounds<Pixels> {
        Bounds::new(
            bounds.origin
                + point(
                    unit(LEFT) + px(self.width * f32::from(column)),
                    unit(TOP) + px(self.height * f32::from(row)),
                ),
            size(px(self.width), px(self.height)),
        )
    }
}

pub(super) fn color(color: Color, p: &TerminalColors, default: Hsla) -> Hsla {
    match color {
        Color::Default => default,
        Color::Rgb(r, g, b) => rgb(u32::from_be_bytes([0, r, g, b])).into(),
        Color::Idx(i @ 0..=15) => p.ansi[i as usize],
        Color::Idx(i @ 16..=231) => {
            let i = i - 16;
            let v = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            rgb(u32::from_be_bytes([0, v(i / 36), v(i / 6 % 6), v(i % 6)])).into()
        }
        Color::Idx(i) => rgb(u32::from((i - 232) * 10 + 8) * 0x010101).into(),
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    fg: Hsla,
    bg: Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
}

struct Run {
    row: u16,
    col: u16,
    end: u16,
    text: String,
    style: Style,
    wide: bool,
}

fn runs(term: &Terminal, p: &TerminalColors, cursor: Option<(u16, u16)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let screen = term.screen();
    let (rows, cols) = screen.size();

    let top = term.viewport();
    let results = term
        .search
        .as_ref()
        .map(|s| s.results.as_slice())
        .unwrap_or_default();
    let mut hit = results.partition_point(|s| s.head.0 < top);
    let current = term.search.as_ref().map(|s| s.current);
    let mut lines = screen.rows(0, cols.get());
    for row in 0..rows.get() {
        let selected = term
            .selection
            .map(|s| s.columns(top + usize::from(row), cols.get()))
            .unwrap_or_default();
        let highlights = if screen.alternate_screen() {
            Vec::new()
        } else {
            super::highlight::ranges(&lines.next().unwrap_or_default())
        };
        let mut spans = highlights.iter().peekable();
        let mut offset = 0;
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            while spans.peek().is_some_and(|(range, _)| range.end <= offset) {
                spans.next();
            }
            let highlighted = spans.peek().filter(|(range, _)| range.contains(&offset));
            offset += cell.contents().len().max(1);
            let mut fg = if let Some((_, index)) = highlighted {
                p.ansi[*index as usize]
            } else if let Color::Idx(i @ 0..=7) = cell.fgcolor()
                && cell.bold()
            {
                p.ansi[i as usize + 8]
            } else {
                color(cell.fgcolor(), p, p.text)
            };
            let mut bg = color(cell.bgcolor(), p, p.bg);
            if cell.inverse() && highlighted.is_none() {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.dim() {
                fg = bg.blend(fg.opacity(0.5));
            }
            let pos = (top + usize::from(row), col);
            while results.get(hit).is_some_and(|s| s.head <= pos) {
                hit += 1
            }
            if results.get(hit).is_some_and(|s| s.anchor <= pos) {
                if Some(hit) == current {
                    bg = bg.blend(p.active_bg);
                    fg = p.active_text;
                } else {
                    bg = bg.blend(p.match_bg);
                }
            } else if selected.contains(&col) {
                bg = bg.blend(p.selection);
                fg = p.selected_text;
            }
            if cursor == Some((row, col)) {
                bg = p.cursor;
                fg = p.cursor_accent;
            }
            if !cell.has_contents() && bg == p.bg && !cell.underline() {
                continue;
            }
            let style = Style {
                fg,
                bg,
                bold: cell.bold(),
                italic: cell.italic(),
                underline: cell.underline(),
            };
            let content = if cell.has_contents() {
                cell.contents()
            } else {
                " "
            };
            let wide = cell.is_wide();
            // Give two-cell glyphs and combining sequences their own origin;
            // the fallback font's advance must never shift the following text.
            let standalone = wide || !content.is_ascii();
            if !standalone
                && let Some(run) = runs.last_mut()
                && !run.wide
                && run.row == row
                && run.end == col
                && run.style == style
            {
                run.end += 1;
                run.text.push_str(content);
            } else {
                runs.push(Run {
                    row,
                    col,
                    end: col.saturating_add(if wide { 2 } else { 1 }),
                    text: content.to_owned(),
                    style,
                    wide: standalone,
                });
            }
        }
    }
    runs
}

fn text_line(text: String, style: Style, grid: Grid, family: &Font, w: &Window) -> ShapedLine {
    let mut face = family.clone();
    if style.bold {
        face.weight = grid.bold_weight;
    }
    if style.italic {
        face.style = FontStyle::Italic;
    }
    let run = TextRun {
        len: text.len(),
        font: face,
        color: style.fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    w.text_system().shape_line(
        text.into(),
        px(grid.font_size),
        &[run],
        Some(px(grid.width)),
    )
}

pub(super) struct Preedit {
    line: ShapedLine,
    rect: Bounds<Pixels>,
    clip: Bounds<Pixels>,
}

impl Preedit {
    fn x(line: &ShapedLine, offset: usize) -> Pixels {
        let mut units = 0;
        for (index, ch) in line.text.char_indices() {
            if units >= offset {
                return line.x_for_index(index);
            }
            units += ch.len_utf16();
        }
        line.width()
    }

    pub(super) fn range_bounds(&self, range: std::ops::Range<usize>) -> Bounds<Pixels> {
        let x = |offset| self.rect.left() + Self::x(&self.line, offset);
        let left = self.clip.left();
        let right = self.clip.right().max(left + px(1.));
        let anchor = x(range.start).clamp(left, right - px(1.));
        Bounds::new(
            point(anchor, self.rect.top()),
            size(
                (x(range.end).min(right) - anchor).max(px(1.)),
                self.rect.size.height,
            ),
        )
    }

    pub(super) fn index_at(&self, point: Point<Pixels>) -> Option<usize> {
        if !self.rect.contains(&point) || !self.clip.contains(&point) {
            return None;
        }
        let index = self.line.index_for_x(point.x - self.rect.left())?;
        Some(self.line.text.get(..index)?.encode_utf16().count())
    }
}

impl Grid {
    pub(super) fn preedit(
        self,
        text: String,
        (family, color): (&Font, Hsla),
        caret: Bounds<Pixels>,
        bounds: Bounds<Pixels>,
        selection_end: usize,
        w: &Window,
    ) -> Preedit {
        let run = TextRun {
            len: text.len(),
            font: family.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = w
            .text_system()
            .shape_line(text.into(), px(self.font_size), &[run], None);
        // Only the actual IME selection scrolls the line, never a range query.
        let end = Preedit::x(&line, selection_end);
        let left = bounds.left() + unit(LEFT);
        let right = (bounds.right() - unit(LEFT + SCROLLBAR)).max(left + px(1.));
        let origin = caret
            .left()
            .min((right - line.width()).max(left))
            .min(right - end - px(1.));
        let rect = Bounds::new(
            point(origin, caret.top()),
            size(line.width(), caret.size.height),
        );
        let clip = Bounds::new(
            bounds.origin + point(unit(LEFT), px(0.)),
            size(
                (bounds.size.width - unit(LEFT * 2. + SCROLLBAR)).max(px(0.)),
                bounds.size.height,
            ),
        );
        Preedit { line, rect, clip }
    }
}

pub(super) fn surface(
    term: &Terminal,
    family: Font,
    colors: TerminalColors,
    focused: bool,
    blinking: bool,
    focus: FocusHandle,
    cx: &Context<Workspace>,
) -> impl IntoElement + use<> {
    let grid = term.grid;
    let p = *cx.global::<Palette>();
    let screen = term.screen();
    let cursor =
        (!screen.hide_cursor() && screen.scrollback() == 0 && (!blinking || term.cursor_visible))
            .then(|| screen.cursor_position());
    let style = screen.cursor_style().shape;
    let block = focused && matches!(style, CursorShape::Block | CursorShape::HollowBlock);
    let spans = runs(term, &colors, cursor.filter(|_| block));
    let cursor_color = colors.cursor;
    let bounds_cell = term.bounds.clone();
    let view = cx.entity();
    let scroll = screen.scrollback();
    let history = screen.scrollback_len();
    let active = term
        .search
        .as_ref()
        .and_then(|s| s.results.get(s.current))
        .copied();
    let top = term.viewport();
    let mut markers = Vec::new();
    if let Some(search) = &term.search {
        for hit in &search.results {
            if markers.last() != Some(&hit.anchor.0) {
                markers.push(hit.anchor.0)
            }
        }
    }
    let selecting = matches!(term.drag, Some(super::mouse::Drag::Selection { .. }));
    let composition = term.composition.clone();
    let selection = term.composition_selection.clone();
    let (row, col) = screen.cursor_position();
    canvas(
        move |bounds, _, _| bounds_cell.set(bounds),
        move |bounds, _, w, cx| {
            if focused {
                if selecting {
                    let owner = view.downgrade();
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                        if phase.capture() && e.dragging() && !bounds.contains(&e.position) {
                            let _ = owner.update(cx, |ws, cx| ws.terminal_move(e, w, cx));
                            cx.stop_propagation();
                        }
                    });
                }
                w.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
            }
            for span in spans {
                let mut cell = grid.cell_bounds(bounds, span.row, span.col);
                cell.size.width = px(grid.width * f32::from(span.end - span.col));
                if span.style.bg != colors.bg {
                    w.paint_quad(fill(cell, span.style.bg));
                }
                if span.style.underline {
                    let line = Bounds::new(
                        point(cell.left(), cell.bottom() - px(1.)),
                        size(cell.size.width, px(1.)),
                    );
                    w.paint_quad(fill(line, span.style.fg));
                }
                if !span.text.trim().is_empty() {
                    let line = text_line(span.text, span.style, grid, &family, w);
                    let _ = line.paint(cell.origin, cell.size.height, TextAlign::Left, None, w, cx);
                }
            }
            let row_count = history + usize::from(grid.rows.get());
            let marker = |row: usize| {
                Bounds::new(
                    point(
                        bounds.right() - unit(5.),
                        bounds.top()
                            + (bounds.size.height - unit(2.))
                                * (row as f32 / row_count as f32).min(1.),
                    ),
                    size(unit(5.), unit(2.)),
                )
            };
            for row in markers {
                w.paint_quad(fill(marker(row), colors.match_ruler));
            }
            if let Some(hit) = active {
                w.paint_quad(fill(marker(hit.anchor.0), colors.active_ruler));
                for rect in grid.match_rects(bounds, top, hit) {
                    w.paint_quad(outline(rect, colors.active_border, BorderStyle::Solid));
                }
            }
            let caret = grid.cell_bounds(bounds, row, col.min(grid.cols.get() - 1));
            if cursor.is_some() && !block {
                if !focused {
                    w.paint_quad(outline(caret, cursor_color, BorderStyle::Solid));
                } else if matches!(style, CursorShape::Underline) {
                    w.paint_quad(fill(
                        Bounds::new(
                            point(caret.left(), caret.bottom() - unit(2.)),
                            size(caret.size.width, unit(2.)),
                        ),
                        cursor_color,
                    ));
                } else {
                    w.paint_quad(fill(
                        Bounds::new(caret.origin, size(unit(2.), caret.size.height)),
                        cursor_color,
                    ));
                }
            }
            if focused && !composition.is_empty() {
                let preedit = grid.preedit(
                    composition,
                    (&family, p.text),
                    caret,
                    bounds,
                    selection.end,
                    w,
                );
                let selected = preedit.range_bounds(selection);
                let Preedit { line, rect, clip } = preedit;
                w.with_content_mask(Some(ContentMask { bounds: clip }), |w| {
                    w.paint_quad(fill(rect, p.panel));
                    w.paint_quad(fill(selected, p.accent.opacity(0.35)));
                    let _ = line.paint(rect.origin, rect.size.height, TextAlign::Left, None, w, cx);
                    w.paint_quad(fill(
                        Bounds::new(
                            point(rect.left(), rect.bottom() - px(1.)),
                            size(rect.size.width, px(1.)),
                        ),
                        p.accent,
                    ));
                });
            }
            if history > 0 && (scroll > 0 || bounds.contains(&w.mouse_position())) {
                let thumb = super::mouse::thumb(bounds, grid.rows.get(), history, scroll);
                w.paint_quad(fill(thumb, p.faint.opacity(0.6)).corner_radii(unit(4.)));
            }
        },
    )
    .size_full()
}

impl Workspace {
    pub(crate) fn terminal_frame(&self) -> Div {
        let dark = self.palette.dark
            && !self.store.preferences["theme"]
                .as_str()
                .is_some_and(|s| s.starts_with("codex"));
        let edge = |angle| {
            linear_gradient(
                angle,
                linear_color_stop(rgba(0x00000065), 0.),
                linear_color_stop(rgba(0x00000000), 1.),
            )
        };
        div().absolute().inset_0().when(dark, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(unit(11.))
                    .bg(edge(180.)),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(unit(11.))
                    .bg(edge(0.)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(unit(11.))
                    .bg(edge(90.)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(unit(11.))
                    .bg(edge(270.)),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Color, TerminalColors, color, rgb, runs};

    #[test]
    fn wrapped_match_outlines_clip_to_visible_rows() {
        use super::{Bounds, Grid, nonzero, px};
        let grid = Grid {
            rows: nonzero(2),
            cols: nonzero(10),
            width: 7.,
            ..Default::default()
        };
        let hit = super::super::Selection {
            column: false,
            anchor: (5, 8),
            head: (7, 3),
        };
        let widths = |top| {
            grid.match_rects(Bounds::default(), top, hit)
                .map(|r| r.size.width)
                .collect::<Vec<_>>()
        };
        assert_eq!(widths(5), vec![px(14.), px(70.)]);
        assert_eq!(widths(6), vec![px(70.), px(21.)]);
        assert_eq!(widths(7), vec![px(21.)]);
        assert!(widths(8).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn windows_terminal_matches_xterm_default_grid_and_respects_overrides() {
        use gpui_kit::{FontRun, PlatformTextSystem, TextSystem, px};
        use serde_json::json;
        use std::{borrow::Cow, sync::Arc};

        let system = Arc::new(gpui_platform_windows::isolated_text_system().unwrap());
        system
            .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
            .unwrap();
        let fonts = TextSystem::new(system.clone());
        let face = super::terminal_font(&json!({}), &fonts);
        let id = system.font_id(&face).unwrap();
        let size = px(12.);
        assert_eq!(face.family.as_ref(), "Consolas");
        for (scale, height) in [(1., 14.), (1.25, 18.), (1.5, 22.), (2., 29.)] {
            assert_eq!(
                super::cell_height(fonts.ascent(id, size), fonts.descent(id, size), 1.05, scale)
                    * scale,
                height
            );
        }
        if let Ok(cjk) = system.font_id(&gpui_kit::font("NSimSun")) {
            let line = system.layout_line(
                "界",
                size,
                &[FontRun {
                    font_id: id,
                    len: "界".len(),
                }],
            );
            assert_eq!(
                line.runs[0].glyphs[0].id,
                system.glyph_for_char(cjk, '界').unwrap()
            );
        }
        for (name, width, height) in [
            ("Consolas", 6.597_656_3, 14.),
            ("JetBrains Mono", 7.2, 16.),
            ("Cascadia Code", 7.03125, 14.),
        ] {
            let prefs = json!({"themeConfig":{"theme":{"fonts":{"code": name}}}});
            let font = super::terminal_font(&prefs, &fonts);
            assert_eq!(font, crate::ui::code_font(name.into()));
            let id = system.font_id(&font).unwrap();
            assert!(
                (f32::from(fonts.advance(id, size, 'W').unwrap().width) - width).abs() < 0.001,
                "{name}"
            );
            assert_eq!(
                super::cell_height(fonts.ascent(id, size), fonts.descent(id, size), 1.05, 1.),
                height,
                "{name}"
            );
        }
    }

    #[gpui_kit::test]
    fn terminal_cells_ignore_ui_zoom_but_follow_device_pixels(cx: &mut gpui_kit::TestAppContext) {
        use super::{Grid, px, size};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let palette = view.read(cx).palette;
            let mut prefs = view.read(cx).store.preferences.clone();
            for dpi in [1., 1.25, 1.5, 2.] {
                w.set_scale_factor(dpi);
                let mut baseline = None;
                for zoom in [100, 125, 200] {
                    prefs["uiZoomPercent"] = zoom.into();
                    palette.install(&prefs, cx);
                    let mut face = super::terminal_font(&prefs, w.text_system());
                    let grid = Grid::new(size(px(800.), px(600.)), 12., &prefs, &mut face, w);
                    assert_eq!(grid.font_size, 12.);
                    assert_eq!(grid.height * dpi, (grid.height * dpi).round());
                    assert_eq!(
                        *baseline.get_or_insert((grid.width, grid.height)),
                        (grid.width, grid.height)
                    );
                }
            }
            palette.install(&view.read(cx).store.preferences.clone(), cx);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn semantic_highlights_follow_wide_characters_and_skip_tui() {
        let mut term = super::super::parser(60);
        term.flush_output();
        let p = &TerminalColors::new(crate::ui::presets::base("fileterm", "dark"));
        term.process("版本 24.04".as_bytes());
        let output = runs(&term, p, None);
        let version = output.last().unwrap();
        assert_eq!((version.col, version.text.as_str()), (5, "24.04"));
        assert_eq!(version.style.fg, rgb(0xe879f9).into());
        term.process(b"\x1b[?1049h\x1b[H24.04");
        assert_eq!(runs(&term, p, None)[0].style.fg, rgb(0xe0e0e0).into());
        term.process(b"\x1b[?1049l");
        assert_eq!(term.screen().contents(), "版本 24.04");
    }

    #[gpui_kit::test]
    fn find_paints_all_matches_and_distinguishes_current(cx: &mut gpui_kit::TestAppContext) {
        let (_, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let mut term = super::super::parser(100);
            term.flush_output();
            term.process("中 demo DEMO".as_bytes());
            term.set_test_search(w, cx, "demo");
            let p = TerminalColors::new(crate::ui::presets::base("fileterm", "dark"));
            let spans = runs(&term, &p, None);
            let first = spans.iter().find(|r| r.col == 3).unwrap();
            let second = spans.iter().find(|r| r.col == 8).unwrap();
            assert_eq!(first.style.bg, p.match_bg);
            assert_eq!(second.style.bg, p.active_bg);
            assert_eq!(second.style.fg, p.active_text);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cjk_and_controls_preserve_absolute_columns() {
        let mut term = super::super::parser(6000);
        term.flush_output();
        term.process("login\r\x1b[2K\x1b[32m中a\x1b[0m!".as_bytes());
        let p = &TerminalColors::new(crate::ui::presets::base("fileterm", "dark"));
        let rows = runs(&term, p, None);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (rows[0].col, rows[0].end, rows[1].col, rows[2].col),
            (0, 2, 2, 3)
        );
        assert_eq!(rows[1].style.fg, rgb(0x10b981).into());
        assert_eq!(rows[2].style.fg, rgb(0xe0e0e0).into());
        assert_eq!(color(Color::Idx(196), p, p.bg), rgb(0xff0000).into());
    }
}
