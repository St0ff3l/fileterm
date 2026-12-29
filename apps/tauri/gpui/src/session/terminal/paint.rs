use super::{Terminal, nonzero};
use crate::ui::TerminalColors;
use crate::ui::unit;
use crate::{Palette, Workspace};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::num::NonZeroU16;
use vt100::{Color, CursorStyle};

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
    weight: FontWeight,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            rows: nonzero(24),
            cols: nonzero(80),
            width: 6.6,
            height: 14.4,
            font_size: 12.,
            weight: FontWeight::NORMAL,
        }
    }
}

impl Grid {
    pub(super) fn new(area: Size<Pixels>, font_size: f32, preferences: &Value, w: &Window) -> Self {
        let weight = match preferences["terminalFontWeight"].as_u64() {
            Some(500) => FontWeight::MEDIUM,
            Some(600) => FontWeight::SEMIBOLD,
            _ => FontWeight::NORMAL,
        };
        let font_size = f32::from(unit(font_size));
        let mut face = crate::ui::code_font(crate::ui::code_family(preferences));
        face.weight = weight;
        let fonts = w.text_system();
        let width = fonts
            .ch_advance(fonts.resolve_font(&face), px(font_size))
            .map(f32::from)
            .unwrap_or(font_size * 0.6)
            .max(1.);
        let factor = preferences["terminalLineHeight"].as_f64().unwrap_or(1.05) as f32;
        // Xterm rounds the line box to device pixels. Its default 12px font
        // occupies 18 device pixels on a 125% display.
        let scale = w.scale_factor();
        let height = (font_size * 1.2 * factor / 1.05 * scale).round().max(1.) / scale;
        let cols = ((f32::from(area.width) - f32::from(unit(LEFT * 2. + SCROLLBAR))) / width)
            .floor() as u16;
        // The shell has already reserved the 40px dock within the 44px inset.
        let rows = ((f32::from(area.height) - f32::from(unit(TOP + 4.))) / height).floor() as u16;
        Self {
            rows: nonzero(rows),
            cols: nonzero(cols),
            width,
            height,
            font_size,
            weight,
        }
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

fn color(color: Color, p: &TerminalColors, default: Hsla) -> Hsla {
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
    let selected = term.selection.and_then(|s| s.range());
    let top = term.viewport();
    let results = term
        .search
        .as_ref()
        .map(|s| s.results.as_slice())
        .unwrap_or_default();
    let mut hit = results.partition_point(|s| s.anchor.0 < top);
    let current = term.search.as_ref().map(|s| s.current);
    let mut lines = screen.rows(0, cols.get());
    for row in 0..rows.get() {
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
            } else if selected.as_ref().is_some_and(|s| s.contains(&pos)) {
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
    face.weight = if style.bold {
        FontWeight::BOLD
    } else {
        grid.weight
    };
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
    // DirectWrite's Consolas has a shorter ink box than Chromium's xterm
    // atlas. Keep the unscaled cell advance for input, selection and wrapping.
    let font_size = if cfg!(target_os = "windows") && family.family.as_ref() == "Consolas" {
        grid.font_size * 1.125
    } else {
        grid.font_size
    };
    w.text_system()
        .shape_line(text.into(), px(font_size), &[run], Some(px(grid.width)))
}

pub(super) fn surface(
    term: &Terminal,
    p: Palette,
    colors: TerminalColors,
    focused: bool,
    blinking: bool,
    focus: FocusHandle,
    cx: &Context<Workspace>,
) -> impl IntoElement + use<> {
    let grid = term.grid;
    let family = crate::ui::code_font(
        gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone(),
    );
    let screen = term.screen();
    let cursor =
        (!screen.hide_cursor() && screen.scrollback() == 0 && (!blinking || term.cursor_visible))
            .then(|| screen.cursor_position());
    let style = screen.cursor_style();
    let block = focused && matches!(style, CursorStyle::BlinkBlock | CursorStyle::SteadyBlock);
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
    let composition = term.composition.clone();
    let (row, col) = screen.cursor_position();
    canvas(
        move |bounds, _, _| bounds_cell.set(bounds),
        move |bounds, _, w, cx| {
            if focused {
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
                    let mut origin = cell.origin;
                    if cfg!(target_os = "windows") {
                        origin.y += px(grid.height / 12.);
                    }
                    let _ = line.paint(origin, cell.size.height, TextAlign::Left, None, w, cx);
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
                if let Some(row) = hit
                    .anchor
                    .0
                    .checked_sub(top)
                    .filter(|r| *r < usize::from(grid.rows.get()))
                {
                    let mut rect = grid.cell_bounds(bounds, row as u16, hit.anchor.1);
                    rect.size.width = px(grid.width * f32::from(hit.head.1 - hit.anchor.1));
                    w.paint_quad(outline(rect, colors.active_border, BorderStyle::Solid));
                }
            }
            let caret = grid.cell_bounds(bounds, row, col.min(grid.cols.get() - 1));
            if cursor.is_some() && !block {
                if !focused {
                    w.paint_quad(outline(caret, cursor_color, BorderStyle::Solid));
                } else if matches!(
                    style,
                    CursorStyle::BlinkUnderline | CursorStyle::SteadyUnderline
                ) {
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
                let composing = Style {
                    fg: p.text,
                    bg: p.panel,
                    bold: false,
                    italic: false,
                    underline: false,
                };
                let line = text_line(composition, composing, grid, &family, w);
                let rect = Bounds::new(caret.origin, size(line.width(), caret.size.height));
                w.paint_quad(fill(rect, p.panel));
                let _ = line.paint(rect.origin, rect.size.height, TextAlign::Left, None, w, cx);
                w.paint_quad(fill(
                    Bounds::new(
                        point(rect.left(), rect.bottom() - px(1.)),
                        size(rect.size.width, px(1.)),
                    ),
                    p.accent,
                ));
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
