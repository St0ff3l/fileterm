mod drag;
use super::{field, keys, rows::Row, table};
use crate::{
    Page, Workspace, icon, tr,
    ui::{text, unit},
};
use gpui_kit::{
    component::{
        WindowExt,
        button::{ButtonVariant, ButtonVariants},
        input::{InputEvent, InputState},
        menu::{ContextMenuExt, PopupMenu},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Tree {
    state: Value,
    expanded: HashSet<String>,
    error: Option<String>,
    pub(super) delete_error: Option<String>,
    edit: Option<(String, Entity<InputState>)>,
}

impl Tree {
    pub(super) fn load(&mut self, state: Value) -> Vec<(String, String)> {
        self.state = state;
        let mut groups: Vec<_> = keys::folders(&self.state)
            .enumerate()
            .map(|(i, (id, name))| {
                (
                    self.order(id, (i as i64 + 1) * 1000),
                    (id.to_owned(), name.to_owned()),
                )
            })
            .collect();
        groups.sort_by_key(|g| g.0);
        self.expanded
            .retain(|id| groups.iter().any(|(_, g)| &g.0 == id));
        groups.into_iter().map(|(_, g)| g).collect()
    }
    pub(super) fn order(&self, id: &str, default: i64) -> i64 {
        let order = if self.state["itemOrder"].is_null() {
            &self.state["keyOrder"]
        } else {
            &self.state["itemOrder"]
        };
        order[id].as_i64().unwrap_or(default)
    }
    fn changed(
        &self,
        id: &str,
        name: Option<&str>,
        items: &[Value],
        zh: bool,
    ) -> Result<Value, &'static str> {
        let mut next = self.state.clone();
        if let Some(name) = name
            && (name.is_empty() || keys::folders(&next).any(|(key, n)| key != id && n == name))
        {
            return Err(tr(
                zh,
                "请填写未使用的文件夹名称",
                "Enter a unique folder name",
            ));
        }
        if next["folders"].is_null() {
            next["folders"] = json!([]);
        }
        let groups = next["folders"]
            .as_array_mut()
            .ok_or("Invalid folder list")?;
        if id.is_empty() {
            let name = name.ok_or("Missing name")?;
            let max = keys::folders(&self.state)
                .enumerate()
                .map(|(i, (id, _))| self.order(id, (i as i64 + 1) * 1000))
                .chain(items.iter().filter(|t| t["folderId"].is_null()).map(|t| {
                    self.order(field(t, "id"), t["importedAt"].as_i64().unwrap_or_default())
                }))
                .max()
                .unwrap_or_default()
                .max(0);
            let id = fileterm_lib::storage::new_id("ssh-folder");
            groups.push(json!({"id":id,"name":name}));
            if next["itemOrder"].is_null() {
                next["itemOrder"] = next["keyOrder"].clone();
            }
            if next["itemOrder"].is_null() {
                next["itemOrder"] = json!({});
            }
            next["itemOrder"]
                .as_object_mut()
                .ok_or("Invalid key order")?
                .insert(id, max.saturating_add(1000).into());
        } else {
            let index = groups
                .iter()
                .position(|g| g["id"] == id)
                .ok_or("Folder no longer exists")?;
            if let Some(name) = name {
                groups[index]["name"] = name.into();
            } else {
                groups.remove(index);
                if let Some(map) = next["assignments"].as_object_mut() {
                    map.retain(|_, v| *v != id);
                }
                for key in ["itemOrder", "keyOrder"] {
                    if let Some(map) = next[key].as_object_mut() {
                        map.remove(id);
                    }
                }
            }
        }
        Ok(next)
    }
}

impl super::Library {
    pub(super) fn apply_key_tree(&mut self, state: Value) {
        self.groups = self.key_tree.load(state);
        let names: HashMap<_, _> = self
            .groups
            .iter()
            .map(|(id, name)| (id.as_str(), name))
            .collect();
        if !names.contains_key(self.active.as_str()) {
            self.active.clear();
        }
        for key in &mut self.items {
            let folder = field(&self.key_tree.state["assignments"], field(key, "id"));
            if let Some(name) = names.get(folder) {
                key["folderName"] = name.as_str().into();
                key["folderId"] = folder.into();
            } else if let Some(fields) = key.as_object_mut() {
                fields.remove("folderName");
                fields.remove("folderId");
            }
        }
    }
}

impl Workspace {
    pub(super) fn can_delete_key(&self, id: &str) -> bool {
        self.page == Page::Keys
            && !self.store.locked
            && !self.library.loading
            && self
                .library
                .items
                .iter()
                .any(|k| k["id"] == id && k["usageCount"] == 0)
    }

    pub(crate) fn refresh_key_manager(&mut self, rows: &[Value], cx: &mut Context<Self>) {
        if self.page != Page::Keys || self.store.locked {
            return;
        }
        self.library.key_tree.delete_error = None;
        if self.library.loading {
            // Invalidate an older read without losing its pending folder metadata.
            self.load_library(cx);
        } else {
            self.library.items = rows.to_vec();
            self.library
                .apply_key_tree(self.library.key_tree.state.clone());
        }
    }

    fn save_key_tree(&mut self, next: Value, cx: &mut Context<Self>) -> bool {
        if self.store.locked || self.page != Page::Keys || self.library.loading {
            return false;
        }
        let app = self.store.app.clone();
        let result = match keys::read_state_snapshot(app.clone()) {
            Ok((_, current)) if current != self.library.key_tree.state => {
                self.library.apply_key_tree(current);
                Err(tr(
                    self.zh,
                    "文件夹已变化，请刷新后重试",
                    "Folders changed. Refresh and retry.",
                )
                .to_owned())
            }
            Ok((expected, _)) => match fileterm_lib::commands::app_compare_and_set_ui_state_item(
                app.clone(),
                keys::UI_KEY.into(),
                expected,
                next.to_string(),
            ) {
                Ok(true) => Ok(()),
                Ok(false) => {
                    if let Ok(current) = keys::read_state(app) {
                        self.library.apply_key_tree(current);
                    }
                    Err(tr(
                        self.zh,
                        "文件夹已变化，请刷新后重试",
                        "Folders changed. Refresh and retry.",
                    )
                    .to_owned())
                }
                Err(e) => Err(e.to_string()),
            },
            Err(e) => Err(e.to_string()),
        };
        self.library.key_tree.error = result.err();
        if self.library.key_tree.error.is_some() {
            cx.notify();
            return false;
        }
        self.library.apply_key_tree(next);
        cx.notify();
        true
    }

    pub(super) fn edit_key_folder(
        &mut self,
        folder: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.page != Page::Keys || self.library.loading {
            return;
        }
        let id = folder.unwrap_or_default();
        let name = self
            .library
            .groups
            .iter()
            .find(|g| g.0 == id)
            .map(|g| g.1.clone())
            .unwrap_or_default();
        self.library.active.clear();
        if id.is_empty() {
            self.library.scroll.set_offset(Default::default());
        }
        let input = cx
            .new(|cx| InputState::new(w, cx).placeholder(tr(self.zh, "文件夹名称", "Folder name")));
        cx.subscribe(&input, |ws, input, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                || !ws
                    .library
                    .key_tree
                    .edit
                    .as_ref()
                    .is_some_and(|(_, e)| *e == input)
            {
                return;
            }
            let (id, draft) = ws.library.key_tree.edit.take().unwrap();
            cx.notify();
            if ws.store.locked || ws.page != Page::Keys {
                return;
            }
            let value = input.read(cx).value();
            let name = value.trim();
            if name.is_empty() || (!id.is_empty() && ws.library.groups.iter().any(|g| g.1 == name))
            {
                return;
            }
            if id.is_empty() && ws.library.groups.iter().any(|g| g.1 == name) {
                ws.library.key_tree.edit = Some((id, draft));
                return;
            }
            match ws
                .library
                .key_tree
                .changed(&id, Some(name), &ws.library.items, ws.zh)
            {
                Ok(state) => {
                    if !ws.save_key_tree(state, cx)
                        && (id.is_empty() || ws.library.groups.iter().any(|g| g.0 == id))
                    {
                        ws.library.key_tree.edit = Some((id, draft));
                    }
                }
                Err(e) => ws.show_error(e.into(), cx),
            }
        })
        .detach();
        input.update(cx, |s, cx| {
            s.set_value(name, w, cx);
            s.focus(w, cx);
            s.select_all(w, cx);
        });
        self.library.key_tree.edit = Some((id, input));
        cx.notify();
    }

    fn remove_key_folder(
        &mut self,
        id: String,
        name: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let owner = cx.weak_entity();
        self.library.key_tree.delete_error = None;
        let note = if zh {
            format!("删除文件夹「{name}」？其中的密钥将移回全部密钥。")
        } else {
            format!("Delete “{name}”? Its keys will return to All keys.")
        };
        let error = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        w.open_alert_dialog(cx, move |d, w, cx| {
            let error = error.clone();
            let message = error.borrow().clone();
            let (owner, id, name) = (owner.clone(), id.clone(), name.clone());
            crate::ui::confirm::action(d, cx, tr(zh, "删除", "Delete"), Some(note.clone()))
                .in_window(w)
                .ok_text(tr(zh, "删除", "Delete"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .when_some(message, |dialog, e| {
                    dialog.child(crate::interaction::modal_error(
                        *cx.global::<crate::Palette>(),
                        e,
                    ))
                })
                .on_ok(move |_, w, cx| {
                    owner
                        .update(cx, |ws, cx| {
                            if ws.store.locked || ws.page != Page::Keys || ws.library.loading {
                                return false;
                            }
                            let result =
                                if ws.library.groups.iter().any(|g| g.0 == id && g.1 == name) {
                                    ws.library
                                        .key_tree
                                        .changed(&id, None, &ws.library.items, zh)
                                } else {
                                    Err(tr(
                                        zh,
                                        "文件夹已变化，请刷新后重试",
                                        "Folders changed. Refresh and retry.",
                                    ))
                                };
                            match result {
                                Ok(next) => {
                                    if ws.save_key_tree(next, cx) {
                                        return true;
                                    }
                                    *error.borrow_mut() = ws.library.key_tree.error.take();
                                }
                                Err(e) => *error.borrow_mut() = Some(e.to_owned()),
                            }
                            w.refresh();
                            false
                        })
                        .unwrap_or(false)
                })
        });
    }

    pub(super) fn key_menu(
        &self,
        id: &str,
        folder: bool,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let owner = cx.weak_entity();
        let zh = self.zh;
        let id = id.to_owned();
        let can_delete = folder || self.can_delete_key(&id);
        move |menu, _, _| {
            let item = |title, delete: bool| {
                let id = id.clone();
                let owner = owner.clone();
                if delete && !can_delete {
                    gpui_kit::component::menu::PopupMenuItem::new(title).disabled(true)
                } else {
                    crate::ui::menu_action(title, delete)
                }
                .on_click(move |_, w, cx| {
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.store.locked || ws.page != Page::Keys || ws.library.loading {
                            return;
                        }
                        if folder {
                            let Some((_, name)) = ws.library.groups.iter().find(|g| g.0 == id)
                            else {
                                return;
                            };
                            if delete {
                                ws.remove_key_folder(id.clone(), name.clone(), w, cx);
                            } else {
                                ws.edit_key_folder(Some(id.clone()), w, cx);
                            }
                        } else if let Some(key) =
                            ws.library.items.iter().find(|key| key["id"] == id)
                        {
                            if delete {
                                if can_delete && key["usageCount"] == 0 {
                                    ws.library_action(
                                        super::actions::Action::DeleteKey,
                                        &id,
                                        w,
                                        cx,
                                    );
                                }
                            } else {
                                ws.key_dialog(Some(&id), w, cx);
                            }
                        }
                    });
                })
            };
            let (edit, delete) = if folder {
                (
                    tr(zh, "重命名文件夹", "Rename folder"),
                    tr(zh, "删除文件夹", "Delete folder"),
                )
            } else {
                (
                    tr(zh, "修改备注", "Edit note"),
                    tr(zh, "删除密钥", "Delete key"),
                )
            };
            menu.min_w(unit(144.))
                .item(item(edit, false))
                .separator()
                .item(item(delete, true))
        }
    }

    pub(super) fn key_rows(
        &self,
        rows: Vec<Row>,
        filter: &str,
        compact: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rendered = vec![];
        let lib = &self.library;
        if let Some(message) = lib
            .key_tree
            .delete_error
            .as_ref()
            .or(lib.key_tree.error.as_ref())
        {
            rendered.push(
                crate::interaction::modal_error(self.palette, message.clone())
                    .mx(unit(14.))
                    .my(unit(10.))
                    .py(unit(9.))
                    .px(unit(12.))
                    .rounded(unit(8.))
                    .into_any_element(),
            );
        }
        if !lib.active.is_empty() {
            rendered.extend(
                rows.into_iter()
                    .enumerate()
                    .map(|(i, row)| self.library_row(i, row, compact, false, cx)),
            );
            return rendered;
        }
        if lib
            .key_tree
            .edit
            .as_ref()
            .is_some_and(|(id, _)| id.is_empty())
        {
            rendered.push(self.folder_line("", "", compact, w, cx));
        }
        let mut children: HashMap<String, Vec<_>> = HashMap::new();
        let mut roots = vec![];
        for (i, row) in rows.into_iter().enumerate() {
            let folder = field(row.data, "folderId");
            if folder.is_empty() {
                roots.push((
                    lib.key_tree
                        .order(&row.id, row.data["importedAt"].as_i64().unwrap_or_default()),
                    None,
                    Some((i, row)),
                ));
            } else {
                children
                    .entry(folder.to_owned())
                    .or_default()
                    .push((i, row));
            }
        }
        for (i, (id, name)) in lib.groups.iter().enumerate() {
            if filter.is_empty() || name.to_lowercase().contains(filter) {
                roots.push((
                    lib.key_tree.order(id, (i as i64 + 1) * 1000),
                    Some((id, name)),
                    None,
                ));
            }
        }
        if lib.sort.manual() {
            roots.sort_by_key(|r| r.0);
        } else if lib.sort.column != "type" || !lib.sort.descending {
            roots.sort_by_key(|r| r.1.is_none());
        }
        for (_, folder, row) in roots {
            if let Some((id, name)) = folder {
                rendered.push(self.folder_line(id, name, compact, w, cx));
                if lib.key_tree.expanded.contains(id) {
                    let nested = children.remove(id).unwrap_or_default();
                    if nested.is_empty() {
                        rendered.push(
                            table::line(true)
                                .h(unit(36.))
                                .pl(unit(52.))
                                .text_size(text(13.))
                                .text_color(self.palette.muted)
                                .child(tr(self.zh, "空文件夹", "Empty Folder"))
                                .into_any_element(),
                        );
                    }
                    for (i, row) in nested {
                        rendered.push(self.library_row(i, row, compact, false, cx));
                    }
                }
            } else if let Some((i, row)) = row {
                rendered.push(self.library_row(i, row, compact, false, cx));
            }
        }
        rendered
    }

    fn folder_line(
        &self,
        id: &str,
        name: &str,
        compact: bool,
        w: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let tree = &self.library.key_tree;
        let expanded = tree.expanded.contains(id);
        let row = table::line(true)
            .id(format!("key-folder-{id}"))
            .h(unit(36.))
            .group("key-folder")
            .text_size(text(13.))
            .text_color(p.text)
            .hover(|s| s.bg(p.hover));
        let label = div().flex().items_center().gap(unit(7.)).child(icon(
            if expanded {
                "manager-app-chevron-down"
            } else {
                "manager-app-chevron-right"
            },
            12.,
            p.muted,
        ));
        let columns = |row: Stateful<Div>, label: Div| {
            row.child(if compact {
                div().flex_1().child(label)
            } else {
                table::cell(true, 0).child(label)
            })
            .when(!compact, |d| {
                d.children((1..5).map(|i| table::cell(true, i).child("--")))
            })
        };
        if let Some((_, input)) = tree.edit.as_ref().filter(|(key, _)| key == id) {
            let label = label
                .child(
                    div().flex_1().min_w_0().child(
                        crate::ui::compact_input(input, p, w, cx, 24.)
                            .text_size(text(13.))
                            .aria_label(tr(self.zh, "文件夹名称", "Folder Name")),
                    ),
                )
                .when(id.is_empty(), |d| d.child(div().w(unit(14.))));
            return columns(row, label)
                .child(table::cell(true, 5))
                .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        cx.stop_propagation();
                        w.prevent_default();
                        ws.library.key_tree.edit = None;
                        cx.notify();
                    }
                }))
                .into_any_element();
        }
        let label = label.child(div().truncate().child(name.to_owned()));
        let id = id.to_owned();
        let name = name.to_owned();
        let menu = self.key_menu(&id, true, cx);
        let rename = id.clone();
        let delete = id.clone();
        self.key_drag(columns(row, label), &id, &name, true, cx)
            .role(Role::Button)
            .aria_label(name.clone())
            .tab_index(0)
            .cursor_pointer()
            .child(
                table::cell(true, 5)
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(unit(4.))
                    .opacity(0.)
                    .group_hover("key-folder", |s| s.opacity(1.))
                    .child(
                        p.icon_button(format!("folder-rename-{id}"))
                            .ghost()
                            .map(crate::ui::button_tip(tr(
                                self.zh,
                                "重命名文件夹",
                                "Rename folder",
                            )))
                            .child(icon("manager-app-edit", 14., p.muted))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                cx.stop_propagation();
                                ws.edit_key_folder(Some(rename.clone()), w, cx)
                            })),
                    )
                    .child(
                        p.icon_button(format!("folder-delete-{id}"))
                            .ghost()
                            .map(crate::ui::button_tip(tr(
                                self.zh,
                                "删除文件夹",
                                "Delete folder",
                            )))
                            .child(icon("manager-app-trash", 14., p.danger))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                cx.stop_propagation();
                                ws.remove_key_folder(delete.clone(), name.clone(), w, cx)
                            })),
                    ),
            )
            .on_click(cx.listener(move |ws, _, _, cx| {
                let expanded = &mut ws.library.key_tree.expanded;
                if !expanded.remove(&id) {
                    expanded.insert(id.clone());
                }
                cx.notify();
            }))
            .test_support()
            .context_menu(menu)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Tree, keys};
    use gpui_kit::{px, size, test::TestWindowExt};
    use serde_json::json;

    #[test]
    fn metadata_changes_preserve_keys_and_unknown_fields() {
        let mut tree = Tree::default();
        let groups=tree.load(json!({"folders":[{"id":"b","name":"B","flag":true},{"id":"a","name":"A"}],
            "keyOrder":{"a":100,"b":200,"key":500},"assignments":{"key":"a","other":"b"},"future":1}));
        assert_eq!(groups[0].0, "a");
        assert!(tree.changed("b", Some("A"), &[], false).is_err());
        let renamed = tree.changed("b", Some("New"), &[], false).unwrap();
        assert_eq!(
            renamed["folders"][0],
            json!({"id":"b","name":"New","flag":true})
        );
        let deleted = tree.changed("a", None, &[], false).unwrap();
        assert_eq!(deleted["assignments"], json!({"other":"b"}));
        assert_eq!(deleted["keyOrder"], json!({"b":200,"key":500}));
        assert_eq!(deleted["future"], 1);
        let added = tree
            .changed(
                "",
                Some("C"),
                &[json!({"id":"key","importedAt":123})],
                false,
            )
            .unwrap();
        let new_id = added["folders"][2]["id"].as_str().unwrap();
        assert_eq!(added["itemOrder"][new_id], 1500);
        assert_eq!(added["itemOrder"]["key"], 500);
    }

    #[gpui_kit::test]
    fn duplicate_create_and_concurrent_delete_preserve_state(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1522.), px(797.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(crate::Page::Keys);
                let state = json!({"folders":[{"id":"a","name":"A"}],"assignments":{"k0":"a"}});
                fileterm_lib::commands::app_set_ui_state_item(
                    ws.store.app.clone(),
                    keys::UI_KEY.into(),
                    state.to_string(),
                )
                .unwrap();
                ws.library.apply_key_tree(state);
                ws.edit_key_folder(None, w, cx);
                cx.notify();
            });
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.input("A", cx);
            w.press("enter", cx);
            w.render_frame(cx);
            assert!(view.read(cx).library.key_tree.edit.is_some());
            w.press("escape", cx);
            w.render_frame(cx);
            let ws = view.read(cx);
            let mut external = ws.library.key_tree.state.clone();
            external["extension"] = 99.into();
            fileterm_lib::commands::app_set_ui_state_item(
                ws.store.app.clone(),
                keys::UI_KEY.into(),
                external.to_string(),
            )
            .unwrap();
            w.click("folder-delete-a", cx);
        });
        for retry in [false, true] {
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.update(|w, cx| {
                use gpui_kit::component::WindowExt;
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                assert_eq!(view.read(cx).library.groups.len(), 1);
                if retry {
                    assert_eq!(view.read(cx).library.key_tree.state["extension"], 99);
                }
                w.click("ok", cx);
            });
        }
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.update(|w, cx| {
            use gpui_kit::component::WindowExt;
            w.render_frame(cx);
            assert!(view.read(cx).library.groups.is_empty());
            assert!(!w.has_active_dialog(cx));
            let ws = view.read(cx);
            let state = keys::read_state(ws.store.app.clone()).unwrap();
            assert_eq!(state["extension"], 99);
            assert!(state["assignments"]["k0"].is_null());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn folder_inline_rename_and_cancel(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1522.), px(797.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(crate::Page::Keys);
                let state = json!({"folders":[{"id":"a","name":"A"}],"assignments":{"k0":"a"}});
                fileterm_lib::commands::app_set_ui_state_item(
                    ws.store.app.clone(),
                    keys::UI_KEY.into(),
                    state.to_string(),
                )
                .unwrap();
                ws.library.apply_key_tree(state);
                cx.notify();
            });
            w.render_frame(cx);
            w.click("key-folder-a", cx);
            assert!(view.read(cx).library.key_tree.expanded.contains("a"));
            w.click("folder-rename-a", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.press("escape", cx);
            assert!(view.read(cx).library.key_tree.edit.is_none());
            assert_eq!(view.read(cx).library.groups[0].1, "A");
            w.click("folder-rename-a", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let input = view
                .read(cx)
                .library
                .key_tree
                .edit
                .as_ref()
                .unwrap()
                .1
                .clone();
            input.update(cx, |s, cx| s.set_value("  Example  ", w, cx));
            w.press("enter", cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = keys::read_state(view.read(cx).store.app.clone()).unwrap();
            assert_eq!(state["folders"][0]["name"], "Example");
            assert_eq!(state["assignments"]["k0"], "a");
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn delete_feedback_survives_cancel_until_keys_change(cx: &mut gpui_kit::TestAppContext) {
        use crate::{Page, library::actions::Action};
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Keys);
                ws.library_action(Action::DeleteKey, "k0", w, cx);
                ws.key_library_changed(
                    &json!([{"id":"k0","name":"id_ed25519","usageCount":1}]),
                    cx,
                );
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("ok", cx);
            assert!(w.has_active_dialog(cx));
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            view.update(cx, |ws, cx| {
                assert!(ws.library.key_tree.delete_error.is_some());
                assert!(!ws.can_delete_key("k0"));
                ws.key_library_changed(
                    &json!([{"id":"k0","name":"id_ed25519","usageCount":0}]),
                    cx,
                );
                assert!(ws.library.key_tree.delete_error.is_none());
                assert!(ws.can_delete_key("k0"));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn reference_events_update_keys_without_losing_folders(cx: &mut gpui_kit::TestAppContext) {
        use crate::{Page, library::actions::Action};
        use gpui_kit::component::WindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Keys);
                ws.library.apply_key_tree(
                json!({"folders":[{"id":"folder","name":"Team"}],"assignments":{"k0":"folder"}}),
            );
                assert!(ws.can_delete_key("k0"));
                ws.key_library_changed(&json!([{"id":"k0","name":"test","usageCount":2}]), cx);
                assert_eq!(ws.library.items[0]["folderName"], "Team");
                assert!(!ws.can_delete_key("k0"));
                ws.library_action(Action::DeleteKey, "k0", w, cx);
                assert!(!w.has_active_dialog(cx));
                ws.key_library_changed(&json!([{"id":"k0","name":"test"}]), cx);
                assert!(!ws.can_delete_key("k0"));
                ws.key_library_changed(&json!([{"id":"k0","name":"test","usageCount":0}]), cx);
                assert!(ws.can_delete_key("k0"));
                ws.key_library_changed(&json!([]), cx);
                assert!(!ws.can_delete_key("k0"));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
