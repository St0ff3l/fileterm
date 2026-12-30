//! Keep secrets in the active dialog. The runtime owns request validity and session checks.
use crate::{
    Palette, Workspace, tr,
    ui::{confirm, form_input, mono, text, unit},
};
use fileterm_lib::commands;
use gpui_kit::{
    component::{
        Disableable, WindowExt,
        button::ButtonVariant,
        dialog::DialogId,
        input::{InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use serde_json::Value;
use std::collections::VecDeque;

#[derive(Default)]
pub(crate) struct Prompts {
    queue: VecDeque<Value>,
    dialog: Option<DialogId>,
    busy: bool,
    invalid: bool,
}

pub(crate) fn row(p: Palette, key: &'static str, value: &str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .min_h(unit(36.))
        .gap(unit(10.))
        .px(unit(10.))
        .py(unit(6.))
        .rounded(unit(4.))
        .bg(p.input)
        .border_1()
        .border_color(p.border)
        .text_size(text(13.))
        .child(div().flex_none().text_color(p.muted).child(key))
        .child(
            div()
                .min_w_0()
                .whitespace_normal()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value.to_owned()),
        )
}

fn help(p: Palette, label: impl Into<SharedString>) -> Div {
    div()
        .whitespace_normal()
        .text_size(text(12.))
        .line_height(text(18.))
        .text_color(p.muted)
        .child(label.into())
}

impl Workspace {
    fn reject_prompt(&self, id: &str) {
        self.store
            .runtime
            .spawn(commands::app_resolve_sudo_password_prompt(
                self.store.app.clone(),
                id.to_owned(),
                true,
                None,
                None,
            ));
    }

    pub(crate) fn cancel_prompts(&mut self) {
        for data in std::mem::take(&mut self.prompts).queue {
            self.reject_prompt(data["requestId"].as_str().unwrap());
        }
    }

    pub(crate) fn queue_prompt(&mut self, data: Value, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = data["requestId"].as_str().filter(|id| !id.is_empty()) else {
            return;
        };
        if self.prompts.queue.iter().any(|d| d["requestId"] == id) {
            return;
        }
        if self.store.locked || !matches!(data["kind"].as_str(), Some("sudo" | "su" | "config")) {
            self.reject_prompt(id);
            return;
        }
        self.prompts.queue.push_back(data);
        self.show_next_prompt(w, cx);
    }

    pub(crate) fn end_prompt(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let active = self
            .prompts
            .queue
            .front()
            .is_some_and(|d| d["requestId"] == id);
        self.prompts.queue.retain(|d| d["requestId"] != id);
        if active {
            if let Some(dialog) = self.prompts.dialog.take() {
                w.close_dialog_by_id(dialog, cx);
            }
            self.prompts.busy = false;
            self.prompts.invalid = false;
            self.show_next_prompt(w, cx);
        }
    }

    fn send_input(
        &mut self,
        id: String,
        value: String,
        save: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked
            || self.prompts.busy
            || value.is_empty()
            || !self
                .prompts
                .queue
                .front()
                .is_some_and(|d| d["requestId"] == id)
        {
            return;
        }
        self.prompts.busy = true;
        w.refresh();
        let job = self
            .store
            .runtime
            .spawn(commands::app_resolve_sudo_password_prompt(
                self.store.app.clone(),
                id.clone(),
                false,
                Some(value),
                Some(save),
            ));
        cx.spawn_in(w, async move |view, cx| {
            let ok = matches!(job.await, Ok(Ok(())));
            let _ = view.update_in(cx, |ws, w, cx| {
                if ok {
                    ws.end_prompt(&id, w, cx);
                } else if ws
                    .prompts
                    .queue
                    .front()
                    .is_some_and(|d| d["requestId"] == id)
                {
                    ws.prompts.invalid = true;
                    ws.prompts.busy = false;
                    w.refresh();
                }
            });
        })
        .detach();
    }

    fn show_next_prompt(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.prompts.dialog.is_some() {
            return;
        }
        let Some(data) = self.prompts.queue.front().cloned() else {
            return;
        };
        let zh = self.zh;
        let id = data["requestId"].as_str().unwrap().to_owned();
        let config = data["kind"] == "config";
        let multi = config && data["multiline"] == true;
        let plain = config && matches!(data["fieldKind"].as_str(), Some("username" | "ipAddress"));
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(!plain)
                .placeholder(if config {
                    ""
                } else {
                    tr(
                        zh,
                        "输入本次执行所需的密码",
                        "Enter password for this command",
                    )
                })
        });
        let area = multi.then(|| cx.new(|cx| TextareaState::new(w, cx).rows(4).soft_wrap(true)));
        if let Some(area) = &area {
            cx.subscribe_in(area, w, |_, _, _: &InputEvent, w, _| w.refresh())
                .detach();
        }
        cx.subscribe_in(&input, w, |_, _, _: &InputEvent, w, _| w.refresh())
            .detach();
        let focus = area.as_ref().map_or_else(
            || input.read(cx).focus_handle(cx),
            |a| a.read(cx).focus_handle(cx),
        );
        let owner = cx.weak_entity();
        let render = move |dialog: gpui_kit::component::dialog::AlertDialog,
                           w: &mut Window,
                           cx: &mut App| {
            let p = *cx.global::<Palette>();
            let (busy, invalid) = owner
                .upgrade()
                .map(|v| {
                    let prompts = &v.read(cx).prompts;
                    (prompts.busy, prompts.invalid)
                })
                .unwrap_or((true, false));
            let get = |k: &str| data[k].as_str().unwrap_or_default();
            let title = if config {
                tr(zh, "连接凭据", "Connection credentials")
            } else if get("kind") == "su" {
                tr(zh, "输入 su 密码", "Enter su password")
            } else {
                tr(zh, "输入 sudo 密码", "Enter sudo password")
            };
            let general = confirm::group(p, tr(zh, "常规", "General"));
            let auth = confirm::group(p, tr(zh, "认证", "Authentication"))
                .mt(unit(10.))
                .mb(unit(8.))
                .text_size(text(13.))
                .gap(unit(6.));
            let mut form = confirm::form(
                dialog,
                w,
                cx,
                title,
                Some("shield"),
                if config { 500. } else { 620. },
                busy,
            );
            let label;
            let mut fields;
            if config {
                label = if get("title").is_empty() {
                    get("field")
                } else {
                    get("title")
                };
                let mut info = general
                    .child(help(
                        p,
                        if get("purpose").is_empty() {
                            tr(
                                zh,
                                "为当前 MCP 操作补充所需的凭据。",
                                "Provide credentials for this MCP operation.",
                            )
                        } else {
                            get("purpose")
                        }
                        .to_owned(),
                    ))
                    .child(row(p, tr(zh, "执行目标", "Target"), get("host")));
                for (key, caption) in [
                    ("path", tr(zh, "目标路径", "Path")),
                    ("service", tr(zh, "服务", "Service")),
                    ("field", tr(zh, "字段", "Field")),
                    ("format", tr(zh, "写入格式", "Format")),
                ] {
                    if !get(key).is_empty() {
                        info = info.child(row(p, caption, get(key)));
                    }
                }
                if data["root"] == true {
                    info = info.child(help(p, tr(zh, "使用 root 权限写入", "Write as root")));
                }
                if data["overwrite"] == true {
                    info = info.child(help(
                        p,
                        tr(zh, "允许覆盖已有内容", "Existing content may be replaced"),
                    ));
                }
                form = form.child(info);
                fields = auth;
                if let (Some(pos), Some(total)) =
                    (data["position"].as_u64(), data["total"].as_u64())
                    && total > 1
                {
                    fields = fields.child(help(p, format!("{pos} / {total}")));
                }
            } else {
                label = tr(zh, "提权密码", "Password");
                let target = format!(
                    "{}{}{}",
                    get("shellUser"),
                    if get("shellUser").is_empty() { "" } else { "@" },
                    get("host")
                );
                let hint = tr(
                    zh,
                    "提权命令将在独立 SSH 通道中执行，不会影响当前终端。密码不会发送给 Agent 或写入命令文本。",
                    "A separate SSH channel runs this command. The password is not sent to the agent or added to the command.",
                );
                form = form.child(
                    general.child(help(p, hint)).child(
                        row(p, tr(zh, "执行目标", "Target"), &target)
                            .child(help(p, get("cwd").to_owned())),
                    ),
                );
                fields =
                    auth.child(tr(zh, "远程命令", "Remote command"))
                        .child(crate::scroll::bounded(
                            "privileged-command",
                            140.,
                            div()
                                .font(mono(cx))
                                .text_size(text(12.))
                                .p(unit(10.))
                                .bg(p.input)
                                .border_1()
                                .border_color(p.border)
                                .rounded(unit(4.))
                                .whitespace_normal()
                                .child(get("command").to_owned()),
                            p,
                        ));
            }
            fields = fields.child(label.to_owned());
            if let Some(a) = &area {
                fields = fields.child(
                    div()
                        .bg(p.input)
                        .rounded(unit(4.))
                        .border_1()
                        .border_color(if a.read(cx).focus_handle(cx).is_focused(w) {
                            p.faint
                        } else {
                            p.border
                        })
                        .child(
                            Textarea::new(a)
                                .appearance(false)
                                .bordered(false)
                                .aria_label(label.to_owned())
                                .p(unit(8.))
                                .h(unit(82.)),
                        ),
                );
            } else {
                fields = fields.child(form_input(&input, p, w, cx).aria_label(label.to_owned()));
            }
            if config {
                fields = fields.child(help(
                    p,
                    tr(
                        zh,
                        "内容仅用于本次请求，不会保存到连接配置。",
                        "Used for this request only. Not stored in the connection.",
                    ),
                ));
            }
            if invalid {
                fields = fields.child(
                    help(
                        p,
                        tr(
                            zh,
                            "输入无效，请检查后重试。",
                            "Invalid input. Check and retry.",
                        ),
                    )
                    .text_color(p.warning),
                );
            }
            form = form.child(fields);
            if !config {
                let hint = tr(
                    zh,
                    "仅本次执行不会保存密码。选择保存并执行后，密码会加密保存到此连接，供后续执行复用。",
                    "Run once does not store the password. Save and run encrypts it for this connection.",
                );
                form = form.child(
                    div()
                        .mb(unit(12.))
                        .border_1()
                        .border_color(p.border_default)
                        .bg(p.modal.blend(p.accent.opacity(0.08)))
                        .p(unit(10.))
                        .flex()
                        .flex_col()
                        .gap(unit(6.))
                        .text_size(text(12.))
                        .child(tr(zh, "说明", "Note"))
                        .child(help(p, hint)),
                );
            }
            let disabled = busy
                || area.as_ref().map_or_else(
                    || input.read(cx).value().is_empty(),
                    |a| a.read(cx).value().is_empty(),
                );
            let submit = {
                let (owner, id, input, area) =
                    (owner.clone(), id.clone(), input.clone(), area.clone());
                move |save: bool, w: &mut Window, cx: &mut App| {
                    if !disabled {
                        let value = area.as_ref().map_or_else(
                            || input.read(cx).value().to_string(),
                            |a| a.read(cx).value().to_string(),
                        );
                        let _ = owner
                            .update(cx, |ws, cx| ws.send_input(id.clone(), value, save, w, cx));
                    }
                }
            };
            let (owner, id) = (owner.clone(), id.clone());
            form = form
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_cancel(move |_, w, cx| {
                    if !busy {
                        let _ = owner.update(cx, |ws, cx| {
                            ws.reject_prompt(&id);
                            ws.end_prompt(&id, w, cx);
                        });
                    }
                    false
                });
            if !config {
                let save = submit.clone();
                form = form.trailing(
                    confirm::dialog_button(
                        cx,
                        p,
                        "save-and-run",
                        tr(zh, "保存并执行", "Save and run"),
                        ButtonVariant::Primary,
                    )
                    .disabled(disabled)
                    .when(disabled, |b| b.opacity(0.5))
                    .on_click(move |_, w, cx| save(true, w, cx)),
                );
            }
            form.ok_disabled(disabled)
                .ok_text(if !config {
                    tr(zh, "仅本次执行", "Run once")
                } else if multi {
                    tr(zh, "继续", "Continue")
                } else {
                    tr(zh, "确定", "OK")
                })
                .when(!config, |f| f.ok_variant(ButtonVariant::Secondary))
                .on_ok(move |_, w, cx| {
                    submit(false, w, cx);
                    false
                })
        };
        self.prompts.dialog = Some(w.open_alert_dialog(cx, render));
        focus.focus(w, cx);
    }
}

