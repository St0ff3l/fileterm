use super::{Cells, Drag, HoverButton, Placement, fixed, unit};
use gpui_kit::{
    App, BoxShadow, Context, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    Render, RenderOnce, SharedString, WeakEntity, Window, canvas, div, prelude::*, rgba,
};
use std::{cell::Cell, rc::Rc};

pub(super) fn placement(folder: bool, y: Pixels, height: Pixels) -> Placement {
    if folder && y >= height * 0.25 && y <= height * 0.75 {
        Placement::Inside
    } else if y < height * 0.5 {
        Placement::Before
    } else {
        Placement::After
    }
}

#[derive(Default)]
struct DragState {
    press: Option<Point<Pixels>>,
    image: Option<WeakEntity<RowImage>>,
}

#[derive(IntoElement)]
pub(super) struct SortableRow {
    pub row: HoverButton,
    pub cells: Rc<Cells>,
    pub drag: Drag,
}

impl RenderOnce for SortableRow {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = SharedString::from(format!("manager-drag-{}", self.drag.id));
        let active = w.with_element_namespace(id.clone(), |w| {
            w.use_keyed_state("ghost", cx, |_, _| DragState::default())
        });
        let dragging = cx.has_active_drag()
            && active
                .read(cx)
                .image
                .as_ref()
                .and_then(WeakEntity::upgrade)
                .is_some();
        let press = active.read(cx).press;
        let pressed = active.clone();
        let released = active.clone();
        let width = Rc::new(Cell::new(Pixels::default()));
        let measured = width.clone();
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(row) = bounds.first() {
                    measured.set(row.size.width);
                }
            })
            .id(id)
            .w_full()
            .when(dragging, |row| row.opacity(0.5))
            .child(self.row)
            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                pressed.update(cx, |state, cx| {
                    state.press = Some(e.position);
                    cx.notify();
                });
            })
            .when_some(press, |row, start| {
                // GPUI starts dragging after 2px. Keep a small pointer tremor a
                // click until the renderer's 5px threshold, even across a row edge.
                row.child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if phase.capture()
                                    && e.dragging()
                                    && (e.position - start).magnitude() < 5.
                                {
                                    cx.stop_propagation();
                                }
                            });
                            w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                                if phase.capture() && e.button == MouseButton::Left {
                                    released.update(cx, |state, cx| {
                                        state.press = None;
                                        cx.notify();
                                    });
                                }
                            });
                        },
                    )
                    .absolute(),
                )
            })
            .on_drag(self.drag, move |_, _, _, cx| {
                let image = cx.new(|_| RowImage {
                    cells: self.cells.clone(),
                    width: width.get(),
                });
                active.update(cx, |state, cx| {
                    state.press = None;
                    state.image = Some(image.downgrade());
                    cx.notify();
                });
                image
            })
    }
}

struct RowImage {
    cells: Rc<Cells>,
    width: Pixels,
}

impl Render for RowImage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.cells
            .row(None, None, cx)
            .w(self.width)
            .opacity(0.78)
            .text_color(self.cells.palette.text)
            .when(!self.cells.folder, |row| row.bg(self.cells.palette.hover))
            .shadow(vec![
                BoxShadow::new(unit(0.), unit(3.), rgba(0x0000002e).into()).blur_radius(unit(10.)),
            ])
            .child(fixed(74.))
    }
}
