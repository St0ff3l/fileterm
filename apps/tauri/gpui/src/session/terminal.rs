mod actions;
mod highlight;
mod input;
mod mouse;
mod paint;
#[cfg(all(test, windows))]
mod pty;
mod search;
mod selection;

use crate::{Workspace, tr};
use fileterm_lib::commands;
use gpui_kit::{
    component::{WindowExt, menu::ContextMenuExt},
    prelude::*,
    *,
};
use serde_json::Value;
use std::{cell::Cell, num::NonZeroU16, rc::Rc, time::Duration};

use paint::Grid;
use selection::Selection;

const FONT_SIZES_KEY: &str = "ui.terminal-font-sizes.v1";
const DEFAULT_FONT_SIZE: f32 = 12.;
const BLINK: Duration = Duration::from_millis(600);

fn nonzero(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v).unwrap_or(NonZeroU16::MIN)
}

pub(super) fn history_limit(preferences: &Value) -> usize {
    let interaction = &preferences["terminalInteraction"];
    if interaction["unlimitedScrollback"] == true {
        u32::MAX as usize
    } else {
        interaction["scrollbackLines"].as_u64().unwrap_or(6000) as usize
    }
}

pub(super) struct Terminal {
    parser: vt100::Parser,
    pending_output: Option<Vec<u8>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    grid: Grid,
    selection: Option<Selection>,
    drag: Option<mouse::Drag>,
    last_mouse: Option<(u16, u16)>,
    wheel: f32,
    profile: String,
    font_size: Option<f32>,
    cursor_visible: bool,
    pending_blink: bool,
    composition: String,
    search: Option<search::Search>,
}

pub(super) fn parser(limit: usize) -> Terminal {
    Terminal {
        parser: vt100::Parser::new(nonzero(24), nonzero(80), limit),
        pending_output: Some(Vec::new()),
        bounds: Rc::default(),
        grid: Grid::default(),
        selection: None,
        drag: None,
        last_mouse: None,
        wheel: 0.,
        profile: String::new(),
        font_size: None,
        cursor_visible: true,
        pending_blink: false,
        composition: String::new(),
        search: None,
    }
}

impl Terminal {
    pub(super) fn process(&mut self, bytes: &[u8]) {
        // The first snapshot can arrive before the terminal has bounds. Do
        // not wrap it at 80 columns: vt100 cannot reflow on the first resize.
        // Background tabs may stay hidden indefinitely, so bound the queue.
        if let Some(pending) = &mut self.pending_output {
            if pending.len().saturating_add(bytes.len()) <= 512 * 1024 {
                pending.extend_from_slice(bytes);
                return;
            }
            self.flush_output();
        }
        let alt = self.screen().alternate_screen();
        self.parser.process(bytes);
        self.cursor_visible = true;
        if alt != self.screen().alternate_screen() {
            self.selection = None;
            self.drag = None;
        }
    }

    fn flush_output(&mut self) {
        if let Some(pending) = self.pending_output.take() {
            self.parser.process(&pending);
        }
    }

    fn resize(&mut self, rows: NonZeroU16, cols: NonZeroU16) -> bool {
        if self.screen().size() == (rows, cols) && self.pending_output.is_none() {
            return false;
        }
        self.parser.screen_mut().set_size(rows, cols);
        self.flush_output();
        self.selection = None;
        self.drag = None;
        true
    }

    fn screen(&self) -> &vt100::Screen {
        self.parser.screen()
    }

    fn scroll(&mut self, rows: isize) {
        let offset = self.screen().scrollback().saturating_add_signed(rows);
        self.parser.screen_mut().set_scrollback(offset);
    }

    fn viewport(&self) -> usize {
        self.screen()
            .scrollback_len()
            .saturating_sub(self.screen().scrollback())
    }

    fn blink(&self) -> bool {
        use vt100::CursorStyle::*;
        !self.screen().hide_cursor()
            && self.screen().scrollback() == 0
            && matches!(
                self.screen().cursor_style(),
                Default | BlinkBlock | BlinkUnderline | BlinkVerticalBar
            )
    }
}

pub(super) struct Write {
    id: String,
    data: String,
    ime: bool,
    revision: Option<String>,
}

