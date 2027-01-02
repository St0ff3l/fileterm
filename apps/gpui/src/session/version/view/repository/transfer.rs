use super::*;
use crate::ui::{confirm, form_input};

fn transfer_request(mode: &str, path: &str, revision: Option<u64>, destination: &str) -> Value {
    json!({"action":mode,"path":path,"revision":revision,"destination":destination})
}

impl Workspace {
    pub(in crate::session::version) fn open_svn_transfer(
        &mut self,
        key: &str,
        mode: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(b) = self
            .sessions
            .versions
            .get_mut(key)
            .filter(|b| !b.foreground_busy() && b.transfer.is_none())
        else {
            return;
        };
        let checkout = mode == "checkout";
        let initial = if checkout {
            b.path.read(cx).value().to_string()
        } else {
            String::new()
        };
        b.destination
            .update(cx, |s, cx| s.set_value(initial, w, cx));
        b.transfer = Some(mode);
        b.error = None;
        let owner = cx.weak_entity();
        let id = key.to_owned();
        let zh = self.zh;
        let title = if checkout {
            tr(zh, "检出工作副本", "Check out working copy")
        } else {
            tr(zh, "导出", "Export")
        };
        let hint = if checkout {
            tr(
                zh,
                "选择空目录，或输入要新建的工作副本路径。",
                "Choose an empty folder or enter a new working copy path.",
            )
        } else {
            tr(
                zh,
                "导出不含 .svn 的副本，目标路径必须不存在。",
                "Export a clean copy without .svn. Choose a path that does not exist.",
            )
        };
        let handle = w.open_dialog(cx, move |dialog, w, cx| {
            let Some(view) = owner.upgrade() else {
                return dialog;
            };
            let ws = view.read(cx);
            let Some(board) = ws
                .sessions
                .versions
                .get(&id)
                .filter(|b| b.transfer == Some(mode))
            else {
                return dialog;
            };
            let p = ws.palette;
            let busy = board.foreground_busy();
            let disabled = busy || board.destination.read(cx).value().trim().is_empty();
            let mut name = board.target(checkout);
            if name.is_empty() {
                let profile = ws
                    .sessions
                    .tabs
                    .iter()
                    .find(|t| t["id"] == id)
                    .map(|t| &t["profileId"]);
                name = ws
                    .store
                    .profiles
                    .iter()
                    .find(|r| Some(&r["id"]) == profile)
                    .map(|r| string(&r["name"]))
                    .unwrap_or("SVN");
            }
            let browse = owner.clone();
            let browse_key = id.clone();
            let fields = column()
                .gap(unit(12.))
                .mx(unit(4.))
                .pt(unit(15.))
                .text_size(text(13.))
                .line_height(text(17.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{name} · {}", board.revision_label(cx))),
                )
                .child(div().line_height(text(17.)).child(hint))
                .child(
                    row()
                        .gap(unit(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(form_input(&board.destination, p, w, cx).disabled(busy)),
                        )
                        .child(
                            p.action_button("svn-destination")
                                .regular_label(tr(zh, "选择目录", "Choose folder"))
                                .disabled(busy)
                                .on_click(move |_, w, cx| {
                                    let _ = browse.update(cx, |ws, cx| {
                                        ws.choose_svn_destination(&browse_key, w, cx)
                                    });
                                }),
                        ),
                )
                .when_some(board.error.as_ref(), |d, e| {
                    d.child(
                        div()
                            .text_color(p.danger)
                            .child(crate::editor::localize_connection_error(e, zh)),
                    )
                });
            let submit = owner.clone();
            let submit_key = id.clone();
            let finish = move |w: &mut Window, cx: &mut App| {
                if disabled {
                    return;
                }
                let _ = submit.update(cx, |ws, cx| {
                    if let Some(b) = ws
                        .sessions
                        .versions
                        .get_mut(&submit_key)
                        .filter(|b| b.transfer == Some(mode))
                        && let Ok(rev) = b.revision_number(ws.zh, cx)
                    {
                        let req = transfer_request(
                            mode,
                            b.target(checkout),
                            rev,
                            b.destination.read(cx).value().as_ref(),
                        );
                        ws.run_version(&submit_key, req, false, w, cx);
                    }
                });
            };
            let ok = finish.clone();
            let close = owner.clone();
            let close_key = id.clone();
            let handle = board.transfer_dialog;
            let buttons = confirm::form_actions(p)
                .mx(-unit(16.))
                .px(unit(20.))
                .pb(unit(10.))
                .child(
                    p.action_button("svn-cancel")
                        .disabled(busy)
                        .panel_label(tr(zh, "取消", "Cancel"))
                        .min_w(unit(68.))
                        .on_click(move |_, w, cx| {
                            if let Some(id) = handle {
                                w.defer(cx, move |w, cx| w.close_dialog_by_id(id, cx))
                            }
                        }),
                )
                .child(
                    p.action_button("svn-submit")
                        .primary()
                        .panel_label(title)
                        .disabled(disabled)
                        .on_click(move |_, w, cx| finish(w, cx)),
                );
            confirm::panel_dialog(dialog, p, w, 520.)
                .title(confirm::closable_heading(p, title, None, busy))
                .pb(unit(0.))
                .gap(unit(20.))
                .child(fields)
                .footer(buttons)
                .keyboard(!busy)
                .overlay_closable(!busy)
                .on_ok(move |_, w, cx| {
                    ok(w, cx);
                    false
                })
                .on_cancel(move |_, _, _| !busy)
                .on_close(move |_, _, cx| {
                    let _ = close.update(cx, |ws, cx| {
                        if let Some(b) = ws.sessions.versions.get_mut(&close_key)
                            && b.transfer_dialog == handle
                        {
                            b.transfer = None;
                            b.transfer_dialog = None;
                            b.error = None;
                            cx.notify()
                        }
                    });
                })
        });
        b.transfer_dialog = Some(handle);
        cx.notify();
    }

    fn choose_svn_destination(&self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self
            .sessions
            .versions
            .get(key)
            .and_then(|b| b.transfer_dialog)
        else {
            return;
        };
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        let key = key.to_owned();
        cx.spawn_in(w, async move |ws, cx| {
            if let Ok(Ok(Some(paths))) = choice.await
                && let Some(folder) = paths.first()
            {
                let _ = ws.update_in(cx, |ws, w, cx| {
                    if let Some(b) = ws
                        .sessions
                        .versions
                        .get(&key)
                        .filter(|b| !b.foreground_busy() && b.transfer_dialog == Some(id))
                    {
                        let path = if b.transfer == Some("checkout") {
                            folder.clone()
                        } else {
                            let name = b
                                .target(false)
                                .rsplit('/')
                                .next()
                                .filter(|name| !name.is_empty())
                                .unwrap_or("svn");
                            folder.join(name)
                        };
                        if let Some(path) = path.to_str() {
                            b.destination
                                .update(cx, |s, cx| s.set_value(path.to_owned(), w, cx))
                        }
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::transfer_request;

    #[test]
    fn svn_transfer_preserves_destination_whitespace() {
        for mode in ["checkout", "export"] {
            let request = transfer_request(mode, "folder", Some(12), "/tmp/working copy ");
            assert_eq!(request["action"], mode);
            assert_eq!(request["destination"], "/tmp/working copy ");
        }
    }
}
