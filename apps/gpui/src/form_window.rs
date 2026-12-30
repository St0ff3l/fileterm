use crate::ui::unit;
use crate::{Page, Workspace, editor_window::form_options, scroll, tr};
use gpui_kit::{
    component::{Disableable, WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use std::rc::Rc;

const TOOLS_WIDTH: &str = "fileterm.hostToolsWingWidth.v2";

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

    fn remember_tools_width(&self, w: &Window) {
        if w.is_maximized() || w.is_fullscreen() {
            return;
        }
        let width = crate::ui::design(w.viewport_size().width)
            .round()
            .clamp(320., 480.);
        if let Err(e) = fileterm_lib::commands::app_set_ui_state_item(
            self.store.app.clone(),
            TOOLS_WIDTH.into(),
            width.to_string(),
        ) {
            fileterm_lib::services::logging::warn(&self.store.app, "host-tools", e.to_string());
        }
    }

    pub(crate) fn toggle_host_tools(&mut self, parent: &Window, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        if let Some(i) = self.forms.iter().position(|f| f.kind == "host-tools") {
            if let Some(child) = self.forms[i].handle {
                let _ = child.update(cx, |_, w, _| {
                    self.remember_tools_width(w);
                    w.remove_window();
                });
                self.forms.remove(i);
                self.sessions.host_tools_open = false;
                cx.notify();
            }
            return;
        }
        self.sessions.host_tools_open = true;
        self.open_child(
            "host-tools",
            None,
            FormTitle::Localized("主机工具", "Host tools"),
            parent,
            cx,
            None,
        );
        cx.notify();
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
        let mut options = form_options(self.main_window, parent, title, kind, cx);
        if kind == "host-tools"
            && let Some(display) = parent.display(cx)
            && let Some(WindowBounds::Windowed(bounds)) = &mut options.window_bounds
        {
            let area = display.visible_bounds();
            let anchor = parent.bounds();
            let width = fileterm_lib::commands::app_get_ui_state_item(
                self.store.app.clone(),
                TOOLS_WIDTH.into(),
            )
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(320.)
            .clamp(320., 480.);
            bounds.size.width = unit(width).max(px(280.)).min(area.size.width);
            let right = anchor.right() + unit(8.);
            let left = anchor.left() - unit(8.) - bounds.size.width;
            bounds.origin.x = if right + bounds.size.width <= area.right() {
                right.max(area.left())
            } else if left >= area.left() {
                left.min(area.right() - bounds.size.width)
            } else {
                area.right() - bounds.size.width
            };
            bounds.origin.y = anchor.top().clamp(
                area.top(),
                (area.bottom() - bounds.size.height).max(area.top()),
            );
        }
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
                    if kind == "host-tools" {
                        ws.sessions.host_tools_open = false;
                    }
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

    pub(crate) fn close_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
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
            return;
        }
        if let Some(doc) = self.forms[index].document()
            && doc.read(cx).dirty(cx)
        {
            if w.has_active_dialog(cx) {
                return;
            }
            let zh = self.zh;
            let view = cx.weak_entity();
            let title = tr(zh, "放弃未保存的更改？", "Discard unsaved changes?");
            crate::ui::confirm::open_without_default(title, w, cx, move |dialog, title, w, cx| {
                let view = view.clone();
                crate::ui::confirm::action(dialog, cx, title, None::<Div>)
                    .ok_variant(ButtonVariant::Danger)
                    .in_window(w)
                    .ok_text(tr(zh, "放弃更改", "Discard changes"))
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
                                cx.notify();
                            }
                        });
                        true
                    })
            });
            return;
        }
        match self.forms[index].kind {
            "host-tools" => {
                self.remember_tools_width(w);
                self.sessions.host_tools_open = false;
            }
            "settings" => {
                self.settings.clear_secrets();
                self.shortcuts.recording = None;
            }
            _ => {}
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

        if matches!(form.kind, "host-tools" | "settings") {
            let tools = form.kind == "host-tools";
            let p = self.palette;
            let linux = cfg!(target_os = "linux");
            let close = div()
                .id("host-tools-handle")
                .role(Role::Button)
                .aria_label(tr(self.zh, "关闭", "Close"))
                .focusable()
                .tab_stop(true)
                .focus_visible(move |s| s.border_1().border_color(p.focus_ring))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(linux, |d| d.size(unit(20.)).rounded_full().mr(unit(6.)))
                .when(!linux, |d| d.w(unit(40.)).h(unit(28.)))
                .on_click(cx.listener(|ws, _, w, cx| {
                    cx.stop_propagation();
                    ws.close_form(w, cx);
                }));
            let bar = div()
                .flex()
                .flex_none()
                .items_center()
                .bg(p.sidebar)
                .border_b_1()
                .border_color(p.border_default)
                .h(unit(28.))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(crate::chrome::HoverButton::new(close, move |d, t| {
                    let (bg, fg) = p.caption_colors(linux, true, t);
                    d.bg(bg).child(crate::icon("window-app-close", 12., fg))
                }));
            let body = if tools {
                self.host_tools(self.sessions.active.as_deref().unwrap_or_default(), w, cx)
                    .into_any_element()
            } else {
                self.settings(w, cx).into_any_element()
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .when(tools, |d| d.child(bar))
                .child(div().flex_1().min_h_0().child(body))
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
            return div().size_full().child(self.manager(page, w, cx));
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
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(unit(44.))
                    .px(unit(16.))
                    .text_size(crate::ui::text(13.))
                    .bg(if command || !p.dark {
                        p.modal
                    } else {
                        p.sidebar
                    })
                    .gap(unit(8.))
                    .child(crate::icon(
                        match form.kind {
                            "command-form" => "app-terminal",
                            "tunnel-form" => "app-connections",
                            _ => "app-shield",
                        },
                        16.,
                        p.faint,
                    ))
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h_full()
                            .flex_1()
                            .min_w_0()
                            .window_control_area(WindowControlArea::Drag)
                            .font_weight(FontWeight::MEDIUM)
                            .child(form.title.label(self.zh)),
                    )
                    .child(
                        p.close_button("form-close", false, cx)
                            .accessibility_label(tr(self.zh, "关闭", "Close"))
                            .disabled(busy)
                            .on_click(cx.listener(cancel)),
                    ),
            );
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
                        div()
                            .flex()
                            .flex_1()
                            .justify_end()
                            .gap(unit(10.))
                            .px(unit(if command { 16. } else { 20. }))
                            .pt(unit(if command { 8. } else { 10. }))
                            .pb(unit(if command { 8. } else { 26. }))
                            .items_center()
                            .border_t_1()
                            .border_color(p.border)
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
