use super::{Sessions, Tab};
use crate::{Page, Workspace, manager::Preview, ui::unit};
use fileterm_lib::commands;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::rc::Rc;

pub(crate) struct TabSnapshot {
    pub(super) tabs: Vec<Tab>,
    homes: Vec<String>,
}

impl TabSnapshot {
    pub(crate) fn matches(&self, sessions: &mut Sessions) -> bool {
        self.tabs == sessions.order && sessions.home_ids.order(&self.tabs) == self.homes
    }
}

struct Drag {
    order: Rc<TabSnapshot>,
    index: usize,
}

fn hide_managed(tabs: &[Value], id: &str) -> bool {
    let Some(tab) = tabs.iter().find(|t| t["id"] == id) else {
        return false;
    };
    !id.starts_with("temporary-ssh-")
        && tab["profileId"].as_str().is_some_and(|p| !p.is_empty())
        && tab["layout"] != "desktop"
        && matches!(tab["status"].as_str(), Some("connecting" | "connected"))
        && !tabs.iter().any(|other| {
            other["id"] != id
                && other["paneRootTabId"].is_null()
                && other["profileId"] == tab["profileId"]
        })
}

impl Sessions {
    pub(crate) fn tab_snapshot(&mut self) -> Rc<TabSnapshot> {
        Rc::new(TabSnapshot {
            tabs: self.order.clone(),
            homes: self.home_ids.order(&self.order).to_vec(),
        })
    }

    pub(super) fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
        self.home_ids.move_tab(&self.order, from, to);
        let tab = self.order.remove(from);
        self.order.insert(to, tab);
        if self.home == from {
            self.home = to;
        } else if from < self.home && self.home <= to {
            self.home -= 1;
        } else if to <= self.home && self.home < from {
            self.home += 1;
        }
    }

    pub(super) fn neighbor(&self, grouped: bool, removed_session: Option<&str>) -> Option<usize> {
        let visible = self.visible_tabs(grouped);
        let at = visible.iter().position(|&i| i == self.selected())?;
        visible[at + 1..]
            .iter()
            .chain(visible[..at].iter().rev())
            .copied()
            .find(|&i| match &self.order[i] {
                Tab::Session(key) | Tab::Monitor(key, _) => Some(key.as_str()) != removed_session,
                Tab::Home(_) => true,
            })
    }
}

