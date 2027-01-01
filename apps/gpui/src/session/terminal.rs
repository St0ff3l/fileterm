mod actions;
mod completion;
pub(super) mod connection;
use crate::services::terminal as engine;
#[path = "../ui/terminal/highlight.rs"]
mod highlight;
#[path = "../ui/terminal/input.rs"]
mod input;
#[path = "../ui/terminal/mouse.rs"]
mod mouse;
#[path = "../ui/terminal/paint.rs"]
mod paint;
pub(super) mod paste;
#[cfg(all(test, any(windows, target_os = "linux")))]
mod pty;
#[cfg(test)]
mod replay;
mod replies;
#[path = "../ui/terminal/search.rs"]
mod search;
mod selection;
use engine::vim;
pub(super) mod zoom;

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

const BLINK: Duration = Duration::from_millis(600);

use engine::nonzero;
pub(super) fn history_limit(preferences: &Value) -> usize {
    let interaction = &preferences["terminalInteraction"];
    if interaction["unlimitedScrollback"] == true {
        u32::MAX as usize
    } else {
        interaction["scrollbackLines"].as_u64().unwrap_or(6000) as usize
    }
}

pub(super) struct Terminal {
    suggestions: completion::Suggestions,
    screen: engine::Screen,
    pending_output: Option<Vec<u8>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    grid: Grid,
    selection: Option<Selection>,
    drag: Option<mouse::Drag>,
    last_mouse: Option<((u16, u16), u8, Modifiers)>,
    wheel: f32,
    remote_scroll: f32,
    zoom_delta: f32,
    pinch_delta: f32,
    cursor_visible: bool,
    pending_blink: bool,
    pub(super) connection_pending: bool,
    hint_shown: bool,
    sync_size: bool,
    composition: String,
    composition_selection: std::ops::Range<usize>,
    search: Option<search::Search>,
    paste_wait: Option<Rc<Cell<bool>>>,
    find_case: bool,
    find_regex: bool,
}

pub(super) fn parser(limit: usize) -> Terminal {
    Terminal {
        suggestions: Default::default(),
        screen: engine::Screen::new(limit),
        pending_output: Some(Vec::new()),
        bounds: Rc::default(),
        grid: Grid::default(),
        selection: None,
        drag: None,
        last_mouse: None,
        wheel: 0.,
        remote_scroll: 0.,
        zoom_delta: 0.,
        pinch_delta: 0.,
        cursor_visible: true,
        pending_blink: false,
        connection_pending: false,
        hint_shown: false,
        sync_size: false,
        composition: String::new(),
        composition_selection: 0..0,
        search: None,
        paste_wait: None,
        find_case: false,
        find_regex: false,
    }
}

impl Terminal {
    pub(super) fn process(&mut self, bytes: &[u8]) {
        // The first snapshot can arrive before the terminal has bounds. Do
        // not wrap it at 80 columns: wait for the first measured grid.
        // Background tabs may stay hidden indefinitely, so bound the queue.
        if let Some(pending) = &mut self.pending_output {
            if pending.len().saturating_add(bytes.len()) <= 512 * 1024 {
                pending.extend_from_slice(bytes);
                return;
            }
            self.flush_output();
        }
        let alt = self.screen().alternate_screen();
        let removed = self
            .screen
            .advance(bytes, self.selection.is_some() || self.drag.is_some());
        self.trim_selection(removed);
        if let Some(search) = &mut self.search {
            search.dirty = true;
        }
        self.cursor_visible = true;
        if alt != self.screen().alternate_screen() {
            self.reset_screen_selection();
        }
    }

    fn reset_screen_selection(&mut self) {
        if let Some(search) = &mut self.search {
            search.results.clear();
            search.current = 0;
            search.dirty = true;
        }
        self.selection = None;
        self.drag = None;
    }

    fn flush_output(&mut self) {
        if let Some(pending) = self.pending_output.take() {
            self.process(&pending);
        }
    }

    fn resize(&mut self, rows: NonZeroU16, cols: NonZeroU16) -> bool {
        if self.screen().size() == (rows, cols) && self.pending_output.is_none() {
            return false;
        }
        self.screen.set_size(rows, cols);
        if let Some(search) = &mut self.search {
            search.dirty = true;
        }
        self.flush_output();
        self.selection = None;
        self.drag = None;
        true
    }