impl Write {
    fn new(tab: &Value, session: &Value, data: String, ime: bool) -> Option<Self> {
        if session["connected"] != true || data.is_empty() {
            return None;
        }
        // Only SSH and serial workers implement the revision-checked write receipt.
        let revision = match tab["sessionType"].as_str()? {
            "ssh" | "serial" => Some(session["aiSessionRevision"].as_str()?.to_owned()),
            "local" | "telnet" => None,
            _ => return None,
        };
        Some(Self {
            id: tab["id"].as_str()?.to_owned(),
            data,
            ime,
            revision,
        })
    }
    pub(super) async fn send(
        self,
        app: fileterm_lib::runtime::AppHandle,
    ) -> Result<(), fileterm_lib::AppError> {
        commands::app_write_terminal(app, self.id, self.data, Some(self.ime), self.revision).await
    }
}

impl Workspace {
    fn terminal_allowed(&self) -> bool {
        !self.store.locked
            && self.editor.is_none()
            && self.interactions.is_empty()
            && self.sessions.active.is_some()
    }

    fn active_terminal(&self) -> Option<&Terminal> {
        self.sessions.screens.get(self.sessions.pane_id()?)
    }

    fn active_terminal_mut(&mut self) -> Option<&mut Terminal> {
        let id = self.sessions.pane_id()?.to_owned();
        self.sessions.screens.get_mut(&id)
    }

    pub(in crate::session) fn terminal_input(
        &mut self,
        data: String,
        reset: bool,
        cx: &mut Context<Self>,
    ) {
        self.write_input(data, reset, false, cx);
    }

    fn write_input(&mut self, data: String, reset: bool, ime: bool, cx: &mut Context<Self>) {
        if !self.terminal_allowed() || data.is_empty() {
            return;
        }
        let Some(id) = self.sessions.pane_id().map(str::to_owned) else {
            return;
        };
        self.write_to_pane(&id, data, reset, ime, cx);
    }

    fn write_to_pane(
        &mut self,
        id: &str,
        data: String,
        reset: bool,
        ime: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.terminal_allowed() || !self.sessions.visible_pane(id) {
            return;
        }
        let Some(tab) = self.sessions.session_tabs().find(|tab| tab["id"] == id) else {
            return;
        };
        let Some(input) = Write::new(tab, &self.sessions.snapshot["sessions"][id], data, ime)
        else {
            return;
        };
        if self.sessions.input.try_send(input).is_err() {
            self.show_error(
                tr(self.zh, "终端输入繁忙", "Terminal input busy").to_string(),
                cx,
            );
        } else if reset && let Some(term) = self.sessions.screens.get_mut(id) {
            term.parser.screen_mut().set_scrollback(0);
            term.cursor_visible = true;
            term.selection = None;
            cx.notify();
        }
    }

    pub(crate) fn terminal_zoom(&mut self, step: i32, cx: &mut Context<Self>) {
        if let Some(id) = self.sessions.pane_id().map(str::to_owned) {
            self.zoom_pane(&id, step, cx);
        }
    }

