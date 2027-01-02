use crate::ui::unit;
use crate::{Page, Workspace, editor_window::form_options, scroll, tr};
use gpui_kit::{
    component::{Disableable, WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use std::rc::Rc;

pub(crate) fn form_header(
    p: crate::Palette,
    icon: &'static str,
    title: SharedString,
    draggable: bool,
    close: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(8.))
        .h(unit(44.))
        .px(unit(16.))
        .bg(if p.dark { p.sidebar } else { p.modal })
        .flex_none()
        .border_b_1()
        .border_color(p.border)
        .child(crate::icon(icon, 16., p.faint))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .when(draggable, |d| {
                    d.window_control_area(WindowControlArea::Drag)
                })
                .font_weight(FontWeight::MEDIUM)
                .text_size(crate::ui::text(13.))
                .child(title),
        )
        .child(close)
}

pub(crate) fn connection_footer(p: crate::Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(10.))
        .px(unit(20.))
        .pt(unit(10.))
        .pb(unit(if p.dark { 10. } else { 16. }))
        .bg(p.panel)
        .border_t_1()
        .border_color(p.border)
}

pub(crate) type Footer = Box<dyn Fn(&App) -> AnyElement>;
type Save = Rc<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;
type Build = Box<dyn FnOnce(&Workspace, &mut Window, &mut Context<Workspace>) -> Content>;

pub(crate) enum Content {
    Form {
        body: AnyView,
        footer: Option<Footer>,
        busy: Box<dyn Fn(&App) -> bool>,
        save: Save,
    },
    File(Entity<crate::file_editor::Document>),
}

pub(crate) struct FormWindow {
    pub handle: Option<AnyWindowHandle>,
    pub kind: &'static str,
    target: Option<String>,
    title: FormTitle,
    build: Option<Build>,
    content: Option<Content>,
}

impl FormWindow {
    pub(crate) fn document(&self) -> Option<Entity<crate::file_editor::Document>> {
        if let Some(Content::File(doc)) = &self.content {
            Some(doc.clone())
        } else {
            None
        }
    }
    fn busy(&self, cx: &App) -> bool {
        match &self.content {
            Some(Content::Form { busy, .. }) => busy(cx),
            Some(Content::File(doc)) => doc.read(cx).saving,
            None => false,
        }
    }
}

pub(crate) enum FormTitle {
    Fixed(SharedString),
    Localized(&'static str, &'static str),
}

impl From<String> for FormTitle {
    fn from(title: String) -> Self {
        Self::Fixed(title.into())
    }
}

impl FormTitle {
    fn label(&self, zh: bool) -> SharedString {
        match self {
            Self::Fixed(title) => title.clone(),
            Self::Localized(cn, en) => tr(zh, cn, en).into(),
        }
    }
}

impl Workspace {
    pub(super) fn sync_child_title(&self, index: Option<usize>, w: &mut Window, cx: &mut App) {
        let title: SharedString = if self.store.locked {
            "FileTerm".into()
        } else if let Some(i) = index {
            self.forms[i].title.label(self.zh)
        } else {
            tr(self.zh, "连接", "Connection").into()
        };
        let previous = w.use_state(cx, |_, _| SharedString::default());
        if previous.read(cx) != &title {
            w.set_window_title(&title);
            previous.update(cx, |last, _| *last = title);
        }
    }

    pub(crate) fn open_settings_window(&mut self, parent: &Window, cx: &mut Context<Self>) {
        if self.can_navigate() {
            self.open_child(
                "settings",
                None,
                FormTitle::Localized("设置", "Settings"),
                parent,
                cx,
                None,
            );
        }
    }

    pub(crate) fn open_manager_window(&mut self, page: Page, w: &Window, cx: &mut Context<Self>) {
        let (kind, title) = match page {
            Page::Connections => (
                "connection-manager",
                FormTitle::Localized("连接管理器", "Connection Manager"),
            ),
            Page::Commands => (
                "command-manager",
                FormTitle::Localized("命令管理器", "Command Manager"),
            ),
            _ => return,
        };
        self.load_manager(page, cx);
        self.open_child(kind, None, title, w, cx, None);
    }

    pub(crate) fn open_form(
        &mut self,
        kind: &'static str,
        target: Option<String>,
        title: FormTitle,
        parent: &Window,
        cx: &mut Context<Self>,
        build: Build,
    ) {
        self.open_child(kind, target, title, parent, cx, Some(build));
    }

