use super::{Sessions, Tab};
use crate::{Page, Workspace, manager::Preview, ui::unit};
use fileterm_lib::commands;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::rc::Rc;

struct Drag {
    order: Rc<Vec<Tab>>,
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
    fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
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

    fn neighbor(&self, grouped: bool, id: &str) -> Option<usize> {
        let visible = self.visible_tabs(grouped);
        let at = visible.iter().position(|&i| i == self.selected())?;
        visible[at + 1..]
            .iter()
            .chain(visible[..at].iter().rev())
            .copied()
            .find(|&i| match &self.order[i] {
                Tab::Session(key) | Tab::Monitor(key, _) => key != id,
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
        order: Rc<Vec<Tab>>,
        label: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let menu = self.tab_menu(index, order.clone(), label.clone(), cx);
        button
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |ws, _, w, cx| {
                    cx.stop_propagation();
                    ws.close_tab(index, w, cx);
                }),
            )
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
                if !ws.can_navigate() || ws.sessions.order != *drag.order {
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
        if !self.sessions.tabs.iter().any(|t| t["id"] == id) {
            return;
        }
        let hide = self.hide_managed(&id);
        let app = self.store.app.clone();
        let mut activate = None;
        if self.sessions.active.as_ref() == Some(&id) {
            if let Some(index) = self.sessions.neighbor(self.server_mode(), &id) {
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
                    commands::app_close_tab(app, id).await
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
    fn drag_preserves_active_home_even_for_duplicate_titles(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.new_home(cx);
                ws.new_home(cx);
            });
            w.render_frame(cx);
            w.drag_to(("tab", 2usize), ("tab", 0usize), cx);
            assert_eq!(view.read(cx).sessions.home, 0);
            view.update(cx, |ws, _| {
                let s = &mut ws.sessions;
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
                assert_eq!(s.neighbor(true, "a"), Some(3));
                assert_eq!(s.neighbor(false, "a"), Some(2));
                s.reorder(3, 0);
                assert_eq!(s.home, 1);
                assert_eq!(s.neighbor(true, "a"), Some(0));
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