impl Workspace {
    pub(crate) fn reveal_tab(&self, index: usize) {
        if let Some(pos) = self
            .sessions
            .visible_tabs(self.server_mode())
            .iter()
            .position(|&i| i == index)
        {
            self.sessions.tab_scroll.scroll_to_item(pos);
        }
    }
    pub(crate) fn tab_events(
        &self,
        button: Stateful<Div>,
        index: usize,
        order: Rc<TabSnapshot>,
        label: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let menu = self.tab_menu(index, order.clone(), label.clone(), cx);
        let right = order.clone();
        let middle = order.clone();
        button
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, _, w, cx| {
                    // The parent context menu opens after this event bubbles.
                    if !right.matches(&mut ws.sessions) {
                        cx.stop_propagation();
                        return;
                    }
                    if ws.sessions.selected() != index {
                        ws.switch_tab(index, w, cx);
                    }
                }),
            )
            .on_aux_click(cx.listener(move |ws, event: &ClickEvent, w, cx| {
                if event.is_middle_click() {
                    cx.stop_propagation();
                    if middle.matches(&mut ws.sessions) {
                        ws.close_tab(index, w, cx);
                    }
                }
            }))
            .on_drag(Drag { index, order }, move |_, _, _, cx| {
                cx.new(|_| Preview(label.clone(), p))
            })
            .drag_over::<Drag>(move |style, drag, _, _| {
                if drag.index < index {
                    style.border_r(unit(2.))
                } else if drag.index > index {
                    style.border_l(unit(2.))
                } else {
                    style
                }
                .border_color(p.highlight)
            })
            .on_drop(cx.listener(move |ws, drag: &Drag, _, cx| {
                if !ws.can_navigate() || !drag.order.matches(&mut ws.sessions) {
                    return;
                }
                let visible = ws.sessions.visible_tabs(ws.server_mode());
                if visible.contains(&drag.index) && visible.contains(&index) {
                    ws.sessions.reorder(drag.index, index);
                    ws.reveal_tab(ws.sessions.selected());
                    cx.notify();
                }
            }))
            .test_support()
            .context_menu(menu)
    }

    pub(super) fn hide_managed(&self, id: &str) -> bool {
        self.server_mode()
            && self.sessions.snapshot["tabs"]
                .as_array()
                .is_some_and(|tabs| hide_managed(tabs, id))
    }

    pub(super) fn close_visible_session(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hide = self.hide_managed(&id);
        self.leave_visible_session(id, hide, w, cx);
    }

    pub(crate) fn hide_external_session(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || id.starts_with("temporary-ssh-")
            || !self
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == id && matches!(t["source"].as_str(), Some("cli" | "mcp")))
        {
            return;
        }
        self.leave_visible_session(id, true, w, cx);
    }

    fn leave_visible_session(
        &mut self,
        id: String,
        hide: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sessions.tabs.iter().any(|t| t["id"] == id) {
            return;
        }
        let app = self.store.app.clone();
        let expected = super::close_revisions(&self.sessions, &id);
        let mut activate = None;
        if self.sessions.active.as_ref() == Some(&id) {
            if let Some(index) = self.sessions.neighbor(self.server_mode(), Some(&id)) {
                if let Tab::Session(key) = &self.sessions.order[index] {
                    let key = key.clone();
                    self.remember_host(&key);
                    self.sessions.active = Some(key.clone());
                    self.sessions.inspector = None;
                    self.sessions.focus.focus(w, cx);
                    self.reveal_tab(index);
                    activate = Some(key);
                } else {
                    self.switch_tab(index, w, cx);
                }
            } else {
                self.navigate(Page::Overview, cx);
            }
        }
        self.snapshot_task(
            async move {
                if let Some(key) = activate {
                    commands::app_activate_tab(app.clone(), key).await?;
                }
                if hide {
                    commands::app_hide_session_to_background(app, id).await
                } else {
                    commands::app_close_confirmed_tab(app, id, expected).await
                }
            },
            false,
            w,
            cx,
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, Tab, hide_managed};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    #[test]
    fn last_group_session_excludes_desktops_temporary_and_duplicate_roots() {
        let tab = json!({"id":"a","profileId":"p","status":"connected"});
        let pane = json!({"id":"b","profileId":"p","paneRootTabId":"a"});
        assert!(hide_managed(&[tab.clone(), pane], "a"));
        assert!(!hide_managed(
            &[
                tab.clone(),
                json!({"id":"b","profileId":"p","isBackground":true})
            ],
            "a"
        ));
        for (key, value) in [
            ("id", "temporary-ssh-1"),
            ("layout", "desktop"),
            ("profileId", ""),
            ("status", "error"),
        ] {
            let mut other = tab.clone();
            other[key] = json!(value);
            assert!(!hide_managed(
                std::slice::from_ref(&other),
                other["id"].as_str().unwrap()
            ));
        }
    }
    #[gpui_kit::test]
    fn context_selects_tab_and_middle_click_waits_for_release(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::MouseButton;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let (first, second) = cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.new_home(cx));
            w.render_frame(cx);
            (
                w.find(("tab", 0usize)).bounds().center(),
                w.find(("tab", 1usize)).bounds().center(),
            )
        });
        cx.simulate_mouse_down(first, MouseButton::Right, Default::default());
        cx.simulate_mouse_up(first, MouseButton::Right, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.selected(), 0));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|w, cx| w.render_frame(cx));
        cx.simulate_mouse_down(second, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 2));
        cx.simulate_mouse_up(first, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 2));
        cx.simulate_mouse_down(second, MouseButton::Middle, Default::default());
        cx.simulate_mouse_up(second, MouseButton::Middle, Default::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.order.len(), 1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn drag_preserves_active_home_even_for_duplicate_titles(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.new_home(cx);
            });
            w.render_frame(cx);
            let before = view.update(cx, |ws, _| ws.sessions.tab_snapshot());
            w.drag_to(("tab", 2usize), ("tab", 0usize), cx);
            assert_eq!(view.read(cx).sessions.home, 0);
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
                assert!(before.tabs == s.order);
                assert!(!before.matches(s));
                s.order = vec![
                    Tab::Home(Page::Overview),
                    Tab::Session("a".into()),
                    Tab::Session("b".into()),
                    Tab::Session("c".into()),
                ];
                s.active = Some("a".into());
                s.tabs = vec![
                    json!({"id":"a","profileId":"x"}),
                    json!({"id":"b","profileId":"y"}),
                    json!({"id":"c","profileId":"x"}),
                ];
                assert_eq!(s.neighbor(true, Some("a")), Some(3));
                assert_eq!(s.neighbor(false, Some("a")), Some(2));
                s.reorder(3, 0);
                assert_eq!(s.home, 1);
                assert_eq!(s.neighbor(true, Some("a")), Some(0));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
