use super::{Sessions, Value, Workspace, commands, tr};
use crate::ui::unit;
use fileterm_lib::services::{PaneNode, SplitDirection};
#[cfg(test)]
use gpui_kit::point;
use gpui_kit::{
    BoxShadow, Context, Div, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Size,
    TestSupportExt, Window, div, prelude::*, px,
};

// Match .terminal-area.has-terminal-dock .terminal-host. Split weights
// apply to the full frame. Each terminal reserves space inside its leaf.
fn terminal_content(mut area: Size<Pixels>, local: bool) -> Size<Pixels> {
    if !local {
        area.height = (area.height - unit(40.)).max(px(1.));
    }
    area
}

pub(super) struct Resize {
    root: String,
    layout: PaneNode,
    path: Vec<usize>,
    row: bool,
    length: f32,
    start: Point<Pixels>,
    initial: f32,
    ratio: f32,
}
impl Resize {
    pub(super) fn update(&mut self, point: Point<Pixels>) {
        let delta = if self.row {
            point.x - self.start.x
        } else {
            point.y - self.start.y
        };
        self.ratio = (self.initial + f32::from(delta) / self.length.max(1.)).clamp(0.1, 0.9);
    }
}
impl Sessions {
    pub(super) fn session_tabs(&self) -> impl Iterator<Item = &Value> {
        self.snapshot["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["isBackground"] != true)
    }
    pub(super) fn splittable(&self, id: &str) -> bool {
        !id.starts_with("temporary-ssh-")
            && self.session_tabs().any(|t| {
                t["id"] == id && matches!(t["sessionType"].as_str(), Some("ssh" | "local"))
            })
    }
    pub(super) fn visible_pane(&self, id: &str) -> bool {
        self.active.as_deref().is_some_and(|root| {
            id == root
                || self
                    .session_tabs()
                    .any(|t| t["id"] == id && t["paneRootTabId"] == root)
        })
    }
    pub(super) fn pane_id(&self) -> Option<&str> {
        let root = self.active.as_deref()?;
        let pending = self.pending_panes.get(root).map(String::as_str);
        match pending
            .filter(|id| self.visible_pane(id))
            .or_else(|| self.snapshot["activePaneTabIdByRoot"][root].as_str())
        {
            Some(id) if self.visible_pane(id) => Some(id),
            _ => Some(root),
        }
    }
}
impl Workspace {
    pub(super) fn activate_pane(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if self.store.locked || !self.sessions.visible_pane(id) {
            return false;
        }
        if self.sessions.pane_id() != Some(id) {
            self.sessions.line_paste = None;
            let root = self.sessions.active.clone().unwrap();
            // Keep only the latest intent while one activation per root is in flight.
            let previous = self.sessions.pending_panes.insert(root.clone(), id.into());
            if previous.is_none() && !cfg!(test) {
                self.commit_pane(root, id.into(), cx);
            }
            cx.notify();
        }
        true
    }