    fn screen(&self) -> &engine::Screen {
        &self.screen
    }

    fn scroll(&mut self, rows: isize) {
        let offset = self.screen().scrollback().saturating_add_signed(rows);
        self.screen.set_scrollback(offset);
    }

    fn viewport(&self) -> usize {
        self.screen()
            .scrollback_len()
            .saturating_sub(self.screen().scrollback())
    }

    fn blink(&self) -> bool {
        !self.screen().hide_cursor()
            && self.screen().scrollback() == 0
            && self.screen().cursor_style().blinking
    }
}

pub(super) struct Write {
    receipt: Option<tokio::sync::oneshot::Sender<()>>,
    id: String,
    data: String,
    ime: bool,
    revision: Option<String>,
}

impl super::Sessions {
    // A full or closed queue drops the sender, failing the receipt.
    pub(super) fn queue_checked_write(
        &self,
        id: &str,
        revision: &str,
        data: String,
    ) -> tokio::sync::oneshot::Receiver<()> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        drop(self.input.try_send(Write {
            receipt: Some(tx),
            id: id.into(),
            data,
            ime: false,
            revision: Some(revision.into()),
        }));
        rx
    }
}

#[cfg(test)]
impl Write {
    pub(crate) fn acknowledge_serial(self, expected: &str) {
        assert_eq!(self.data, expected);
        assert_eq!(self.revision.as_deref(), Some("first"));
        self.receipt.unwrap().send(()).unwrap();
    }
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
            receipt: None,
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
        // A canceled paste can still be waiting behind earlier keystrokes.
        if self.receipt.as_ref().is_some_and(|tx| tx.is_closed()) {
            return Ok(());
        }
        let result =
            commands::app_write_terminal(app, self.id, self.data, Some(self.ime), self.revision)
                .await;
        let Some(tx) = self.receipt else {
            return result;
        };
        // Paste and serial quick send report dropped receipts in their original pane.
        if result.is_ok() {
            let _ = tx.send(());
        }
        Ok(())
    }
}

impl Workspace {
    fn terminal_allowed(&self) -> bool {
        self.can_navigate() && self.sessions.active.is_some()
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
        self.observe_completion(&id, &data, reset && !ime);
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
        if !self.terminal_allowed()
            || !self.sessions.visible_pane(id)
            || self.sessions.serial_busy(id)
        {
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
            term.screen.set_scrollback(0);
            term.cursor_visible = true;
            term.selection = None;
            cx.notify();
        }
    }

