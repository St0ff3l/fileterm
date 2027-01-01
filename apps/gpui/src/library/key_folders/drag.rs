use super::{Tree, field, keys};
use crate::{Page, Workspace, manager::Preview};
use gpui_kit::{Context, Div, DragMoveEvent, Stateful, prelude::*};
use serde_json::{Value, json};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
enum Position {
    Above,
    Inside,
    Below,
}
struct Drag {
    source: String,
    folder: bool,
    position: Cell<Position>,
    revision: u64,
}

impl Tree {
    fn moved(
        &self,
        items: &[Value],
        source: &str,
        target: &str,
        position: Position,
    ) -> Option<Value> {
        if source.is_empty() || source == target {
            return None;
        }
        let folders: Vec<_> = keys::folders(&self.state).map(|(id, _)| id).collect();
        let key = |id: &str| items.iter().find(|v| v["id"] == id);
        let is_folder = folders.contains(&source);
        if !is_folder {
            key(source)?;
        }
        let parent = if position == Position::Inside {
            if is_folder || (!target.is_empty() && !folders.contains(&target)) {
                return None;
            }
            target
        } else if folders.contains(&target) {
            ""
        } else {
            field(key(target)?, "folderId")
        };
        if is_folder && !parent.is_empty() {
            return None;
        }
        let mut siblings = vec![];
        if parent.is_empty() {
            for (i, id) in folders.iter().enumerate() {
                if *id != source {
                    siblings.push((*id, self.order(id, (i as i64 + 1) * 1000)));
                }
            }
        }
        for item in items {
            let id = field(item, "id");
            if id != source && field(item, "folderId") == parent {
                siblings.push((
                    id,
                    self.order(id, item["importedAt"].as_i64().unwrap_or_default()),
                ));
            }
        }
        siblings.sort_by_key(|(_, rank)| *rank);
        let mut next = self.state.clone();
        if !is_folder {
            if parent.is_empty() {
                if let Some(assign) = next["assignments"].as_object_mut() {
                    assign.remove(source);
                }
            } else {
                next["assignments"][source] = parent.into();
            }
        }
        if next["itemOrder"].is_null() {
            next["itemOrder"] = next["keyOrder"].clone();
        }
        if next["itemOrder"].is_null() {
            next["itemOrder"] = json!({});
        }
        let order = next["itemOrder"].as_object_mut()?;
        if position == Position::Inside && !parent.is_empty() {
            let rank = siblings
                .last()
                .map_or(0, |s| s.1)
                .max(0)
                .saturating_add(1000);
            order.insert(source.to_string(), rank.into());
        } else {
            let index = if position == Position::Inside {
                siblings.len()
            } else {
                siblings.iter().position(|s| s.0 == target)?
                    + usize::from(position == Position::Below)
            };
            siblings.insert(index, (source, 0));
            for (i, (id, _)) in siblings.into_iter().enumerate() {
                order.insert(id.to_owned(), ((i + 1) * 1000).into());
            }
        }
        Some(next)
    }
}

impl Workspace {
    pub(in crate::library) fn key_sidebar_drop(
        &self,
        row: Stateful<Div>,
        target: &str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let target = target.to_owned();
        let p = self.palette;
        row.drag_over::<Drag>(
            move |style, d, _, _| if d.folder { style } else { style.bg(p.active) },
        )
        .on_drop(
            cx.listener(move |ws, d: &Drag, _, cx| ws.drop_key(d, &target, Position::Inside, cx)),
        )
    }

    pub(in crate::library) fn key_drag(
        &self,
        row: Stateful<Div>,
        id: &str,
        name: &str,
        folder: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        if !self.library.sort.manual()
            || self.library.loading
            || self.library.key_tree.edit.is_some()
        {
            return row;
        }
        let p = self.palette;
        let target = id.to_owned();
        let label = name.to_owned();
        row.on_drag(
            Drag {
                source: target.clone(),
                folder,
                position: Cell::new(Position::Above),
                revision: self.library.revision,
            },
            move |_, _, _, cx| cx.new(|_| Preview(label.clone(), p)),
        )
        .on_drag_move(move |e: &DragMoveEvent<Drag>, _, cx| {
            if !e.bounds.contains(&e.event.position) {
                return;
            }
            let d = e.drag(cx);
            let y = (e.event.position.y - e.bounds.top()) / e.bounds.size.height;
            d.position
                .set(if folder && !d.folder && (0.25..=0.75).contains(&y) {
                    Position::Inside
                } else if y >= 0.5 {
                    Position::Below
                } else {
                    Position::Above
                });
        })
        .drag_over::<Drag>(move |s, d, _, _| match d.position.get() {
            Position::Inside => s.bg(p.active),
            Position::Above => s.border_t_2().border_color(p.highlight),
            Position::Below => s.border_b_2().border_color(p.highlight),
        })
        .on_drop(
            cx.listener(move |ws, d: &Drag, _, cx| ws.drop_key(d, &target, d.position.get(), cx)),
        )
    }

    fn drop_key(&mut self, d: &Drag, target: &str, position: Position, cx: &mut Context<Self>) {
        if self.page != Page::Keys
            || self.store.locked
            || self.library.loading
            || self.library.revision != d.revision
            || !self.library.sort.manual()
        {
            return;
        }
        let Some(next) =
            self.library
                .key_tree
                .moved(&self.library.items, &d.source, target, position)
        else {
            return;
        };
        if self.save_key_tree(next, cx) && position == Position::Inside && !target.is_empty() {
            self.library.key_tree.expanded.insert(target.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Position::*, Tree};
    use serde_json::json;
    #[test]
    fn drag_preserves_unrelated_siblings_and_never_nests_folders() {
        let mut t = Tree::default();
        t.load(json!({"folders":[{"id":"f","name":"F"}],"assignments":{"a":"f"},"keyOrder":{"a":200,"z":500}}));
        let items = [
            json!({"id":"a","folderId":"f"}),
            json!({"id":"b"}),
            json!({"id":"z"}),
        ];
        let into = t.moved(&items, "b", "f", Inside).unwrap();
        assert_eq!(into["assignments"]["b"], "f");
        assert_eq!(into["itemOrder"]["b"], 1200);
        let above = t.moved(&items, "b", "a", Above).unwrap();
        assert_eq!(above["itemOrder"]["b"], 1000);
        assert_eq!(above["itemOrder"]["a"], 2000);
        assert_eq!(above["itemOrder"]["z"], 500);
        assert!(t.moved(&items, "f", "a", Above).is_none());
        let root = t.moved(&items, "a", "", Inside).unwrap();
        assert!(root["assignments"]["a"].is_null());
        assert_eq!(root["itemOrder"]["a"], 4000);
    }
}