    fn commit_pane(&mut self, root: String, id: String, cx: &mut Context<Self>) {
        let task = self.store.runtime.spawn(commands::app_set_active_pane(
            self.store.app.clone(),
            root.clone(),
            id.clone(),
        ));
        cx.spawn(async move |view, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| v.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let next = ws.sessions.pending_panes.remove(&root);
                match result {
                    Ok(snapshot) => ws.sessions.apply(snapshot, cx),
                    Err(e) => ws.show_error(e, cx),
                }
                if let Some(next) = next
                    && next != id
                    && !ws.store.locked
                    && ws
                        .sessions
                        .session_tabs()
                        .any(|t| t["id"] == root && t["paneRoot"]["kind"] == "split")
                    && (next == root
                        || ws
                            .sessions
                            .session_tabs()
                            .any(|t| t["id"] == next && t["paneRootTabId"] == root))
                {
                    ws.sessions.pending_panes.insert(root.clone(), next.clone());
                    ws.commit_pane(root, next, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn has_split(&self) -> bool {
        self.sessions.tabs.iter().any(|t| {
            t["id"].as_str() == self.sessions.active.as_deref() && t["paneRoot"]["kind"] == "split"
        })
    }

    pub(crate) fn close_current_pane(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.sessions.pane_id().map(str::to_owned) {
            self.close_leaf(&id, w, cx);
        }
    }

    fn close_leaf(&mut self, id: &str, w: &Window, cx: &mut Context<Self>) {
        if !self.can_navigate() || !self.has_split() || !self.sessions.visible_pane(id) {
            return;
        }
        let Some(root) = self.sessions.active.clone() else {
            return;
        };
        self.snapshot_task(
            commands::app_close_pane(self.store.app.clone(), root, id.into()),
            self.sessions.pane_id() == Some(id),
            w,
            cx,
        );
    }

    pub(crate) fn split_terminal(&mut self, direction: &str, w: &Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        let Some(id) = self.sessions.pane_id() else {
            return;
        };
        if !self.sessions.splittable(id) {
            return;
        }
        self.snapshot_task(
            commands::app_split_tab(self.store.app.clone(), id.into(), direction.into()),
            true,
            w,
            cx,
        );
    }

    pub(crate) fn track_pane_resize(
        &mut self,
        event: &gpui_kit::MouseMoveEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(drag) = &mut self.sessions.pane_drag else {
            return false;
        };
        if event.dragging() {
            drag.update(event.position);
        } else {
            self.sessions.pane_drag = None;
        }
        cx.notify();
        true
    }

    pub(super) fn finish_pane_resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        let Some(d) = self.sessions.pane_drag.take() else {
            return;
        };
        if self.sessions.active.as_ref() != Some(&d.root) || self.store.locked {
            return;
        }
        self.snapshot_task(
            commands::app_set_pane_weights_if_current(
                self.store.app.clone(),
                d.root,
                d.path,
                vec![d.ratio, 1. - d.ratio],
                Some(d.layout),
            ),
            false,
            w,
            cx,
        );
    }

    pub(super) fn terminal_tree(
        &mut self,
        id: &str,
        area: Size<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tree = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| serde_json::from_value(t["paneRoot"].clone()).ok());
        if self
            .sessions
            .pane_drag
            .as_ref()
            .is_some_and(|d| d.root != id || tree.as_ref() != Some(&d.layout))
        {
            self.sessions.pane_drag = None;
        }
        match tree {
            Some(node) => self.render_pane(&node, area, vec![], w, cx),
            None => self.terminal(
                id,
                terminal_content(area, self.sessions.is_local()),
                None,
                w,
                cx,
            ),
        }
    }

    fn render_pane(
        &mut self,
        node: &PaneNode,
        area: Size<Pixels>,
        path: Vec<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.palette;
        let base = div()
            .flex()
            .flex_none()
            .w(area.width)
            .h(area.height)
            .relative()
            .overflow_hidden();
        let root = self.sessions.active.clone().unwrap();
        match node {
            PaneNode::Leaf { tab_id } => {
                if !self.sessions.visible_pane(tab_id) {
                    return base;
                }
                let active = self.sessions.pane_id() == Some(tab_id.as_str());
                let focus = w
                    .use_keyed_state(format!("pane-focus-{tab_id}"), cx, |_, cx| {
                        cx.focus_handle()
                    })
                    .read(cx)
                    .clone();
                let focused = focus.contains_focused(w, cx);
                let id = tab_id.clone();
                let close = p
                    .close_button("close-pane", true)
                    .accessibility_label(tr(self.zh, "关闭窗格", "Close Pane"))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if ws.sessions.active.as_ref() == Some(&root) {
                            ws.close_leaf(&id, w, cx);
                        }
                    }));
                base.child(
                    div()
                        .id(SharedString::from(format!("pane-{tab_id}")))
                        .test_support()
                        .track_focus(&focus)
                        .group("pane")
                        .size_full()
                        .relative()
                        .child(
                            self.terminal(
                                tab_id,
                                terminal_content(area, self.sessions.is_local()),
                                Some(
                                    div()
                                        .absolute()
                                        .top(unit(8.))
                                        .right(unit(8.))
                                        .rounded_md()
                                        .shadow_sm()
                                        .bg(p.card.opacity(0.82))
                                        .when(!focused, |d| {
                                            d.invisible().group_hover("pane", |s| s.visible())
                                        })
                                        .child(close),
                                ),
                                w,
                                cx,
                            ),
                        )
                        .when(active, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border_2()
                                    .border_color(p.outline),
                            )
                        }),
                )
            }
            PaneNode::Split {
                direction,
                children,
                weights,
            } => {
                let row = *direction == SplitDirection::Row;
                let length = f32::from(if row { area.width } else { area.height });
                let count = children.len();
                let available =
                    (length - f32::from(unit(8.)) * count.saturating_sub(1) as f32).max(0.);
                let drag = self
                    .sessions
                    .pane_drag
                    .as_ref()
                    .filter(|d| d.root == root && d.path == path)
                    .map(|d| d.ratio);
                let mut container = base.when(!row, |d| d.flex_col());
                for (i, child) in children.iter().enumerate() {
                    let weight = if let Some(first) = drag {
                        if i == 0 { first } else { 1. - first }
                    } else if weights.len() == count {
                        weights[i]
                    } else {
                        1. / count as f32
                    };
                    let mut next = path.clone();
                    next.push(i);
                    let mut child_area = area;
                    if row {
                        child_area.width = px(available * weight);
                    } else {
                        child_area.height = px(available * weight);
                    }
                    container = container.child(self.render_pane(child, child_area, next, w, cx));
                    if i + 1 == count {
                        continue;
                    }
                    let key = path.clone();
                    let parent = root.clone();
                    let halo = move || {
                        vec![
                            BoxShadow::new(unit(0.), unit(0.), p.outline.opacity(0.28))
                                .spread_radius(unit(1.)),
                        ]
                    };
                    let divider = div()
                        .id(SharedString::from(format!("pane-divider-{path:?}-{i}")))
                        .test_support()
                        .group("divider")
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .when(row, |d| d.w(unit(8.)).h_full().cursor_col_resize())
                        .when(!row, |d| d.h(unit(8.)).w_full().cursor_row_resize())
                        .child(
                            div()
                                .when(row, |d| d.w(unit(1.)).h_full())
                                .when(!row, |d| d.h(unit(1.)).w_full())
                                .bg(p.border)
                                .when(drag.is_some(), |d| d.bg(p.outline).shadow(halo()))
                                .group_hover("divider", move |s| s.bg(p.outline).shadow(halo())),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |ws, e: &MouseDownEvent, _, cx| {
                                if count == 2 {
                                    let Some(layout) = ws
                                        .sessions
                                        .tabs
                                        .iter()
                                        .find(|t| t["id"] == parent)
                                        .and_then(|t| {
                                            serde_json::from_value(t["paneRoot"].clone()).ok()
                                        })
                                    else {
                                        return;
                                    };
                                    ws.sessions.pane_drag = Some(Resize {
                                        layout,
                                        root: parent.clone(),
                                        path: key.clone(),
                                        row,
                                        length,
                                        start: e.position,
                                        initial: weight,
                                        ratio: weight,
                                    });
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }),
                        );
                    container = container.child(divider);
                }
                container
            }
        }
    }
}

