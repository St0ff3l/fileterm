use super::*;
use crate::Palette;
use crate::ui::PanelButton as _;
use gpui_kit::component::{
    WindowExt,
    input::{InputState, Position, RopeExt},
};

const ENCODINGS: [(&str, &str, &str); 15] = [
    ("utf-8", "Unicode", "UTF-8"),
    ("utf-8-bom", "Unicode", "UTF-8 with BOM"),
    ("utf-16le", "Unicode", "UTF-16 LE"),
    ("utf-16be", "Unicode", "UTF-16 BE"),
    ("gb18030", "Simplified Chinese", "GB18030"),
    ("gbk", "Simplified Chinese", "GBK"),
    ("big5", "Traditional Chinese", "Big5"),
    ("shift_jis", "Japanese", "Shift_JIS"),
    ("euc-jp", "Japanese", "EUC-JP"),
    ("iso-2022-jp", "Japanese", "ISO-2022-JP"),
    ("euc-kr", "Korean", "EUC-KR"),
    ("cp949", "Korean", "CP949"),
    ("windows-1252", "Western", "Windows-1252"),
    ("iso-8859-1", "Western", "ISO-8859-1"),
    ("windows-1251", "Cyrillic", "Windows-1251"),
];
fn encoding_label(id: &str, zh: bool) -> String {
    let &(_, family, codec) = ENCODINGS
        .iter()
        .find(|item| item.0 == id)
        .unwrap_or(&ENCODINGS[0]);
    let name = match (family, zh) {
        ("Simplified Chinese", true) => "简体中文",
        ("Traditional Chinese", true) => "繁体中文",
        ("Japanese", true) => "日文",
        ("Korean", true) => "韩语",
        _ => family,
    };
    format!("{name} ({codec})")
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Save,
    Reload,
    Undo,
    Redo,
    Select,
    Traditional,
    Simplified,
    Find,
    Replace,
    GoTo,
    Wrap,
    Numbers,
    Minimap,
    Whitespace,
}
use self::Action::*;

fn menu_row(
    p: Palette,
    key: impl Into<ElementId>,
    disabled: bool,
) -> gpui_kit::component::button::Button {
    p.action_button(key)
        .ghost()
        .tab_stop(!disabled)
        .disabled(disabled)
        .flex_none()
        .py_0()
        .h(unit(26.))
        .w_full()
        .px(unit(10.))
        .rounded(unit(7.))
        .text_size(crate::ui::text(12.))
        .text_color(p.menu_text)
        .when(disabled, |b| b.opacity(0.56))
}
fn menu_list(p: Palette) -> Stateful<Div> {
    div()
        .id("editor-status-options")
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .max_h(unit(360.))
        .p(unit(5.))
        .rounded(unit(10.))
        .bg(p.context_menu)
        .border_1()
        .border_color(p.menu_border)
        .shadow_lg()
}
impl Document {
    fn editor_menu(
        &self,
        id: &'static str,
        trigger: gpui_kit::component::button::Button,
        p: Palette,
        cx: &Context<Self>,
    ) -> gpui_kit::base::Popover {
        let listener = cx.weak_entity();
        gpui_kit::base::Popover::new(id)
            .open(self.open_menu == Some(id))
            .trigger_with(move |open, _, _| {
                trigger
                    .when(open, |b| b.bg(p.active).text_color(p.highlight))
                    .into_any_element()
            })
            .on_open_change(move |show, _, cx| {
                let _ = listener.update(cx, |doc, cx| {
                    if *show || doc.open_menu == Some(id) {
                        doc.open_menu = show.then_some(id);
                        cx.notify();
                    }
                });
            })
    }

