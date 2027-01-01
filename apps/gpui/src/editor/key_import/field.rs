use super::{KeyImport, key_options};
use crate::{
    Palette, Workspace,
    editor::fields::Form,
    interaction::modal_error,
    tr,
    ui::{PanelButton as _, select::select, text, unit},
};
use gpui_kit::{
    Context, Div, TestSupportExt,
    component::{Disableable, button::ButtonVariants},
    div,
    prelude::*,
};

/// Both parents use the same field. Login keeps its picker entity because it
/// is also the source of the response to the pending runtime challenge.
pub(crate) struct KeyField<'a> {
    pub(crate) login: Option<&'a str>,
    pub(crate) legacy: Option<&'a str>,
    pub(crate) dialog: Option<&'a KeyImport>,
    pub(crate) notice: Option<&'a Result<String, String>>,
    pub(crate) disabled: bool,
}

impl KeyField<'_> {
    pub(crate) fn render(
        self,
        selector: impl IntoElement,
        p: Palette,
        zh: bool,
        cx: &mut Context<Workspace>,
    ) -> Div {
        let request = self.login.map(str::to_owned);
        let loading = self.dialog.is_some_and(|d| d.busy);
        let disabled = self.disabled || self.dialog.is_some();
        let mut field = crate::interaction::ssh_field(tr(zh, "私钥", "Private Key"), true, p)
            .text_size(text(13.))
            .line_height(text(19.5))
            .text_color(p.text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(10.))
                    .child(
                        div()
                            .id(if self.login.is_some() {
                                "login-key-select"
                            } else {
                                "editor-key-select"
                            })
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .child(selector),
                    )
                    .child(
                        p.action_button("editor-key-new")
                            .primary()
                            .min_w(unit(112.))
                            .h(unit(36.))
                            .px(unit(12.))
                            .flex_none()
                            .regular_label(tr(zh, "导入新密钥", "Import New Key"))
                            .disabled(disabled)
                            .loading(loading)
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                if let Some(id) = request.as_ref() {
                                    ws.begin_login_import(id, w, cx);
                                } else {
                                    ws.begin_key_import(false, w, cx);
                                }
                            })),
                    ),
            );
        if let Some(path) = self.legacy {
            field = field.child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(unit(12.))
                    .px(unit(12.))
                    .py(unit(10.))
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(8.))
                    .bg(p.hover)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(p.muted)
                            .text_size(text(12.))
                            .child(format!(
                                "{}{path}",
                                tr(zh, "旧私钥路径：", "Legacy private key path: ")
                            )),
                    )
                    .child(
                        p.action_button("editor-key-legacy")
                            .h(unit(36.))
                            .px(unit(12.))
                            .flex_none()
                            .regular_label(tr(zh, "导入到密钥管理器", "Import to Key Manager"))
                            .disabled(disabled)
                            .on_click(cx.listener(|ws, _, w, cx| ws.begin_key_import(true, w, cx))),
                    ),
            );
        }
        if let Some(notice) = self.notice
            && self.dialog.is_none()
        {
            field = field.child(match notice {
                Ok(message) => div()
                    .text_size(text(12.))
                    .line_height(text(18.))
                    .text_color(p.muted)
                    .child(message.clone()),
                Err(message) => div().child(modal_error(p, message.clone())),
            });
        }
        field
    }
}

impl Form<'_, '_> {
    pub(in crate::editor) fn private_key(&mut self) -> Div {
        let e = self.editor;
        let current = e.form["privateKeyId"].as_str().unwrap_or_default();
        let field = KeyField {
            login: None,
            legacy: e.form["privateKeyPath"]
                .as_str()
                .filter(|path| !path.trim().is_empty() && current.is_empty()),
            dialog: e.key_import.as_ref(),
            notice: e.key_notice.as_ref(),
            disabled: e.busy(),
        };
        let revision = e.revision.clone();
        let options = key_options(&e.keys, self.zh)
            .into_iter()
            .map(|c| (c.0.into(), c.1))
            .collect();
        let picker = select(
            "connection-private-key",
            current.into(),
            options,
            self.palette,
            self.cx,
            move |ws, value, _, cx| {
                if let Some(e) = ws.editor.as_mut()
                    && !ws.store.locked
                    && !e.busy()
                    && e.revision == revision
                    && e.key_import.is_none()
                    && e.form["authType"] == "privateKey"
                {
                    e.change("privateKeyId", value);
                    cx.notify();
                }
            },
        )
        .aria_label(tr(self.zh, "私钥", "Private key"))
        .disabled(e.busy() || e.key_import.is_some());
        field.render(picker, self.palette, self.zh, self.cx)
    }
}