#[test]
fn divider_clamps_on_its_own_axis() {
    let mut d = Resize {
        root: "r".into(),
        layout: PaneNode::Leaf { tab_id: "r".into() },
        path: vec![1],
        row: true,
        length: 400.,
        start: point(px(100.), px(100.)),
        initial: 0.5,
        ratio: 0.5,
    };
    d.update(point(px(200.), px(800.)));
    assert_eq!(d.ratio, 0.75);
    d.row = false;
    d.update(point(px(200.), px(800.)));
    assert_eq!(d.ratio, 0.9);
    d.update(point(px(200.), px(-800.)));
    assert_eq!(d.ratio, 0.1);
}

#[test]
fn stale_tab_focus_and_resize_preserve_current_workspace() {
    use fileterm_lib::services::WorkspaceState;
    use serde_json::json;
    let (store, root) = crate::visual::fixture();
    store.runtime.block_on(async {
        let state = store.app.state::<WorkspaceState>();
        let mut tab: Value =
            serde_json::from_str::<Value>(include_str!("fixture.json")).unwrap()["tabs"][0].clone();
        tab["id"] = "a".into();
        tab["paneRoot"] = json!({"kind":"split","direction":"row","weights":[0.5,0.5],
            "children":[{"kind":"leaf","tabId":"a"},{"kind":"leaf","tabId":"b"}]});
        let mut child = tab.clone();
        child["id"] = "b".into();
        child["paneRoot"] = Value::Null;
        child["paneRootTabId"] = "other".into();
        *state.tabs.write().await = serde_json::from_value(json!([tab, child])).unwrap();
        let activate = |id: &str| commands::app_activate_tab(store.app.clone(), id.into());
        *state.active_tab_id.write().await = None;
        activate("removed").await.unwrap();
        activate("b").await.unwrap();
        assert!(state.active_tab_id.read().await.is_none());
        let focus =
            |id: &str| commands::app_set_active_pane(store.app.clone(), "a".into(), id.into());
        assert!(focus("b").await.is_err());
        assert_eq!(state.ai_session_revision("b").await, 0);
        state.tabs.write().await[1].pane_root_tab_id = Some("a".into());
        activate("b").await.unwrap();
        assert_eq!(state.active_tab_id.read().await.as_deref(), Some("a"));
        commands::app_hide_session_to_background(store.app.clone(), "b".into())
            .await
            .unwrap();
        activate("a").await.unwrap();
        activate("b").await.unwrap();
        assert!(state.active_tab_id.read().await.is_none());
        commands::app_attach_background_session(store.app.clone(), "b".into())
            .await
            .unwrap();
        assert_eq!(state.active_tab_id.read().await.as_deref(), Some("a"));
        focus("b").await.unwrap();
        focus("b").await.unwrap();
        assert_eq!(state.ai_session_revision("b").await, 1);
        focus("a").await.unwrap();
        assert_eq!(state.ai_session_revision("b").await, 2);
        let initial = state.tabs.read().await[0].pane_root.clone().unwrap();
        let resize = |layout| {
            commands::app_set_pane_weights_if_current(
                store.app.clone(),
                "a".into(),
                vec![],
                vec![0.3, 0.7],
                Some(layout),
            )
        };
        resize(initial.clone()).await.unwrap();
        let updated = state.tabs.read().await[0].pane_root.clone().unwrap();
        assert_ne!(updated, initial);
        state.tabs.write().await[0].pane_root = Some(initial.clone());
        resize(updated).await.unwrap();
        assert_eq!(
            state.tabs.read().await[0].pane_root.as_ref(),
            Some(&initial)
        );
        commands::app_close_tab(store.app.clone(), "b".into())
            .await
            .unwrap();
        {
            let tabs = state.tabs.read().await;
            assert_eq!(tabs.len(), 1);
            assert_eq!(tabs[0].id, "a");
            assert!(tabs[0].pane_root.is_none());
        }
        assert_eq!(state.active_tab_id.read().await.as_deref(), Some("a"));
        assert!(focus("b").await.is_err());
        assert!(state.active_pane_tab_id_by_root.read().await.is_empty());
        assert_eq!(state.ai_session_revision("b").await, 0);
    });
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn pane_drag_ends_over_navigation(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{size, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1450.), px(900.)));
    let pos = cx.update(|w, cx| {
        w.activate_window();
        w.render_frame(cx);
        let pos = w.find("navigation-resizer").bounds().center();
        view.update(cx, |ws, _| {
            ws.sessions.pane_drag = Some(Resize {
                root: "inactive".into(),
                layout: PaneNode::Leaf {
                    tab_id: "inactive".into(),
                },
                path: vec![],
                row: true,
                length: 400.,
                start: pos,
                initial: 0.5,
                ratio: 0.5,
            });
        });
        pos
    });
    let end = point(pos.x - px(60.), pos.y);
    cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).sessions.pane_drag.as_ref().unwrap().ratio,
            0.35
        )
    });
    cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
    cx.update(|_, cx| assert!(view.read(cx).sessions.pane_drag.is_none()));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn pane_close_failure_retry_and_late_focus(cx: &mut gpui_kit::TestAppContext) {
    use crate::visual::{connected_workspace, open_workspace, run_until};
    use serde_json::{Value, json};
    let (view, cx, root) = open_workspace(cx);
    let original = cx.update(|w,cx| {
        connected_workspace(&view,w,cx);
        view.update(cx,|ws,cx|{
            let mut original = ws.sessions.snapshot.clone();
            let mut split = original.clone();
            let regions:Value = serde_json::from_str(include_str!("../visual/workspace_regions.json")).unwrap();
            split["tabs"][0]["paneRoot"] = regions["pair"].clone();
            split["tabs"].as_array_mut().unwrap().push(json!({"id":"right","paneRootTabId":"terminal-demo","sessionType":"ssh","status":"connected"}));
            split["sessions"]["right"] = split["sessions"]["terminal-demo"].clone();
            split["activePaneTabIdByRoot"]["terminal-demo"]="right".into();
            split["workspaceRevision"]=201.into();
            ws.sessions.apply(split,cx);
            assert_eq!(ws.sessions.pane_id(), Some("right"));
            ws.close_current_pane(w,cx);
            assert_eq!(ws.sessions.pending_opens,1);
            original["workspaceRevision"]=202.into();
            original
        })
    });
    run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            assert!(ws.error.take().is_some());
            assert_eq!(ws.sessions.pane_id(), Some("right"));
            ws.snapshot_task(async move { Ok(original) }, true, w, cx);
            ws.navigate(crate::Page::Overview, cx);
            assert!(ws.sessions.active.is_none());
        })
    });
    run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
        view.read(cx).sessions.pending_opens == 0
    });
    cx.update(|_, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.sessions.snapshot["workspaceRevision"], 202);
        assert!(ws.sessions.active.is_none());
        assert!(ws.sessions.snapshot["sessions"]["right"].is_null());
    });
    std::fs::remove_dir_all(root).unwrap();
}