    fn open_child(
        &mut self,
        kind: &'static str,
        target: Option<String>,
        title: FormTitle,
        parent: &Window,
        cx: &mut Context<Self>,
        build: Option<Build>,
    ) {
        if self.store.locked {
            return;
        }
        let key = target.clone();
        let same =
            move |f: &FormWindow| f.kind == kind && (kind != "file-editor" || f.target == key);
        let mut next = FormWindow {
            kind,
            target,
            title,
            handle: None,
            build,
            content: None,
        };
        if let Some(old) = self.forms.iter_mut().find(|f| same(f)) {
            if old.target != next.target && !old.busy(cx) {
                next.handle = old.handle;
                *old = next;
                cx.notify();
            }
            if let Some(child) = old.handle {
                #[cfg(windows)]
                let placement =
                    crate::editor_window::placement::anchor(self.main_window, parent, cx);
                let _ = child.update(cx, |_, w, _cx| {
                    #[cfg(any(windows, target_os = "linux"))]
                    crate::tray::reveal_child(w, _cx);
                    #[cfg(windows)]
                    if let Some(anchor) = placement {
                        anchor.restore(w);
                    }
                    w.activate_window();
                });
            }
            return;
        }
        let title = next.title.label(self.zh);
        self.forms.push(next);
        let options = form_options(self.main_window, parent, title, kind, cx);
        let opening_key = same.clone();
        let view = cx.entity();
        cx.spawn(async move |this, cx| {
            let opening = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |w, cx| {
                    let handle = w.window_handle();
                    view.update(cx, |ws, cx| {
                        crate::window_geometry::watch_display(
                            w,
                            crate::editor_window::form_minimum(kind),
                            cx,
                        );
                        if let Some(form) = ws.forms.iter_mut().find(|f| opening_key(f)) {
                            form.handle = Some(handle);
                        }
                        cx.notify();
                    });
                    let weak = view.downgrade();
                    w.on_window_should_close(cx, move |w, cx| {
                        let _ = weak.update(cx, |ws, cx| ws.close_form(w, cx));
                        false
                    });
                    view
                })
            });
            if let Err(e) = opening.await {
                let _ = this.update(cx, |ws, cx| {
                    ws.forms.retain(|f| !same(f));
                    ws.show_error(e.to_string(), cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn blocking_form(&self, cx: &App) -> Option<&FormWindow> {
        self.forms
            .iter()
            .find(|f| f.busy(cx) || f.document().is_some_and(|doc| doc.read(cx).dirty(cx)))
    }

    pub(crate) fn allow_main_close(&self, cx: &mut Context<Self>) -> bool {
        if let Some(form) = self.blocking_form(cx) {
            if !self.store.locked
                && let Some(child) = form.handle
            {
                let _ = child.update(cx, |_, w, _cx| {
                    #[cfg(any(windows, target_os = "linux"))]
                    crate::tray::reveal_child(w, _cx);
                    w.activate_window();
                });
            }
            return false;
        }
        true
    }

    pub(crate) fn quit_after_editors(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.blocking_form(cx) else {
            self.prepare_exit(w, cx);
            return;
        };
        if self.store.locked || form.document().is_none() {
            self.allow_main_close(cx);
            return;
        }
        if let Some(child) = form.handle {
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = child.update(cx, |_, w, cx| {
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.store.locked {
                            return;
                        }
                        if ws.blocking_form(cx).and_then(|f| f.handle) != Some(child) {
                            return ws.resume_editor_quit(cx);
                        }
                        #[cfg(any(windows, target_os = "linux"))]
                        crate::tray::reveal_child(w, cx);
                        w.activate_window();
                        ws.close_form_for_exit(w, cx, true);
                    });
                });
            });
        }
    }

