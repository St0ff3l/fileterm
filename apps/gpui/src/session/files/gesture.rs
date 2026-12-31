//! A name starts a transfer. Dragging a different cell extends the selection
//! in visible order. Both operations belong to the listing where they began.
use super::{Entry, FileScope, Panel, Side, Side::*, tr};
use crate::{
    Palette,
    ui::{text, unit},
};
use gpui_kit::{
    App, Context, DragMoveEvent, Entity, Modifiers, Pixels, Point, Window, div, prelude::*,
};
use std::{cell::OnceCell, collections::HashSet};

pub(super) struct Selection {
    scope: FileScope,
    side: Side,
    base: HashSet<String>,
    anchor: Option<String>,
    last: Option<usize>,
}

impl Panel {
    pub(super) fn begin_selection(&mut self, side: Side, at: Option<usize>, mods: Modifiers) {
        let base = if mods.control || mods.platform {
            self[side].selected.clone()
        } else {
            HashSet::new()
        };
        if let Some(i) = at {
            self[side].select(i, mods);
        } else {
            self[side].clear();
        }
        self.selection = Some(Selection {
            scope: self.file_scope(),
            side,
            base,
            anchor: self[side].anchor.clone(),
            last: at,
        });
    }

    pub(super) fn extend_selection(&mut self, side: Side, at: usize) -> bool {
        let scope = self.file_scope();
        let Some(selection) = self.selection.as_mut() else {
            return false;
        };
        if selection.scope != scope {
            self.selection = None;
            return false;
        }
        if selection.side != side || selection.last == Some(at) {
            return false;
        }
        let pane = match side {
            Local => &mut self.local,
            Remote => &mut self.remote,
        };
        let Some(&index) = pane.visible.get(at) else {
            return false;
        };
        let entry = &pane.items[index];
        if !entry.regular() {
            return false;
        }
        let anchor = selection.anchor.get_or_insert_with(|| entry.path.clone());
        if !pane.visible_entries().any(|e| &e.path == anchor) {
            return false;
        }
        selection.last = Some(at);
        pane.anchor = Some(anchor.clone());
        pane.selected = selection.base.clone();
        pane.select(
            at,
            Modifiers {
                control: true,
                shift: true,
                ..Default::default()
            },
        );
        true
    }
}

pub(super) struct Drag {
    scope: FileScope,
    session: String,
    pub(super) side: Side,
    path: String,
    // Materialize large multi-selections once, only when the drag threshold is met.
    payload: OnceCell<(Vec<String>, Entity<Preview>)>,
}

impl Drag {
    pub(super) fn new(panel: &Panel, side: Side, path: &str) -> Self {
        Self {
            scope: panel.file_scope(),
            session: panel.id.clone(),
            side,
            path: path.into(),
            payload: OnceCell::new(),
        }
    }

    fn current(&self, panel: &Panel) -> bool {
        self.session == panel.id && self.scope == panel.file_scope()
    }

    pub(super) fn start(
        &self,
        owner: &Entity<Panel>,
        offset: Point<Pixels>,
        cx: &mut App,
    ) -> Entity<Preview> {
        let panel = owner.read(cx);
        let pane = &panel[self.side];
        let picked = pane.selected.contains(&self.path);
        let entries: Vec<_> = pane
            .visible_entries()
            .filter(|e| {
                self.current(panel)
                    && e.regular()
                    && if picked {
                        pane.selected.contains(&e.path)
                    } else {
                        e.path == self.path
                    }
            })
            .collect();
        let preview = Preview::new(&entries, panel.palette, panel.zh, offset);
        let paths = entries.into_iter().map(|e| e.path.clone()).collect();
        let view = cx.new(|_| preview);
        let _ = self.payload.set((paths, view.clone()));
        view
    }

    pub(super) fn paths(&self, panel: &Panel, side: Side) -> Option<Vec<String>> {
        let (paths, _) = self.payload.get()?;
        (self.current(panel) && self.side != side && !paths.is_empty()).then(|| paths.clone())
    }

    pub(super) fn hint(event: &DragMoveEvent<Self>, folder: Option<(Side, &str)>, cx: &mut App) {
        let drag = event.drag(cx);
        let Some((_, view)) = drag.payload.get() else {
            return;
        };
        if let Some((side, _)) = folder
            && (drag.side == side || !event.bounds.contains(&event.event.position))
        {
            return;
        }
        let view = view.clone();
        view.update(cx, |view, cx| {
            let hint = folder.map(|(side, name)| {
                let prefix = if side == Remote {
                    tr(view.zh, "上传到：", "Upload to: ")
                } else {
                    tr(view.zh, "下载到：", "Download to: ")
                };
                format!("{prefix}{name}")
            });
            if hint != view.hint {
                view.hint = hint;
                cx.notify()
            }
        });
    }
}

pub(super) struct Preview {
    names: String,
    first_name: String,
    first_is_folder: bool,
    hint: Option<String>,
    offset: Point<Pixels>,
    palette: Palette,
    zh: bool,
}

