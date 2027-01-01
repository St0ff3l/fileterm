use super::*;
use serde_json::json;

pub(super) fn response(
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
        if text(request, "fingerprint").trim().is_empty() || text(request, "host").trim().is_empty()
        {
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
            // The gateway ticket never leaves the worker. A password-only
            // prompt has exactly one input, and it must never become a username.
            let username = if password_only {
                ""
            } else {
                // ECMAScript trim also discards the BOM that can accompany pasted names.
                fields
                    .first()
                    .ok_or(invalid)?
                    .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            };
            if !password_only && username.is_empty() {
                return Err(tr(zh, "请输入登录用户名。", "Enter the login username."));
            }
            if let Some(key) = private_key {
                if password_only || request["authType"] == "kubernetes" {
                    return Err(invalid);
                }
                if key.trim().is_empty() {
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

#[cfg(test)]
mod tests {
    use super::{Decision::*, response};
    use serde_json::json;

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

    #[test]
    fn login_validation_order_and_user_whitespace_follow_the_modal() {
        let req = json!({"kind":"credentials"});
        for (zh, name, password, key) in [
            (
                true,
                "请输入登录用户名。",
                "请输入远程主机的 SSH 登录密码。",
                "请选择已导入的密钥",
            ),
            (
                false,
                "Enter the login username.",
                "Enter the SSH login password for the remote host.",
                "Choose an imported key",
            ),
        ] {
            let empty = [" \u{feff} ".into(), "".into()];
            assert_eq!(response(&req, Submit, &empty, None, false, zh), Err(name));
            assert_eq!(
                response(&req, Submit, &empty, Some(""), false, zh),
                Err(name)
            );
            let named = [" \u{feff}user\u{3000}".into(), "".into()];
            assert_eq!(
                response(&req, Submit, &named, None, false, zh),
                Err(password)
            );
            for id in ["", "  "] {
                assert_eq!(
                    response(&req, Submit, &named, Some(id), false, zh),
                    Err(key)
                );
            }
            let valid = [named[0].clone(), "  ".into()];
            assert_eq!(
                response(&req, Submit, &valid, None, true, zh).unwrap(),
                json!({"kind":"credentials","canceled":false,"authType":"password","username":"user","password":"  "})
            );
        }
    }

    #[test]
    fn password_only_and_kubernetes_never_switch_to_a_private_key() {
        let gateway =
            json!({"kind":"credentials","passwordOnly":true,"tabId":"temporary-ssh-fixture"});
        let fields = [" sample ".into()];
        assert_eq!(
            response(&gateway, Submit, &fields, None, false, false).unwrap(),
            json!({"kind":"credentials","canceled":false,"authType":"password","username":"","password":" sample "})
        );
        let kubernetes = json!({"kind":"credentials","authType":"kubernetes"});
        let fields = [" user ".into(), " sample ".into()];
        assert_eq!(
            response(&kubernetes, Submit, &fields, None, false, false).unwrap(),
            json!({"kind":"credentials","canceled":false,"authType":"password","username":"user","password":" sample "})
        );
        for req in [gateway, kubernetes] {
            assert!(response(&req, Submit, &fields, Some("k"), false, false).is_err());
        }
    }

    #[test]
    fn cancellation_never_carries_secret_fields_or_remember_flags() {
        let fields = [" user ".into(), " sample ".into()];
        for kind in ["credentials", "key-passphrase", "keyboard-interactive"] {
            let req = json!({"kind":kind});
            assert_eq!(
                response(&req, Cancel, &fields, Some("k"), true, false).unwrap(),
                json!({"kind":kind, "canceled":true})
            );
            assert!(response(&req, Trust, &fields, None, true, false).is_err());
        }
        let phrase = json!({"kind":"key-passphrase","reason":"invalid-saved"});
        assert_eq!(
            response(&phrase, Submit, &fields[1..], None, true, false).unwrap(),
            json!({"kind":"key-passphrase","canceled":false,"passphrase":" sample ","savePassphrase":true})
        );
        let challenge = json!({"kind":"keyboard-interactive","prompts":[]});
        assert_eq!(
            response(&challenge, Submit, &[], None, true, false).unwrap(),
            json!({"kind":"keyboard-interactive","canceled":false,"answers":[]})
        );
        let certificate =
            json!({"protocol":"rdp","kind":"host-verification","host":"fixture","fingerprint":" "});
        assert!(response(&certificate, Once, &[], None, false, false).is_err());
        assert_eq!(
            response(&certificate, Cancel, &fields, None, true, false).unwrap(),
            json!({"kind":"host-verification","decision":"cancel"})
        );
    }

    #[gpui_kit::test]
    fn empty_passphrase_enter_reports_validation_without_sending_a_reply(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.zh = false;
                ws.request_interaction(
                    json!({"requestId":"phrase", "kind":"key-passphrase","keyName":"Fixture"}),
                    w,
                    cx,
                );
                assert!(ws.interactions[0].awaiting_input(cx));
            });
            w.render_frame(cx);
            w.press("enter", cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert_eq!(ws.interactions.len(), 1);
            let prompt = &ws.interactions[0];
            assert!(!prompt.busy);
            assert_eq!(
                prompt.error.as_deref(),
                Some("Enter the private key passphrase.")
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
