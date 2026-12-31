use crate::ui::PanelButton as _;
mod model;
use super::{Panel, Side::Remote, View, Workspace, icon, tr};
use crate::ui::{text, unit};
use fileterm_lib::commands;
use gpui_kit::{
    Context, Div, ExternalPaths, KeyDownEvent, Role, TestSupportExt, Window,
    component::{Sizable, WindowExt, button::ButtonVariants},
    div,
    prelude::*,
};
pub(super) use model::Tree;

impl Panel {
    // Called after the directory snapshot has been applied. Do not borrow the
    // workspace again during render or schedule network work for a hidden tab.
    pub(super) fn sync_tree(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        if !self.tree_mode {
            if !self.tree.current.is_empty() {
                self.tree.reset()
            }
            return;
        }
        if self.view != View::Files || !self.current(ws) || !self.available(Remote) {
            return;
        }
        if self.tree.current.is_empty() {
            self.tree.update(&self.remote.path, &self.remote.items);
        }
        if self.tree.reveal {
            self.tree.reveal = false;
            if let Some(i) = self
                .tree
                .visible()
                .iter()
                .position(|row| row.path == self.tree.focused)
            {
                self.tree_scroll.scroll_to_item(i);
            }
        }
        let Some(read) = self.tree.next() else { return };
        if cfg!(test) {
            return;
        }
        let connection = self.connection;
        let job = ws.store.runtime.spawn(commands::app_list_remote_directory(
            ws.store.app.clone(),
            self.id.clone(),
            read.path.clone(),
        ));
        cx.spawn(async move |panel, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|rows| rows.map_err(|e| e.to_string()));
            let _ = panel.update(cx, |panel, cx| {
                if connection != panel.connection || panel.tree.pending.as_ref() != Some(&read) {
                    return;
                }
                if panel
                    .owner
                    .upgrade()
                    .is_none_or(|owner| !panel.current(owner.read(cx)))
                {
                    panel.tree.pending = None;
                    return;
                }
                if panel.tree.finish(read, result) {
                    cx.notify()
                }
            });
        })
        .detach();
    }

    fn focus_directory(&mut self, path: String, w: &mut Window, cx: &mut Context<Self>) {
        self.active = Remote;
        self.tree.focused = path;
        self.tree_focus.focus(w, cx);
        cx.notify();
    }

    fn tree_keys(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.tree_focus.is_focused(w)
            || w.has_active_dialog(cx)
            || !self.tree_mode
            || self.view != View::Files
        {
            return;
        }
        let key = &event.keystroke;
        if event.prefer_character_input
            || key.modifiers.control
            || key.modifiers.platform
            || key.modifiers.alt
            || !matches!(
                key.key.as_str(),
                "up" | "down"
                    | "home"
                    | "end"
                    | "left"
                    | "right"
                    | "enter"
                    | "return"
                    | "space"
                    | " "
            )
        {
            return;
        }
        w.prevent_default();
        cx.stop_propagation();
        self.active = Remote;
        if let Some(path) = self.tree.key(&key.key)
            && !event.is_held
        {
            self.open_path(Remote, path, w, cx);
        }
        cx.notify();
    }

    fn directory_row(&self, row: model::Row, i: usize, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let path = row.path;
        let selected = path == self.tree.current;
        let expanded = self.tree.expanded.contains(&path);
        let focused = path == self.tree.focused;
        let loading = self
            .tree
            .pending
            .as_ref()
            .is_some_and(|read| read.path == path);
        let label = if row.depth == 0 {
            path.clone()
        } else {
            model::name(&path).to_string()
        };
        let toggle = path.clone();
        let open = path.clone();
        let hint = path.clone();
        let drop_target = path.clone();
        let item = div()
            .id(("tree-item", i))
            .role(Role::TreeItem)
            .aria_label(label.clone())
            .aria_expanded(expanded)
            .aria_selected(selected)
            .when(focused, |d| {
                d.track_focus(&self.tree_focus)
                    .tab_index(0)
                    .focus_visible(move |s| s.border_1().border_color(p.focus_ring))
            })
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(unit(5.))
            .h(unit(24.))
            .pl(unit(8. + 16. * row.depth as f32))
            .pr(unit(10.))
            .when(selected, |d| d.bg(p.active))
            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
            .child(
                div()
                    .id(("tree-toggle", i))
                    .w(unit(22.))
                    .h(unit(24.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(p.hover))
                    .aria_label(if expanded {
                        tr(self.zh, "收起", "Collapse")
                    } else {
                        tr(self.zh, "展开", "Expand")
                    })
                    .on_click(cx.listener(move |panel, _, w, cx| {
                        cx.stop_propagation();
                        panel.tree.toggle(&toggle);
                        panel.focus_directory(toggle.clone(), w, cx);
                    }))
                    .child(icon(
                        if expanded {
                            "app-chevron-down"
                        } else {
                            "app-chevron-right"
                        },
                        12.,
                        p.faint,
                    ))
                    .test_support(),
            )
            .child(p.file_icon(&path, true, expanded, 14.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .id(("tree-name", i))
                    .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx))
                    .child(label),
            )
            .when(loading, |d| {
                d.child(
                    crate::motion::loading_ring(
                        10.,
                        p.border,
                        p.muted,
                        std::time::Duration::from_millis(800),
                        cx,
                    )
                    .ml_auto(),
                )
            })
            .relative()
            .child(self.upload_zone(drop_target.clone(), cx))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(p.active))
            .on_drop(cx.listener(move |panel, paths: &ExternalPaths, w, cx| {
                cx.stop_propagation();
                panel.drop_upload(paths, drop_target.clone(), w, cx);
            }))
            .on_click(cx.listener(move |panel, _, w, cx| {
                panel.focus_directory(open.clone(), w, cx);
                panel.open_path(Remote, open.clone(), w, cx)
            }))
            .test_support();
        let mut block = div()
            .flex()
            .flex_col()
            .min_w_0()
            .flex_shrink_0()
            .child(item);
        if expanded && let Some(error) = self.tree.errors.get(&path) {
            let detail = error.clone();
            block = block.child(
                div()
                    .flex()
                    .items_center()
                    .px(unit(10.))
                    .py(unit(4.))
                    .gap(unit(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(p.danger)
                            .id(("tree-error", i))
                            .truncate()
                            .tooltip(move |w, cx| crate::ui::compact_tip(detail.clone(), w, cx))
                            .child(error.clone()),
                    )
                    .child(
                        p.action_button(("retry-tree", i))
                            .ghost()
                            .small()
                            .compact_label(tr(self.zh, "重试", "Retry"))
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                panel.tree.errors.remove(&path);
                                panel.focus_directory(path.clone(), w, cx);
                            })),
                    ),
            );
        }
        block
    }

    pub(super) fn directory_tree(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let title = tr(zh, "远程目录树", "Remote directory tree");
        let list = div()
            .id("directory-tree")
            .size_full()
            .overflow_y_scroll()
            .role(Role::Tree)
            .font(crate::ui::mono(cx))
            .aria_label(title)
            .on_key_down(cx.listener(Self::tree_keys))
            .children(
                self.tree
                    .visible()
                    .into_iter()
                    .enumerate()
                    .map(|(i, row)| self.directory_row(row, i, cx)),
            );
        let header = div()
            .h(unit(24.))
            .flex_shrink_0()
            .px(unit(10.))
            .bg(p.bg)
            .flex()
            .items_center()
            .justify_between()
            .text_color(p.muted)
            .text_size(text(10.))
            .border_b_1()
            .border_color(p.border)
            .child(title)
            .child(
                p.icon_button("locate-current-directory")
                    .ghost()
                    .w(unit(22.))
                    .h(unit(24.))
                    .p_0()
                    .map(crate::ui::button_tip(tr(
                        zh,
                        "定位当前目录",
                        "Locate current directory",
                    )))
                    .child(icon("locate", 14., p.muted))
                    .on_click(cx.listener(|panel, _, w, cx| {
                        panel.tree.locate();
                        panel.focus_directory(panel.tree.current.clone(), w, cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .h_full()
            .bg(p.panel)
            .text_size(text(11.))
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(self.upload_zone(self.remote.path.clone(), cx))
                    .on_drop(cx.listener(|panel, paths: &ExternalPaths, w, cx| {
                        panel.drop_upload(paths, panel.remote.path.clone(), w, cx);
                    }))
                    .child(crate::scroll::vertical(list, &self.tree_scroll, p)),
            )
    }
}

#[cfg(test)]
mod tests;
