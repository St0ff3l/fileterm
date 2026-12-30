mod search;
mod selection;
pub(crate) mod vim;
pub(crate) use search::{HIGHLIGHT_LIMIT, Seek};
pub(crate) use selection::{Position, Selection};
pub(crate) fn nonzero(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v).unwrap_or(NonZeroU16::MIN)
}

use alacritty_terminal::{
    Term,
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    index::{Column, Line},
    term::{
        Config, TermMode,
        cell::{Cell as RawCell, Flags},
    },
    vte::ansi,
};
use std::{cell::RefCell, num::NonZeroU16, rc::Rc};

use alacritty_terminal::vte;

// Alacritty ignores DECSET 9. Observe private modes without keeping a second grid.
#[derive(Default)]
struct X10(Option<bool>);
impl vte::Perform for X10 {
    fn csi_dispatch(
        &mut self,
        params: &vte::Params,
        intermediates: &[u8],
        ignore: bool,
        action: char,
    ) {
        if ignore || intermediates != b"?" || !matches!(action, 'h' | 'l') {
            return;
        }
        for param in params {
            match param {
                [9] => self.0 = Some(action == 'h'),
                [1000 | 1002 | 1003] if action == 'h' => self.0 = None,
                _ => {}
            }
        }
    }
    fn esc_dispatch(&mut self, _: &[u8], _: bool, byte: u8) {
        if byte == b'c' {
            self.0 = None
        }
    }
}

struct Size(usize, usize);
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.0
    }
    fn screen_lines(&self) -> usize {
        self.0
    }
    fn columns(&self) -> usize {
        self.1
    }
}

