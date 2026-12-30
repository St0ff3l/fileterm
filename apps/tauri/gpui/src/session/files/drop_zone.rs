//! GPUI 0.3 leaves keyboard modality set for a platform FileDropEvent. Its
//! normal drop listener then suppresses hover. Keep the typed drag, and use
//! the clipped hitbox at release for that case only. Never inject a mouse event.
use super::{FileScope, Panel, Side::Local};
use gpui_kit::{
    Context, DragMoveEvent, ExternalPaths, FileDropEvent, HitboxBehavior, MouseButton,
    MouseDownEvent, MouseUpEvent, Window, canvas, component::WindowExt, prelude::*,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Default)]
pub(super) struct Incoming(Rc<RefCell<Option<(FileScope, ExternalPaths)>>>);

impl Panel {
    pub(super) fn track_upload(
        &mut self,
        event: &DragMoveEvent<ExternalPaths>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !event.bounds.contains(&event.event.position) {
            return;
        }
        self.track_external_paths(event.drag(cx));
    }

    pub(super) fn track_external_paths(&self, paths: &ExternalPaths) {
        let mut incoming = self.incoming.0.borrow_mut();
        if incoming.as_ref().is_none_or(|(_, last)| last != paths) {
            *incoming = Some((self.file_scope(), paths.clone()));
        }
    }

    pub(super) fn clear_incoming_on_exit(&self) -> impl IntoElement + use<> {
        let incoming = self.incoming.clone();
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                let exited = incoming.clone();
                w.on_mouse_event(move |e: &FileDropEvent, phase, _, _| {
                    if phase.capture() && matches!(e, FileDropEvent::Exited | FileDropEvent::Ended)
                    {
                        exited.0.borrow_mut().take();
                    }
                });
                let restart = incoming.clone();
                w.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                    if phase.capture() {
                        restart.0.borrow_mut().take();
                    }
                });
                w.on_mouse_event(move |_: &MouseUpEvent, phase, _, _| {
                    if phase.bubble() {
                        incoming.0.borrow_mut().take();
                    }
                });
            },
        )
        .absolute()
    }

    pub(super) fn upload_zone(
        &self,
        target: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        let incoming = self.incoming.clone();
        canvas(
            |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, w, _| {
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if !phase.bubble()
                        || e.button != MouseButton::Left
                        || !w.last_input_was_keyboard()
                        || !cx.has_active_drag()
                        || !hitbox.bounds.contains(&e.position)
                        || !hitbox.is_hovered_at(e.position, w)
                    {
                        return;
                    }
                    let Some((scope, paths)) = incoming.0.borrow_mut().take() else {
                        return;
                    };
                    let _ = view.update(cx, |panel, cx| {
                        if panel.file_scope() == scope {
                            panel.drop_upload(&paths, target.clone(), w, cx)
                        }
                    });
                    cx.stop_propagation();
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    pub(super) fn drop_upload(
        &self,
        paths: &ExternalPaths,
        target: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tracked = self.incoming.0.borrow_mut().take();
        if tracked.is_some_and(|(scope, entries)| scope != self.file_scope() || entries != *paths)
            || w.has_active_dialog(cx)
            || self
                .owner
                .upgrade()
                .is_none_or(|owner| !self.current(owner.read(cx)))
        {
            return;
        }
        let Some(paths) = paths
            .paths()
            .iter()
            .map(|path| path.to_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        self.confirm_drop(Local, paths, target, w, cx);
    }
}
