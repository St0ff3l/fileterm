use super::{KeyImport, Source};
use crate::{
    Palette, Workspace, tr,
    ui::{
        self, PanelButton as _,
        confirm::dialog_button,
        icon,
        segmented::{SegmentShape, Segments},
        text, unit,
    },
};
use gpui_kit::{
    Context, Div, FontWeight, Role, TestSupportExt, Window,
    base::FocusTrapElement,
    component::{
        Disableable,
        button::{ButtonVariant, ButtonVariants},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};

fn label(title: &'static str) -> Div {
    div()
        .text_size(text(13.))
        .line_height(text(19.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

fn hint(p: Palette, title: impl Into<String>) -> Div {
    div()
        .text_size(text(12.))
        .line_height(text(18.))
        .text_color(p.muted)
        .whitespace_normal()
        .child(title.into())
}

pub(crate) struct FileField<'a> {
    pub path: Option<&'a std::path::Path>,
    pub existing: Option<&'a str>,
    pub busy: bool,
    pub choosing: bool,
    pub id: &'static str,
}
impl FileField<'_> {
    pub(crate) fn render(
        self,
        p: Palette,
        zh: bool,
        w: &Window,
        on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> Div {
        let selected = self.path.map(|path| path.to_string_lossy());
        let name = selected
            .as_deref()
            .map(|s| {
                s.rsplit(['/', '\\'])
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(s)
            })
            .unwrap_or_else(|| tr(zh, "尚未选择私钥文件", "No private key file selected"))
            .to_owned();
        let choose = if self.choosing {
            tr(zh, "选择中…", "Selecting…")
        } else if selected.is_some() {
            tr(zh, "重新选择", "Choose Again")
        } else {
            tr(zh, "选择文件", "Choose File")
        };
        let stacked = ui::design(w.viewport_size().width) <= 760.;
        let color = if selected.is_some() { p.text } else { p.muted };
        let file = div()
            .id("editor-key-filename")
            .flex()
            .items_center()
            .min_w_0()
            .min_h(unit(36.))
            .px(unit(10.))
            .py(unit(6.))
            .gap(unit(8.))
            .when(!stacked, |d| d.flex_1())
            .when(stacked, |d| d.w_full())
            .when_some(selected, |d, path| {
                let path = path.into_owned();
                d.tooltip(move |w, cx| ui::compact_tip(path.clone(), w, cx))
            })
            .rounded(unit(8.))
            .border_1()
            .border_color(p.border)
            .bg(p.bg)
            .text_color(color)
            .child(icon("material-description", 18., color))
            .child(div().min_w_0().truncate().child(name));
        let button = p
            .action_button(self.id)
            .flex_none()
            .min_w(unit(112.))
            .h(unit(36.))
            .px(unit(12.))
            .when(stacked, |b| b.w_full())
            .gap(unit(7.))
            .child(icon("app-folder", 14., p.muted))
            .regular_label(choose)
            .disabled(self.busy || self.choosing)
            .loading(self.choosing)
            .on_click(on_click);
        let row = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .when(stacked, |row| row.flex_col())
            .child(file)
            .child(button);
        let notice=self.existing.map(|note|{
            let title=tr(zh,"该私钥已经导入","This private key is already imported");
            let body=tr(zh,"当前备注“{note}”，保存后将直接使用已有密钥，不会重复创建。","The current note is “{note}”. Saving will use the existing key without creating a duplicate.").replace("{note}",note);
            div().flex().items_start().px(unit(12.)).py(unit(10.)).gap(unit(10.)).rounded(unit(8.)).border_1().border_color(p.border).bg(p.hover)
                .child(icon("material-info",19.,p.cyan))
                .child(div().flex().flex_1().min_w_0().flex_col().gap(unit(3.))
                    .child(label(title)).child(hint(p,body)))
        });
        let help = tr(
            zh,
            "支持所有文件；保存时会校验是否为有效的 SSH 私钥。",
            "All file types are supported; the file is validated as an SSH private key when saved.",
        );
        div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .child(label(tr(zh, "选择密钥文件", "Choose Key File")))
            .child(row)
            .children(notice)
            .child(hint(p, help))
    }
}

impl KeyImport {
    fn file_field(&self, p: Palette, zh: bool, w: &Window, cx: &mut Context<Workspace>) -> Div {
        let Source::File(path) = &self.source else {
            return div();
        };
        let id = self.id.clone();
        FileField {
            path: path.as_deref(),
            existing: self.existing.as_deref(),
            busy: self.busy,
            choosing: self.choosing,
            id: "editor-key-file",
        }
        .render(
            p,
            zh,
            w,
            cx.listener(move |ws, _, _, cx| ws.choose_key_file(&id, cx)),
        )
    }

    fn text_field(&self, p: Palette, zh: bool, w: &Window, cx: &mut Context<Workspace>) -> Div {
        let Source::Text(state) = &self.source else {
            return div();
        };
        let filled = !state.read(cx).value().is_empty();
        let hidden = !self.revealed && filled;
        let title = tr(zh, "私钥文本", "Private key text");
        let id = self.id.clone();
        let reveal = if self.revealed {
            tr(zh, "隐藏文本", "Hide text")
        } else {
            tr(zh, "显示文本", "Show text")
        };
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(label(title))
            .when(filled, |d| {
                d.child(
                    p.action_button("editor-key-reveal")
                        .ghost()
                        .h(unit(20.))
                        .compact_label(reveal)
                        .disabled(self.busy)
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if let Some(d) = ws.current_import(&id)
                                && !d.busy
                            {
                                d.revealed = !d.revealed;
                                cx.notify();
                            }
                        })),
                )
            });
        let content = div()
            .size_full()
            .id("editor-key-content")
            .test_support()
            .when(hidden, |d| d.opacity(0.))
            .child(
                ui::form_textarea(state, p, w, cx)
                    .h(unit(176.))
                    .disabled(self.busy)
                    .aria_label(title),
            );
        let area = div()
            .relative()
            .h(unit(176.))
            .bg(p.input)
            .rounded(unit(4.))
            .font(ui::mono(cx))
            .child(content)
            .when(hidden, |d| {
                d.border_1().border_color(p.border).child(
                    div()
                        .absolute()
                        .top(unit(8.))
                        .left(unit(10.))
                        .text_color(p.muted)
                        .child(tr(zh, "已隐藏私钥文本", "Private key text is hidden")),
                )
            });
        let help = tr(
            zh,
            "支持 OpenSSH、PEM 或兼容格式；内容只会短暂用于导入，不会写入连接配置。",
            "OpenSSH, PEM, and compatible formats are supported; the text is only used during import and is not saved in the connection profile.",
        );
        div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .child(header)
            .child(area)
            .child(hint(p, help))
    }

    pub(crate) fn import_dialog(
        &self,
        p: Palette,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let is_text = matches!(self.source, Source::Text(_));
        let title = tr(zh, "导入 SSH 私钥", "Import SSH Private Key");
        let note = tr(zh, "备注信息", "Note");
        let id = self.id.clone();
        let window = w.window_handle();
        let segments = Segments {
            neutral: true,
            key: "editor-key-source",
            selected: usize::from(is_text),
            font: 12.,
            titles: [
                tr(zh, "选择文件", "Choose file"),
                tr(zh, "填写文本", "Enter text"),
            ],
            palette: p,
            disabled: [self.busy || self.choosing; 2],
        }
        .layout_control(
            tr(zh, "私钥来源", "Private key source"),
            ["editor-key-source-file", "editor-key-text"],
            (
                Some(if zh { 196. } else { 222. }),
                28.,
                3.,
                4.,
                SegmentShape::Control,
            ),
            Some(["app-folder", "app-edit"]),
            cx,
            move |_, index, cx| {
                let id = id.clone();
                let view = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, w, cx| {
                        let _ = view.update(cx, |ws, cx| ws.switch_source(&id, index == 1, w, cx));
                    });
                });
            },
        );
        let note_help = tr(
            zh,
            "备注用于在连接表单中优先识别密钥，不能为空。",
            "The note helps identify this key in connection forms and cannot be empty.",
        );
        let source = if is_text {
            self.text_field(p, zh, w, cx)
        } else {
            self.file_field(p, zh, w, cx)
        };
        let body = div()
            .flex()
            .flex_col()
            .p(unit(16.))
            .pt(unit(18.))
            .gap(unit(14.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .child(label(note))
                    .child(
                        ui::form_input(&self.note, p, w, cx)
                            .id("editor-key-note")
                            .aria_label(note)
                            .disabled(self.busy),
                    )
                    .child(hint(p, note_help)),
            )
            .child(segments)
            .child(source)
            .when_some(self.error.clone(), |d, message| {
                d.child(crate::interaction::modal_error(p, message).mt(unit(2.)))
            });
        let save = self.id.clone();
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(unit(10.))
            .border_t_1()
            .border_color(p.border)
            .pt(unit(8.))
            .pb(unit(10.))
            .px(unit(16.))
            .child(
                dialog_button(
                    cx,
                    p,
                    "editor-key-cancel",
                    tr(zh, "取消", "Cancel"),
                    ButtonVariant::Secondary,
                )
                .disabled(self.busy)
                .on_click(cx.listener(|ws, _, w, cx| ws.cancel_key_import(w, cx))),
            )
            .child(
                dialog_button(
                    cx,
                    p,
                    "editor-key-save",
                    tr(zh, "保存", "Save"),
                    ButtonVariant::Primary,
                )
                .disabled(!self.can_save(cx))
                .loading(self.busy)
                .on_click(cx.listener(move |ws, _, w, cx| ws.submit_key(&save, w, cx))),
            );
        let compact = ui::design(w.viewport_size().width) <= 640.;
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(unit(24.))
            .bg(gpui_kit::black().opacity(0.36))
            .track_focus(&self.focus)
            .focus_trap("ssh-import-dialog", &self.focus)
            .role(Role::Dialog)
            .aria_label(title)
            .a11y_synthetic_children(|b| b.parent_node().set_modal())
            .child(
                div()
                    .id("editor-key-dialog")
                    .test_support()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .w_full()
                    .max_w(unit(if compact { 360. } else { 540. }))
                    .max_h_full()
                    .rounded(unit(if compact { 16. } else { 18. }))
                    .border_1()
                    .border_color(p.border)
                    .shadow_lg()
                    .bg(p.panel)
                    .text_color(p.text)
                    .text_size(text(13.))
                    .line_height(text(19.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_none()
                            .h(unit(44.))
                            .px(unit(16.))
                            .gap(unit(8.))
                            .bg(p.sidebar)
                            .border_b_1()
                            .border_color(p.border)
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon("app-key", 16., p.muted))
                            .child(title),
                    )
                    .child(
                        div()
                            .min_h_0()
                            .child(body)
                            .overflow_y_scrollbar()
                            .id("editor-key-scroll"),
                    )
                    .child(footer),
            )
    }
}