    fn zoom_pane(&mut self, id: &str, step: i32, cx: &mut Context<Self>) {
        if !self.terminal_allowed() || self.store.preferences["terminalZoomLocked"] == true {
            return;
        }
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        let current = term.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        let next = if step == 0 {
            DEFAULT_FONT_SIZE
        } else {
            (current + step as f32).clamp(8., 28.)
        };
        if current == next {
            return;
        }
        term.font_size = Some(next);
        let profile = term.profile.clone();
        if !profile.is_empty() {
            for screen in self
                .sessions
                .screens
                .values_mut()
                .filter(|screen| screen.profile == profile)
            {
                screen.font_size = Some(next);
            }
            let app = self.store.app.clone();
            if let Ok(data) = commands::app_get_ui_state_item(app.clone(), FONT_SIZES_KEY.into()) {
                let mut sizes: serde_json::Map<String, Value> = data
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_default();
                sizes.insert(profile, Value::from(next as u32));
                if let Err(error) = commands::app_set_ui_state_item(
                    app,
                    FONT_SIZES_KEY.into(),
                    Value::Object(sizes).to_string(),
                ) {
                    self.show_error(error.to_string(), cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn terminal(
        &mut self,
        id: &str,
        area: Size<Pixels>,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let active = self.sessions.pane_id() == Some(id);
        let closeable = self.has_split();
        let splittable = self.sessions.splittable(id);
        let limit = self.sessions.history_limit;
        let session = &self.sessions.snapshot["sessions"][id];
        let profile = session["profileId"].as_str().unwrap_or_default();
        let term = self
            .sessions
            .screens
            .entry(id.to_owned())
            .or_insert_with(|| parser(limit));
        if term.font_size.is_none() || term.profile != profile {
            term.profile = profile.to_owned();
            let sizes: Option<Value> = (!profile.is_empty())
                .then(|| {
                    commands::app_get_ui_state_item(self.store.app.clone(), FONT_SIZES_KEY.into())
                        .ok()
                        .flatten()
                })
                .flatten()
                .and_then(|s| serde_json::from_str(&s).ok());
            let font = sizes
                .and_then(|sizes| sizes[profile].as_f64())
                .map(|n| n as f32)
                .unwrap_or(DEFAULT_FONT_SIZE);
            term.font_size = Some(font.clamp(8., 28.));
        }
        let grid = Grid::new(
            area,
            term.font_size.unwrap_or(DEFAULT_FONT_SIZE),
            &self.store.preferences,
            w,
        );
        term.grid = grid;
        if term.resize(grid.rows, grid.cols) && !cfg!(test) {
            self.store.runtime.spawn(commands::app_resize_terminal(
                self.store.app.clone(),
                id.to_owned(),
                grid.cols.get().into(),
                grid.rows.get().into(),
                (grid.width * f32::from(grid.cols.get())) as u32,
                (grid.height * f32::from(grid.rows.get())) as u32,
            ));
        }

        let focused = active && self.sessions.focus.is_focused(w);
        let blinking = focused && term.blink() && !cx.reduce_motion();
        if blinking && !term.pending_blink {
            term.pending_blink = true;
            let id = id.to_owned();
            cx.spawn_in(w, async move |view, cx| {
                cx.background_executor().timer(BLINK).await;
                let _ = view.update(cx, |ws, cx| {
                    let visible = ws.sessions.pane_id() == Some(id.as_str());
                    if let Some(term) = ws.sessions.screens.get_mut(&id) {
                        term.pending_blink = false;
                        if !ws.store.locked && visible {
                            term.cursor_visible = !term.cursor_visible;
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        let search = term
            .search
            .as_ref()
            .filter(|_| active)
            .map(|search| search.bar(self.palette, self.zh, cx));
        let surface = paint::surface(
            term,
            self.palette,
            self.terminal_colors,
            focused,
            blinking,
            self.sessions.focus.clone(),
            cx,
        );
        let view = cx.weak_entity();
        let zh = self.zh;
        let can_copy = term.selection.is_some_and(|s| s.range().is_some());
        let id = id.to_string();
        let down = |button: MouseButton, d: Stateful<Div>| {
            let id = id.clone();
            d.on_mouse_down(
                button,
                cx.listener(move |ws, e, w, cx| {
                    if ws.activate_pane(&id, cx) {
                        ws.terminal_down(e, w, cx);
                    }
                }),
            )
        };
        let wheel = id.clone();
        let viewport = div()
            .id("terminal-viewport")
            .size_full()
            .relative()
            .when(active, |d| d.track_focus(&self.sessions.focus))
            .cursor_text()
            .on_key_down(cx.listener(Self::terminal_key))
            .child(surface)
            .on_scroll(cx.listener(move |ws, e, _, cx| ws.terminal_wheel(&wheel, e, cx)));
        let viewport = down(
            MouseButton::Right,
            down(MouseButton::Middle, down(MouseButton::Left, viewport)),
        )
        .when(active, |d| {
            d.on_mouse_move(cx.listener(Self::terminal_move))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::terminal_up))
                .on_mouse_up(MouseButton::Middle, cx.listener(Self::terminal_up))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::terminal_up))
        })
        .test_support();
        let keys = [
            "copy",
            "paste",
            "splitVertical",
            "splitHorizontal",
            "close",
            "find",
        ]
        .map(|name| self.shortcuts.model.label(name));
        let interactive = div()
            .size_full()
            .child(viewport)
            .context_menu(move |menu, _, _| {
                let action =
                    |key: usize,
                     label,
                     callback: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                        let view = view.clone();
                        let id = id.clone();
                        crate::ui::menu_item(label, keys.get(key).cloned().unwrap_or_default())
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |ws, cx| {
                                    if ws.sessions.pane_id() == Some(id.as_str())
                                        && ws.terminal_allowed()
                                    {
                                        ws.sessions.focus.focus(w, cx);
                                        callback(ws, w, cx);
                                    }
                                });
                            })
                    };
                menu.item(
                    action(0, tr(zh, "复制", "Copy"), |ws, _, cx| {
                        ws.terminal_copy(cx)
                    })
                    .disabled(!can_copy),
                )
                .item(action(1, tr(zh, "粘贴", "Paste"), Self::terminal_paste))
                .item(
                    action(
                        6,
                        tr(zh, "粘贴选定的文本", "Paste Selected Text"),
                        Self::paste_selection,
                    )
                    .disabled(!can_copy),
                )
                .when(splittable, |menu| {
                    menu.separator()
                        .item(action(
                            2,
                            tr(zh, "垂直分屏", "Split Vertically"),
                            |ws, w, cx| ws.split_terminal("row", w, cx),
                        ))
                        .item(action(
                            3,
                            tr(zh, "水平分屏", "Split Horizontally"),
                            |ws, w, cx| ws.split_terminal("column", w, cx),
                        ))
                        .when(closeable, |menu| {
                            menu.item(action(
                                4,
                                tr(zh, "关闭窗格", "Close Pane"),
                                Self::close_current_pane,
                            ))
                        })
                })
                .separator()
                .item(action(5, tr(zh, "查找", "Find"), Self::terminal_find))
                .separator()
                .item(action(
                    6,
                    tr(zh, "保存终端内容日志", "Save terminal content log"),
                    Self::save_session_log,
                ))
                .item(action(6, tr(zh, "清屏", "Clear Screen"), |ws, _, cx| {
                    if let Some(term) = ws.active_terminal_mut() {
                        term.clear_display();
                        cx.notify();
                    }
                }))
            });
        div()
            .relative()
            .w_full()
            .h(area.height)
            .flex_none()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(self.terminal_colors.bg)
            .child(interactive)
            .children(search)
    }

    fn terminal_has_focus(&self, window: &mut Window, cx: &mut App) -> bool {
        self.terminal_allowed()
            && self.sessions.focus.is_focused(window)
            && !window.has_active_dialog(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{nonzero, parser};
    use gpui_kit::{EntityInputHandler, test::TestWindowExt};

    #[gpui_kit::test]
    fn composition_and_clipboard_respect_focus_revision_and_lock(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        cx.update(|w, cx| {
            let original = view.update(cx, |ws, cx| {
                let mut snapshot: serde_json::Value =
                    serde_json::from_str(include_str!("fixture.json")).unwrap();
                snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "fixture-1".into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                // Keep the real sender alive until normal workspace teardown.
                // Closing it here wakes GPUI's test scheduler from Tokio.
                std::mem::replace(&mut ws.sessions.input, tx)
            });
            w.render_frame(cx);
            w.click("terminal-viewport", cx);
            view.update(cx, |ws, cx| {
                assert!(ws.terminal_has_focus(w, cx));
                ws.replace_and_mark_text_in_range(None, "zhong", None, w, cx);
                assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
                assert!(rx.try_recv().is_err());
                ws.replace_text_in_range(None, "中", w, cx);
                assert_eq!(ws.marked_text_range(w, cx), None);
                let write = rx.try_recv().unwrap();
                assert_eq!(write.id, "terminal-demo");
                assert_eq!(write.data, "中");
                assert!(write.ime);
                assert_eq!(write.revision.as_deref(), Some("fixture-1"));

                let term = ws.active_terminal_mut().unwrap();
                term.process(b"\x1b[?2004h");
                term.select_word(0, 1);
                ws.terminal_copy(cx);
                ws.terminal_paste(w, cx);
                assert_eq!(rx.try_recv().unwrap().data, "\x1b[200~Welcome\x1b[201~");

                ws.store.locked = true;
                ws.replace_text_in_range(None, "blocked", w, cx);
                ws.terminal_paste(w, cx);
                ws.terminal_input("blocked".into(), false, cx);
                assert!(rx.try_recv().is_err());
                ws.store.locked = false;
                ws.sessions.input = original;
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn split_terminals_keep_one_tab_and_route_input_to_the_active_leaf(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        cx.update(|w, cx| {
            let original = view.update(cx, |ws, cx| {
                let mut data: serde_json::Value =
                    serde_json::from_str(include_str!("fixture.json")).unwrap();
                let mut child = data["tabs"][0].clone();
                child["id"] = "child".into();
                child["paneRootTabId"] = "terminal-demo".into();
                data["tabs"].as_array_mut().unwrap().push(child);
                data["tabs"][0]["paneRoot"] = serde_json::json!({
                    "kind":"split","direction":"row","weights":[0.6,0.4],
                    "children":[
                        {"kind":"leaf","tabId":"terminal-demo"},
                        {"kind":"leaf","tabId":"child"}
                    ]
                });
                data["activePaneTabIdByRoot"]["terminal-demo"] = "child".into();
                data["sessions"]["child"] = data["sessions"]["terminal-demo"].clone();
                data["sessions"]["child"]["aiSessionRevision"] = "child-revision".into();
                data["sessions"]["child"]["terminalTranscript"] = "second".into();
                data["sessions"]["terminal-demo"]["aiSessionRevision"] = "root-revision".into();
                ws.sessions.apply(data, cx);
                ws.sessions.active = Some("terminal-demo".into());
                std::mem::replace(&mut ws.sessions.input, tx)
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                assert_eq!(ws.sessions.tabs.len(), 1);
                assert_eq!(ws.active_terminal().unwrap().screen().contents(), "second");
                ws.terminal_input("x".into(), false, cx);
                let write = rx.try_recv().unwrap();
                assert_eq!(write.id, "child");
                assert_eq!(write.revision.as_deref(), Some("child-revision"));
                assert!(!ws.activate_pane("foreign", cx));
                assert!(ws.activate_pane("terminal-demo", cx));
                let mut stale = ws.sessions.snapshot.clone();
                stale["workspaceRevision"] = 201.into();
                ws.sessions.apply(stale, cx);
                assert_eq!(ws.sessions.pane_id(), Some("terminal-demo"));
                ws.terminal_input("y".into(), false, cx);
                assert_eq!(rx.try_recv().unwrap().id, "terminal-demo");
                ws.sessions
                    .screens
                    .get_mut("child")
                    .unwrap()
                    .process(b"\x1b[?1049h");
                ws.terminal_wheel(
                    "child",
                    &gpui_kit::ScrollEvent {
                        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., 1.)),
                        ..Default::default()
                    },
                    cx,
                );
                assert_eq!(rx.try_recv().unwrap().id, "child");
                assert_eq!(ws.sessions.pane_id(), Some("terminal-demo"));
                ws.sessions.input = original;
            });
            w.render_frame(cx);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn first_layout_preserves_transcript_and_arriving_output_in_order() {
        for (rows, cols, len) in [(5, 36, 57), (24, 80, 73), (33, 189, 152)] {
            let mut term = parser(60);
            let message = format!("login\r\n{}\r\n", "x".repeat(len));
            term.process(message.as_bytes());
            term.process(b"$ ");
            assert!(term.resize(nonzero(rows), nonzero(cols)));
            assert_eq!(
                term.screen().contents(),
                format!("login\n{}\n$ ", "x".repeat(len))
            );
            let prompt_row = if len > usize::from(cols) { 3 } else { 2 };
            assert_eq!(term.screen().cursor_position(), (prompt_row, 2));
            assert!(!term.resize(nonzero(rows), nonzero(cols)));
            term.process(b"echo");
            assert_eq!(term.screen().cursor_position(), (prompt_row, 6));
        }
    }
}