    pub(super) fn menu_bar(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let mut bar = div().flex().items_center().gap(unit(4.));
        let editable = self.editable(cx);
        let dirty = self.dirty(cx);
        let can_reload = !dirty && !self.saving && !self.loading && self.source_available(cx);
        let toggles = [
            (Wrap, self.wrap),
            (Numbers, self.numbers),
            (Whitespace, self.whitespace),
            (Minimap, self.minimap),
        ];
        for (key, title, items) in [
            (
                "file",
                tr(zh, "文件", "File"),
                vec![
                    (Save, tr(zh, "保存", "Save")),
                    (Reload, tr(zh, "重新按编码打开", "Reopen with Encoding")),
                ],
            ),
            (
                "edit",
                tr(zh, "编辑", "Edit"),
                vec![
                    (Undo, tr(zh, "撤销", "Undo")),
                    (Redo, tr(zh, "重做", "Redo")),
                    (Select, tr(zh, "全选", "Select All")),
                    (
                        Traditional,
                        tr(zh, "转换为繁体中文", "Convert to Traditional Chinese"),
                    ),
                    (
                        Simplified,
                        tr(zh, "转换为简体中文", "Convert to Simplified Chinese"),
                    ),
                ],
            ),
            (
                "search",
                tr(zh, "搜索", "Search"),
                vec![
                    (Find, tr(zh, "查找", "Find")),
                    (Replace, tr(zh, "替换", "Replace")),
                    (GoTo, tr(zh, "跳转到行", "Go to Line")),
                ],
            ),
            (
                "preferences",
                tr(zh, "偏好设置", "Preferences"),
                vec![
                    (Wrap, tr(zh, "自动换行", "Word Wrap")),
                    (Numbers, tr(zh, "显示行号", "Show Line Numbers")),
                    (Minimap, tr(zh, "显示缩略图", "Show Minimap")),
                    (Whitespace, tr(zh, "显示空白字符", "Show Whitespace")),
                ],
            ),
        ] {
            let owner = cx.weak_entity();
            let trigger = p
                .action_button(key)
                .ghost()
                .h(unit(26.))
                .px(unit(9.))
                .text_size(crate::ui::text(12.))
                .toolbar_label(title);
            let saving = self.saving;
            bar = bar.child(
                self.editor_menu(key, trigger, p, cx)
                    .anchor(Anchor::TopLeft)
                    .offset(unit(6.))
                    .content(move |_, _, _| {
                        let mut list = menu_list(p).test_support().min_w(unit(152.));
                        for (ix, (action, label)) in items.into_iter().enumerate() {
                            let owner = owner.clone();
                            if matches!(action, Select | Traditional) {
                                list = list.child(
                                    div()
                                        .flex_none()
                                        .h(unit(1.))
                                        .my(unit(5.))
                                        .mx(unit(4.))
                                        .bg(p.border),
                                );
                            }
                            let disabled = match action {
                                Save => !editable || !dirty,
                                Reload => !can_reload,
                                Undo | Redo | Traditional | Simplified | Replace => !editable,
                                _ => false,
                            };
                            let checked = toggles
                                .iter()
                                .find(|(id, _)| *id == action)
                                .map(|(_, on)| *on);
                            let label = if action == Save && saving {
                                tr(zh, "保存中", "Saving")
                            } else {
                                label
                            };
                            let content = div()
                                .flex()
                                .items_center()
                                .w_full()
                                .gap(unit(6.))
                                .when_some(checked, |el, on| {
                                    el.child(div().size(unit(12.)).when(on, |el| {
                                        el.child(crate::ui::icon("app-check", 12., p.menu_text))
                                    }))
                                })
                                .child(label);
                            list = list.child(
                                menu_row(p, (key, ix), disabled).child(content).on_click(
                                    move |_, w, cx| {
                                        let _ = owner.update(cx, |doc, cx| {
                                            if checked.is_none() && action != Save {
                                                doc.open_menu = None;
                                                cx.notify();
                                            }
                                            doc.act(action, w, cx);
                                        });
                                    },
                                ),
                            );
                        }
                        list
                    }),
            );
        }
        bar
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.open_menu.is_some()
            && !w.has_active_dialog(cx)
            && key.modifiers == Modifiers::default()
        {
            match key.key.as_str() {
                "escape" => {
                    self.open_menu = None;
                    cx.notify();
                }
                "down" => w.focus_next(cx),
                "up" => w.focus_prev(cx),
                _ => return,
            }
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        let mut main = if cfg!(target_os = "macos") {
            Modifiers::command()
        } else {
            Modifiers::control()
        };
        if w.has_active_dialog(cx) {
            return;
        }
        if self.open_menu.is_none() && self.search_option(key, cx) {
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        let mut modifiers = key.modifiers;
        modifiers.shift = false;
        if (key.key == "f3" && modifiers == Modifiers::default())
            || (cfg!(target_os = "macos") && key.key == "g" && modifiers == main)
        {
            self.open_menu = None;
            self.input.update(cx, |input, cx| {
                if input.search_session().query.is_empty() {
                    search::open(input, false, false, cx);
                }
                let found = if key.modifiers.shift {
                    input.previous_search_match(cx)
                } else {
                    input.next_search_match(cx)
                };
                if let Some(range) = found {
                    input.set_selected_range(range, cx);
                } else if !input.search_session().open {
                    search::open(input, false, true, cx);
                }
            });
            cx.notify();
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        let action = if cfg!(target_os = "macos")
            && key.key == "f"
            && key.modifiers == (Modifiers { alt: true, ..main })
        {
            Replace
        } else if key.modifiers == main {
            match key.key.as_str() {
                "s" => Save,
                "f" => Find,
                "h" if !cfg!(target_os = "macos") => Replace,
                "g" if !cfg!(target_os = "macos") => GoTo,
                "z" => Undo,
                "y" => Redo,
                _ => return,
            }
        } else {
            main.shift = true;
            if key.modifiers == main && key.key == "z" {
                Redo
            } else if cfg!(target_os = "macos")
                && key.modifiers == Modifiers::control()
                && key.key == "g"
            {
                GoTo
            } else {
                return;
            }
        };
        if matches!(action, Find | Replace | GoTo) {
            self.open_menu = None;
            cx.notify();
        }
        if matches!(action, Undo | Redo) {
            if !self.input.read(cx).focus_handle(cx).is_focused(w)
                || !self.undo_ending(action == Redo, cx)
            {
                return;
            }
        } else {
            self.act(action, w, cx);
        }
        cx.stop_propagation();
        w.prevent_default();
    }

    pub(super) fn act(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        if owner.read(cx).store.locked {
            return;
        }
        if !self.editable(cx) && matches!(action, Undo | Redo | Traditional | Simplified | Replace)
        {
            return;
        }
        match action {
            Save => return self.save(w, cx),
            Reload => {
                if self.editable(cx) && !self.dirty(cx) {
                    self.input.update(cx, |input, cx| input.focus(w, cx));
                    self.open_menu = Some("file-encoding");
                    cx.notify();
                }
                return;
            }
            Traditional | Simplified => return self.convert(action == Traditional, w, cx),
            GoTo => return self.go_to(owner.read(cx).zh, w, cx),
            Undo | Redo if self.undo_ending(action == Redo, cx) => return,
            Whitespace => {
                self.whitespace = !self.whitespace;
                if let Err(e) = commands::app_set_ui_state_item(
                    owner.read(cx).store.app.clone(),
                    WHITESPACE.into(),
                    self.whitespace.to_string(),
                ) {
                    self.error = Some(e.to_string());
                }
            }
            _ => {}
        }
        self.input.update(cx, |input, cx| {
            let keep_query = action == Replace
                && input.search_session().open
                && !input.focus_handle(cx).is_focused(w);
            if self.open_menu != Some("preferences") {
                input.focus(w, cx);
            }
            match action {
                Undo => w.dispatch_action(Box::new(gpui_kit::component::input::Undo), cx),
                Redo => w.dispatch_action(Box::new(gpui_kit::component::input::Redo), cx),
                Select => input.select_all(w, cx),
                Find | Replace => search::open(input, action == Replace, keep_query, cx),
                Wrap => {
                    self.wrap = !self.wrap;
                    input.set_soft_wrap(self.wrap, w, cx);
                }
                Numbers => {
                    self.numbers = !self.numbers;
                    input.set_line_number(self.numbers, w, cx);
                }
                Whitespace => input.set_show_whitespaces(self.whitespace, w, cx),
                Minimap => self.minimap = !self.minimap,
                _ => unreachable!(),
            }
        });
        cx.notify();
    }

    fn preview_jump(
        &mut self,
        field: &Entity<InputState>,
        zero: bool,
        original: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let value = field.read(cx).value();
        self.jump_row = self.input.update(cx, |state, cx| {
            let (row, _) = location::resolve(
                state.text(),
                self.crlf,
                state.indent_tab_size().tab_size,
                value.trim().strip_prefix(':').unwrap_or(&value),
                zero,
            )?;
            let bounds = state.input_bounds();
            let mut pos = original;
            if let Some(rect) = state.row_bounds(row) {
                pos.y = state.scroll_offset().y + bounds.center().y - rect.center().y;
            } else if let Some(height) = state.line_height() {
                pos.y = bounds.size.height / 2. - height * (row as f32 + 0.5);
            }
            pos.y = pos.y.min(px(0.));
            state.set_scroll_offset(pos, cx);
            Some(row)
        });
        cx.notify();
    }

    fn go_to(&self, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        const ZERO: &str = "gotoLine.useZeroBasedOffset";
        let Some(app) = self.owner.upgrade().map(|ws| ws.read(cx).store.app.clone()) else {
            return;
        };
        let zero = Rc::new(Cell::new(
            commands::app_get_ui_state_item(app.clone(), ZERO.into())
                .ok()
                .flatten()
                .as_deref()
                == Some("true"),
        ));
        let title = tr(zh, "跳转到行", "Go to Line");
        let entry = cx.new(|cx| InputState::new(w, cx).default_value(":"));
        let field = entry.clone();
        let owner = cx.weak_entity();
        let input = self.input.clone();
        let crlf = self.crlf;
        let original = input.read(cx).scroll_offset();
        let preview = input.clone();
        let basis = zero.clone();
        cx.subscribe_in(&entry, w, move |doc, field, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::Change) {
                doc.preview_jump(field, basis.get(), original, cx);
                w.refresh();
            }
        })
        .detach();
        w.open_dialog(cx, move |dialog, w, cx| {
            let p = *cx.global::<Palette>();
            let value = field.read(cx).value();
            let query = value.trim().strip_prefix(':').unwrap_or(&value);
            let state = input.read(cx);
            let target = location::resolve(
                state.text(),
                crlf,
                state.indent_tab_size().tab_size,
                query,
                zero.get(),
            );
            let hint = location::hint(
                state.text(),
                crlf,
                state.indent_tab_size().tab_size,
                query,
                zero.get(),
                target,
            );
            let owner = owner.clone();
            let clicked = owner.clone();
            let zero = zero.clone();
            let app = app.clone();
            let preview = preview.clone();
            let focus = field.clone();
            let toggle_owner = owner.clone();
            let closing = owner.clone();
            let color = |dark, light| rgb(if p.dark { dark } else { light });
            dialog
                .margin_top(unit(42.))
                .min_h_0()
                .width(unit(600.).min(w.viewport_size().width - unit(24.)))
                .overlay(false)
                .close_button(false)
                .p(unit(6.))
                .gap(unit(6.))
                .bg(color(0x252526, 0xf0f0f0))
                .rounded_none()
                .border_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(unit(26.))
                        .bg(color(0x3c3c3c, 0xffffff))
                        .border_1()
                        .border_color(color(0x007fd4, 0x0087e1))
                        .child(
                            gpui_kit::component::input::Input::new(&field)
                                .appearance(false)
                                .bordered(false)
                                .aria_label(title)
                                .flex_1()
                                .h_full(),
                        )
                        .when(query.starts_with(':'), |d| {
                            d.child(
                                p.action_button("editor-zero-based")
                                    .ghost()
                                    .label("[0]")
                                    .tooltip("Toggle Zero-Based Offset")
                                    .h(unit(22.))
                                    .when(zero.get(), |b| b.bg(p.highlight.opacity(0.25)))
                                    .on_click(move |_, w, cx| {
                                        let next = !zero.get();
                                        zero.set(next);
                                        if let Err(e) = commands::app_set_ui_state_item(
                                            app.clone(),
                                            ZERO.into(),
                                            next.to_string(),
                                        ) {
                                            eprintln!("Unable to save offset preference: {e}");
                                        }
                                        let _ = toggle_owner.update(cx, |doc, cx| {
                                            doc.preview_jump(&focus, next, original, cx)
                                        });
                                        focus.update(cx, |s, cx| s.focus(w, cx));
                                        w.refresh();
                                    }),
                            )
                        }),
                )
                .child(
                    div()
                        .id("editor-goto-target")
                        .mt(unit(6.))
                        .h(unit(22.))
                        .flex()
                        .items_center()
                        .pl(unit(11.))
                        .rounded(unit(3.))
                        .bg(color(0x04395e, 0x0060c0))
                        .text_color(rgb(0xffffff))
                        .text_size(unit(13.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(hint)
                        .when_some(target, |d, (row, col)| {
                            d.cursor_pointer().on_click(move |_, w, cx| {
                                w.close_dialog(cx);
                                let _ = clicked.update(cx, |doc, cx| {
                                    doc.jump_row = None;
                                    doc.jump(row, col, w, cx);
                                    cx.notify();
                                });
                            })
                        }),
                )
                .on_close(move |_, _, cx| {
                    let _ = closing.update(cx, |doc, cx| {
                        doc.jump_row = None;
                        cx.notify();
                    });
                })
                .on_cancel(move |_, _, cx| {
                    preview.update(cx, |input, cx| input.set_scroll_offset(original, cx));
                    true
                })
                .on_ok(move |_, w, cx| {
                    let Some((row, col)) = target else {
                        return false;
                    };
                    let _ = owner.update(cx, |doc, cx| doc.jump(row, col, w, cx));
                    true
                })
        });
        w.defer(cx, move |w, cx| {
            entry.update(cx, |s, cx| {
                s.focus(w, cx);
                s.set_selected_range(1..1, cx);
            })
        });
    }
    pub(super) fn jump(&self, row: usize, col: usize, w: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded || !self.source_available(cx) {
            return;
        }
        self.input.update(cx, |state, cx| {
            let text = state.text();
            if row >= text.lines_len() {
                return;
            }
            let line = text.slice_line(row);
            let offset = line.utf16_to_byte_idx(col.min(line.len_utf16()));
            let chars = line.byte_to_char_idx(offset);
            state.set_cursor_position(Position::new(row as u32, chars as u32), w, cx);
        });
    }
    pub(super) fn status_menus(
        &self,
        p: Palette,
        zh: bool,
        dirty: bool,
        cx: &Context<Self>,
    ) -> Div {
        let current = self.encoding;
        let crlf = self.crlf;
        let editable = self.editable(cx);
        let language = self.input.read(cx).language_name();
        let name = languages::LANGUAGES
            .iter()
            .find(|l| l.0 == language.as_ref())
            .map_or("Plain Text", |l| l.1);
        let button = |id: &'static str| {
            gpui_kit::component::button::Button::new(id)
                .custom(
                    gpui_kit::component::button::ButtonCustomVariant::new(cx)
                        .foreground(p.faint)
                        .hover(p.card)
                        .hover_foreground(p.highlight)
                        .active(p.card),
                )
                .h(unit(24.))
                .rounded(unit(4.))
                .bg(p.card)
                .border_1()
                .border_color(p.border)
                .px(unit(8.))
                .text_size(crate::ui::text(11.))
        };
        let menu = |id: &'static str, label: String| {
            let owner = cx.weak_entity();
            let language = language.clone();
            self.editor_menu(id, button(id).toolbar_label(label), p, cx)
                .anchor(Anchor::BottomRight)
                .offset(unit(8.))
                .content(move |_, _, _| {
                    let row = |key: &'static str, title: String, active: bool, disabled: bool| {
                        let owner = owner.clone();
                        menu_row(p, key, disabled)
                            .when(active, |el| {
                                el.bg(p.active)
                                    .text_color(p.text)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!disabled, |el| {
                                el.on_click(move |_, w, cx| {
                                    let _ = owner.update(cx, |doc, cx| {
                                        doc.open_menu = None;
                                        cx.notify();
                                        match id {
                                            "file-encoding" => doc.reload(key, w, cx),
                                            "file-ending" => doc.ending(key == "crlf", w, cx),
                                            _ => doc.input.update(cx, |input, cx| {
                                                input.set_highlighter(key, cx);
                                                input.focus(w, cx);
                                            }),
                                        }
                                    });
                                })
                            })
                            .child(div().w_full().child(title))
                    };
                    let list = menu_list(p).test_support().w(unit(240.));
                    match id {
                        "file-ending" => list
                            .child(row("lf", "LF (Unix / Linux)".into(), !crlf, !editable))
                            .child(row("crlf", "CRLF (Windows)".into(), crlf, !editable)),
                        "file-encoding" => {
                            list.children(ENCODINGS.into_iter().map(|(key, _, _)| {
                                row(
                                    key,
                                    encoding_label(key, zh),
                                    current == key,
                                    dirty || !editable,
                                )
                            }))
                        }
                        _ => {
                            list.children(languages::LANGUAGES.iter().map(|&(key, label, _, _)| {
                                row(key, label.into(), language.as_ref() == key, false)
                            }))
                        }
                    }
                })
        };
        div()
            .flex()
            .items_center()
            .gap(unit(6.))
            .child(menu("file-ending", if crlf { "CRLF" } else { "LF" }.into()))
            .child(menu("file-encoding", encoding_label(current, zh)))
            .child(menu("file-language", name.into()))
    }
    pub(super) fn retry_encoding(
        &self,
        p: Palette,
        zh: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = tr(zh, "重新按编码打开", "Reopen with Encoding");
        let mut options = vec![("".into(), label.to_owned())];
        options.extend(ENCODINGS.map(|(id, _, _)| (id.into(), encoding_label(id, zh))));
        crate::ui::select::select(
            "file-read-encoding",
            "".into(),
            options,
            p,
            cx,
            |doc, value, w, cx| {
                if let Some(&(id, _, _)) =
                    ENCODINGS.iter().find(|item| Some(item.0) == value.as_str())
                {
                    doc.reload(id, w, cx);
                }
            },
        )
        .aria_label(label)
        .unavailable(vec!["".into()])
        .disabled(self.loading || self.saving || !self.source_available(cx))
    }

    fn reload(&mut self, encoding: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        if self.dirty(cx) || self.saving || self.loading {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.source_available(cx) || !ENCODINGS.iter().any(|item| item.0 == encoding) {
            return;
        }
        let app = ws.store.app.clone();
        let path = self.path.clone();
        let tab = self.tab.clone();
        let job = ws.store.runtime.spawn(async move {
            let enc = Some(read_encoding(encoding));
            if let Some(id) = tab {
                commands::app_read_remote_file(app, id, path, enc)
                    .await
                    .map_err(|e| e.to_string())
            } else {
                tokio::task::spawn_blocking(move || local_files::app_read_local_file(path, enc))
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())
            }
        });
        self.loading = true;
        self.saved = None;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = this.update_in(cx, |doc, w, cx| {
                doc.finish_reload(result, encoding, w, cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{ENCODINGS, encoding_label};
    #[test]
    fn encoding_families() {
        assert_eq!(encoding_label("gbk", true), "简体中文 (GBK)");
        assert_eq!(
            encoding_label("utf-8-bom", false),
            "Unicode (UTF-8 with BOM)"
        );
        assert_eq!(
            ENCODINGS
                .iter()
                .map(|e| e.0)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            15
        );
    }
}
