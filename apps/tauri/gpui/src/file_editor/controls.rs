use super::*;
use crate::Palette;
use crate::ui::unit;
use gpui_kit::component::{
    input::{Redo, Undo},
    menu::{DropdownMenu, PopupMenuItem},
};

const ENCODINGS: [(&str, &str); 15] = [
    ("utf-8", "UTF-8"),
    ("utf-8-bom", "UTF-8 BOM"),
    ("utf-16le", "UTF-16 LE"),
    ("utf-16be", "UTF-16 BE"),
    ("gb18030", "GB18030"),
    ("gbk", "GBK"),
    ("big5", "Big5"),
    ("shift_jis", "Shift_JIS"),
    ("euc-jp", "EUC-JP"),
    ("iso-2022-jp", "ISO-2022-JP"),
    ("euc-kr", "EUC-KR"),
    ("cp949", "CP949"),
    ("windows-1252", "Windows-1252"),
    ("iso-8859-1", "ISO-8859-1"),
    ("windows-1251", "Windows-1251"),
];

#[derive(Clone, Copy)]
enum Action {
    Save,
    Undo,
    Redo,
    Select,
    Find,
    Replace,
    Wrap,
    Numbers,
}

impl Document {
    pub(super) fn menu_bar(&self, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let mut bar = div().flex().items_center().gap(unit(2.));
        let blocked = self.saving || self.loading || !self.dirty(cx);
        for (key, title, items) in [
            (
                "file",
                tr(zh, "文件", "File"),
                vec![(Action::Save, tr(zh, "保存", "Save"))],
            ),
            (
                "edit",
                tr(zh, "编辑", "Edit"),
                vec![
                    (Action::Undo, tr(zh, "撤销", "Undo")),
                    (Action::Redo, tr(zh, "重做", "Redo")),
                    (Action::Select, tr(zh, "全选", "Select all")),
                ],
            ),
            (
                "search",
                tr(zh, "搜索", "Search"),
                vec![
                    (Action::Find, tr(zh, "查找", "Find")),
                    (Action::Replace, tr(zh, "替换", "Replace")),
                ],
            ),
            (
                "preferences",
                tr(zh, "偏好设置", "Preferences"),
                vec![
                    (Action::Wrap, tr(zh, "自动换行", "Word wrap")),
                    (Action::Numbers, tr(zh, "显示行号", "Show line numbers")),
                ],
            ),
        ] {
            let owner = cx.weak_entity();
            let (wrap, numbers) = (self.wrap, self.numbers);
            bar = bar.child(
                p.action_button(key)
                    .ghost()
                    .h(unit(28.))
                    .px(unit(8.))
                    .label(title)
                    .dropdown_menu(move |mut menu, _, _| {
                        for &(action, label) in &items {
                            let owner = owner.clone();
                            let item = PopupMenuItem::new(label);
                            let item = match action {
                                Action::Save => item.disabled(blocked),
                                Action::Wrap => item.checked(wrap),
                                Action::Numbers => item.checked(numbers),
                                _ => item,
                            };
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

    fn act(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(action, Action::Save) {
            self.save(w, cx);
            return;
        }
        self.input.update(cx, |input, cx| {
            input.focus(w, cx);
            match action {
                Action::Undo => w.dispatch_action(Box::new(Undo), cx),
                Action::Redo => w.dispatch_action(Box::new(Redo), cx),
                Action::Select => input.select_all(w, cx),
                Action::Find | Action::Replace => {
                    input.open_search(matches!(action, Action::Replace), cx)
                }
                Action::Wrap => {
                    self.wrap = !self.wrap;
                    input.set_soft_wrap(self.wrap, w, cx)
                }
                Action::Numbers => {
                    self.numbers = !self.numbers;
                    input.set_line_number(self.numbers, w, cx)
                }
                Action::Save => unreachable!(),
            }
        });
        cx.notify();
    }

    pub(super) fn encoding_menu(
        &self,
        p: Palette,
        dirty: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.encoding;
        let owner = cx.weak_entity();
        p.action_button("file-encoding")
            .ghost()
            .h(unit(26.))
            .label(ENCODINGS.iter().find(|e| e.0 == current).unwrap().1)
            .disabled(dirty || self.loading || self.saving)
            .dropdown_menu(move |mut menu, _, _| {
                for (id, title) in ENCODINGS {
                    let owner = owner.clone();
                    menu = menu.item(PopupMenuItem::new(title).checked(id == current).on_click(
                        move |_, w, cx| {
                            let _ = owner.update(cx, |doc, cx| doc.reload(id, w, cx));
                        },
                    ));
                }
                menu
            })
    }

    fn reload(&mut self, encoding: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        if self.dirty(cx) || self.saving || self.loading {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if ws.store.locked {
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
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|v| v);
            let _ = this.update_in(cx, |doc, w, cx| {
                doc.loading = false;
                if !doc.dirty(cx) && !owner.read(cx).store.locked {
                    match result {
                        Ok(text) => {
                            let contents = text
                                .strip_prefix('\u{feff}')
                                .unwrap_or(&text)
                                .replace("\r\n", "\n");
                            doc.input
                                .update(cx, |input, cx| input.set_value(contents, w, cx));
                            doc.baseline = doc.input.read(cx).value();
                            doc.counts = counts(&doc.baseline);
                            doc.crlf = text.contains("\r\n");
                            doc.encoding = if encoding == "utf-8" && text.starts_with('\u{feff}') {
                                "utf-8-bom"
                            } else {
                                encoding
                            };
                            doc.original = text;
                            doc.loaded = true;
                            doc.saved = false;
                            doc.error = None;
                        }
                        Err(e) => doc.error = Some(e),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
