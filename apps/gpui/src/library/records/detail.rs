use super::{approval, field, result, summary};
use crate::{
    Palette, Workspace, scroll, tr,
    ui::{confirm, design, text, unit},
};
use gpui_kit::{
    component::{WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use serde_json::Value;

fn snapshot(item: &Value, masked: bool) -> Value {
    if !masked {
        return item.clone();
    }
    let mut safe = serde_json::Map::new();
    for key in ["ts", "source", "action", "approval", "status", "durationMs"] {
        if let Some(value) = item.get(key) {
            safe.insert(key.into(), value.clone());
        }
    }
    if let Some(code) = item["execution"]["exitCode"].as_i64() {
        safe.insert("execution".into(), serde_json::json!({"exitCode":code}));
    }
    Value::Object(safe)
}

fn body(item: &Value, masked: bool, zh: bool, p: Palette, mono: Font) -> impl IntoElement {
    let row = |label: &'static str, value: String| {
        div()
            .flex()
            .gap(unit(14.))
            .child(
                div()
                    .w(unit(114.))
                    .flex_none()
                    .text_color(p.muted)
                    .child(label),
            )
            .child(div().flex_1().min_w_0().font(mono.clone()).child(value))
    };
    let group = |title: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .p(unit(12.))
            .rounded(unit(6.))
            .border_1()
            .border_color(p.border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
    };
    let time = super::local_time(field(item, "ts"), true);
    let mut target = summary(item, masked);
    if masked {
        target = "••••".into()
    } else if target == "—"
        && let Some(tab) = item["target"]["tabId"].as_str()
    {
        target = tab.into()
    }
    let status = result(field(item, "status"), zh);
    let general = group(tr(zh, "常规", "General"))
        .child(row(
            tr(zh, "来源", "Source"),
            field(item, "source").to_uppercase(),
        ))
        .child(row(tr(zh, "时间", "Time"), time))
        .child(row(tr(zh, "动作", "Action"), field(item, "action").into()))
        .child(row(
            tr(zh, "审批方式", "Approval"),
            approval(field(item, "approval"), zh).into(),
        ))
        .child(row(
            tr(zh, "客户端会话", "Client session"),
            item["bridgeSessionId"].as_str().unwrap_or("—").into(),
        ))
        .child(row(
            tr(zh, "结果", "Result"),
            item["durationMs"]
                .as_u64()
                .map_or_else(|| status.into(), |ms| format!("{status} · {ms} ms")),
        ))
        .when_some(item["execution"]["exitCode"].as_i64(), |d, code| {
            d.child(row(tr(zh, "退出码", "Exit code"), code.to_string()))
        })
        .child(row(tr(zh, "目标连接", "Target connection"), target))
        .when_some(item["error"].as_str(), |d, e| {
            d.child(div().text_color(p.danger).child(e.to_owned()))
        });
    let code = |id: &'static str, title, hint: &'static str, value: String| {
        group(title)
            .child(div().text_size(text(12.)).text_color(p.muted).child(hint))
            .child(scroll::bounded(
                id,
                160.,
                div()
                    .p(unit(8.))
                    .bg(p.input)
                    .font(mono.clone())
                    .child(value),
                p,
            ))
    };
    let command_hint = tr(
        zh,
        "命令文本会保存在本机调用记录中。如果命令包含密码或令牌，它们也会被记录。",
        "Command text is saved in the local call log. Passwords or tokens included in the command are saved too.",
    );
    let metadata_hint = tr(
        zh,
        "参数仅记录操作元数据。命令文本单独记录，文件正文和模板实参已省略。",
        "Only operation metadata is kept here. Command text is recorded separately. File contents and template arguments are omitted.",
    );
    div()
        .id("record-detail")
        .test_support()
        .flex()
        .flex_col()
        .gap(unit(12.))
        .text_color(p.text)
        .text_size(text(13.))
        .line_height(text(19.))
        .child(general)
        .when_some(
            item["command"].as_str().filter(|s| !s.is_empty()),
            |d, cmd| {
                d.child(code(
                    "record-command",
                    tr(zh, "执行命令", "Command"),
                    command_hint,
                    cmd.to_owned(),
                ))
            },
        )
        .when(!masked, |d| {
            d.child(code(
                "record-params",
                tr(zh, "参数元数据", "Parameter metadata"),
                metadata_hint,
                format!("{:#}", item["params"]),
            ))
        })
}

impl Workspace {
    pub(in crate::library) fn open_record_detail(
        &self,
        item: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = cx.weak_entity();
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let item = snapshot(item, masked);
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let owner = owner.clone();
            let Some(view) = owner.upgrade() else {
                return dialog;
            };
            let ws = view.read(cx);
            let zh = ws.zh;
            let hide = masked
                || ws.store.locked
                || ws.store.preferences["maskConnectionAddresses"] == true;
            let safe = snapshot(&item, hide);
            let height = (design(w.viewport_size().height) - 160.).clamp(80., 560.);
            let content = scroll::bounded(
                "record-content",
                height,
                body(&safe, hide, zh, ws.palette, crate::ui::mono(cx)),
                ws.palette,
            );
            confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "调用详情", "Call detail"),
                Some("app-terminal"),
                620.,
                false,
            )
            .child(content)
            .cancel_text(tr(zh, "关闭", "Close"))
            .ok_text(if hide {
                tr(zh, "复制脱敏 JSON", "Copy masked JSON")
            } else {
                tr(zh, "复制 JSON", "Copy JSON")
            })
            .ok_variant(ButtonVariant::Primary)
            .on_ok(move |_, _, cx| {
                if let Some(view) = owner.upgrade() {
                    let ws = view.read(cx);
                    if !ws.store.locked
                        && (hide || ws.store.preferences["maskConnectionAddresses"] != true)
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(format!("{safe:#}")));
                    }
                }
                true
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use serde_json::Value;

    #[gpui_kit::test]
    fn copy_record_respects_address_mask(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for masked in [false, true] {
            let expected = cx.update(|w, cx| {
                let expected = view.update(cx, |ws, cx| {
                    ws.set_library_fixture(crate::Page::Records);
                    ws.store.preferences["maskConnectionAddresses"] = masked.into();
                    let row = &mut ws.library.items[1];
                    row["command"] = "demo".into();
                    row["execution"] = serde_json::json!({"exitCode":0});
                    row["bridgeSessionId"] = "sample".into();
                    cx.notify();
                    row.clone()
                });
                w.render_frame(cx);
                w.click("record-1", cx);
                expected
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx));
                w.click("ok", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert!(!w.has_active_dialog(cx));
                let value: Value =
                    serde_json::from_str(&cx.read_from_clipboard().unwrap().text().unwrap())
                        .unwrap();
                assert_eq!(value["execution"]["exitCode"], 0);
                if masked {
                    for key in ["command", "params", "target", "bridgeSessionId"] {
                        assert!(value.get(key).is_none());
                    }
                } else {
                    assert_eq!(value, expected);
                }
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
