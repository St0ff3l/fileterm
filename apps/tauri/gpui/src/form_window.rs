use crate::ui::unit;
use crate::{Page, Workspace, editor_window::form_options, icon, scroll, tr};
use gpui_kit::{
    component::{
        Disableable, WindowExt,
        button::{ButtonVariant, ButtonVariants},
    },
    prelude::*,
    *,
};
use std::rc::Rc;

type Save = Rc<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;
type Build = Box<dyn FnOnce(&Workspace, &mut Window, &mut Context<Workspace>) -> Content>;

pub(crate) enum Content {
    Form {
        body: AnyView,
        busy: Box<dyn Fn(&App) -> bool>,
        save: Save,
    },
    File(Entity<crate::file_editor::Document>),
}

pub(crate) struct FormWindow {
    pub handle: Option<AnyWindowHandle>,
    pub kind: &'static str,
    target: Option<String>,
    title: SharedString,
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

impl Workspace {
    pub(crate) fn open_manager_window(&mut self, page: Page, w: &Window, cx: &mut Context<Self>) {
        let (kind, title) = match page {
            Page::Connections => (
                "connection-manager",
                tr(self.zh, "连接管理器", "Connection Manager"),
            ),
            Page::Commands => (
                "command-manager",
                tr(self.zh, "命令管理器", "Command Manager"),
            ),
            _ => return,
        };
        self.load_manager(page, cx);
        self.open_child(kind, None, title.into(), w, cx, None);
    }

    pub(crate) fn open_form(
        &mut self,
        kind: &'static str,
        target: Option<String>,
        title: SharedString,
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
        title: SharedString,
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
            title: title.clone(),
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
                let _ = child.update(cx, |_, w, _| w.activate_window());
            }
            return;
        }
        self.forms.push(next);
        let options = form_options(parent, title, kind, cx);
        let opening_key = same.clone();
        let view = cx.entity();
        cx.spawn(async move |this, cx| {
            let opening = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |w, cx| {
                    let handle = w.window_handle();
                    view.update(cx, |ws, cx| {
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

    pub(crate) fn allow_main_close(&self, cx: &mut Context<Self>) -> bool {
        if let Some(form) = self
            .forms
            .iter()
            .find(|f| f.busy(cx) || f.document().is_some_and(|doc| doc.read(cx).dirty(cx)))
        {
            if !self.store.locked
                && let Some(child) = form.handle
            {
                let _ = child.update(cx, |_, w, _| w.activate_window());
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
        if self.forms[index].busy(cx) {
            return;
        }
        if let Some(doc) = self.forms[index].document()
            && doc.read(cx).dirty(cx)
        {
            if self.store.locked || w.has_active_dialog(cx) {
                return;
            }
            let zh = self.zh;
            let view = cx.weak_entity();
            w.open_alert_dialog(cx, move |dialog, _, cx| {
                let view = view.clone();
                crate::ui::confirm::action(
                    dialog,
                    cx,
                    tr(zh, "放弃未保存的更改？", "Discard unsaved changes?"),
                    None::<Div>,
                )
                .ok_variant(ButtonVariant::Danger)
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
        self.forms.remove(index);
        w.remove_window();
        cx.notify();
    }

    pub(crate) fn form_panel(
        &mut self,
        index: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some(build) = self.forms[index].build.take() {
            w.set_window_title(&self.forms[index].title);
            self.forms[index].content = Some(build(self, w, cx));
        }
        let form = &self.forms[index];

        let Some(content) = &form.content else {
            let page = if form.kind == "connection-manager" {
                Page::Connections
            } else {
                Page::Commands
            };
            return div().size_full().child(self.manager(page, w, cx));
        };
        let (body, save) = match content {
            Content::File(doc) => return div().size_full().child(doc.clone()),
            Content::Form { body, save, .. } => (body, save.clone()),
        };
        let busy = form.busy(cx);
        let p = self.palette;

        let cancel = cx.listener(|ws, _: &ClickEvent, w, cx| ws.close_form(w, cx));
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.panel)
            .on_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    ws.close_form(w, cx)
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(unit(48.))
                    .px(unit(18.))
                    .bg(p.sidebar)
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
                            .child(form.title.clone()),
                    )
                    .child(
                        p.icon_button("form-close")
                            .ghost()
                            .size(unit(28.))
                            .p_0()
                            .accessibility_label(tr(self.zh, "关闭", "Close"))
                            .child(icon("material-close", 16., p.faint))
                            .disabled(busy)
                            .on_click(cx.listener(|ws, _, w, cx| ws.close_form(w, cx))),
                    ),
            );
        shell
            .child(div().flex_1().min_h_0().child(scroll::pane(
                form.kind.into(),
                div().p(unit(24.)).child(body.clone()),
                p,
            )))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(unit(10.))
                    .px(unit(18.))
                    .py(unit(12.))
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        p.action_button("form-cancel")
                            .h(unit(32.))
                            .min_w(unit(68.))
                            .label(tr(self.zh, "取消", "Cancel"))
                            .disabled(busy)
                            .on_click(cancel),
                    )
                    .child(
                        p.action_button("form-save")
                            .primary()
                            .h(unit(32.))
                            .min_w(unit(68.))
                            .label(tr(self.zh, "保存", "Save"))
                            .disabled(busy)
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if !ws.store.locked {
                                    save(ws, w, cx)
                                }
                            })),
                    ),
            )
    }
}