    // Recheck every editor after each approval. Cancel never schedules the next one.
    pub(crate) fn resume_editor_quit(&self, cx: &mut Context<Self>) {
        let main = self.main_window;
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = main.update(cx, |_, w, cx| {
                let _ = owner.update(cx, |ws, cx| {
                    if !ws.store.locked {
                        ws.quit_after_editors(w, cx);
                    }
                });
            });
        });
    }

    pub(crate) fn close_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.close_form_for_exit(w, cx, false);
    }

    fn close_form_for_exit(&mut self, w: &mut Window, cx: &mut Context<Self>, quitting: bool) {
        let Some(index) = self
            .forms
            .iter()
            .position(|f| f.handle == Some(w.window_handle()))
        else {
            return;
        };
        if self.store.locked {
            return self.return_to_unlock(cx);
        }
        if self.forms[index].busy(cx) {
            if let Some(doc) = self.forms[index].document() {
                doc.update(cx, |d, _| {
                    d.close_after_save = true;
                    d.quit_after_save |= quitting;
                });
            }
            return;
        }
        if let Some(doc) = self.forms[index].document()
            && doc.read(cx).dirty(cx)
        {
            if w.has_active_dialog(cx) {
                // Only the live discard dialog may join a later tray quit.
                if quitting && let Some(pending) = doc.read(cx).discard_quit.upgrade() {
                    pending.set(true);
                }
                return;
            }
            let quitting = Rc::new(std::cell::Cell::new(quitting));
            doc.update(cx, |d, _| d.discard_quit = Rc::downgrade(&quitting));
            let view = cx.weak_entity();
            let cancel = cx.focus_handle();
            let initial = cancel.clone();
            w.open_alert_dialog(cx, move |dialog, w, cx| {
                let zh = cx.global::<crate::ui::Palette>().zh;
                let quitting = quitting.clone();
                let title = tr(zh, "放弃未保存的更改？", "Discard unsaved changes?");
                let view = view.clone();
                crate::ui::confirm::action(
                    dialog,
                    cx,
                    title,
                    Some(tr(
                        zh,
                        "关闭编辑器将丢失这份文件中尚未保存的修改。",
                        "Closing the editor will permanently discard unsaved changes to this file.",
                    )),
                )
                .ok_variant(ButtonVariant::Danger)
                .in_window(w)
                .cancel_focus(initial.clone())
                .ok_text(tr(zh, "放弃更改", "Discard Changes"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if !ws.store.locked
                            && let Some(i) = ws
                                .forms
                                .iter()
                                .position(|f| f.handle == Some(w.window_handle()))
                            && !ws.forms[i].busy(cx)
                        {
                            ws.forms.remove(i);
                            w.remove_window();
                            if quitting.get() {
                                ws.resume_editor_quit(cx);
                            }
                            cx.notify();
                        }
                    });
                    true
                })
            });
            cancel.focus(w, cx);
            return;
        }
        if self.forms[index].kind == "settings" {
            self.settings.clear_secrets();
            self.shortcuts.recording = None;
        }
        self.forms.remove(index);
        w.remove_window();
        cx.notify();
    }

    // A reused window may already have switched targets before its next paint.
    fn current_form(&self, handle: AnyWindowHandle, id: EntityId) -> bool {
        self.forms.iter().any(|form| {
            form.handle == Some(handle)
                && matches!(&form.content,Some(Content::Form{body,..}) if body.entity_id()==id)
        })
    }

    pub(crate) fn form_panel(
        &mut self,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some(build) = self.forms[index].build.take() {
            self.forms[index].content = Some(build(self, w, cx));
        }
        let form = &self.forms[index];

        if form.kind == "settings" {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().child(self.settings(w, cx)))
                .on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape"
                        && !e.is_held
                        && !e.prefer_character_input
                        && !w.default_prevented()
                        && !w.has_active_dialog(cx)
                    {
                        cx.stop_propagation();
                        ws.close_form(w, cx);
                    }
                }));
        }
        let Some(content) = &form.content else {
            let page = if form.kind == "connection-manager" {
                Page::Connections
            } else {
                Page::Commands
            };
            return div()
                .size_full()
                .relative()
                .child(self.manager(page, w, cx))
                .children(self.manager_banner(w.window_handle(), cx));
        };
        let (body, save, footer) = match content {
            Content::File(doc) => return div().size_full().child(doc.clone()),
            Content::Form {
                body, save, footer, ..
            } => (body, save.clone(), footer.as_ref().map(|build| build(cx))),
        };
        let busy = form.busy(cx);
        let p = self.palette;

        let id = body.entity_id();
        let cancel = move |ws: &mut Workspace,
                           _: &ClickEvent,
                           w: &mut Window,
                           cx: &mut Context<Workspace>| {
            if ws.current_form(w.window_handle(), id) {
                ws.close_form(w, cx);
            }
        };
        let command = form.kind == "command-form";
        let (leading, test) = if command {
            (footer, None)
        } else {
            (None, footer)
        };
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.modal)
            .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape"
                    && !w.default_prevented()
                    && ws.current_form(w.window_handle(), id)
                {
                    w.prevent_default();
                    cx.stop_propagation();
                    if !e.is_held {
                        ws.close_form(w, cx);
                    }
                }
            }))
            .child(form_header(
                p,
                match form.kind {
                    "command-form" => "app-terminal",
                    "tunnel-form" => "app-connections",
                    _ => "app-shield",
                },
                form.title.label(self.zh),
                true,
                p.close_button("form-close", false)
                    .accessibility_label(tr(self.zh, "关闭", "Close"))
                    .disabled(busy)
                    .on_click(cx.listener(cancel)),
            ));
        shell
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(command, |d| {
                        d.child(scroll::pane(
                            format!("{}-{id}", form.kind),
                            div()
                                .h_full()
                                .px(unit(16.))
                                .py(unit(14.))
                                .child(body.clone()),
                            p,
                        ))
                    })
                    .when(!command, |d| d.child(body.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .when(!command, |d| {
                        d.child(
                            div()
                                .w(unit(190.))
                                .bg(p.sidebar)
                                .border_r_1()
                                .border_color(p.border),
                        )
                    })
                    .child(
                        connection_footer(p)
                            .when(command, |d| d.px(unit(16.)).py(unit(8.)))
                            .flex_1()
                            .justify_end()
                            .when_some(leading, |d, f| d.child(div().flex_1().child(f)))
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "form-cancel",
                                    tr(self.zh, "取消", "Cancel"),
                                    ButtonVariant::Secondary,
                                )
                                .disabled(busy)
                                .on_click(cx.listener(cancel)),
                            )
                            .children(test)
                            .child(
                                crate::ui::confirm::dialog_button(
                                    cx,
                                    p,
                                    "form-save",
                                    tr(self.zh, "保存", "Save"),
                                    ButtonVariant::Primary,
                                )
                                .disabled(busy)
                                .on_click(cx.listener(
                                    move |ws, _, w, cx| {
                                        if !ws.store.locked
                                            && ws.current_form(w.window_handle(), id)
                                        {
                                            save(ws, w, cx)
                                        }
                                    },
                                )),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn reused_form_keeps_same_target_and_rejects_previous_instance(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use super::{Content, FormTitle};
        use gpui_kit::{AppContext, Context, IntoElement, Render, Window, div};
        struct Draft;
        impl Render for Draft {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let mut initial = None;
        for (target, same) in [("a", true), ("a", true), ("b", false), ("a", false)] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.open_form(
                        "proxy-form",
                        Some(target.into()),
                        FormTitle::Localized("代理", "Proxy"),
                        w,
                        cx,
                        Box::new(|_, _, cx| {
                            let body = cx.new(|_| Draft);
                            Content::Form {
                                body: body.into(),
                                footer: None,
                                busy: Box::new(|_| false),
                                save: std::rc::Rc::new(|_, _, _| {}),
                            }
                        }),
                    );
                })
            });
            cx.run_until_parked();
            cx.update(|_, cx| {
                let child = view.read(cx).forms[0].handle.unwrap();
                child
                    .update(cx, |_, w, cx| {
                        w.render_frame(cx);
                        let side = gpui_kit::px(28.);
                        assert_eq!(
                            w.find("form-close").bounds().size,
                            gpui_kit::size(side, side)
                        );
                    })
                    .unwrap();
                let ws = view.read(cx);
                assert_eq!(ws.forms.len(), 1);
                let Some(Content::Form { body, .. }) = &ws.forms[0].content else {
                    panic!()
                };
                assert!(ws.current_form(child, body.entity_id()));
                let (handle, first) = *initial.get_or_insert((child, body.entity_id()));
                assert_eq!(child, handle);
                assert_eq!(ws.current_form(child, first), same);
            });
        }
        cx.update(|_, cx| {
            let child = view.read(cx).forms[0].handle.unwrap();
            child
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    w.focus_next(cx);
                    w.render_frame(cx);
                    crate::visual::repeat_escape(w, cx);
                    assert_eq!(view.read(cx).forms.len(), 1);
                    w.press("escape", cx);
                })
                .unwrap();
            assert!(view.read(cx).forms.is_empty());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn child_caption_tracks_language_and_lock(cx: &mut gpui_kit::TestAppContext) {
        let (view, _, root) = crate::visual::open_workspace(cx);
        let (_, child) = cx.add_window_view(|w, cx| {
            view.update(cx, |ws, _| ws.editor_window = Some(w.window_handle()));
            gpui_kit::base::Root::new(view.clone(), w, cx)
        });
        for (zh, locked, expected) in [
            (false, false, "Connection"),
            (true, false, "连接"),
            (true, true, "FileTerm"),
            (false, false, "Connection"),
        ] {
            child.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.zh = zh;
                    ws.store.locked = locked;
                    cx.notify();
                });
                w.render_frame(cx);
            });
            assert_eq!(child.window_title().as_deref(), Some(expected));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
