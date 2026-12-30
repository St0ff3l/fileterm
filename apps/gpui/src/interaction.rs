use crate::ui::PanelButton as _;
use crate::ui::selection::SelectionControl;
mod layout;
mod queue;
mod verification;
use crate::ui::unit;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fileterm_lib::commands;
use gpui_kit::{
    App, ClickEvent, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, SharedString,
    TestSupportExt, Window,
    base::FocusTrapElement,
    component::{
        Disableable, IndexPath,
        button::ButtonVariants,
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
        select::{SelectEvent, SelectState},
    },
    div,
    prelude::*,
};
use serde_json::{Value, json};

use crate::{
    Workspace, tr,
    ui::select::{Choice, MenuItems},
};

pub(crate) struct Interaction {
    pub(crate) owner: gpui_kit::AnyWindowHandle,
    request: Value,
    fields: Vec<(String, Entity<InputState>)>,
    method: Option<Entity<SelectState<MenuItems>>>,
    keys: Option<Entity<SelectState<MenuItems>>>,
    remember: bool,
    busy: bool,
    error: Option<String>,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

#[derive(Clone, Copy, PartialEq)]
enum Decision {
    Cancel,
    Once,
    Trust,
    Submit,
}

fn text<'a>(request: &'a Value, key: &str) -> &'a str {
    request[key].as_str().unwrap_or_default()
}

fn temporary(request: &Value) -> bool {
    text(request, "tabId").starts_with("temporary-ssh-")
}

fn response(
    request: &Value,
    choice: Decision,
    fields: &[SharedString],
    private_key: Option<&str>,
    remember: bool,
    zh: bool,
) -> Result<Value, &'static str> {
    let kind = text(request, "kind");
    if choice == Decision::Cancel {
        return Ok(if kind == "host-verification" {
            json!({"kind":kind,"decision":"cancel"})
        } else {
            json!({"kind":kind,"canceled":true})
        });
    }
    let invalid = tr(
        zh,
        "认证请求无效，请重新连接。",
        "Invalid authentication request. Reconnect to try again.",
    );
    if kind == "host-verification" {
        if text(request, "fingerprint").is_empty() || text(request, "host").is_empty() {
            return Err(invalid);
        }
        let decision = match choice {
            Decision::Once => "accept-once",
            Decision::Trust if !temporary(request) => "accept-and-save",
            _ => return Err(invalid),
        };
        return Ok(json!({"kind":kind,"decision":decision}));
    }
    if choice != Decision::Submit {
        return Err(invalid);
    }
    match kind {
        "credentials" => {
            let password_only = request["passwordOnly"] == true;
            let username = if password_only {
                ""
            } else {
                fields.first().ok_or(invalid)?.trim()
            };
            if !password_only && username.is_empty() {
                return Err(tr(zh, "请输入登录用户名。", "Enter the login username."));
            }
            if let Some(key) = private_key {
                if password_only || request["authType"] == "kubernetes" {
                    return Err(invalid);
                }
                if key.is_empty() {
                    return Err(tr(zh, "请选择已导入的密钥", "Choose an imported key"));
                }
                return Ok(
                    json!({"kind":kind, "canceled":false, "username":username, "authType":"privateKey", "privateKeyId":key}),
                );
            }
            let password = fields.get(usize::from(!password_only)).ok_or(invalid)?;
            if password.is_empty() {
                return Err(tr(
                    zh,
                    "请输入远程主机的 SSH 登录密码。",
                    "Enter the SSH login password for the remote host.",
                ));
            }
            Ok(
                json!({"kind":kind, "canceled":false, "username":username, "authType":"password", "password":password.as_str()}),
            )
        }
        "key-passphrase" => {
            let phrase = fields.first().ok_or(invalid)?;
            if phrase.is_empty() {
                return Err(tr(
                    zh,
                    "请输入私钥口令。",
                    "Enter the private key passphrase.",
                ));
            }
            Ok(
                json!({"kind":kind, "canceled":false, "passphrase":phrase.as_str(), "savePassphrase":remember}),
            )
        }
        "keyboard-interactive" => {
            let prompts = request["prompts"].as_array().ok_or(invalid)?;
            if fields.len() != prompts.len() {
                return Err(invalid);
            }
            if fields
                .iter()
                .zip(prompts)
                .any(|(a, p)| p["echo"] != true && a.is_empty())
            {
                return Err(tr(zh, "请完成验证。", "Complete the verification."));
            }
            let answers: Vec<_> = fields.iter().map(|v| v.as_str()).collect();
            Ok(json!({"kind":kind, "canceled":false, "answers":answers}))
        }
        _ => Err(invalid),
    }
}

