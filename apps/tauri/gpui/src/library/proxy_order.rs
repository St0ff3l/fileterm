use super::{field, managed::group};
use crate::{Page, Workspace, manager::Preview};
use gpui_kit::{Context, Div, DragMoveEvent, Stateful, prelude::*};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
};

pub(super) const KEY: &str = "fileterm.proxy-manager.manual-order";
pub(super) fn protocol(item: &Value) -> u8 {
    match group(item, Page::Proxies) {
        "ssh" => 0,
        "http-tunnel" => 1,
        "socks5" => 2,
        _ => 3,
    }
}
pub(super) fn timestamp(item: &Value) -> Option<i64> {
    item["updatedAt"]
        .as_i64()
        .or_else(|| item["createdAt"].as_i64())
}
pub(super) fn references(item: &Value) -> u64 {
    item["usageCount"].as_u64().unwrap_or_else(|| {
        item["boundConnectionNames"]
            .as_array()
            .map_or(0, |v| v.len() as u64)
    })
}
fn key(item: &Value) -> String {
    let kind = if item["host"].is_string() {
        "proxy"
    } else {
        "tunnel"
    };
    format!("{kind}:{}", field(item, "id"))
}
pub(super) fn arrange<'a, T>(rows: &mut [T], order: &[String], data: impl Fn(&T) -> &'a Value) {
    let rank: HashMap<_, _> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
    rows.sort_by_cached_key(|row| rank.get(&key(data(row))).copied().unwrap_or(usize::MAX));
}

struct Drag {
    source: String,
    below: Cell<bool>,
}

fn moved(
    mut all: Vec<String>,
    mut visible: Vec<String>,
    source: &str,
    target: &str,
    below: bool,
) -> Option<Vec<String>> {
    if source == target {
        return None;
    }
    let before = visible.iter().position(|id| id == source)?;
    let item = visible.remove(before);
    let index = visible.iter().position(|id| id == target)?;
    visible.insert(index + usize::from(below), item);
    let slots: HashSet<_> = visible.iter().cloned().collect();
    let mut next = visible.into_iter();
    for id in &mut all {
        if slots.contains(id) {
            *id = next.next()?;
        }
    }
    next.next().is_none().then_some(all)
}

impl Workspace {
    pub(super) fn proxy_drag(
        &self,
        row: Stateful<Div>,
        data: &Value,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = self.palette;
        let target = key(data);
        let name = field(data, "name").to_owned();
        row.on_drag(
            Drag {
                source: target.clone(),
                below: Cell::new(false),
            },
            move |_, _, _, cx| cx.new(|_| Preview(name.clone(), p)),
        )
        .on_drag_move(move |e: &DragMoveEvent<Drag>, _, cx| {
            if e.bounds.contains(&e.event.position) {
                e.drag(cx)
                    .below
                    .set(e.event.position.y >= e.bounds.center().y);
            }
        })
        .drag_over::<Drag>(move |style, d, _, _| {
            if d.below.get() {
                style.border_b_2()
            } else {
                style.border_t_2()
            }
            .border_color(p.highlight)
        })
        .on_drop(cx.listener(move |ws, d: &Drag, _, cx| {
            if ws.store.locked
                || ws.page != Page::Proxies
                || ws.library.sort.column != "custom"
                || ws.library.routes
            {
                return;
            }
            let Some((_, search)) = ws
                .library
                .searches
                .iter()
                .find(|(page, _)| *page == Page::Proxies)
            else {
                return;
            };
            let filter = search.read(cx).value().trim().to_lowercase();
            let visible = ws
                .library_rows(&filter)
                .into_iter()
                .map(|r| key(r.data))
                .collect();
            let mut items: Vec<_> = ws.library.items.iter().collect();
            arrange(&mut items, &ws.library.proxy_order, |v| *v);
            let Some(order) = moved(
                items.into_iter().map(key).collect(),
                visible,
                &d.source,
                &target,
                d.below.get(),
            ) else {
                return;
            };
            let value = serde_json::Value::from(order.clone()).to_string();
            match fileterm_lib::commands::app_set_ui_state_item(
                ws.store.app.clone(),
                KEY.into(),
                value,
            ) {
                Ok(_) => {
                    ws.library.proxy_order = order;
                    cx.notify();
                }
                Err(e) => ws.show_error(e.to_string(), cx),
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{key, moved};
    use serde_json::json;
    #[test]
    fn moving_filtered_proxies_keeps_hidden_slots_and_separates_tunnels() {
        let a = key(&json!({"id":"a","host":"localhost"}));
        let b = key(&json!({"id":"a","type":"ssh"}));
        let all = vec![a.clone(), "hidden".into(), b.clone()];
        let visible = vec![a.clone(), b.clone()];
        assert!(moved(all.clone(), visible.clone(), "absent", &b, true).is_none());
        assert_eq!(
            moved(all, visible, &a, &b, true).unwrap(),
            [b, "hidden".into(), a]
        );
    }
}