    pub(super) fn terminal(
        &mut self,
        id: &str,
        area: Size<Pixels>,
        pane_close: Option<Div>,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let serial = self.serial_panel(id, area.height, w, cx);
        let area = size(
            area.width,
            area.height - serial.as_ref().map_or(px(0.), |(_, h)| *h),
        );
        let active = self.sessions.pane_id() == Some(id);
        let suggestions = self.completion_popup(id, area, w, cx);
        let closeable = self.has_split();
        let splittable = self.sessions.splittable(id);
        let limit = self.sessions.history_limit;
        let font_size = self
            .sessions
            .font_sizes
            .get(self.sessions.zoom_profile(id).unwrap_or_default());
        let term = self
            .sessions
            .screens
            .entry(id.to_owned())
            .or_insert_with(|| parser(limit));
        let mut face = paint::terminal_font(&self.store.preferences, w.text_system());
        let mut grid = Grid::new(
            area,
            font_size as f32,
            &self.store.preferences,
            &mut face,
            w,
        );
        if let Some(weight) = fileterm_lib::services::fonts::imported_bold_weight(
            &self.store.app,
            face.family.as_ref(),
        ) {
            grid.bold_weight = FontWeight(f32::from(weight));
        }
        term.grid = grid;
        let sync_size = std::mem::take(&mut term.sync_size);
        if (term.resize(grid.rows, grid.cols) || sync_size) && !cfg!(test) {
            self.store.runtime.spawn(commands::app_resize_terminal(
                self.store.app.clone(),
                id.to_owned(),
                grid.cols.get().into(),
                grid.rows.get().into(),
                (grid.width * f32::from(grid.cols.get())) as u32,
                (grid.height * f32::from(grid.rows.get())) as u32,
            ));
        }

        if let Some(search) = &mut term.search {
            search.schedule_refresh(id, cx);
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
        let search =
            term.search.as_ref().filter(|_| active).map(|search| {
                search.bar(self.palette, self.zh, term.find_case, term.find_regex, cx)
            });
        let surface = paint::surface(
            term,
            face,
            self.terminal_colors,
            focused,
            blinking,
            self.sessions.focus.clone(),
            cx,
        );
        let view = cx.weak_entity();
        let zh = self.zh;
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
        let pinch = id.clone();
        let viewport = div()
            .id("terminal-viewport")
            .size_full()
            .relative()
            .when(active, |d| d.track_focus(&self.sessions.focus))
            .cursor_text()
            .on_key_down(cx.listener(Self::terminal_key))
            .child(surface)
            .on_pinch(cx.listener(move |ws, e, _, cx| {
                cx.stop_propagation();
                ws.terminal_pinch(&pinch, e, cx);
            }))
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
                .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::terminal_up))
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
            .context_menu(move |menu, _, cx| {
                let Ok(Some(target)) =
                    view.update(cx, |ws, _| actions::MenuTarget::capture(ws, &id))
                else {
                    return menu;
                };
                let can_paste_selection = target.selected.is_some();
                let action =
                    |key: usize,
                     label,
                     callback: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                        target.item(
                            view.clone(),
                            label,
                            keys.get(key).cloned().unwrap_or_default(),
                            callback,
                        )
                    };
                menu.item(
                    action(0, tr(zh, "复制", "Copy"), |ws, _, cx| {
                        ws.terminal_copy(cx)
                    })
                    .disabled(!target.can_copy),
                )
                .item(action(1, tr(zh, "粘贴", "Paste"), Self::terminal_paste))
                .item(
                    target
                        .item(
                            view.clone(),
                            tr(zh, "粘贴选定的文本", "Paste Selected Text"),
                            String::new(),
                            {
                                let selected = target.selected.clone();
                                move |ws, w, cx| {
                                    if let Some(text) = &selected {
                                        ws.paste(
                                            ClipboardItem::new_string(text.to_string()),
                                            w,
                                            cx,
                                        );
                                    }
                                }
                            },
                        )
                        .disabled(!can_paste_selection),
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
        let body = div()
            .relative()
            .w_full()
            .h(area.height)
            .flex_none()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(self.terminal_colors.bg)
            .child(interactive)
            .children(pane_close)
            .children(suggestions)
            .children(search);
        match serial {
            Some((panel, _)) => div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .child(panel)
                .child(body),
            None => body,
        }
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
    fn composing_terminal_defers_tab_shortcuts(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                ws.shortcuts.model = ws.shortcuts.model.change("newTab", "F7".into()).unwrap();
                ws.replace_and_mark_text_in_range(None, "zhong", None, w, cx);
                assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
            });
        });
        cx.simulate_keystrokes("f7");
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.sessions.active.as_deref(), Some("terminal-demo"));
                assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
                ws.unmark_text(w, cx);
            });
        });
        cx.simulate_keystrokes("f7");
        cx.update(|_, cx| assert!(view.read(cx).sessions.active.is_none()));
        std::fs::remove_dir_all(root).unwrap();
    }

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
                let dead_key = gpui_kit::KeyDownEvent {
                    keystroke: gpui_kit::Keystroke::parse("alt-e").unwrap(),
                    is_held: false,
                    prefer_character_input: true,
                };
                ws.terminal_key(&dead_key, w, cx);
                assert!(rx.try_recv().is_err());
                ws.replace_and_mark_text_in_range(None, "A\u{1f600}wen", None, w, cx);
                ws.replace_and_mark_text_in_range(Some(3..6), "文", Some(0..1), w, cx);
                assert_eq!(ws.selected_text_range(false, w, cx).unwrap().range, 3..4);
                ws.replace_and_mark_text_in_range(Some(1..2), "", None, w, cx);
                assert_eq!(
                    ws.text_for_range(0..4, &mut None, w, cx).unwrap(),
                    "A\u{1f600}文"
                );
                let viewport = ws.active_terminal().unwrap().bounds.get();
                let after_emoji = ws.bounds_for_range(3..3, viewport, w, cx).unwrap();
                assert_eq!(
                    ws.character_index_for_point(after_emoji.center(), w, cx),
                    Some(3)
                );
                ws.replace_and_mark_text_in_range(None, "zhong", None, w, cx);
                assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
                let bounds = ws.active_terminal().unwrap().bounds.get();
                let first = ws.bounds_for_range(0..0, bounds, w, cx).unwrap();
                let last = ws.bounds_for_range(5..5, bounds, w, cx).unwrap();
                assert!(last.left() > first.left());
                assert!(last.right() <= bounds.right());
                assert_eq!(ws.character_index_for_point(first.center(), w, cx), Some(0));
                assert_eq!(ws.character_index_for_point(bounds.origin, w, cx), None);
                let mut narrow = bounds;
                narrow.size.width = crate::ui::unit(55.);
                let edge = ws.bounds_for_range(5..5, narrow, w, cx).unwrap();
                let clipped = ws.bounds_for_range(0..1, narrow, w, cx).unwrap();
                assert_eq!(clipped.size.width, gpui_kit::px(1.));
                assert!(edge.left() >= narrow.left() + crate::ui::unit(14.));
                assert!(edge.right() <= narrow.right() - crate::ui::unit(28.));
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
                let menu = super::actions::MenuTarget::capture(ws, "terminal-demo").unwrap();
                assert!(menu.current(ws));
                assert!(super::actions::MenuTarget::capture(ws, "other").is_none());
                ws.terminal_copy(cx);
                ws.terminal_paste(w, cx);
                assert_eq!(rx.try_recv().unwrap().data, "\x1b[200~Welcome\x1b[201~");

                assert_eq!(menu.selected.as_deref(), Some("Welcome"));
                let term = ws.active_terminal_mut().unwrap();
                term.process(
                    "\x1b[?1049h\x1b[?1002h\x1b[H界\x1b[4;1H-- VISUAL --\x1b[H".as_bytes(),
                );
                let visual = super::actions::MenuTarget::capture(ws, "terminal-demo").unwrap();
                assert!(visual.can_copy);
                assert!(visual.selected.is_none());
                ws.terminal_copy(cx);
                assert_eq!(
                    cx.read_from_clipboard().unwrap().text().as_deref(),
                    Some("界")
                );
                ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                    "new".into();
                assert!(!menu.current(ws));
                ws.replace_and_mark_text_in_range(None, "pin", None, w, cx);
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                assert!(ws.sessions.ime_target.is_none());
                assert!(ws.active_terminal().unwrap().composition.is_empty());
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
                ws.terminal_output("terminal-demo", b"\x1b[6n", cx);
                let reply = rx.try_recv().unwrap();
                assert_eq!(reply.id, "terminal-demo");
                assert_eq!(reply.revision.as_deref(), Some("root-revision"));
                assert!(reply.data.starts_with("\x1b[") && reply.data.ends_with('R'));
                ws.terminal_input("x".into(), false, cx);
                let write = rx.try_recv().unwrap();
                assert_eq!(write.id, "child");
                assert_eq!(write.revision.as_deref(), Some("child-revision"));
                assert!(!ws.activate_pane("foreign", cx));
                ws.sessions.focus.focus(w, cx);
                ws.replace_and_mark_text_in_range(None, "zhong", None, w, cx);
                assert_eq!(ws.marked_text_range(w, cx), Some(0..5));
                assert!(ws.activate_pane("terminal-demo", cx));
                ws.replace_text_in_range(None, "中", w, cx);
                assert!(rx.try_recv().is_err());
                assert!(ws.sessions.screens["child"].composition.is_empty());
                ws.replace_and_mark_text_in_range(None, "wen", None, w, cx);
                ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                    "reconnected".into();
                ws.replace_text_in_range(None, "文", w, cx);
                assert!(rx.try_recv().is_err());
                ws.replace_and_mark_text_in_range(None, "pin", None, w, cx);
                assert!(ws.activate_pane("child", cx));
                ws.replace_and_mark_text_in_range(None, "", None, w, cx);
                assert!(ws.sessions.ime_target.is_none());
                assert!(ws.sessions.screens["terminal-demo"].composition.is_empty());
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
                        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., 3.)),
                        ..Default::default()
                    },
                    cx,
                );
                let scroll = rx.try_recv().unwrap();
                assert_eq!(scroll.id, "child");
                assert_eq!(scroll.data, "\x1b[A");
                assert!(rx.try_recv().is_err());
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