impl Preview {
    fn new(entries: &[&Entry], palette: Palette, zh: bool, offset: Point<Pixels>) -> Self {
        let mut names = entries
            .iter()
            .take(2)
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let count = entries.len();
        if count > 2 {
            names += &if zh {
                format!(" 等 {count} 项")
            } else {
                format!(" {count} items")
            };
        }
        Self {
            names,
            first_name: entries
                .first()
                .map(|entry| entry.name.clone())
                .unwrap_or_default(),
            first_is_folder: entries.first().is_some_and(|entry| entry.folder),
            hint: None,
            offset,
            palette,
            zh,
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .relative()
            .left(self.offset.x + unit(14.))
            .top(self.offset.y + unit(14.))
            .flex()
            .flex_col()
            .max_w(unit(360.))
            .min_h(unit(28.))
            .justify_center()
            .bg(p.sidebar)
            .border_1()
            .border_color(p.border_default)
            .rounded(unit(5.))
            .px(unit(10.))
            .text_color(p.text)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(unit(7.))
                    .font_family(super::table::mono())
                    .text_size(text(12.))
                    .child(p.file_icon(&self.first_name, self.first_is_folder, false, 14.))
                    .child(div().truncate().child(self.names.clone())),
            )
            .when_some(self.hint.clone(), |d, hint| {
                d.py(unit(6.)).gap(unit(3.)).child(
                    div()
                        .truncate()
                        .max_w(unit(338.))
                        .text_color(p.muted)
                        .text_size(text(11.))
                        .child(hint),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fixture_panel;
    use super::*;
    use gpui_kit::{
        ExternalPaths, InputEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
        TestAppContext, component::WindowExt, point, px, size, test::TestWindowExt,
    };

    #[gpui_kit::test]
    fn drag_snapshot_preserves_range_base_and_expires_with_its_listing(cx: &mut TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let panel = fixture_panel(&ws, w, cx);
            let drag = panel.update(cx, |p, _| {
                p.remote.select(5, Default::default());
                p.begin_selection(
                    Remote,
                    Some(1),
                    Modifiers {
                        control: true,
                        ..Default::default()
                    },
                );
                assert!(!p.extend_selection(Local, 0));
                assert!(p.extend_selection(Remote, 4));
                assert_eq!(p.remote.selected.len(), 5);
                assert!(p.extend_selection(Remote, 2));
                assert_eq!(p.remote.selected.len(), 3);
                Drag::new(p, Remote, &p.remote.picked()[0].path)
            });
            let preview = drag.start(&panel, point(px(3.), px(9.)), cx);
            assert_eq!(preview.read(cx).first_name, "logs");
            assert!(preview.read(cx).first_is_folder);
            assert!(preview.read(cx).names.starts_with("logs, projects"));
            assert!(preview.read(cx).names.contains('3'));
            panel.update(cx, |p, cx| {
                p.remote.clear();
                assert!(drag.paths(p, Remote).is_none());
                assert_eq!(drag.paths(p, Local).unwrap().len(), 3);
                let mut paths = ExternalPaths(Default::default());
                paths.0.push(root.join("fixture.txt"));
                p.track_external_paths(&paths);
                p.remote.listing += 1;
                assert!(!p.extend_selection(Remote, 3));
                assert!(p.selection.is_none());
                assert!(drag.paths(p, Local).is_none());
                p.drop_upload(&paths, p.remote.path.clone(), w, cx);
                assert!(!w.has_active_dialog(cx));
                p.begin_selection(Remote, None, Default::default());
                assert!(p.extend_selection(Remote, 3));
                assert_eq!(p.remote.selected.len(), 1);
                assert!(p.extend_selection(Remote, 1));
                assert_eq!(p.remote.selected.len(), 3);
            });
        });
        cx.run_until_parked();
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn name_drag_transfers_but_other_cells_select_in_visible_order(cx: &mut TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1580.), px(1060.)));
        cx.update(|w, cx| {
            let _ = fixture_panel(&ws, w, cx);
            super::super::tests::settle_panel(w, cx);
            let row = |i: usize| ("remote-item", i);
            let name = |i: usize| ("remote-name", i);
            let down = |position| {
                MouseDownEvent {
                    position,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input()
            };
            let up = |position| {
                MouseUpEvent {
                    position,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input()
            };
            let moved = |position| {
                MouseMoveEvent {
                    position,
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }
                .to_platform_input()
            };
            let cell = |w: &Window, i| {
                point(
                    w.find(name(i)).bounds().right() + px(10.),
                    w.find(row(i)).bounds().center().y,
                )
            };
            for e in [
                down(cell(w, 0)),
                moved(cell(w, 3)),
                moved(cell(w, 2)),
                up(cell(w, 2)),
            ] {
                w.dispatch_event(e, cx);
                w.render_frame(cx);
                assert!(!cx.has_active_drag());
            }
            for i in 0..4 {
                assert_eq!(w.find(row(i)).selected(), Some(i < 3), "row {i}");
            }
            let start = w.find(name(1)).bounds().center();
            let target = w.find(("local-item", 1usize)).bounds().center();
            for event in [
                down(start),
                moved(start + point(px(10.), px(0.))),
                moved(target),
            ] {
                w.dispatch_event(event, cx);
                w.render_frame(cx);
            }
            assert!(cx.has_active_drag());
            for i in 0..3 {
                assert_eq!(w.find(row(i)).selected(), Some(true))
            }
            w.dispatch_event(up(target), cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            w.click(name(0), cx);
            assert_eq!(w.find(row(0)).selected(), Some(true));
            assert_eq!(w.find(row(1)).selected(), Some(false));
        });
        cx.run_until_parked();
        fileterm_lib::services::logging::flush();
        std::fs::remove_dir_all(root).unwrap();
    }
}
