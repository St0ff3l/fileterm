use super::{Dashboard, Row, Tree, Workspace, role_info};
use crate::{Page, icon, ui::unit};
use gpui_kit::{
    App, Context, Div, KeyDownEvent, MouseButton, Role, SharedString, TestSupportExt, div,
    prelude::*,
};
use std::cell::Cell;

pub(super) struct CardDrag {
    source: String,
    root: String,
    pub(super) after: Cell<bool>,
}

impl CardDrag {
    pub(super) fn new(source: &str, root: &str) -> Self {
        Self {
            source: source.into(),
            root: root.into(),
            after: Cell::new(false),
        }
    }
}

impl Dashboard {
    pub(super) fn can_reorder(&self, cx: &App) -> bool {
        !self.list
            && self.source.0.manual()
            && self.tag.is_empty()
            && self.status == 0
            && self.search.read(cx).value().trim().is_empty()
    }

    pub(in crate::manager) fn focus_profile(&mut self, id: &str) {
        self.focus_request = Some(id.to_owned());
    }

    pub(super) fn restore_selection(&mut self, focus_mode: bool) {
        if self.last_focus_mode && !focus_mode {
            self.collapsed = false;
        }
        self.last_focus_mode = focus_mode;
        if let Some(key) = self
            .focus_request
            .take()
            .filter(|id| self.source.1.contains(id))
        {
            self.selected = Some(key);
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|id| !id.is_empty() && !self.source.1.contains(id))
        {
            self.selected = self.source.1.first().cloned();
        }
    }
}

impl Workspace {
    pub(super) fn reorder_dashboard(
        &mut self,
        drag: &CardDrag,
        target: &str,
        cx: &mut Context<Self>,
    ) {
        use super::super::tree::Placement;
        if self.page != Page::Overview
            || !self.server_mode()
            || self.store.locked
            || !self.manager.sort.manual()
            || !self.dashboard.can_reorder(cx)
            || self.hosts.folder.as_deref().unwrap_or_default() != drag.root
        {
            return;
        }
        let tree = Tree::new(&self.store.profiles, &self.store.folders);
        let visible = tree
            .walk(&drag.root, None, self.manager.sort)
            .into_iter()
            .filter(|(n, _)| !n.folder())
            .map(|(n, _)| n.id)
            .collect::<Vec<_>>();
        if !visible.contains(&drag.source.as_str())
            || !visible.contains(&target)
            || visible
                .iter()
                .copied()
                .ne(self.dashboard.source.1.iter().map(String::as_str))
        {
            return;
        }
        let position = if drag.after.get() {
            Placement::After
        } else {
            Placement::Before
        };
        let Some((parent, order)) = tree.target(&drag.source, target, position) else {
            return;
        };
        let parent = (!parent.is_empty()).then(|| parent.to_string());
        if let Err(e) = self.store.move_item(&drag.source, parent.as_deref(), order) {
            self.show_error(e, cx);
        } else if let Some(parent) = parent {
            self.manager.expanded.insert(parent);
        }
        cx.notify();
    }

    pub(super) fn server_tags(
        &self,
        row: &Row,
        location: &'static str,
        limit: usize,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let tags = row.node.data["tags"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut content = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(unit(4.))
            .overflow_hidden()
            .when(location == "inspector", |d| d.flex_wrap());
        if location == "inspector" {
            let (symbol, role) = role_info(row.node.text("deviceRole"), self.zh);
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(4.))
                    .px(unit(6.))
                    .h(unit(19.))
                    .rounded(unit(3.))
                    .bg(p.chip)
                    .text_size(crate::ui::text(10.))
                    .text_color(p.muted)
                    .child(icon(symbol, 12., p.muted))
                    .child(role),
            );
        }
        for (index, tag) in tags
            .iter()
            .filter_map(|v| v.as_str())
            .take(limit)
            .enumerate()
        {
            let active = tag == self.dashboard.tag;
            let tag = tag.to_string();
            let toggle = tag.clone();
            let label = tag.clone();
            content = content.child(
                div()
                    .id(SharedString::from(format!(
                        "dashboard-tag-{location}-{}-{index}",
                        row.id
                    )))
                    .role(Role::Button)
                    .aria_label(tag.clone())
                    .aria_selected(active)
                    .focusable()
                    .tab_stop(true)
                    .min_w_0()
                    .max_w(unit(84.))
                    .truncate()
                    .px(unit(6.))
                    .h(unit(19.))
                    .line_height(crate::ui::text(17.))
                    .border_1()
                    .border_color(if active { p.highlight } else { p.border })
                    .rounded(unit(3.))
                    .text_size(crate::ui::text(10.))
                    .cursor_pointer()
                    .bg(if active { p.selected } else { p.chip })
                    .text_color(if active { p.highlight } else { p.muted })
                    .hover(move |s| s.bg(p.hover))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.dashboard.toggle_tag(&tag);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            ws.dashboard.toggle_tag(&toggle);
                            w.prevent_default();
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .child(label)
                    .test_support(),
            );
        }
        if tags.len() > limit {
            content = content.child(format!("+{}", tags.len() - limit));
        }
        content
    }
}

impl Dashboard {
    fn toggle_tag(&mut self, tag: &str) {
        if self.tag == tag {
            self.tag.clear()
        } else {
            self.tag = tag.into()
        }
        self.scroll.set_offset(Default::default());
    }
}

#[gpui_kit::test]
fn dashboard_tag_toggle_clear_focus_and_filtered_drop(cx: &mut gpui_kit::TestAppContext) {
    use crate::{Page, visual::open_workspace};
    use gpui_kit::test::TestWindowExt;
    use serde_json::json;
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        owner.update(cx, |ws, cx| {
            ws.set_preference(json!({"workspaceMode":"server-management"}), w, cx);
            ws.store.profiles = vec![
                json!({"id":"a","name":"Alpha","tags":["edge","lab","prod","more"],"type":"ssh"}),
                json!({"id":"b","name":"Beta","type":"ssh"}),
            ];
            ws.store.folders.clear();
            ws.sessions.tabs = vec![json!({"profileId":"b","id":"tab"})];
            ws.manager.sort = Default::default();
            ws.page = Page::Overview;
            ws.remember_host("tab");
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-b").selected(), Some(true));
        w.click("dashboard-tag-card-a-0", cx);
        w.render_frame(cx);
        assert!(w.try_find("dashboard-b").is_none());
        assert_eq!(w.find("dashboard-a").selected(), Some(true));
        owner.update(cx, |ws, cx| {
            assert!(!ws.dashboard.can_reorder(cx));
            let drag = CardDrag::new("a", "");
            ws.reorder_dashboard(&drag, "b", cx);
            assert!(ws.error.is_none());
            ws.dashboard.selected = Some(String::new());
            ws.dashboard.collapsed = true;
            ws.focus_mode = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-a").selected(), Some(false));
        w.click("dashboard-tag-card-a-0", cx);
        owner.update(cx, |ws, cx| {
            ws.focus_mode = false;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-b").selected(), Some(false));
        assert!(!owner.read(cx).dashboard.collapsed);
        assert!(owner.read(cx).dashboard.can_reorder(cx));
        w.click("dashboard-b", cx);
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-b").selected(), Some(true));
    });
    std::fs::remove_dir_all(root).unwrap();
}