impl Interaction {
    fn awaiting_input(&self, cx: &App) -> bool {
        match text(&self.request, "kind") {
            "key-passphrase" => self
                .fields
                .first()
                .is_none_or(|(_, state)| state.read(cx).value().is_empty()),
            "keyboard-interactive" => self.request["prompts"].as_array().is_none_or(|prompts| {
                prompts.len() != self.fields.len()
                    || prompts
                        .iter()
                        .zip(&self.fields)
                        .any(|(prompt, (_, state))| {
                            prompt["echo"] != true && state.read(cx).value().is_empty()
                        })
            }),
            _ => false,
        }
    }

    fn wants_key(&self, cx: &App) -> bool {
        self.method
            .as_ref()
            .and_then(|method| method.read(cx).selected_value())
            .is_some_and(|method| method == "privateKey")
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        if let Some((_, input)) = self.fields.first() {
            input.update(cx, |state, cx| state.focus(window, cx));
        } else {
            window.focus(&self.focus, cx);
        }
    }
}

impl Workspace {
    pub(crate) fn request_interaction(
        &mut self,
        request: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let id = text(&request, "requestId");
        if id.is_empty()
            || self
                .interactions
                .iter()
                .any(|i| i.request["requestId"] == id)
        {
            return;
        }
        if let Some(expiry) = request["expiresAt"].as_u64() {
            let elapsed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let Some(delay) = Duration::from_millis(expiry).checked_sub(elapsed) else {
                return;
            };
            let id = id.to_owned();
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(delay).await;
                let _ = this.update_in(cx, |view, window, cx| {
                    view.remove_interactions(|i| i.request["requestId"] == id, window, cx);
                });
            })
            .detach();
        }
        let mut fields = vec![];
        let mut method = None;
        let mut add = |label: String, initial: &str, masked: bool| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(initial.to_owned())
                    .masked(masked)
            });
            let id = id.to_owned();
            cx.subscribe_in(
                &input,
                window,
                move |view, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        view.answer_interaction(&id, Decision::Submit, window, cx);
                    } else if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                },
            )
            .detach();
            fields.push((label, input));
        };
        match text(&request, "kind") {
            "host-verification" => {}
            "credentials" => {
                if request["passwordOnly"] != true {
                    add(
                        tr(zh, "登录用户", "Login User").into(),
                        text(&request, "username"),
                        false,
                    );
                }
                add(tr(zh, "密码", "Password").into(), "", true);
                if request["passwordOnly"] != true && request["authType"] != "kubernetes" {
                    let items = vec![
                        Choice("password".into(), tr(zh, "密码", "Password").into()),
                        Choice("privateKey".into(), tr(zh, "私钥", "Private Key").into()),
                    ];
                    let select = cx.new(|cx| {
                        SelectState::new(
                            MenuItems::from(items),
                            Some(IndexPath::new(0)),
                            window,
                            cx,
                        )
                    });
                    cx.subscribe_in(
                        &select,
                        window,
                        |view, select, _: &SelectEvent<MenuItems>, window, cx| {
                            let Some(item) = view.interactions.front_mut() else {
                                return;
                            };
                            if item.method.as_ref() != Some(select) || view.store.locked {
                                return;
                            }
                            item.error = None;
                            if item.wants_key(cx) && item.keys.is_none() {
                                match commands::app_list_ssh_keys(view.store.app.clone()) {
                                    Ok(keys) => {
                                        let keys: Vec<_> = keys
                                            .into_iter()
                                            .map(|key| {
                                                Choice(
                                                    text(&key, "id").to_owned(),
                                                    format!(
                                                        "{} · {}",
                                                        text(&key, "name"),
                                                        text(&key, "algorithm")
                                                    ),
                                                )
                                            })
                                            .collect();
                                        item.keys = Some(cx.new(|cx| {
                                            SelectState::new(
                                                MenuItems::from(keys),
                                                None,
                                                window,
                                                cx,
                                            )
                                        }));
                                    }
                                    Err(e) => item.error = Some(e.to_string()),
                                }
                            }
                            cx.notify();
                        },
                    )
                    .detach();
                    method = Some(select);
                }
            }
            "key-passphrase" => add(tr(zh, "口令", "Passphrase").into(), "", true),
            "keyboard-interactive" => {
                for (index, prompt) in request["prompts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let label = text(prompt, "prompt");
                    add(
                        if label.is_empty() {
                            format!("Challenge {}", index + 1)
                        } else {
                            label.to_owned()
                        },
                        "",
                        prompt["echo"] != true,
                    );
                }
            }
            _ => return,
        }
        let first = self.interactions.is_empty();
        let item = Interaction {
            owner: window.window_handle(),
            request,
            fields,
            method,
            keys: None,
            remember: false,
            busy: false,
            error: None,
            focus: cx.focus_handle(),
            previous: if first && !self.store.locked {
                window.focused(cx)
            } else {
                None
            },
        };
        if first && !self.store.locked {
            item.focus(window, cx);
        }
        self.interactions.push_back(item);
        cx.notify();
    }

    fn answer_interaction(
        &mut self,
        id: &str,
        choice: Decision,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.interactions.front_mut() else {
            return;
        };
        if self.store.locked
            || item.busy
            || item.request["requestId"] != id
            || (choice == Decision::Submit && item.awaiting_input(cx))
        {
            return;
        }
        let key = item.wants_key(cx).then(|| {
            item.keys
                .as_ref()
                .and_then(|s| s.read(cx).selected_value())
                .map(String::as_str)
                .unwrap_or_default()
        });
        let fields: Vec<_> = item
            .fields
            .iter()
            .map(|(_, v)| v.read(cx).value())
            .collect();
        let reply = match response(&item.request, choice, &fields, key, item.remember, self.zh) {
            Ok(reply) => reply,
            Err(message) => {
                item.error = Some(message.into());
                cx.notify();
                return;
            }
        };
        item.busy = true;
        item.error = None;
        cx.notify();
        let id = id.to_owned();
        let pending = self
            .store
            .runtime
            .spawn(commands::app_resolve_ssh_interaction(
                self.store.app.clone(),
                id.clone(),
                reply,
            ));
        cx.spawn_in(window, async move |this, cx| {
            let result = pending
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |view, window, cx| {
                let Some(item) = view.interactions.front_mut() else {
                    return;
                };
                if item.request["requestId"] != id {
                    return;
                }
                if result.is_ok()
                    && choice == Decision::Trust
                    && !view.store.locked
                    && let Some(editor) = &mut view.editor
                {
                    editor.accept_test_fingerprint(&item.request);
                }
                if let Err(message) = result
                    && !message.contains("no longer pending")
                    && !message.contains("receiver is no longer available")
                {
                    item.busy = false;
                    item.error = Some(message);
                    cx.notify();
                    return;
                }
                view.remove_interactions(|i| i.request["requestId"] == id, window, cx);
            });
        })
        .detach();
    }

    pub(crate) fn interaction(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let item = self.interactions.front().expect("active SSH prompt");
        let request = &item.request;
        let id = text(request, "requestId");
        let kind = text(request, "kind");
        let p = self.palette;
        let zh = self.zh;
        let host = kind == "host-verification";
        let rdp = request["protocol"] == "rdp";
        let title = match kind {
            "credentials" => tr(zh, "SSH 登录", "SSH Sign In"),
            "key-passphrase" => tr(zh, "SSH 私钥口令", "SSH Private Key Passphrase"),
            "keyboard-interactive" => tr(zh, "SSH MFA 验证", "SSH MFA verification"),
            _ if rdp => tr(zh, "确认 RDP 服务器证书", "Verify RDP server certificate"),
            _ => tr(zh, "安全警告", "Security Warning"),
        };
        let target = match text(request, "authenticationTarget") {
            "jump-host" => tr(zh, "跳板机", "Jump host"),
            "target" => tr(zh, "目标主机", "Target host"),
            _ => tr(zh, "当前主机", "Current host"),
        };
        let connection = text(request, "connectionName").trim();
        let caption = if connection.is_empty() {
            target.into()
        } else {
            format!("{target} · {connection}")
        };
        let description = match kind {
            "credentials" => tr(
                zh, "当前连接缺少登录信息，请补充认证信息后继续连接。",
                "This connection needs login credentials. Complete the authentication details to continue.",
            ).into(),
            "key-passphrase" if request["reason"] == "invalid-saved" => tr(
                zh, "已保存的口令无法解锁该私钥，请重新输入。",
                "The saved passphrase could not unlock this private key. Enter it again.",
            ).into(),
            "key-passphrase" => tr(zh,"该私钥已加密，请输入口令。","This private key is encrypted. Enter its passphrase.").into(),
            "keyboard-interactive" => String::new(),
            _ if rdp => tr(
                zh, "系统无法验证这台 RDP 服务器的证书。请核对下方 SHA-256 指纹，确认服务器身份后再继续。",
                "The system could not verify the RDP server certificate. Check the SHA-256 fingerprint below to confirm the server’s identity before continuing.",
            ).into(),
            _ => tr(
                zh, "该主机的密钥尚未信任。请确认主机公钥指纹后再继续连接。",
                "This host key is not trusted yet. Confirm the fingerprint before continuing.",
            ).into(),
        };
        let login = kind == "credentials";
        let mut body = div().flex().flex_col().w_full().gap(unit(12.)).p(unit(16.));
        let mut fields = if host {
            body = verification::body(request, description, caption, p, zh, cx);
            div()
        } else if login {
            body = body
                .px(unit(14.))
                .pt(unit(10.))
                .pb(unit(12.))
                .gap(unit(8.))
                .child(layout::general(request, description, caption, p, zh).gap(unit(6.)));
            layout::group(p, tr(zh, "认证", "Authentication")).px(unit(18.))
        } else {
            layout::challenge(request, description, caption, p, zh, cx)
        };
        if let Some(method) = &item.method {
            let label = tr(zh, "方法", "Method");
            fields = fields.child(layout::field(label, login, p).child(
                crate::ui::select::form_field(method, p, label, "", item.busy),
            ));
        }
        for (index, (label, input)) in item.fields.iter().enumerate() {
            if index == 1 && item.wants_key(cx) {
                if let Some(keys) = &item.keys {
                    let label = tr(zh, "私钥", "Private Key");
                    fields = fields.child(layout::field(label, login, p).child(
                        crate::ui::select::form_field(
                            keys,
                            p,
                            label,
                            tr(zh, "请选择已导入的密钥", "Choose an imported key"),
                            item.busy,
                        ),
                    ));
                }
            } else {
                fields = fields.child(
                    layout::field(label, login, p).child(
                        crate::ui::form_input(input, p, window, cx)
                            .aria_label(label.clone())
                            .disabled(item.busy),
                    ),
                );
            }
        }
        if kind == "key-passphrase" {
            let id = id.to_owned();
            fields = fields.child(
                SelectionControl::new("remember-phrase")
                    .label(tr(
                        zh,
                        "保存此密钥口令，后续自动使用",
                        "Save this key passphrase for future use",
                    ))
                    .checked(item.remember)
                    .disabled(item.busy)
                    .on_change(cx.listener(move |view, v: &bool, _, cx| {
                        if let Some(item) = view.interactions.front_mut()
                            && item.request["requestId"] == id
                        {
                            item.remember = *v;
                            cx.notify();
                        }
                    })),
            );
        }
        if !host {
            body = body.child(fields);
        }
        if let Some(error) = &item.error {
            body = body.child(div().text_color(p.danger).child(error.clone()));
        }
        let respond = |choice| {
            let id = id.to_owned();
            cx.listener(move |view, _: &ClickEvent, window, cx| {
                view.answer_interaction(&id, choice, window, cx)
            })
        };
        let cancel = tr(zh, "取消", "Cancel");
        let action = |label: &'static str, choice| {
            p.panel_button(label, zh, window)
                .secondary()
                .text_color(p.text)
                .panel_label(label)
                .min_w(unit(68.))
                .px(unit(14.))
                .accessibility_id(label)
                .disabled(item.busy)
                .on_click(respond(choice))
        };
        let mut actions = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .justify_end()
            .gap(unit(10.))
            .px(unit(16.))
            .pt(unit(8.))
            .pb(unit(10.))
            .border_t_1()
            .border_color(p.border)
            .child(action(cancel, Decision::Cancel));
        if host {
            let once = action(tr(zh, "只接受本次", "Accept Once"), Decision::Once);
            actions = if temporary(request) {
                actions.child(once.primary().text_color(p.on_accent))
            } else {
                actions.child(once).child(
                    action(tr(zh, "接受并保存", "Accept and Save"), Decision::Trust)
                        .primary()
                        .text_color(p.on_accent)
                        .loading(item.busy),
                )
            };
        } else {
            actions = actions.child(
                action(tr(zh, "继续连接", "Continue"), Decision::Submit)
                    .disabled(item.busy || item.awaiting_input(cx))
                    .primary()
                    .text_color(p.on_accent)
                    .loading(item.busy),
            );
        }
        let esc_id = id.to_owned();
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(0.36))
            .track_focus(&item.focus)
            .focus_trap(format!("ssh-{id}"), &item.focus)
            .role(Role::Dialog)
            .aria_label(title)
            .a11y_synthetic_children(|b| b.parent_node().set_modal())
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && !window.default_prevented() {
                    window.prevent_default();
                    cx.stop_propagation();
                    if !event.is_held {
                        view.answer_interaction(&esc_id, Decision::Cancel, window, cx);
                    }
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .id("interaction-card")
                    .w(unit(if login { 620. } else { 500. }))
                    .max_w(window.viewport_size().width - unit(32.))
                    .max_h(window.viewport_size().height - unit(48.))
                    .rounded(unit(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.modal)
                    .shadow_lg()
                    .text_size(crate::ui::text(13.))
                    .text_color(p.text)
                    .line_height(crate::ui::text(18.))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_none()
                            .min_h(unit(44.))
                            .px(unit(16.))
                            .gap(unit(12.))
                            .bg(p.modal)
                            .border_b_1()
                            .border_color(p.border)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(crate::ui::text(13.))
                            .child(
                                div()
                                    .flex()
                                    .min_w_0()
                                    .items_center()
                                    .gap(unit(8.))
                                    .child(crate::ui::icon(
                                        if host {
                                            "app-shield"
                                        } else if login {
                                            "app-server"
                                        } else {
                                            "app-key"
                                        },
                                        16.,
                                        p.muted,
                                    ))
                                    .child(title),
                            )
                            .child(
                                p.close_button("close-interaction", false, cx)
                                    .accessibility_label(cancel)
                                    .flex_none()
                                    .disabled(item.busy)
                                    .on_click(respond(Decision::Cancel)),
                            ),
                    )
                    .child(
                        div()
                            .min_h_0()
                            .when(login, |d| d.max_h(window.viewport_size().height * 0.65))
                            .child(body)
                            .overflow_y_scrollbar()
                            .id(id.to_owned()),
                    )
                    .child(actions)
                    .test_support(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Decision::*, response};
    use serde_json::json;

    #[gpui_kit::test]
    fn escape_in_method_list_preserves_prompt(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                ws.request_interaction(
                    json!({
                        "requestId":"method-list", "kind":"credentials", "username":"fixture"
                    }),
                    w,
                    cx,
                );
            });
            w.render_frame(cx);
            assert_eq!(
                w.find("interaction-card").bounds().size.width,
                gpui_kit::px(620.)
            );
            assert!(w.find("常规").bounds().bottom() < w.find("认证").bounds().top());
            assert!(
                w.find("interaction-card").bounds().size.height
                    <= w.viewport_size().height * 0.65 + gpui_kit::px(98.)
            );
            assert_eq!(
                w.find((
                    "input",
                    workspace.read(cx).interactions.front().unwrap().fields[0]
                        .1
                        .entity_id()
                ))
                .bounds()
                .size
                .height,
                gpui_kit::px(36.)
            );
            w.click("dropdown-chevron", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("dropdown-checked").is_some());
        });
        cx.simulate_keystrokes("down escape");
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("dropdown-checked").is_none());
            crate::visual::repeat_escape(w, cx);
            let item = workspace.read(cx).interactions.front().unwrap();
            assert!(!item.busy && item.error.is_none());
            assert!(!item.wants_key(cx));
            assert_eq!(item.fields[0].1.read(cx).value().as_str(), "fixture");
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn trust_is_explicit_and_temporary_tabs_never_save() {
        let mut request = json!({"kind":"host-verification","host":"example.test","fingerprint":"current","knownFingerprint":"previous"});
        assert!(response(&request, Submit, &[], None, false, false).is_err());
        assert_eq!(
            response(&request, Trust, &[], None, false, false).unwrap()["decision"],
            "accept-and-save"
        );
        request["tabId"] = json!("temporary-ssh-test");
        assert!(response(&request, Trust, &[], None, false, false).is_err());
        assert_eq!(
            response(&request, Once, &[], None, false, false).unwrap()["decision"],
            "accept-once"
        );
        assert_eq!(
            response(&request, Cancel, &[], None, false, false).unwrap()["decision"],
            "cancel"
        );
    }

    #[test]
    fn credentials_are_scoped_to_the_selected_method() {
        let request = json!({"kind":"credentials"});
        let fields = [" name ".into(), "example".into()];
        assert_eq!(
            response(&request, Submit, &fields, Some("a"), false, false).unwrap(),
            json!({"kind":"credentials","canceled":false,"username":"name","authType":"privateKey","privateKeyId":"a"})
        );
        assert_eq!(
            response(&request, Cancel, &fields, None, false, false).unwrap(),
            json!({"kind":"credentials","canceled":true})
        );
        let gateway = json!({"kind":"credentials","passwordOnly":true});
        assert_eq!(
            response(&gateway, Submit, &fields[1..], None, false, false).unwrap()["username"],
            ""
        );
        assert!(response(&gateway, Submit, &fields[1..], Some("a"), false, false).is_err());
    }

    #[test]
    fn challenge_and_passphrase_require_nonempty_secret_fields() {
        let request =
            json!({"kind":"keyboard-interactive","prompts":[{"echo":true},{"echo":false}]});
        let fields = ["".into(), "example".into()];
        assert!(response(&request, Submit, &fields[..1], None, false, false).is_err());
        assert!(
            response(
                &request,
                Submit,
                &["".into(), "".into()],
                None,
                false,
                false
            )
            .is_err()
        );
        assert_eq!(
            response(&request, Submit, &fields, None, false, false).unwrap()["answers"],
            json!(["", "example"])
        );
        let passphrase = json!({"kind":"key-passphrase"});
        assert!(response(&passphrase, Submit, &fields[..1], None, false, false).is_err());
        assert_eq!(
            response(&passphrase, Submit, &fields[1..], None, false, false).unwrap()["savePassphrase"],
            false
        );
    }
}
