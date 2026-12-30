use super::{Workspace, Write, engine::Color, paint};
use alacritty_terminal::{
    event::{Event, WindowSize},
    vte::ansi::{NamedColor, Rgb},
};
use gpui_kit::{Context, Rgba};
impl Workspace {
    pub(in crate::session) fn terminal_output(
        &mut self,
        id: &str,
        bytes: &[u8],
        cx: &mut Context<Self>,
    ) {
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        // Hidden panes can receive a query before their first layout.
        if bytes.contains(&0x1b) {
            term.flush_output();
        }
        let _ = term.screen.replies();
        let before = term.screen.deadline();
        term.process(bytes);
        if let Some(deadline) = term.screen.deadline()
            && before != Some(deadline)
        {
            let id = id.to_owned();
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(deadline.saturating_duration_since(std::time::Instant::now()))
                    .await;
                let _ = view.update(cx, |ws, cx| {
                    if let Some(term) = ws.sessions.screens.get_mut(&id)
                        && term.screen.deadline() == Some(deadline)
                    {
                        term.screen.finish_sync();
                        ws.send_replies(&id, cx);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        self.send_replies(id, cx);
    }
    fn send_replies(&mut self, id: &str, cx: &mut Context<Self>) {
        let term = &self.sessions.screens[id];
        let events = term.screen.replies();
        if events.is_empty() || self.store.locked || self.sessions.serial_busy(id) {
            return;
        }
        let Some(tab) = self.sessions.session_tabs().find(|tab| tab["id"] == id) else {
            return;
        };
        let term = &self.sessions.screens[id];
        let (rows, cols) = term.screen.size();
        let colors = &self.terminal_colors;
        let mut data = String::new();
        for event in events {
            let reply = match event {
                Event::PtyWrite(s) => s,
                Event::TextAreaSizeRequest(f) => f(WindowSize {
                    num_lines: rows.get(),
                    num_cols: cols.get(),
                    cell_width: term.grid.width.round() as u16,
                    cell_height: term.grid.height.round() as u16,
                }),
                Event::ColorRequest(i, f) => {
                    let color = match i {
                        0..=255 => paint::color(Color::Idx(i as u8), colors, colors.text),
                        n if n == NamedColor::Foreground as usize => colors.text,
                        n if n == NamedColor::Background as usize => colors.bg,
                        n if n == NamedColor::Cursor as usize => colors.cursor,
                        _ => continue,
                    };
                    let rgba = Rgba::from(color);
                    let channel = |v: f32| (v * 255.).round() as u8;
                    f(Rgb {
                        r: channel(rgba.r),
                        g: channel(rgba.g),
                        b: channel(rgba.b),
                    })
                }
                _ => continue,
            };
            data.push_str(&reply);
        }
        let input = Write::new(tab, &self.sessions.snapshot["sessions"][id], data, false);
        if let Some(input) = input
            && self.sessions.input.try_send(input).is_err()
        {
            self.show_error(
                super::tr(self.zh, "终端输入繁忙", "Terminal input busy").to_string(),
                cx,
            );
        }
    }
}
