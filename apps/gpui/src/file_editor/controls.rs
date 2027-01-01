use super::*;
use crate::Palette;
use crate::ui::PanelButton as _;
use gpui_kit::component::{
    WindowExt,
    input::{InputState, Position, RopeExt},
    menu::{DropdownMenu, PopupMenu},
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
fn encoding_items(
    mut menu: PopupMenu,
    owner: &WeakEntity<Document>,
    current: &str,
    zh: bool,
) -> PopupMenu {
    for (id, _, _) in ENCODINGS {
        let owner = owner.clone();
        menu = menu.item(
            crate::ui::menu_action(encoding_label(id, zh), false)
                .checked(id == current)
                .on_click(move |_, w, cx| {
                    let _ = owner.update(cx, |doc, cx| doc.reload(id, w, cx));
                }),
        );
    }
    menu.scrollable(true).max_h(unit(360.))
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

impl Document {
    pub(super) fn menu_bar(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let mut bar = div().flex().items_center().gap(unit(4.));
        let editable = self.editable(cx);
        let dirty = self.dirty(cx);
        let can_reload = !dirty && !self.saving && !self.loading && self.source_available(cx);
        let current = self.encoding;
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
            bar = bar.child(
                p.action_button(key)
                    .ghost()
                    .h(unit(26.))
                    .px(unit(9.))
                    .text_size(crate::ui::text(12.))
                    .toolbar_label(title)
                    .dropdown_menu(move |mut menu, w, cx| {
                        for &(action, label) in &items {
                            let owner = owner.clone();
                            if action == Reload && can_reload {
                                menu = menu.submenu(label, w, cx, move |popup, _, _| {
                                    encoding_items(popup, &owner, current, zh)
                                });
                                continue;
                            }
                            if matches!(action, Select | Traditional) {
                                menu = menu.separator();
                            }
                            let mut item =
                                crate::ui::menu_action(label, false).disabled(match action {
                                    Save => !editable || !dirty,
                                    Reload => !can_reload,
                                    Undo | Redo | Traditional | Simplified | Replace => !editable,
                                    _ => false,
                                });
                            if let Some((_, on)) = toggles.iter().find(|(id, _)| *id == action) {
                                item = item.checked(*on);
                            }
                            menu = menu.item(item.on_click(move |_, w, cx| {
                                let _ = owner.update(cx, |doc, cx| doc.act(action, w, cx));
                            }));
                        }
                        menu
                    }),
            );
        }
        bar
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let mut main = if cfg!(target_os = "macos") {
            Modifiers::command()
        } else {
            Modifiers::control()
        };
        let action = if key.modifiers == main {
            match key.key.as_str() {
                "s" => Save,
                "f" => Find,
                "h" if !cfg!(target_os = "macos") => Replace,
                "g" => GoTo,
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
        if w.has_active_dialog(cx) {
            return;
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
            Reload => return,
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
            input.focus(w, cx);
            match action {
                Undo => w.dispatch_action(Box::new(gpui_kit::component::input::Undo), cx),
                Redo => w.dispatch_action(Box::new(gpui_kit::component::input::Redo), cx),
                Select => input.select_all(w, cx),
                Find | Replace => input.open_search(action == Replace, cx),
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

    fn go_to(&self, zh: bool, w: &mut Window, cx: &mut Context<Self>) {
        let title = tr(zh, "跳转到行", "Go to Line");
        let lines = self.counts(cx).0;
        let current = self.cursor(cx).0;
        let entry = cx.new(|cx| InputState::new(w, cx).default_value(current.to_string()));
        let owner = cx.weak_entity();
        let field = entry.clone();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let entry = field.clone();
            let owner = owner.clone();
            let valid = location(&entry.read(cx).value(), lines).is_some();
            crate::ui::confirm::action(
                dialog,
                cx,
                title,
                Some(format!(
                    "{} 1–{lines}  ({})",
                    tr(zh, "行", "Line"),
                    tr(zh, "行:列", "line:column")
                )),
            )
            .child(crate::ui::form_input(&entry, *cx.global::<Palette>(), w, cx).aria_label(title))
            .when(!valid, |d| {
                d.child(div().text_color(cx.global::<Palette>().danger).child(tr(
                    zh,
                    "行号超出范围",
                    "Line number out of range",
                )))
            })
            .ok_text(title)
            .cancel_text(tr(zh, "取消", "Cancel"))
            .on_ok(move |_, w, cx| {
                let Some((row, col)) = location(&entry.read(cx).value(), lines) else {
                    return false;
                };
                let _ = owner.update(cx, |doc, cx| doc.jump(row, col, w, cx));
                true
            })
        });
        w.defer(cx, move |w, cx| {
            entry.update(cx, |s, cx| {
                s.focus(w, cx);
                s.select_all(w, cx);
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
        let owner = cx.weak_entity();
        let endings = owner.clone();
        let syntax = owner.clone();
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
        div()
            .flex()
            .items_center()
            .gap(unit(6.))
            .child(
                button("file-ending")
                    .toolbar_label(if crlf { "CRLF" } else { "LF" })
                    .disabled(!self.editable(cx))
                    .dropdown_menu(move |mut menu, _, _| {
                        for (ending, label) in [(false, "LF"), (true, "CRLF")] {
                            let owner = endings.clone();
                            menu = menu.item(
                                crate::ui::menu_action(label, false)
                                    .checked(ending == crlf)
                                    .on_click(move |_, w, cx| {
                                        let _ =
                                            owner.update(cx, |doc, cx| doc.ending(ending, w, cx));
                                    }),
                            );
                        }
                        menu
                    }),
            )
            .child(
                button("file-encoding")
                    .toolbar_label(encoding_label(current, zh))
                    .disabled(dirty || self.loading || self.saving || !self.source_available(cx))
                    .dropdown_menu(move |menu, _, _| encoding_items(menu, &owner, current, zh)),
            )
            .child(button("file-language").toolbar_label(name).dropdown_menu(
                move |mut menu, _, _| {
                    for &(id, label, _, _) in languages::LANGUAGES {
                        let owner = syntax.clone();
                        menu = menu.item(
                            crate::ui::menu_action(label, false)
                                .checked(id == language.as_ref())
                                .on_click(move |_, w, cx| {
                                    let _ = owner.update(cx, |doc, cx| {
                                        doc.input.update(cx, |input, cx| {
                                            input.set_highlighter(id, cx);
                                            input.focus(w, cx);
                                        });
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    menu.scrollable(true).max_h(unit(360.))
                },
            ))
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

fn location(s: &str, lines: usize) -> Option<(usize, usize)> {
    let (line, col) = s.trim().split_once(':').unwrap_or((s, "1"));
    let row = line.trim().parse::<usize>().ok()?.checked_sub(1)?;
    let column = col.trim().parse::<usize>().ok()?.checked_sub(1)?;
    (row < lines).then_some((row, column))
}

#[cfg(test)]
mod tests {
    use super::{ENCODINGS, encoding_label, location};
    #[test]
    fn go_to_validation_and_encoding_families() {
        assert_eq!(location(" 2:3 ", 2), Some((1, 2)));
        assert_eq!(location("1", 1), Some((0, 0)));
        for value in ["", "0", "3", "2:0", "1:1:2", "-1", "1:"] {
            assert_eq!(location(value, 2), None);
        }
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
