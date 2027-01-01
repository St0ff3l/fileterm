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

fn body(
    item: &Value,
    masked: bool,
    zh: bool,
    p: Palette,
    mono: Font,
    handles: &[ScrollHandle; 2],
    w: &Window,
) -> impl IntoElement {
    let client = tr(zh, "客户端会话", "Client session");
    let label_width = w
        .text_system()
        .shape_line(
            client.into(),
            text(13.).to_pixels(w.rem_size()),
            &[w.text_style().to_run(client.len())],
            None,
        )
        .width()
        .ceil();
    let code_height = (design(w.viewport_size().height) * 0.3).clamp(120., 192.);
    let source = field(item, "source");
    let accent = match source {
        "cli" => p.highlight,
        "mcp" => p.success,
        _ => p.faint,
    };
    let row = |label: &'static str, value: String| {
        div()
            .flex()
            .gap(unit(14.))
            .child(
                div()
                    .w(label_width)
                    .whitespace_nowrap()
                    .flex_none()
                    .text_color(p.faint)
                    .child(label),
            )
            .child(div().flex_1().min_w_0().font(mono.clone()).child(value))
    };
    let group = |title| {
        confirm::fieldset(p, title, 13.)
            .pb(unit(13.))
            .px(unit(17.))
            .gap(unit(8.))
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
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(tr(zh, "来源", "Source"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(unit(42.))
                        .h(unit(22.))
                        .px(unit(8.))
                        .rounded_full()
                        .border_1()
                        .border_color(if matches!(source, "cli" | "mcp") {
                            accent
                        } else {
                            p.border
                        })
                        .text_color(accent)
                        .font(mono.clone())
                        .text_size(text(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(source.to_ascii_uppercase()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(unit(6.))
                .child(row(tr(zh, "时间", "Time"), time))
                .child(row(tr(zh, "动作", "Action"), field(item, "action").into()))
                .child(row(
                    tr(zh, "审批方式", "Approval"),
                    approval(field(item, "approval"), zh).into(),
                ))
                .child(row(
                    client,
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
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(unit(6.))
                .child(tr(zh, "目标连接", "Target connection"))
                .child(
                    div()
                        .px(unit(10.))
                        .py(unit(8.))
                        .rounded(unit(4.))
                        .border_1()
                        .border_color(p.border)
                        .bg(p.input)
                        .text_color(p.text)
                        .child(target),
                ),
        )
        .when_some(item["error"].as_str().filter(|e| !e.is_empty()), |d, e| {
            d.child(
                div()
                    .text_color(p.danger)
                    .text_size(text(12.))
                    .child(e.to_owned()),
            )
        });
    let code = |handle: &ScrollHandle,
                id: &'static str,
                title: &'static str,
                hint: &'static str,
                value: String| {
        group(title)
            .child(div().text_size(text(12.)).text_color(p.faint).child(hint))
            .child(
                div()
                    .id(id)
                    .test_support()
                    .focusable()
                    .on_key_down({
                        let handle = handle.clone();
                        move |e, w, cx| {
                            if e.keystroke.modifiers == Modifiers::default()
                                && scroll::content_key(&handle, &e.keystroke.key)
                            {
                                w.prevent_default();
                                cx.stop_propagation();
                                w.refresh();
                            }
                        }
                    })
                    .tab_stop(true)
                    .aria_label(title)
                    .h(unit(code_height + 2.))
                    .rounded(unit(6.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .bg(p.input)
                    .focus_visible(|s| s.border_color(p.focus_ring))
                    .child(scroll::vertical(
                        div()
                            .id(format!("{id}-body"))
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(handle)
                            .child(
                                div()
                                    .id(format!("{id}-text"))
                                    .test_support()
                                    .px(unit(12.))
                                    .py(unit(10.))
                                    .font(mono.clone())
                                    .line_height(text(21.))
                                    .child(value),
                            ),
                        handle,
                        p,
                    )),
            )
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
        .pt(unit(10.))
        .pb(unit(14.))
        .test_support()
        .flex()
        .flex_col()
        .gap(unit(8.))
        .text_color(p.text)
        .text_size(text(13.))
        .line_height(text(19.5))
        .child(general)
        .when_some(
            item["command"].as_str().filter(|s| !s.is_empty()),
            |d, cmd| {
                d.child(code(
                    &handles[0],
                    "record-command",
                    tr(zh, "执行命令", "Command"),
                    command_hint,
                    cmd.to_owned(),
                ))
            },
        )
        .when(!masked, |d| {
            d.child(code(
                &handles[1],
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
        use std::{cell::Cell, rc::Rc};
        #[derive(Clone, Copy, PartialEq)]
        enum CopyState {
            Idle,
            Pending,
            Failed,
        }
        let copy = Rc::new(Cell::new(CopyState::Idle));
        let handles = [ScrollHandle::new(), ScrollHandle::new()];
        let owner = cx.weak_entity();
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let item = snapshot(item, masked);
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let owner = owner.clone();
            let copy = copy.clone();
            let cancel = copy.clone();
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
                body(
                    &safe,
                    hide,
                    zh,
                    ws.palette,
                    crate::ui::mono(cx),
                    &handles,
                    w,
                ),
                ws.palette,
            );
            confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "调用详情", "Call detail"),
                Some("material-description"),
                540.,
                false,
            )
            .scroll_body(content)
            .submitting(copy.get() == CopyState::Pending)
            .when(copy.get() == CopyState::Failed, |d| {
                d.child(
                    crate::interaction::modal_error(
                        ws.palette,
                        tr(
                            zh,
                            "无法确认已复制，请重试。",
                            "Could not verify the copy. Try again.",
                        )
                        .into(),
                    )
                    .test_support(),
                )
            })
            .on_cancel(move |_, _, _| cancel.get() != CopyState::Pending)
            .cancel_text(tr(zh, "关闭", "Close"))
            .ok_text(if hide {
                tr(zh, "复制脱敏 JSON", "Copy masked JSON")
            } else {
                tr(zh, "复制 JSON", "Copy JSON")
            })
            .ok_variant(ButtonVariant::Primary)
            .on_ok(move |_, w, cx| {
                let (Some(view), Some(dialog)) = (owner.upgrade(), w.active_dialog(cx)) else {
                    return false;
                };
                let ws = view.read(cx);
                if copy.get() == CopyState::Pending
                    || ws.store.locked
                    || (!hide && ws.store.preferences["maskConnectionAddresses"] == true)
                {
                    return false;
                }
                let json = format!("{safe:#}");
                copy.set(CopyState::Pending);
                cx.write_to_clipboard(ClipboardItem::new_string(json.clone()));
                // GPUI returns no write result. Give Wayland a frame to publish the offer.
                let copy = copy.clone();
                w.on_next_frame(move |w, cx| {
                    if w.active_dialog(cx) != Some(dialog) {
                        copy.set(CopyState::Idle);
                        return;
                    }
                    if cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .is_some_and(|text| text == json || text.replace("\r\n", "\n") == json)
                    {
                        w.close_dialog_by_id(dialog, cx);
                    } else {
                        copy.set(CopyState::Failed);
                        w.refresh();
                    }
                });
                false
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    use serde_json::Value;

    #[gpui_kit::test]
    fn keyboard_opens_record_on_key_down_and_escape_closes(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{InputEvent, KeyDownEvent, Keystroke};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(crate::Page::Records);
                cx.notify();
            });
            w.render_frame(cx);
            for key in ["enter", "space"] {
                w.right_click("record-1", cx);
                assert!(!w.has_active_dialog(cx));
                w.dispatch_event(
                    KeyDownEvent {
                        keystroke: Keystroke::parse(key).unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                w.render_frame(cx);
                assert!(w.has_active_dialog(cx), "{key}");
                w.press("escape", cx);
                w.render_frame(cx);
                assert!(!w.has_active_dialog(cx));
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn command_keys_scroll_inside_record(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(crate::Page::Records);
                ws.store.preferences["maskConnectionAddresses"] = false.into();
                ws.library.items[1]["command"] = "example\n".repeat(60).into();
                cx.notify();
            });
            w.click("record-1", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("record-command", cx);
            let outer = w.find("record-detail").bounds().top();
            let top = w.find("record-command-text").bounds().top();
            for key in ["down", "pagedown", "end"] {
                let before = w.find("record-command-text").bounds().top();
                w.press(key, cx);
                w.render_frame(cx);
                assert!(
                    w.find("record-command-text").bounds().top() < before,
                    "{key}"
                );
                let delta = before - w.find("record-command-text").bounds().top();
                match key {
                    "down" => assert_eq!(delta, super::unit(40.)),
                    "pagedown" => assert_eq!(delta, super::unit(168.)),
                    _ => {}
                }
                assert_eq!(w.find("record-detail").bounds().top(), outer);
            }
            w.press("home", cx);
            w.render_frame(cx);
            assert_eq!(w.find("record-command-text").bounds().top(), top);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn copy_record_retries_with_current_mask(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(crate::Page::Records);
                ws.store.preferences["maskConnectionAddresses"] = false.into();
                ws.library.items[1]["command"] = "private".into();
                cx.notify();
            });
            w.render_frame(cx);
            w.click("record-1", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            assert!(
                cx.read_from_clipboard()
                    .unwrap()
                    .text()
                    .unwrap()
                    .contains("private")
            );
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("other".into()));
            w.simulate_next_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.find("ssh-error");
            view.update(cx, |ws, cx| {
                ws.store.preferences["maskConnectionAddresses"] = true.into();
                cx.notify();
            });
            w.refresh();
            w.render_frame(cx);
            w.click("ok", cx);
            w.simulate_next_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(!w.has_active_dialog(cx));
            let json: Value =
                serde_json::from_str(&cx.read_from_clipboard().unwrap().text().unwrap()).unwrap();
            assert!(json.get("command").is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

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
                w.simulate_next_frame(cx);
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