#[derive(Default)]
struct Events {
    pub replies: Vec<Event>,
    pub title: Option<String>,
    pub bell: bool,
}
#[derive(Default, Clone)]
struct Listener(Rc<RefCell<Events>>);
impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let mut events = self.0.borrow_mut();
        match event {
            Event::PtyWrite(_) | Event::ColorRequest(..) | Event::TextAreaSizeRequest(_)
                if events.replies.len() < 256 =>
            {
                events.replies.push(event)
            }
            Event::Title(title) => {
                events.title = Some(
                    title
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(256)
                        .collect(),
                )
            }
            Event::ResetTitle => events.title = None,
            Event::Bell => events.bell = true,
            // OSC 52 must not read or overwrite the system clipboard.
            _ => {}
        }
    }
}
pub(crate) struct Screen {
    term: Term<Listener>,
    parser: ansi::Processor,
    modes: vte::Parser,
    x10: X10,
    events: Listener,
    limit: usize,
}
fn config(limit: usize) -> Config {
    Config {
        scrolling_history: limit.min((i32::MAX as usize) - 65536),
        default_cursor_style: ansi::CursorStyle {
            shape: ansi::CursorShape::Beam,
            blinking: true,
        },
        ..Config::default()
    }
}
impl Screen {
    pub fn new(limit: usize) -> Self {
        let events = Listener::default();
        let options = config(limit);
        Self {
            limit: options.scrolling_history,
            term: Term::new(options, &Size(24, 80), events.clone()),
            events,
            parser: Default::default(),
            modes: vte::Parser::new(),
            x10: X10::default(),
        }
    }
    pub fn deadline(&self) -> Option<std::time::Instant> {
        self.parser.sync_timeout().sync_timeout()
    }
    pub fn finish_sync(&mut self) {
        self.parser.stop_sync(&mut self.term);
    }
    pub fn replies(&self) -> Vec<Event> {
        std::mem::take(&mut self.events.0.borrow_mut().replies)
    }
    #[cfg(test)]
    pub fn process(&mut self, bytes: &[u8]) {
        self.advance(bytes, false);
    }
    pub fn advance(&mut self, bytes: &[u8], tracking: bool) -> usize {
        self.modes.advance(&mut self.x10, bytes);
        if !tracking || self.alternate_screen() {
            self.parser.advance(&mut self.term, bytes);
            return 0;
        }
        // Count evictions even when the history is already full. Limit temporary growth.
        let mut removed = 0;
        for chunk in bytes.chunks(4096) {
            let old = self.scrollback_len();
            if !self.alternate_screen() {
                self.term.grid_mut().update_history(self.limit + 4096);
            }
            self.parser.advance(&mut self.term, chunk);
            if self.alternate_screen() {
                self.term.set_options(config(self.limit));
                continue;
            }
            let new = self.scrollback_len();
            removed += new.saturating_sub(self.limit) + old.saturating_sub(new);
            self.term.grid_mut().update_history(self.limit);
        }
        removed
    }
    pub fn clear_display(&mut self, row: u16, col: u16) {
        let mut local: ansi::Processor = Default::default();
        if row > 0 {
            local.advance(&mut self.term, format!("\x1b[{row}S").as_bytes());
        }
        if self.term.screen_lines() > 1 {
            local.advance(&mut self.term, b"\x1b[2;1H\x1b[J");
        }
        local.advance(
            &mut self.term,
            format!("\x1b[1;{}H", col.saturating_add(1)).as_bytes(),
        );
        self.term.grid_mut().clear_history();
    }
    pub fn size(&self) -> (NonZeroU16, NonZeroU16) {
        (
            nonzero(self.term.screen_lines() as u16),
            nonzero(self.term.columns() as u16),
        )
    }
    pub fn set_size(&mut self, rows: NonZeroU16, cols: NonZeroU16) {
        self.term
            .resize(Size(rows.get() as usize, cols.get().max(2) as usize));
    }
    pub fn scrollback(&self) -> usize {
        self.term.grid().display_offset()
    }
    pub fn scrollback_len(&self) -> usize {
        self.term.history_size()
    }
    pub fn scrollback_capacity(&self) -> usize {
        if self.alternate_screen() {
            0
        } else {
            self.limit
        }
    }
    pub fn set_scrollback_capacity(&mut self, limit: usize) -> usize {
        let old = self.scrollback_len();
        let options = config(limit);
        self.limit = options.scrolling_history;
        self.term.set_options(options);
        old.saturating_sub(self.scrollback_len())
    }
    pub fn set_scrollback(&mut self, n: usize) {
        let delta = n.min(self.scrollback_len()) as i32 - self.scrollback() as i32;
        self.term.grid_mut().scroll_display(Scroll::Delta(delta));
    }
    pub fn cursor_position(&self) -> (u16, u16) {
        let p = self.term.grid().cursor.point;
        (p.line.0 as u16, p.column.0 as u16)
    }
    pub fn cursor_style(&self) -> ansi::CursorStyle {
        self.term.cursor_style()
    }
    pub fn hide_cursor(&self) -> bool {
        !self.term.mode().contains(TermMode::SHOW_CURSOR)
            || self.cursor_style().shape == ansi::CursorShape::Hidden
    }
    pub fn alternate_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }
    pub fn application_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }
    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }
    pub fn mouse_protocol_mode(&self) -> MouseProtocolMode {
        use MouseProtocolMode::*;
        if let Some(press) = self.x10.0 {
            return if press { Press } else { None };
        }
        let mode = self.term.mode();
        if mode.contains(TermMode::MOUSE_MOTION) {
            AnyMotion
        } else if mode.contains(TermMode::MOUSE_DRAG) {
            ButtonMotion
        } else if mode.contains(TermMode::MOUSE_REPORT_CLICK) {
            PressRelease
        } else {
            None
        }
    }
    pub fn mouse_protocol_encoding(&self) -> MouseProtocolEncoding {
        use MouseProtocolEncoding::*;
        let mode = self.term.mode();
        if mode.contains(TermMode::SGR_MOUSE) {
            Sgr
        } else if mode.contains(TermMode::UTF8_MOUSE) {
            Utf8
        } else {
            Default
        }
    }
    fn line(&self, row: u16) -> Line {
        Line(i32::from(row) - self.scrollback() as i32)
    }
    pub fn cell(&self, row: u16, col: u16) -> Option<Cell<'_>> {
        if row as usize >= self.term.screen_lines() || col as usize >= self.term.columns() {
            return None;
        }
        let raw = &self.term.grid()[self.line(row)][Column(col as usize)];
        let mut buf = [0; 4];
        let c = if raw.flags.contains(Flags::HIDDEN) {
            ' '
        } else {
            raw.c
        };
        let text = c.encode_utf8(&mut buf);
        let combined = raw
            .zerowidth()
            .filter(|_| !raw.flags.contains(Flags::HIDDEN))
            .map(|marks| {
                let mut value = text.to_owned();
                value.extend(marks);
                value
            });
        let len = text.len();
        Some(Cell {
            raw,
            buf,
            len,
            combined,
        })
    }
    pub fn row_wrapped(&self, row: u16) -> bool {
        self.term.grid()[self.line(row)][Column(self.term.columns() - 1)]
            .flags
            .contains(Flags::WRAPLINE)
    }
    fn text(&self, line: Line, start: u16, end: u16, keep: u16) -> String {
        let row = &self.term.grid()[line];
        let mut text = String::new();
        let mut last = 0;
        for col in start..end.min(self.term.columns() as u16) {
            let c = &row[Column(col as usize)];
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            if c.flags.contains(Flags::HIDDEN) {
                text.push(' ')
            } else {
                text.push(c.c);
                if let Some(marks) = c.zerowidth() {
                    text.extend(marks)
                }
            }
            if col < keep || c.c != ' ' || c.zerowidth().is_some() {
                last = text.len()
            }
        }
        text.truncate(last);
        text
    }
    pub fn cursor_line(&self) -> String {
        let (r, c) = self.cursor_position();
        self.text(Line(i32::from(r)), 0, self.term.columns() as u16, c)
    }
    pub fn contents_between(&self, row: u16, start: u16, last: u16, end: u16) -> String {
        debug_assert_eq!(row, last);
        let line = self.line(row);
        let keep = if end < self.term.columns() as u16
            && self.term.grid()[line][Column(end as usize)].c != ' '
        {
            end
        } else {
            0
        };
        self.text(line, start, end, keep)
    }
    pub fn rows(&self, start: u16, end: u16) -> impl Iterator<Item = String> + '_ {
        (0..self.term.screen_lines() as u16).map(move |row| {
            let line = self.line(row);
            let cursor = self.term.grid().cursor.point;
            self.text(
                line,
                start,
                end,
                if cursor.line == line {
                    cursor.column.0 as u16
                } else {
                    0
                },
            )
        })
    }
    #[cfg(test)]
    pub fn contents(&self) -> String {
        let mut result = String::new();
        for (row, line) in self.rows(0, self.term.columns() as u16).enumerate() {
            if row > 0 && !self.row_wrapped(row as u16 - 1) {
                result.push('\n')
            }
            result.push_str(&line);
        }
        result.trim_end_matches('\n').to_owned()
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseProtocolMode {
    None,
    Press,
    PressRelease,
    ButtonMotion,
    AnyMotion,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseProtocolEncoding {
    Default,
    Utf8,
    Sgr,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Default,
    Idx(u8),
    Rgb(u8, u8, u8),
}
impl From<ansi::Color> for Color {
    fn from(value: ansi::Color) -> Self {
        match value {
            ansi::Color::Named(n) if (n as usize) < 16 => Self::Idx(n as u8),
            ansi::Color::Indexed(i) => Self::Idx(i),
            ansi::Color::Spec(c) => Self::Rgb(c.r, c.g, c.b),
            _ => Self::Default,
        }
    }
}
pub struct Cell<'a> {
    raw: &'a RawCell,
    buf: [u8; 4],
    len: usize,
    combined: Option<String>,
}
impl Cell<'_> {
    pub fn contents(&self) -> &str {
        self.combined
            .as_deref()
            .unwrap_or_else(|| std::str::from_utf8(&self.buf[..self.len]).unwrap())
    }
    pub fn has_contents(&self) -> bool {
        self.contents() != " "
    }
    pub fn is_wide(&self) -> bool {
        self.raw.flags.contains(Flags::WIDE_CHAR)
    }
    pub fn is_wide_continuation(&self) -> bool {
        self.raw
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
    }
    pub fn inverse(&self) -> bool {
        self.raw.flags.contains(Flags::INVERSE)
    }
    pub fn bold(&self) -> bool {
        self.raw.flags.contains(Flags::BOLD)
    }
    pub fn italic(&self) -> bool {
        self.raw.flags.contains(Flags::ITALIC)
    }
    pub fn dim(&self) -> bool {
        self.raw.flags.contains(Flags::DIM)
    }
    pub fn underline(&self) -> bool {
        self.raw.flags.intersects(Flags::ALL_UNDERLINES)
    }
    pub fn fgcolor(&self) -> Color {
        self.raw.fg.into()
    }
    pub fn bgcolor(&self) -> Color {
        self.raw.bg.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pane_events_and_synchronized_output() {
        let mut screen = Screen::new(8);
        screen.process(b"\x1b]2;test\x07\x07\x1b]52;c;?\x07\x1b[6n");
        assert_eq!(screen.events.0.borrow().title.as_deref(), Some("test"));
        assert!(screen.events.0.borrow().bell);
        assert!(
            matches!(screen.replies().as_slice(),[Event::PtyWrite(reply)] if reply=="\x1b[1;1R")
        );
        assert!(screen.replies().is_empty());
        screen.process(b"\x1b[?2026hhidden");
        assert!(screen.deadline().is_some());
        assert_eq!(screen.contents(), "");
        screen.finish_sync();
        assert_eq!(screen.contents(), "hidden");
        assert!(screen.deadline().is_none());
    }
}
