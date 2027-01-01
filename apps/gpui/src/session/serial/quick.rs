use super::{InputState, SelectionControl, Workspace, tr, unit};
use crate::ui::PanelButton as _;
use fileterm_lib::{runtime::AppHandle, storage};
use gpui_kit::{
    component::{Disableable, input::InputEvent},
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::time::Duration;

const FILE: &str = "serial-quick-send.json";

#[derive(Default)]
struct Saved {
    history: Vec<String>,
    macros: Vec<(String, String)>,
}
impl Saved {
    fn read(rows: &[Value], profile: &str) -> Self {
        let Some(row) = rows.iter().find(|v| v["profileId"] == profile) else {
            return Self::default();
        };
        let history = row["history"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .take(30)
            .map(str::to_owned)
            .collect();
        let mut macros: Vec<_> = row["macros"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .filter_map(|m| {
                Some((
                    m["name"].as_str()?.to_owned(),
                    m["value"].as_str()?.to_owned(),
                ))
            })
            .take(20)
            .collect();
        macros.reverse();
        Self { history, macros }
    }
    fn save(&mut self, app: &AppHandle, profile: &str, name: Option<&str>, text: &str) -> bool {
        let Ok(mut rows) = storage::read_json_array(app, FILE) else {
            return false;
        };
        let mut next = Self::read(&rows, profile);
        if let Some(name) = name {
            let name = name.trim();
            if name.is_empty() || text.trim().is_empty() {
                return false;
            }
            next.macros.retain(|(key, _)| key != name);
            next.macros.push((name.into(), text.trim().into()));
            if next.macros.len() > 20 {
                next.macros.remove(0);
            }
        } else {
            next.history.retain(|v| v != text);
            next.history.insert(0, text.into());
            next.history.truncate(30);
        }
        rows.retain(|v| v["profileId"] != profile);
        let macros: Vec<_> = next
            .macros
            .iter()
            .map(|(name, value)| json!({"name":name,"value":value}))
            .collect();
        rows.push(json!({"profileId":profile,"macros":macros,"history":next.history}));
        let ok = storage::write_json_array(app, FILE, &rows).is_ok();
        if ok || name.is_none() {
            *self = next;
        }
        ok
    }
}

pub(super) struct Quick {
    profile: String,
    open: bool,
    draft: Entity<InputState>,
    name: Entity<InputState>,
    interval: Entity<InputState>,
    newline: bool,
    saved: Saved,
    message: Option<&'static str>,
    task: Option<Task<()>>,
    looping: bool,
}
impl Quick {
    pub(super) fn stop(&mut self) {
        self.task = None;
        self.looping = false;
    }
}

impl Workspace {
    // A return to the tab before the next timer tick must not restart a loop.
    pub(crate) fn stop_hidden_serial_activity(&mut self) {
        let can_navigate = self.can_navigate();
        let sessions = &mut self.sessions;
        for (id, p) in &mut sessions.serial {
            let hidden = !sessions.active.as_ref().is_some_and(|root| {
                root == id
                    || sessions.snapshot["tabs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|t| t["id"] == id.as_str() && t["paneRootTabId"] == root.as_str())
            });
            if !can_navigate || hidden {
                p.picker = None;
            }
            if self.store.locked || hidden {
                p.stop_quick();
            }
        }
    }

    fn toggle_quick(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(q) = self.sessions.panel(id).quick.as_mut() {
            q.open = !q.open;
            if !q.open {
                q.stop();
            }
            cx.notify();
            return;
        }
        let Some(profile) = self.sessions.snapshot["sessions"][id]["profileId"]
            .as_str()
            .map(str::to_owned)
        else {
            return;
        };
        let saved = Saved::read(
            &storage::read_json_array(&self.store.app, FILE).unwrap_or_default(),
            &profile,
        );
        let zh = self.zh;
        let draft = cx.new(|cx| {
            InputState::new(w, cx).placeholder(tr(
                zh,
                "输入要发送的文本或命令",
                "Text or command to send",
            ))
        });
        let name = cx.new(|cx| InputState::new(w, cx).placeholder(tr(zh, "宏名称", "Macro name")));
        let interval = cx.new(|cx| InputState::new(w, cx).default_value("1000"));
        let key = id.to_owned();
        cx.subscribe(&draft, move |ws, _, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } => ws.quick_send(&key, None, false, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        cx.subscribe(&name, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        self.sessions.panel(id).quick = Some(Quick {
            profile,
            open: true,
            draft,
            name,
            interval,
            newline: true,
            saved,
            message: None,
            task: None,
            looping: false,
        });
        cx.notify();
    }

    fn quick_ready(&self, id: &str) -> bool {
        self.can_navigate()
            && self.sessions.visible_pane(id)
            && self.sessions.serial_connected(id)
            && !self.sessions.serial_busy(id)
            && self.sessions.snapshot["sessions"][id]["connected"] == true
            && self.sessions.snapshot["sessions"][id]["aiSessionRevision"].is_string()
    }

    fn quick_send(
        &mut self,
        id: &str,
        value: Option<String>,
        repeat: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.quick_ready(id) {
            return;
        }
        let Some(p) = self.sessions.serial.get_mut(id) else {
            return;
        };
        let Some(q) = p.quick.as_mut() else { return };
        if !q.open || q.task.is_some() {
            return;
        }
        let text = value.unwrap_or_else(|| q.draft.read(cx).value().to_string());
        if text.is_empty() || (repeat && text.trim().is_empty()) {
            return;
        }
        let millis = q
            .interval
            .read(cx)
            .value()
            .parse::<u64>()
            .unwrap_or(50)
            .clamp(50, 3600000);
        let mut bytes = text.clone();
        if q.newline {
            bytes.push('\r');
        }
        let id = id.to_owned();
        let revision = p.revision.clone();
        q.looping = repeat;
        q.message = None;
        q.task = Some(cx.spawn(async move |view, cx| {
            let mut failed = true;
            loop {
                if repeat {
                    cx.background_executor()
                        .timer(Duration::from_millis(millis))
                        .await;
                }
                let Ok(Some(receipt)) = view.update(cx, |ws, _| {
                    if !ws.quick_ready(&id)
                        || ws.sessions.snapshot["sessions"][&id]["aiSessionRevision"] != revision
                    {
                        return None;
                    }
                    Some(
                        ws.sessions
                            .queue_checked_write(&id, revision.as_str()?, bytes.clone()),
                    )
                }) else {
                    break;
                };
                failed = receipt.await.is_err();
                if failed || !repeat {
                    break;
                }
            }
            let _ = view.update(cx, |ws, cx| {
                let Some(p) = ws.sessions.serial.get_mut(&id) else {
                    return;
                };
                if p.revision != revision {
                    return;
                }
                let Some(q) = p.quick.as_mut() else { return };
                if failed {
                    q.message = Some(tr(ws.zh, "串口写入失败", "Serial write failed"));
                } else if !repeat {
                    q.saved.save(&ws.store.app, &q.profile, None, &text);
                }
                q.stop();
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn quick_panel(&mut self, id: &str, w: &Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let ready = self.quick_ready(id);
        let p = self.sessions.panel(id);
        let target = id.to_owned();
        let open = p.quick.as_ref().is_some_and(|q| q.open);
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(unit(5.))
            .border_t_1()
            .border_color(self.palette.border)
            .pt(unit(4.))
            .child(
                div()
                    .id("serial-quick")
                    .role(Role::Button)
                    .tab_index(0)
                    .cursor_pointer()
                    .child(format!(
                        "{} {}",
                        if open { "▾" } else { "▸" },
                        tr(zh, "快捷发送", "Quick send")
                    ))
                    .on_click(cx.listener(move |ws, _, w, cx| ws.toggle_quick(&target, w, cx)))
                    .test_support(),
            );
        let Some(q) = p.quick.as_mut().filter(|q| q.open) else {
            return panel;
        };
        if !ready {
            q.stop();
        }
        let looping = q.looping;
        let busy = q.task.is_some();
        let empty = q.draft.read(cx).value().is_empty();
        let row = || div().flex().flex_wrap().items_center().gap(unit(5.));
        let button = |key: &str, label: &str| {
            self.palette
                .serial_button(key.to_owned(), cx)
                .toolbar_label(label.to_owned())
        };
        let target = id.to_owned();
        let key = id.to_owned();
        panel =
            panel.child(
                row()
                    .child(
                        div().flex_grow(1.).w(unit(180.)).min_w_0().child(
                            crate::ui::compact_input(
                                &q.draft,
                                self.palette,
                                w,
                                cx,
                                crate::ui::layout(23., 14.),
                            )
                            .disabled(!ready || looping),
                        ),
                    )
                    .child(
                        button("quick-send", tr(zh, "发送", "Send"))
                            .disabled(!ready || empty || busy)
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                ws.quick_send(&target, None, false, cx)
                            })),
                    )
                    .child(
                        SelectionControl::new("quick-newline")
                            .label(tr(zh, "发送换行", "Append newline"))
                            .checked(q.newline)
                            .disabled(looping)
                            .on_change(cx.listener(move |ws, v: &bool, _, cx| {
                                if let Some(q) = ws
                                    .sessions
                                    .serial
                                    .get_mut(&key)
                                    .and_then(|p| p.quick.as_mut())
                                {
                                    q.newline = *v;
                                    cx.notify();
                                }
                            })),
                    ),
            );
        if !q.saved.history.is_empty() {
            let mut history = row().child(tr(zh, "历史:", "History:"));
            for (i, item) in q.saved.history.iter().take(6).enumerate() {
                let draft = q.draft.clone();
                let text = item.clone();
                history = history.child(
                    button(&format!("quick-history-{i}"), item)
                        .disabled(looping)
                        .on_click(move |_, w, cx| {
                            draft.update(cx, |d, cx| d.set_value(text.clone(), w, cx));
                        }),
                );
            }
            panel = panel.child(history);
        }
        let target = id.to_owned();
        panel = panel.child(
            row()
                .child(
                    div().flex_1().child(
                        crate::ui::compact_input(
                            &q.name,
                            self.palette,
                            w,
                            cx,
                            crate::ui::layout(23., 14.),
                        )
                        .disabled(looping),
                    ),
                )
                .child(
                    button("quick-save", tr(zh, "保存宏", "Save macro"))
                        .disabled(looping || empty || q.name.read(cx).value().is_empty())
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            let Some(q) = ws
                                .sessions
                                .serial
                                .get_mut(&target)
                                .and_then(|p| p.quick.as_mut())
                            else {
                                return;
                            };
                            let name = q.name.read(cx).value();
                            let value = q.draft.read(cx).value();
                            if q.saved.save(&ws.store.app, &q.profile, Some(&name), &value) {
                                q.name.update(cx, |n, cx| n.set_value("", w, cx));
                                q.message = None;
                            } else {
                                q.message = Some(tr(zh, "无法保存宏", "Unable to save macro"));
                            }
                            cx.notify();
                        })),
                ),
        );
        if !q.saved.macros.is_empty() {
            let mut macros = row().child(tr(zh, "已保存宏:", "Saved macros:"));
            for (i, (name, value)) in q.saved.macros.iter().enumerate() {
                let target = id.to_owned();
                let value = value.clone();
                macros = macros.child(
                    button(&format!("quick-macro-{i}"), name)
                        .disabled(!ready || busy)
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.quick_send(&target, Some(value.clone()), false, cx)
                        })),
                );
            }
            panel = panel.child(macros);
        }
        let target = id.to_owned();
        let label = if looping {
            tr(zh, "停止循环", "Stop loop")
        } else {
            tr(zh, "开始循环", "Start loop")
        };
        panel = panel.child(
            row()
                .child(tr(zh, "循环间隔（毫秒）", "Loop interval (ms)"))
                .child(
                    crate::ui::compact_input(
                        &q.interval,
                        self.palette,
                        w,
                        cx,
                        crate::ui::layout(23., 14.),
                    )
                    .w(unit(90.))
                    .disabled(looping),
                )
                .child(
                    button("quick-loop", label)
                        .disabled(!looping && (!ready || busy || empty))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if looping {
                                if let Some(q) = ws
                                    .sessions
                                    .serial
                                    .get_mut(&target)
                                    .and_then(|p| p.quick.as_mut())
                                {
                                    q.stop();
                                    cx.notify();
                                }
                            } else {
                                ws.quick_send(&target, None, true, cx);
                            }
                        })),
                )
                .child(tr(
                    zh,
                    "循环发送当前输入；请确认设备能承受发送频率。",
                    "Repeats the current input. Confirm the device can handle the rate.",
                )),
        );
        if let Some(message) = q.message {
            panel = panel.child(message);
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::{FILE, Saved};
    use fileterm_lib::storage;
    use gpui_kit::test::TestWindowExt;
    use serde_json::{Value, json};
    use std::time::Duration;
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "renders serial quick-send loop with Metal"]
    fn mac_region_preview_serial_quick_loop() {
        use crate::visual::region_previews::render_regions;
        render_regions(Some(|app, view, dir| {
            let main = app.update(|cx| view.read(cx).main_window);
            app.simulate_window_scale_factor_change(main, 1.25);
            app.update_window(main, |_, w, cx| {
                let id = "terminal-demo";
                view.update(cx, |ws, cx| {
                    let mut snapshot: Value =
                        serde_json::from_str(include_str!("../fixture.json")).unwrap();
                    snapshot["tabs"][0]["sessionType"] = "serial".into();
                    snapshot["tabs"][0]["layout"] = "terminal".into();
                    snapshot["sessions"][id]["aiSessionRevision"] = "preview".into();
                    snapshot["sessions"][id]["connected"] = true.into();
                    ws.sessions.apply(snapshot, cx);
                    ws.sessions.active = Some(id.into());
                    ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
                    cx.notify();
                });
                w.render_frame(cx);
                w.click("serial-quick", cx);
                view.update(cx, |ws, cx| {
                    let quick = ws.sessions.serial[id].quick.as_ref().unwrap();
                    quick
                        .draft
                        .update(cx, |draft, cx| draft.set_value("hello", w, cx));
                });
                w.render_frame(cx);
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                let id = "terminal-demo";
                w.render_frame(cx);
                w.click("quick-loop", cx);
                w.render_frame(cx);
                assert!(
                    view.read(cx).sessions.serial[id]
                        .quick
                        .as_ref()
                        .unwrap()
                        .looping
                );
                let region = w.find("terminal-area").bounds();
                let header = w.find("serial-quick").bounds();
                let last = w.find("quick-loop").bounds();
                let scale = |value| (f32::from(value) * 1.25).round() as u32;
                let image = w.render_to_image().unwrap();
                image::imageops::crop_imm(
                    &image,
                    scale(region.left()),
                    scale(header.top()),
                    scale(region.right()) - scale(region.left()),
                    scale(last.bottom() + gpui_kit::px(8.)) - scale(header.top()),
                )
                .to_image()
                .save(dir.join("serial-quick-loop.png"))
                .unwrap();
            })
            .unwrap();
        }));
    }

    #[test]
    fn profile_local_macros_and_history() {
        let (store, root) = crate::visual::fixture();
        let mut data = Saved::default();
        let history: Vec<_> = (0..30).map(|i| i.to_string()).collect();
        let macros: Vec<_> = (0..20)
            .map(|i| json!({"name":i.to_string(),"value":"original"}))
            .collect();
        storage::write_json_array(
            &store.app,
            FILE,
            &[json!({"profileId":"a","history":history,"macros":macros})],
        )
        .unwrap();
        assert!(data.save(&store.app, "a", Some(" new "), " command "));
        assert!(data.save(&store.app, "a", Some("new"), " changed "));
        assert!(data.save(&store.app, "a", None, "1"));
        assert!(data.save(&store.app, "a", None, " now "));
        assert!(data.save(&store.app, "b", None, "other"));
        let rows = storage::read_json_array(&store.app, FILE).unwrap();
        let a = Saved::read(&rows, "a");
        assert_eq!(a.macros.len(), 20);
        assert_eq!(a.macros[0].0, "1");
        assert_eq!(a.macros.last().unwrap().1, "changed");
        assert_eq!(a.history.len(), 30);
        assert_eq!(&a.history[..3], [" now ", "1", "0"]);
        assert_eq!(Saved::read(&rows, "b").history, ["other"]);
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn receipt_gates_repetition_and_history(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let id = "terminal-demo";
        let (tx, mut rx) = tokio::sync::mpsc::channel(8);
        let original = cx.update(|w, cx| {
            let original = view.update(cx, |ws, cx| {
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("../fixture.json")).unwrap();
                snapshot["tabs"][0]["sessionType"] = "serial".into();
                snapshot["tabs"][0]["layout"] = "terminal".into();
                snapshot["sessions"][id]["aiSessionRevision"] = "first".into();
                snapshot["sessions"][id]["connected"] = true.into();
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some(id.into());
                ws.sessions.panel(id).lines.poll = Some(gpui_kit::Task::ready(()));
                std::mem::replace(&mut ws.sessions.input, tx)
            });
            w.render_frame(cx);
            w.click("serial-quick", cx);
            original
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let q = ws.sessions.serial[id].quick.as_ref().unwrap();
                q.draft.update(cx, |d, cx| d.set_value("hello", w, cx));
                q.interval.update(cx, |d, cx| d.set_value("1", w, cx));
            });
            w.render_frame(cx);
            let q = view.read(cx).sessions.serial[id].quick.as_ref().unwrap();
            for field in [&q.draft, &q.name, &q.interval] {
                assert_eq!(
                    w.find(("input", field.entity_id())).bounds().size.height,
                    super::unit(23.)
                );
            }
            assert_eq!(
                w.find(("input", q.interval.entity_id()))
                    .bounds()
                    .size
                    .width,
                super::unit(90.)
            );
            w.click("quick-send", cx);
        });
        cx.run_until_parked();
        rx.try_recv().unwrap().acknowledge_serial("hello\r");
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert_eq!(
                view.read(cx).sessions.serial[id]
                    .quick
                    .as_ref()
                    .unwrap()
                    .saved
                    .history,
                ["hello"]
            );
            view.update(cx, |ws, cx| ws.quick_send(id, None, true, cx));
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(49));
        cx.run_until_parked();
        assert!(rx.try_recv().is_err());
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        let pending = rx.try_recv().unwrap();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert!(rx.try_recv().is_err());
        pending.acknowledge_serial("hello\r");
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.active = None;
                cx.notify();
            });
            w.render_frame(cx);
            view.update(cx, |ws, cx| {
                ws.sessions.active = Some(id.into());
                assert!(!ws.sessions.serial[id].quick.as_ref().unwrap().looping);
                ws.quick_send(id, None, true, cx);
                assert!(ws.sessions.serial[id].quick.as_ref().unwrap().looping);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.serial_progress(json!({"tabId":id,"status":"running"}), cx);
            })
        });
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert!(rx.try_recv().is_err());
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                assert!(!ws.sessions.serial[id].quick.as_ref().unwrap().looping);
                ws.sessions.input = original;
            })
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(root).unwrap();
    }
}
