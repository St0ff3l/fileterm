use super::*;
use crate::{
    Palette, icon, scroll,
    ui::{design, select::select, text},
};
use gpui_kit::component::input::Input;

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(unit(12.))
}
fn line() -> Div {
    div().flex().items_center().min_w_0().gap(unit(8.))
}
fn result_status(value: &Value, p: Palette, zh: bool) -> (&'static str, Hsla) {
    match value.as_str() {
        Some("success") => (tr(zh, "成功", "Success"), p.success),
        Some("failed") => (tr(zh, "失败", "Failed"), p.danger),
        Some("timedOut") => (tr(zh, "超时", "Timed out"), p.warning),
        Some("inputRequired") => (tr(zh, "需要输入", "Input required"), p.warning),
        Some("error") => (tr(zh, "错误", "Error"), p.danger),
        _ => (tr(zh, "未知", "Unknown"), p.muted),
    }
}

impl Dialog {
    pub(super) fn title(&self, zh: bool) -> &'static str {
        if matches!(self.mode, Mode::History) {
            tr(zh, "批量运行记录", "Batch history")
        } else if self.run.is_some() {
            tr(zh, "执行结果", "Batch results")
        } else {
            tr(zh, "批量执行命令", "Run batch")
        }
    }

    fn picker(&self, hosts: &[Host], p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let busy = self.running();
        let mut folders = vec![(json!("all"), tr(zh, "全部", "All").into())];
        folders.extend(self.folders.iter().map(|v| {
            (
                v["id"].clone(),
                v["name"].as_str().unwrap_or_default().to_owned(),
            )
        }));
        folders.push((json!("ungrouped"), tr(zh, "未分类", "Uncategorized").into()));
        let choices = self
            .visible()
            .map(|v| {
                (
                    v["id"].clone(),
                    v["name"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect::<Vec<_>>();
        let empty = choices.is_empty();
        let template = self
            .template()
            .and_then(|row| row["command"].as_str())
            .unwrap_or_default();
        let preview = parameters::batch_preview(template, &self.args(cx));
        let mut form = column()
            .child(
                line()
                    .child(
                        div().flex_1().min_w_0().child(
                            select(
                                "batch-folders",
                                json!(self.folder),
                                folders,
                                p,
                                cx,
                                |d, v, w, cx| {
                                    if !d.running() && v != d.folder {
                                        d.folder = v.as_str().unwrap_or("all").into();
                                        d.choose(None, w, cx);
                                    }
                                },
                            )
                            .compact(busy),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            select(
                                "batch-templates",
                                json!(self.selected),
                                choices,
                                p,
                                cx,
                                |d, v, w, cx| {
                                    if v != d.selected {
                                        d.choose(v.as_str(), w, cx);
                                    }
                                },
                            )
                            .compact(busy || empty),
                        ),
                    ),
            )
            .child(tr(zh, "命令预览", "Command preview"))
            .child(
                div()
                    .id("batch-preview")
                    .test_support()
                    .rounded(unit(8.))
                    .bg(p.section)
                    .min_h(unit(84.))
                    .p(unit(12.))
                    .whitespace_normal()
                    .child(if empty {
                        tr(zh, "当前分组没有命令。", "No templates in this folder.").into()
                    } else {
                        preview
                    }),
            );
        for (index, field) in &self.params {
            form = form.child(
                line()
                    .child(format!("{} {index}", tr(zh, "参数", "Parameter")))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .id(SharedString::from(format!("batch-arg-{index}")))
                            .test_support()
                            .child(Input::new(field).h(unit(32.)).disabled(busy)),
                    ),
            );
        }
        form = form.child(format!(
            "{} ({})",
            tr(zh, "目标主机", "Target hosts"),
            hosts.len()
        ));
        for host in hosts {
            form = form.child(
                line()
                    .child(icon("material-dns", 16., p.muted))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(host.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(text(12.))
                            .text_color(p.muted)
                            .truncate()
                            .child(host.address.clone()),
                    ),
            );
        }
        form
    }

    fn results(&self, run: &Value, p: Palette, zh: bool, cx: &Context<Self>) -> Div {
        let mut body = column();
        if let Some(message) = run["historyError"].as_str() {
            body = body.child(div().text_color(p.danger).child(format!(
                "{} {message}",
                tr(zh, "写入历史失败。", "History could not be saved.")
            )));
        }
        body = body.child(
            line()
                .text_color(p.muted)
                .child(div().flex_1().child(tr(zh, "主机", "Host")))
                .child(div().w(unit(108.)).child(tr(zh, "状态", "Status")))
                .child(div().w(unit(72.)).child(tr(zh, "退出码", "Exit code"))),
        );
        for (i, row) in run["results"].as_array().into_iter().flatten().enumerate() {
            let (status, color) = result_status(&row["status"], p, zh);
            let host = if let Mode::Run(hosts) = &self.mode {
                hosts.iter().find(|h| h.target.profile == row["profileId"])
            } else {
                None
            };
            let name = host
                .map(|h| h.name.as_str())
                .or_else(|| row["name"].as_str())
                .unwrap_or("—");
            let exit = row["exitCode"]
                .as_i64()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into());
            body = body.child(
                line()
                    .id(("batch-result", i))
                    .test_support()
                    .border_t_1()
                    .border_color(p.border)
                    .pt(unit(8.))
                    .child(
                        column()
                            .flex_1()
                            .gap(unit(2.))
                            .child(div().truncate().child(name.to_owned()))
                            .when_some(host, |d, h| {
                                d.child(
                                    div()
                                        .truncate()
                                        .text_size(text(11.))
                                        .text_color(p.muted)
                                        .child(h.address.clone()),
                                )
                            }),
                    )
                    .child(div().w(unit(108.)).text_color(color).child(status))
                    .child(div().w(unit(72.)).child(exit)),
            );
            if let Some(output) = row["error"]
                .as_str()
                .or_else(|| row["output"].as_str())
                .filter(|s| !s.is_empty())
            {
                let expanded = self.expanded.contains(&i);
                let title = if row["error"].is_string() {
                    tr(zh, "错误", "Error")
                } else {
                    tr(zh, "输出", "Output")
                };
                body = body.child(
                    p.action_button(("batch-output", i))
                        .ghost()
                        .aria_selected(expanded)
                        .label(title)
                        .on_click(cx.listener(move |d, _, _, cx| {
                            if !d.expanded.remove(&i) {
                                d.expanded.insert(i);
                            }
                            cx.notify();
                        })),
                );
                if expanded {
                    body = body.child(
                        div()
                            .id(("batch-output-body", i))
                            .test_support()
                            .p(unit(8.))
                            .bg(p.section)
                            .whitespace_normal()
                            .child(output.to_owned()),
                    );
                }
            }
            if row["outputTruncated"] == true {
                body = body.child(div().text_color(p.muted).child(tr(
                    zh,
                    "输出已截断",
                    "Output truncated",
                )));
            }
        }
        body
    }
}

impl Render for Dialog {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        let ws = owner.read(cx);
        if !ws.batch_live(w) {
            return div();
        }
        let (p, zh) = (ws.palette, ws.zh);
        let mut body = column().text_size(text(13.)).text_color(p.text);
        let mut footer = line().justify_end();
        if let Some(error) = &self.error {
            body = body.child(
                div()
                    .id("batch-error")
                    .test_support()
                    .text_color(p.danger)
                    .whitespace_normal()
                    .child(error.clone()),
            );
        }
        match &self.mode {
            Mode::Prepare(message, connect) => {
                body = body.child(
                    line()
                        .id("batch-prepare")
                        .text_color(p.faint)
                        .py(unit(8.))
                        .test_support()
                        .child(icon("material-dns", 18., p.muted))
                        .child(*message),
                );
                if let Some((key, name)) = connect {
                    let key = key.clone();
                    let owner = self.owner.clone();
                    footer = footer
                        .border_t_1()
                        .border_color(p.border)
                        .pt(unit(12.))
                        .child(
                            p.action_button("batch-connect")
                                .primary()
                                .panel_label(format!("{} {name}", tr(zh, "连接", "Connect")))
                                .on_click(move |_, w, cx| {
                                    let _ = owner.update(cx, |ws, cx| {
                                        if !ws.batch_live(w)
                                            || !ws.store.profiles.iter().any(|p| {
                                                p["id"] == key
                                                    && p["type"] == "ssh"
                                                    && p["deviceMode"] != "network-device"
                                            })
                                            || super::super::live_tabs(
                                                &ws.sessions.tabs,
                                                &ws.sessions.snapshot["sessions"],
                                            )
                                            .contains_key(key.as_str())
                                        {
                                            return;
                                        }
                                        w.close_dialog(cx);
                                        if ws.dashboard.status == 3 {
                                            ws.dashboard.status = 0;
                                        }
                                        ws.dashboard.selected = Some(key.clone());
                                        if !cfg!(test) {
                                            ws.open_profile(key.clone(), w, cx);
                                        }
                                        cx.notify();
                                    });
                                }),
                        );
                }
            }
            Mode::Run(hosts) if self.run.is_none() => {
                let busy = self.running();
                if busy {
                    body = body.child(
                        div()
                            .id("batch-running")
                            .test_support()
                            .text_color(p.muted)
                            .child(tr(zh, "正在执行…", "Running…")),
                    );
                }
                body = body.child(self.picker(hosts, p, zh, cx));
                let empty = self
                    .template()
                    .and_then(|t| t["command"].as_str())
                    .is_none_or(|s| s.trim().is_empty());
                footer = footer
                    .child(
                        p.action_button("batch-cancel")
                            .panel_label(tr(zh, "取消", "Cancel"))
                            .disabled(busy)
                            .on_click(cx.listener(|d, _, w, cx| {
                                if !d.running() {
                                    w.close_dialog(cx);
                                }
                            })),
                    )
                    .child(
                        p.action_button("batch-submit")
                            .primary()
                            .panel_label(tr(zh, "批量执行命令", "Run batch"))
                            .disabled(busy || empty)
                            .on_click(cx.listener(|d, _, w, cx| d.start(w, cx))),
                    );
            }
            Mode::History if self.error.is_none() => {
                if self.history.is_empty() {
                    let label = if self.pending.is_some() {
                        tr(zh, "正在加载…", "Loading…")
                    } else {
                        tr(zh, "暂无执行记录", "No batch history")
                    };
                    body = body.child(
                        div()
                            .id("batch-empty")
                            .test_support()
                            .text_color(p.muted)
                            .child(label),
                    );
                } else {
                    let choices = self
                        .history
                        .iter()
                        .map(|entry| {
                            (
                                entry["id"].clone(),
                                format!(
                                    "{} · {}",
                                    super::super::view::time(&entry["startedAt"], zh, false),
                                    entry["templateName"].as_str().unwrap_or("—")
                                ),
                            )
                        })
                        .collect();
                    let id = self
                        .run
                        .as_ref()
                        .map(|r| r["id"].clone())
                        .unwrap_or_default();
                    body = body.child(select(
                        "batch-entries",
                        id,
                        choices,
                        p,
                        cx,
                        |d, v, _, cx| {
                            d.run = d.history.iter().find(|item| item["id"] == v).cloned();
                            d.expanded.clear();
                            cx.notify();
                        },
                    ));
                }
            }
            _ => {}
        }
        if let Some(run) = &self.run {
            body = body.child(self.results(run, p, zh, cx));
            if matches!(self.mode, Mode::History) {
                body = body.child(div().text_color(p.faint).text_size(text(12.)).whitespace_normal().child(tr(
                    zh, "保留最近 30 次运行记录。命令输出和参数仅在当次会话显示。",
                    "The last 30 runs are kept. Output and arguments are only shown during the current session."
                )));
            }
        }
        column()
            .child(scroll::bounded(
                "batch-dialog",
                (design(w.viewport_size().height) - 192.).max(112.),
                body,
                p,
            ))
            .child(footer)
    }
}