#[cfg(test)]
mod tests {
    #[gpui_kit::test]
    fn prompts_are_scoped_and_revoked_on_lock(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        use serde_json::json;
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            ws.update(cx, |s, cx| {
                for id in ["one", "two", "two", "three"] {
                    s.queue_prompt(
                        json!({"kind":"sudo","requestId":id,"command":"id","host":"example.test"}),
                        w,
                        cx,
                    );
                }
                s.end_prompt("two", w, cx);
                assert_eq!(s.prompts.queue.len(), 2);
                s.send_input("two".into(), "stale".into(), true, w, cx);
                assert!(!s.prompts.busy);
            });
            w.render_frame(cx);
            w.render_frame(cx);
            w.click("cancel", cx);
            w.render_frame(cx);
            ws.update(cx, |s, cx| {
                assert_eq!(s.prompts.queue.len(), 1);
                assert_eq!(s.prompts.queue[0]["requestId"], "three");
                s.end_prompt("one", w, cx);
                assert!(s.prompts.dialog.is_some());
                s.store.has_lock_password = true;
                s.lock(w, cx);
                assert!(s.prompts.queue.is_empty());
                assert!(s.prompts.dialog.is_none());
                s.queue_prompt(json!({"kind":"config","requestId":"locked"}), w, cx);
                assert!(s.prompts.queue.is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
